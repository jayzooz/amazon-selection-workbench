//! Tauri command handlers.
use crate::amazon;
use crate::crawler;
use crate::model::*;
use crate::report::{self, ReportResult};
use crate::state::{AppState, Settings, SettingsView};
use crate::store;
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

pub const DEFAULT_ENDPOINT: &str =
    "https://github.com/jayzooz/amazon-selection-workbench/releases/latest/download/latest.json";

#[derive(Serialize, Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct UpdateProgress {
    pub stage: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ExportResult {
    pub path: String,
}

fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for ch in s.bytes() {
        if ch == b'=' || ch == b'\n' || ch == b'\r' || ch == b' ' {
            continue;
        }
        let v = b64_val(ch).ok_or_else(|| "Base64 数据无效".to_string())?;
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn settings_view(app: &AppHandle, st: &AppState) -> SettingsView {
    let s = st.settings.lock().unwrap().clone();
    SettingsView {
        settings: s,
        version: app.package_info().version.to_string(),
        base_dir: st.base.to_string_lossy().to_string(),
        default_data_dir: st.default_data_dir().to_string_lossy().to_string(),
        data_dir: st.data_dir().to_string_lossy().to_string(),
        default_endpoint: DEFAULT_ENDPOINT.to_string(),
        app_name: "Amazon 选品工作台".to_string(),
    }
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, Arc<AppState>>) -> SettingsView {
    settings_view(&app, &state)
}

pub fn validate_settings(s: &Settings) -> Result<(), String> {
    let t = s.crawl_time.trim();
    if t.len() != 5 || !t.contains(':') {
        return Err("抓取时间格式应为 HH:MM，例如 04:00".to_string());
    }
    for (i, c) in t.chars().enumerate() {
        if i == 2 {
            if c != ':' {
                return Err("抓取时间格式应为 HH:MM，例如 04:00".to_string());
            }
        } else if !c.is_ascii_digit() {
            return Err("抓取时间只能包含数字和冒号".to_string());
        }
    }
    let mut parts = t.split(':');
    let h: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(99);
    let m: u32 = parts.next().and_then(|x| x.parse().ok()).unwrap_or(99);
    if h > 23 || m > 59 {
        return Err("抓取时间超出范围（00:00 - 23:59）".to_string());
    }
    if !(0.0..=100.0).contains(&s.threshold) {
        return Err("潜力分阈值必须在 0 到 100 之间".to_string());
    }
    if !(3..=15).contains(&s.throttle_sec) {
        return Err("页间节流需在 3 到 15 秒之间".to_string());
    }
    if let Some(p) = &s.crawl_proxy {
        let p = p.trim();
        if !p.is_empty() && !(p.starts_with("http://") || p.starts_with("https://")) {
            return Err("抓取代理需以 http:// 或 https:// 开头，留空则直连".to_string());
        }
    }
    if let Some(ep) = &s.update_endpoint {
        let e = ep.trim();
        if !e.is_empty() && !(e.starts_with("http://") || e.starts_with("https://")) {
            return Err("更新源地址需以 http:// 或 https:// 开头".to_string());
        }
    }
    Ok(())
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    settings: Settings,
) -> Result<SettingsView, String> {
    validate_settings(&settings)?;
    {
        let mut cur = state.settings.lock().unwrap();
        let mut s = settings.clone();
        s.crawl_time = settings.crawl_time.trim().to_string();
        s.data_dir = match &settings.data_dir {
            Some(d) if !d.trim().is_empty() => Some(d.trim().to_string()),
            _ => None,
        };
        s.update_endpoint = match &settings.update_endpoint {
            Some(e) if !e.trim().is_empty() => Some(e.trim().to_string()),
            _ => None,
        };
        s.crawl_proxy = match &settings.crawl_proxy {
            Some(p) if !p.trim().is_empty() => Some(p.trim().to_string()),
            _ => None,
        };
        let proxy = s.crawl_proxy.clone();
        *cur = s;
        // 代理设置变更后重建抓取客户端
        state.set_client(crate::state::build_client(&proxy));
    }
    state.save_settings()?;
    let _ = std::fs::create_dir_all(state.data_dir());
    state.log_line("app.log", "settings saved");
    Ok(settings_view(&app, &state))
}

#[tauri::command]
pub fn get_dashboard(state: State<'_, Arc<AppState>>) -> Result<Dashboard, String> {
    let threshold = state.settings.lock().unwrap().threshold;
    store::build_dashboard(&state.data_dir(), threshold)
}

#[tauri::command]
pub fn get_categories(state: State<'_, Arc<AppState>>) -> Vec<CategoryStatus> {
    let ddir = state.data_dir();
    if let Some(dt) = store::latest_date(&ddir) {
        if let Some(s) = store::load_snapshot(&ddir, &dt) {
            if !s.categories.is_empty() {
                return s.categories;
            }
        }
    }
    let mut cats = store::load_cat_cache(&ddir);
    if cats.is_empty() {
        cats = amazon::fallback_categories();
    }
    cats.into_iter()
        .map(|c| CategoryStatus {
            slug: c.slug,
            name: c.name,
            zh: c.zh,
            best: ListStatus {
                status: "pending".to_string(),
                ..Default::default()
            },
            new_rel: ListStatus {
                status: "pending".to_string(),
                ..Default::default()
            },
        })
        .collect()
}

#[tauri::command]
pub fn get_category(state: State<'_, Arc<AppState>>, slug: String) -> Result<CategoryView, String> {
    store::build_category_view(&state.data_dir(), &slug)
}

#[tauri::command]
pub fn get_crawl_status(state: State<'_, Arc<AppState>>) -> CrawlStatus {
    state.crawl.lock().unwrap().clone()
}

#[tauri::command]
pub fn start_crawl(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if state.crawling.load(Ordering::SeqCst) {
        return Err("正在抓取中，请稍候".to_string());
    }
    let st = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        crawler::run_crawl(app, st, false).await;
    });
    Ok(())
}

