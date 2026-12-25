//! C2 评论抓取桥接：调用 tools/c2 下的 Node 脚本（复用 Edge 登录态 + 7890 代理）。
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};

fn c2_dir() -> PathBuf {
    if let Ok(p) = std::env::var("C2_TOOLS_DIR") {
        return PathBuf::from(p);
    }
    PathBuf::from(r"D:\deepseekworkspace\workbuddy_shared\outbox\选品工作台\tools\c2")
}

fn node_exe() -> String {
    std::env::var("C2_NODE").unwrap_or_else(|_| {
        r"C:\Users\75208\.workbuddy\binaries\node\versions\22.22.2\node.exe".to_string()
    })
}

fn node_path() -> String {
    std::env::var("C2_NODE_PATH").unwrap_or_else(|_| {
        r"C:\Users\75208\.workbuddy\binaries\node\workspace\node_modules".to_string()
    })
}

fn edge_running() -> usize {
    let out = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq msedge.exe", "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    out.lines()
        .filter(|l| l.to_lowercase().contains("msedge.exe"))
        .count()
}

fn proxy_ok() -> bool {
    use std::net::{SocketAddr, TcpStream};
    let addr: SocketAddr = "127.0.0.1:7890".parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_millis(800)).is_ok()
}

/// 前置检测：返回 (是否就绪, 提示文案)
pub fn env_check() -> (bool, String) {
    let cookies = std::env::var("TEMP")
        .map(|t| PathBuf::from(t).join("edgeprof").join("Default").join("Network").join("Cookies"))
        .unwrap_or_else(|_| PathBuf::from(r"C:\Users\75208\AppData\Local\Temp\edgeprof\Default\Network\Cookies"));
    let has_profile = cookies.exists();
    let fresh = if has_profile {
        cookies
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|mt| SystemTime::now().duration_since(mt).ok())
            .map(|d| d.as_secs() < 2 * 24 * 3600)
            .unwrap_or(false)
    } else {
        false
    };
    let edge = edge_running();
    let proxy = proxy_ok();

    if !proxy {
        return (false, "未检测到 127.0.0.1:7890 代理。C2 抓评论需海外出口，直连会触发 Amazon 风控；请先打开 FlClash 全局代理（7890）后重试。".to_string());
    }
    if edge > 0 {
        return (false, format!("检测到 {} 个 Edge 进程正在运行。请先完全退出 Edge，再点「抓评论」（登录态拷贝期间 Edge 会锁住 Cookies）。", edge));
    }
    if !has_profile {
        return (false, "未找到 Edge 登录态 %TEMP%\\edgeprof。需先在 Edge 登录 Amazon、完全退出 Edge 后运行 tools\\c2\\copy-edge-profile.ps1 拷贝登录态，再来抓评论。".to_string());
    }
    if !fresh {
        return (false, "Edge 登录态已超过 2 天可能过期。请在 Edge 重新登录 Amazon、完全退出后运行 tools\\c2\\copy-edge-profile.ps1 重拷登录态，再来抓评论。".to_string());
    }
    (true, "环境就绪：登录态新鲜、7890 代理在线、Edge 已退出".to_string())
}

/// 运行 C2 抓评论 + 导入，返回 (条数, 说明)
pub fn fetch_reviews(asin: &str, data_dir: &std::path::Path) -> Result<(usize, String), String> {
    let (ok, hint) = env_check();
    if !ok {
        return Err(hint);
    }
    let dir = c2_dir();
    let js_fetch = dir.join("c2-edge-reviews.js");
    let js_import = dir.join("c2-import.js");
    if !js_fetch.exists() || !js_import.exists() {
        return Err(format!("未找到 C2 脚本目录：{}", dir.display()));
    }
    let node = node_exe();
    let np = node_path();

    // 1) 抓取
    let out = Command::new(&node)
        .arg(&js_fetch)
        .arg(asin)
        .current_dir(&dir)
        .env("NODE_PATH", &np)
        .env("C2_PROXY", "http://127.0.0.1:7890")
        .output()
        .map_err(|e| format!("启动 Node 失败：{}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    let line = stdout
        .lines()
        .find(|l| l.starts_with("OK ") || l.starts_with("FAIL "))
        .unwrap_or("")
        .to_string();
    if !line.starts_with("OK ") {
        return Err(format!("C2 抓取未成功：{}（{}）", line, stderr.trim().chars().take(160).collect::<String>()));
    }
    let count: usize = line
        .split("抓到")
        .nth(1)
        .and_then(|s| s.split('条').next())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if count == 0 {
        return Err("C2 抓取到 0 条评论（可能登录态失效或触发风控，请重登 Amazon 后重拷登录态）。".to_string());
    }

    // 2) 导入 ai_packs
    let imp = Command::new(&node)
        .arg(&js_import)
        .arg(asin)
        .current_dir(&dir)
        .env("C2_APP_DATA", data_dir)
        .output()
        .map_err(|e| format!("启动导入脚本失败：{}", e))?;
    let imp_out = String::from_utf8_lossy(&imp.stdout).to_string();
    if !imp_out.contains("IMPORTED") {
        return Err(format!("C2 导入失败：{}", imp_out.trim().chars().take(160).collect::<String>()));
    }
    Ok((count, line))
}

/// 读取某 ASIN 已导入的真实评论（优先今天 ai_packs，否则最近日期）
pub fn load_reviews(data_dir: &std::path::Path, asin: &str) -> Option<serde_json::Value> {
    let packs = data_dir.join("ai_packs");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&packs)
        .ok()?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(&format!("{}_", asin)))
                    .unwrap_or(false)
        })
        .collect();
    dirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    for d in dirs {
        let p = d.join("reviews.json");
        if let Ok(t) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                return Some(v);
            }
        }
    }
    None
}