#[tauri::command]
pub fn pause_crawl(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if !state.crawling.load(Ordering::SeqCst) {
        return Err("当前没有抓取任务".to_string());
    }
    state.paused.store(true, Ordering::SeqCst);
    state.log_line("crawl.log", "pause requested");
    Ok(())
}

#[tauri::command]
pub fn resume_crawl(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.paused.store(false, Ordering::SeqCst);
    state.log_line("crawl.log", "resume requested");
    Ok(())
}

#[tauri::command]
pub fn cancel_crawl(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if !state.crawling.load(Ordering::SeqCst) {
        return Err("当前没有抓取任务".to_string());
    }
    state.cancel.store(true, Ordering::SeqCst);
    state.paused.store(false, Ordering::SeqCst);
    state.log_line("crawl.log", "cancel requested");
    Ok(())
}

#[tauri::command]
pub fn retry_failed(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if state.crawling.load(Ordering::SeqCst) {
        return Err("正在抓取中，请稍候".to_string());
    }
    let st = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        crawler::run_retry_failed(app, st, false).await;
    });
    Ok(())
}


fn detail_is_fresh(d: &ProductDetail) -> bool {
    let s: String = d.fetched_at.chars().take(10).collect();
    match (
        chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d"),
        chrono::Local::now().date_naive(),
    ) {
        (Ok(dt), today) => (today - dt).num_days() < 3,
        _ => false,
    }
}

#[tauri::command]
pub async fn get_item(
    state: State<'_, Arc<AppState>>,
    asin: String,
    force: Option<bool>,
) -> Result<ItemView, String> {
    let st = state.inner().clone();
    let ddir = st.data_dir();
    let (item, snap_date) = store::find_item(&ddir, &asin)?;
    let force = force.unwrap_or(false);
    let path = ddir.join("details").join(format!("{}.json", asin));
    let cached: Option<ProductDetail> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let detail = match cached {
        Some(c) if !force && detail_is_fresh(&c) => c,
        other => {
            let d = amazon::fetch_detail(&st.http(), &asin).await;
            if d.ok {
                let _ = std::fs::create_dir_all(ddir.join("details"));
                if let Ok(t) = serde_json::to_string(&d) {
                    let _ = std::fs::write(&path, t);
                }
                d
            } else if let Some(c) = other {
                let mut c2 = c;
                c2.error = Some(format!(
                    "最新抓取失败，显示的是缓存数据：{}",
                    d.error.clone().unwrap_or_default()
                ));
                c2
            } else {
                d
            }
        }
    };
    let detail_date = detail.fetched_at.clone();
    Ok(ItemView {
        item,
        detail,
        detail_date,
        snapshot_date: snap_date,
    })
}

#[tauri::command]
pub fn get_watchlist(state: State<'_, Arc<AppState>>) -> Vec<WatchRow> {
    store::watch_rows(&state.data_dir())
}

#[tauri::command]
pub fn watch_add(
    state: State<'_, Arc<AppState>>,
    asin: String,
    priority: String,
    note: String,
) -> Result<Vec<WatchRow>, String> {
    let ddir = state.data_dir();
    let mut list = store::load_watchlist(&ddir);
    if list.iter().any(|w| w.asin == asin) {
        return Err("该商品已在选品池中".to_string());
    }
    let (item, _) = store::find_item(&ddir, &asin)?;
    list.push(WatchEntry {
        asin,
        priority: if priority.is_empty() { "B".into() } else { priority },
        note,
        added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        title: item.title.clone(),
        image: item.image.clone(),
        price_at_add: item.price,
        rating_at_add: item.rating,
        reviews_at_add: item.reviews,
    });
    store::save_watchlist(&ddir, &list)?;
    Ok(store::watch_rows(&ddir))
}

#[tauri::command]
pub fn watch_update(
    state: State<'_, Arc<AppState>>,
    asin: String,
    priority: String,
    note: String,
) -> Result<Vec<WatchRow>, String> {
    let ddir = state.data_dir();
    let mut list = store::load_watchlist(&ddir);
    if let Some(w) = list.iter_mut().find(|w| w.asin == asin) {
        w.priority = priority;
        w.note = note;
    }
    store::save_watchlist(&ddir, &list)?;
    Ok(store::watch_rows(&ddir))
}

#[tauri::command]
pub fn watch_remove(state: State<'_, Arc<AppState>>, asin: String) -> Result<Vec<WatchRow>, String> {
    let ddir = state.data_dir();
    let mut list = store::load_watchlist(&ddir);
    list.retain(|w| w.asin != asin);
    store::save_watchlist(&ddir, &list)?;
    Ok(store::watch_rows(&ddir))
}

#[tauri::command]
pub fn save_export(
    state: State<'_, Arc<AppState>>,
    filename: String,
    base64_data: String,
) -> Result<ExportResult, String> {
    let safe: String = filename
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let dir = state.data_dir().join("exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(safe);
    let bytes = b64_decode(&base64_data)?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(ExportResult {
        path: path.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("只允许打开 http/https 链接".to_string());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn generate_report(state: State<'_, Arc<AppState>>) -> Result<ReportResult, String> {
    let threshold = state.settings.lock().unwrap().threshold;
    let r = report::generate(&state.data_dir(), threshold)?;
    state.log_line("app.log", &format!("report generated: {}", r.html_path));
    Ok(r)
}

#[tauri::command]
pub fn get_logs(state: State<'_, Arc<AppState>>, kind: String) -> Vec<String> {
    let name = match kind.as_str() {
        "update" => "update.log",
        "app" => "app.log",
        _ => "crawl.log",
    };
    let p = state.base.join("logs").join(name);
    let txt = std::fs::read_to_string(p).unwrap_or_default();
    let lines: Vec<String> = txt.lines().map(|s| s.to_string()).collect();
    let start = lines.len().saturating_sub(200);
    lines[start..].to_vec()
}

/// 候选更新源：设置里可用分号分隔多个镜像；默认源总在末尾兜底。
fn candidate_endpoints(endpoint: Option<String>) -> Vec<url::Url> {
    let mut urls: Vec<url::Url> = Vec::new();
    for part in endpoint.unwrap_or_default().split(';') {
        let s = part.trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(u) = url::Url::parse(s) {
            if !urls.contains(&u) {
                urls.push(u);
            }
        }
    }
    if let Ok(def) = url::Url::parse(DEFAULT_ENDPOINT) {
        if !urls.contains(&def) {
            urls.push(def);
        }
    }
    urls
}

/// 逐源重试检查更新（每源 2 次、间隔 1.5s），任一成功即返回。
async fn check_with_retry(
    app: &AppHandle,
    endpoints: &[url::Url],
) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let mut last = String::new();
    for url in endpoints {
        let updater = match app
            .updater_builder()
            .endpoints(vec![url.clone()])
            .and_then(|b| b.build())
        {
            Ok(u) => u,
            Err(e) => {
                last = e.to_string();
                continue;
            }
        };
        for attempt in 0..2 {
            match updater.check().await {
                Ok(v) => return Ok(v),
                Err(e) => {
                    last = e.to_string();
                    if attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    }
                }
            }
        }
    }
    Err(last)
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Option<UpdateInfo>, String> {
    let endpoint = state.settings.lock().unwrap().update_endpoint.clone();
    let urls = candidate_endpoints(endpoint);
    let res = check_with_retry(&app, &urls).await;
    match res {
        Ok(Some(u)) => {
            state.log_line(
                "update.log",
                &format!("update available: {} -> {}", u.current_version, u.version),
            );
            Ok(Some(UpdateInfo {
                version: u.version.clone(),
                current_version: u.current_version.clone(),
                notes: u.body.clone(),
                date: u.date.map(|d| d.to_string()),
            }))
        }
        Ok(None) => {
            state.log_line("update.log", "no update available");
            Ok(None)
        }
        Err(e) => {
            state.log_line("update.log", &format!("check failed ({} sources): {}", urls.len(), e));
            Err(format!(
                "直连 GitHub 检查更新失败（已重试 {} 个源）。若网络不稳，可在「设置」里填写镜像源（多个用分号分隔）后重试。详情：{}",
                urls.len(),
                e
            ))
        }
    }
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let endpoint = state.settings.lock().unwrap().update_endpoint.clone();
    let urls = candidate_endpoints(endpoint);
    let update = match check_with_retry(&app, &urls).await? {
        Some(u) => u,
        None => return Err("当前已是最新版本".to_string()),
    };
    let version = update.version.clone();
    state.log_line("update.log", &format!("downloading update {}", version));
    let _ = app.emit(
        "update_progress",
        UpdateProgress {
            stage: "downloading".to_string(),
            downloaded: 0,
            total: None,
            message: "正在下载并安装更新...".to_string(),
        },
    );
    let res = update.download_and_install(|_chunk: usize, _total: Option<u64>| {}, || {}).await;
    if let Err(e) = res {
        state.log_line("update.log", &format!("install failed: {}", e));
        return Err(format!("更新安装失败: {}", e));
    }
    state.log_line("update.log", &format!("update {} installed, restarting", version));
    let _ = app.emit(
        "update_progress",
        UpdateProgress {
            stage: "done".to_string(),
            downloaded: 0,
            total: None,
            message: "更新安装完成，正在重启...".to_string(),
        },
    );
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    app.restart();
}

#[tauri::command]
pub fn js_log(state: State<'_, Arc<AppState>>, msg: String) {
    state.log_line("app.log", &format!("[ui] {}", msg));
}

/// 探测当前抓取代理/网络是否可用（返回 (是否可用, 提示)）
pub async fn probe_crawl_proxy_inner(st: &Arc<AppState>) -> (bool, String) {
    let proxy = st.settings.lock().unwrap().crawl_proxy.clone();
    let client = crate::state::build_client(&proxy);
    let mode = match &proxy {
        Some(p) if !p.trim().is_empty() => format!("代理 {}", p.trim()),
        _ => "直连".to_string(),
    };
    let has_proxy = proxy.as_deref().map(|p| !p.trim().is_empty()).unwrap_or(false);
    let url = format!("{}/gp/bestsellers/", crate::amazon::BASE);
    let (ready, hint) = match crate::amazon::fetch_html(&client, &url).await {
        Ok(_) => (true, format!("{} 可用：Amazon 页面正常，可以开始抓取", mode)),
        Err(e) => {
            let m = e.msg();
            if m.starts_with("网络错误") || m.starts_with("HTTP 错误") {
                let h = if has_proxy {
                    format!("代理/网络不可用：{} 连不上或 Amazon 返回 {}, 请检查 FlClash 7890 是否运行后重试", mode, m)
                } else {
                    format!("网络不可用：直连 Amazon 失败（{}），请检查网络或到设置里填抓取代理（如 http://127.0.0.1:7890）", m)
                };
                (false, h)
            } else if m.contains("验证码") {
                (true, format!("{} 网络通，但 Amazon 返回验证码页，抓取时会自动退避重试", mode))
            } else {
                (false, format!("{} 探测失败：{}", mode, m))
            }
        }
    };
    (ready, hint)
}

/// 探测当前抓取代理/网络是否可用（开始抓取前调用，避免空跑 80 页全失败）
#[tauri::command]
pub async fn probe_crawl_proxy(state: State<'_, Arc<AppState>>) -> Result<serde_json::Value, String> {
    let (ready, hint) = probe_crawl_proxy_inner(&state).await;
    let mode = match &state.settings.lock().unwrap().crawl_proxy {
        Some(p) if !p.trim().is_empty() => format!("代理 {}", p.trim()),
        _ => "直连".to_string(),
    };
    Ok(serde_json::json!({ "ready": ready, "mode": mode, "hint": hint }))
}
