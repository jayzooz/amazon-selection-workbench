//! Crawl orchestration.
use crate::amazon;
use crate::model::*;
use crate::state::AppState;
use crate::store;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

fn emit(
    app: &AppHandle,
    kind: &str,
    done: usize,
    total: usize,
    current: &str,
    message: &str,
    ok: Option<bool>,
    summary: Option<CrawlSummary>,
) {
    let _ = app.emit(
        "crawl",
        CrawlEvent {
            kind: kind.to_string(),
            done,
            total,
            current: current.to_string(),
            message: message.to_string(),
            ok,
            summary,
        },
    );
}

fn pending_list() -> ListStatus {
    ListStatus {
        status: "pending".to_string(),
        ..Default::default()
    }
}

fn apply_group(snap: &mut Snapshot, list: &str, cat: &Category, st: &ListStatus, items: Vec<RawItem>) {
    if st.status == "ok" {
        snap.items
            .retain(|i| !(i.list == list && i.category_slug == cat.slug));
        snap.items.extend(items);
    }
    if !snap.categories.iter().any(|c| c.slug == cat.slug) {
        snap.categories.push(CategoryStatus {
            slug: cat.slug.clone(),
            name: cat.name.clone(),
            zh: cat.zh.clone(),
            best: pending_list(),
            new_rel: pending_list(),
        });
    }
    if let Some(cs) = snap.categories.iter_mut().find(|c| c.slug == cat.slug) {
        cs.name = cat.name.clone();
        cs.zh = cat.zh.clone();
        if list == "bestsellers" {
            cs.best = st.clone();
        } else {
            cs.new_rel = st.clone();
        }
    }
}

pub async fn run_crawl(app: AppHandle, st: Arc<AppState>, auto: bool) -> CrawlSummary {
    if st.crawling.swap(true, Ordering::SeqCst) {
        return CrawlSummary {
            date: String::new(),
            started_at: String::new(),
            finished_at: String::new(),
            duration_secs: 0,
            total_categories: 0,
            pages_ok: 0,
            pages_failed: 0,
            pages_empty: 0,
            pages_captcha: 0,
            pages_network: 0,
            items_total: 0,
            unique_asins: 0,
            price_missing: 0,
            failures: vec![],
            aborted: true,
            message: "已有抓取任务在运行".to_string(),
        };
    }
    st.paused.store(false, Ordering::SeqCst);
    st.cancel.store(false, Ordering::SeqCst);
    let started = Instant::now();
    let started_at = amazon::now_iso();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let ddir = st.data_dir();
    let _ = std::fs::create_dir_all(&ddir);
    st.log_line("crawl.log", &format!("=== start {} auto={} ===", today, auto));

    // 开抓前探测代理/网络：出口不可用立刻中止，不空跑 80 页全失败
    let probe = crate::commands::probe_crawl_proxy_inner(&st).await;
    if !probe.0 {
        let reason = probe.1;
        st.log_line("crawl.log", &format!("=== aborted before crawl: {} ===", reason));
        let summary = CrawlSummary {
            date: today.clone(),
            started_at: started_at.clone(),
            finished_at: amazon::now_iso(),
            duration_secs: started.elapsed().as_secs(),
            total_categories: 0,
            pages_ok: 0,
            pages_failed: 0,
            pages_empty: 0,
            pages_captcha: 0,
            pages_network: 0,
            items_total: 0,
            unique_asins: 0,
            price_missing: 0,
            failures: vec![],
            aborted: true,
            message: reason.clone(),
        };
        {
            let mut cs = st.crawl.lock().unwrap();
            cs.running = false;
            cs.paused = false;
            cs.message = reason.clone();
            cs.finished_at = Some(amazon::now_iso());
            cs.summary = Some(summary.clone());
        }
        st.save_crawl_status();
        emit(&app, "done", 0, 0, "", &reason, Some(false), Some(summary.clone()));
        st.crawling.store(false, Ordering::SeqCst);
        return summary;
    }
    st.log_line("crawl.log", &format!("probe ok: {}", probe.1));
    emit(&app, "start", 0, 0, "", "正在获取类目导航...", None, None);

    let cats = match amazon::fetch_categories(&st.http()).await {
        Ok(c) => {
            st.log_line("crawl.log", &format!("categories fetched: {}", c.len()));
            store::save_cat_cache(&ddir, &c);
            c
        }
        Err(e) => {
            st.log_line("crawl.log", &format!("categories fetch failed: {}", e.msg()));
            let cached = store::load_cat_cache(&ddir);
            if cached.is_empty() {
                amazon::fallback_categories()
            } else {
                cached
            }
        }
    };
    let total = cats.len() * 2;
    let mut snap = store::load_snapshot(&ddir, &today).unwrap_or_else(|| Snapshot {
        date: today.clone(),
        generated_at: String::new(),
        categories: vec![],
        items: vec![],
    });
    for c in &cats {
        if !snap.categories.iter().any(|x| x.slug == c.slug) {
            snap.categories.push(CategoryStatus {
                slug: c.slug.clone(),
                name: c.name.clone(),
                zh: c.zh.clone(),
                best: pending_list(),
                new_rel: pending_list(),
            });
        }
    }
    {
        let mut cs = st.crawl.lock().unwrap();
        cs.running = true;
        cs.paused = false;
        cs.done = 0;
        cs.total = total;
        cs.current = String::new();
        cs.message = "正在抓取".to_string();
        cs.started_at = Some(started_at.clone());
        cs.finished_at = None;
    }
    st.save_crawl_status();
    emit(
        &app,
        "start",
        0,
        total,
        "",
        &format!("共 {} 个类目 x 2 榜单 = {} 页，预计 8-15 分钟", cats.len(), total),
        None,
        None,
    );

    let mut done = 0usize;
    let mut pages_ok = 0usize;
    let mut pages_failed = 0usize;
    let mut pages_empty = 0usize;
    let mut failures: Vec<CrawlFailure> = Vec::new();
    let mut aborted = false;
    let mut abort_msg = String::new();
    let mut captcha_streak = 0u32;
    let mut network_streak = 0u32;
    let mut pages_captcha = 0usize;
    let mut pages_network = 0usize;
    const NETWORK_ABORT_THRESHOLD: u32 = 5;
    let throttle_sec = {
        let s = st.settings.lock().unwrap();
        s.throttle_sec.clamp(3, 15)
    } as f64;

    'outer: for c in &cats {
        for (kind, kind_zh) in [("bestsellers", "热销榜"), ("new-releases", "新品榜")] {
            // 取消检查
            if st.cancel.load(Ordering::SeqCst) {
                aborted = true;
                abort_msg = "用户取消抓取（已完成部分已保存）".to_string();
                break 'outer;
            }
            // 暂停等待（每 0.3s 检查一次恢复或取消）
            if st.paused.load(Ordering::SeqCst) {
                {
                    let mut cs = st.crawl.lock().unwrap();
                    cs.paused = true;
                    cs.message = "已暂停".to_string();
                }
                emit(&app, "paused", done, total, "", "已暂停，点「继续」恢复", None, None);
                st.log_line("crawl.log", "=== paused ===");
                while st.paused.load(Ordering::SeqCst) && !st.cancel.load(Ordering::SeqCst) {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                }
                {
                    let mut cs = st.crawl.lock().unwrap();
                    cs.paused = false;
                }
                if st.cancel.load(Ordering::SeqCst) {
                    aborted = true;
                    abort_msg = "用户取消抓取（已完成部分已保存）".to_string();
                    break 'outer;
                }
                st.log_line("crawl.log", "=== resumed ===");
                emit(&app, "resumed", done, total, "", "已继续抓取", None, None);
            }
            // 页间节流：默认 6-10 秒/页（设置可调 3-15）；连续验证码退避 8+4×streak 上限 24 秒
            if done > 0 {
                let (lo, span) = if captcha_streak > 0 {
                    ((8.0 + (captcha_streak.min(4) as f64) * 4.0).min(24.0), 6.0)
                } else {
                    (throttle_sec, 4.0)
                };
                amazon::sleep_rand(lo, span).await;
            }
            let current = format!("{} · {}", c.zh, kind_zh);
            emit(
                &app,
                "progress",
                done,
                total,
                &current,
                &format!("抓取中 {}", current),
                None,
                None,
            );
            {
                let mut cs = st.crawl.lock().unwrap();
                cs.done = done;
                cs.current = current.clone();
            }
            let mut lst = ListStatus {
                status: "failed".to_string(),
                count: 0,
                attempts: 0,
                error: None,
                fetched_at: Some(amazon::now_iso()),
            };
            let mut new_items: Vec<RawItem> = Vec::new();
            match amazon::fetch_list_with_retry(&st.http(), kind, c, 3).await {
                Ok(lf) => {
                    captcha_streak = 0;
                    network_streak = 0;
                    let n = lf.items.len();
                    new_items = lf.items;
                    lst.status = "ok".to_string();
                    lst.count = n;
                    lst.attempts = lf.attempts;
                    pages_ok += 1;
                    st.log_line(
                        "crawl.log",
                        &format!("OK {} {} count={} attempts={}", c.slug, kind, n, lf.attempts),
                    );
                    emit(
                        &app,
                        "log",
                        done + 1,
                        total,
                        &current,
                        &format!("成功：{}（{} 条，尝试 {} 次）", current, n, lf.attempts),
                        Some(true),
                        None,
                    );
                }
                Err((msg, att)) => {
                    lst.attempts = att;
                    lst.error = Some(msg.clone());
                    if msg.starts_with("空榜单:") {
                        captcha_streak = 0;
                        network_streak = 0;
                        lst.status = "empty".to_string();
                        pages_empty += 1;
                        st.log_line(
                            "crawl.log",
                            &format!("EMPTY {} {} attempts={} err={}", c.slug, kind, att, msg),
                        );
                        emit(
                            &app,
                            "log",
                            done + 1,
                            total,
                            &current,
                            &format!("空榜单：{}（页面正常但无商品）", current),
                            Some(true),
                            None,
                        );
                    } else {
                        let is_network = msg.starts_with("网络错误") || msg.starts_with("HTTP 错误");
                        let is_captcha = msg.contains("验证码") || msg.contains("3781 字节");
                        if is_captcha {
                            captcha_streak += 1;
                            pages_captcha += 1;
                        } else {
                            captcha_streak = 0;
                        }
                        if is_network {
                            network_streak += 1;
                            pages_network += 1;
                        } else {
                            network_streak = 0;
                        }
                        pages_failed += 1;
                        failures.push(CrawlFailure {
                            slug: c.slug.clone(),
                            zh: c.zh.clone(),
                            list: kind.to_string(),
                            attempts: att,
                            error: msg.clone(),
                        });
                        let tag = if is_network { "NET" } else if is_captcha { "CAPTCHA" } else { "FAIL" };
                        st.log_line(
                            "crawl.log",
                            &format!("{} {} {} attempts={} err={}", tag, c.slug, kind, att, msg),
                        );
                        emit(
                            &app,
                            "log",
                            done + 1,
                            total,
                            &current,
                            &format!("{}：{}（{}）", if is_network { "网络错误" } else { "失败" }, current, msg),
                            Some(false),
                            None,
                        );
                    }
                }
            }
            apply_group(&mut snap, kind, c, &lst, new_items);
            snap.generated_at = amazon::now_iso();
            if let Err(e) = store::save_snapshot(&ddir, &snap) {
                st.log_line("crawl.log", &format!("save snapshot failed: {}", e));
            }
            done += 1;
            {
                let mut cs = st.crawl.lock().unwrap();
                cs.done = done;
            }
            if network_streak >= NETWORK_ABORT_THRESHOLD {
                aborted = true;
                abort_msg = format!("连续 {} 页网络错误（代理/出口掉线），已中止本轮，已抓数据已保存；网络恢复后点「重试失败页」续抓", network_streak);
                st.log_line("crawl.log", &format!("=== abort: {} ===", abort_msg));
                break 'outer;
            }
            if done == 4 && pages_ok == 0 {
                aborted = true;
                abort_msg = "前 4 页全部失败（可能被验证码拦截或网络异常），已中止".to_string();
                break 'outer;
            }
        }
    }

    let finished_at = amazon::now_iso();
    let duration_secs = started.elapsed().as_secs();
    let dv = store::derive(&snap, None, None);
    let unique_asins = dv.scored.len();
    let price_missing = dv.scored.iter().filter(|s| !s.has_price).count();
    let items_total = snap.items.len();
    let msg = if aborted {
        abort_msg.clone()
    } else if failures.is_empty() {
        "抓取完成".to_string()
    } else {
        format!("抓取完成，{} 页失败（验证码 {} / 网络错误 {}）", pages_failed, pages_captcha, pages_network)
    };
    let summary = CrawlSummary {
        date: today.clone(),
        started_at: started_at.clone(),
        finished_at: finished_at.clone(),
        duration_secs,
        total_categories: cats.len(),
        pages_ok,
        pages_failed,
        pages_empty,
        pages_captcha,
        pages_network,
        items_total,
        unique_asins,
        price_missing,
        failures: failures.clone(),
        aborted,
        message: msg.clone(),
    };
    {
        let mut cs = st.crawl.lock().unwrap();
        cs.running = false;
        cs.paused = false;
        cs.done = done;
        cs.total = total;
        cs.current = String::new();
        cs.message = msg.clone();
        cs.finished_at = Some(finished_at.clone());
        cs.summary = Some(summary.clone());
    }
    st.save_crawl_status();
    st.log_line(
        "crawl.log",
        &format!(
            "=== done ok={} failed={} captcha={} network={} empty={} items={} unique={} price_missing={} duration={}s msg={} ===",
            pages_ok, pages_failed, pages_captcha, pages_network, pages_empty, items_total, unique_asins, price_missing, duration_secs, msg
        ),
    );
    emit(&app, "done", done, total, "", &msg, Some(!aborted), Some(summary.clone()));
    st.crawling.store(false, Ordering::SeqCst);
    // 全量抓取完成后，自动对当前失败页做一轮重试（复用 v0.3.1 remaining 收敛机制）；
    // 空榜单 EMPTY 不在 failures 中、不会重试；仍失败的保留状态供下次手动重试。
    if !aborted && !failures.is_empty() {
        st.log_line("crawl.log", "=== auto retry after full crawl ===");
        run_retry_failed(app, st, true).await;
    }
    summary
}




/// 只重抓上一次汇总中「失败」的页（不含空榜单），合并进当天快照。返回重抓页数。
/// skip_network=true 时跳过网络错误页（自动重试用，等出口恢复后再手动重试）
pub async fn run_retry_failed(app: AppHandle, st: Arc<AppState>, skip_network: bool) -> usize {
    let ddir = st.data_dir();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut snap = match store::load_snapshot(&ddir, &today) {
        Some(s) => s,
        None => return 0,
    };
    let cats = store::load_cat_cache(&ddir);
    if cats.is_empty() {
        return 0;
    }
    let failures = st
        .crawl
        .lock()
        .unwrap()
        .summary
        .as_ref()
        .map(|s| s.failures.clone())
        .unwrap_or_default();
    if failures.is_empty() {
        return 0;
    }
    st.crawling.store(true, Ordering::SeqCst);
    st.paused.store(false, Ordering::SeqCst);
    st.cancel.store(false, Ordering::SeqCst);
    st.log_line("crawl.log", &format!("=== retry_failed {} pages ===", failures.len()));
    let total = failures.len();
    // 失败集合：默认保留全部，成功的页移除；空榜单不算失败也移除。
    // 每轮结束把该集合写回 summary.failures，避免下次重试复用最初的失败列表。
    let mut remaining: Vec<CrawlFailure> = failures.clone();
    let mut done = 0usize;
    let mut ok = 0usize;
    let mut fail = 0usize;
    let mut captcha_streak = 0u32;
    let mut network_streak = 0u32;
    let throttle_sec = {
        let s = st.settings.lock().unwrap();
        s.throttle_sec.clamp(3, 15)
    } as f64;
    for f in &failures {
        if st.cancel.load(Ordering::SeqCst) {
            break;
        }
        // 自动重试时跳过网络错误页，留待出口恢复后手动重试
        if skip_network && (f.error.starts_with("网络错误") || f.error.starts_with("HTTP 错误")) {
            done += 1;
            continue;
        }
        if network_streak >= 5 {
            st.log_line("crawl.log", "=== retry abort: 连续 5 页网络错误，等出口恢复后再重试 ===");
            break;
        }
        let cat = match cats.iter().find(|c| c.slug == f.slug) {
            Some(c) => c.clone(),
            None => continue,
        };
        let current = format!("{} · {}", cat.zh, f.list);
        // 节流：默认 6-10 秒（设置可调 3-15）；连续验证码退避 8+4×streak 上限 24 秒
        let (lo, span) = if captcha_streak > 0 {
            ((8.0 + (captcha_streak.min(4) as f64) * 4.0).min(24.0), 6.0)
        } else {
            (throttle_sec, 4.0)
        };
        amazon::sleep_rand(lo, span).await;
        emit(&app, "progress", done, total, &current, &format!("重试 {}/{} {}", done + 1, total, current), None, None);
        let lf = amazon::fetch_list_with_retry(&st.http(), &f.list, &cat, 3).await;
        match lf {
            Ok(lf) => {
                ok += 1;
                captcha_streak = 0;
                network_streak = 0;
                remaining.retain(|x| !(x.slug == f.slug && x.list == f.list));
                let lst = ListStatus {
                    status: "ok".to_string(),
                    count: lf.items.len(),
                    attempts: lf.attempts,
                    error: None,
                    fetched_at: Some(amazon::now_iso()),
                };
                apply_group(&mut snap, &f.list, &cat, &lst, lf.items);
                st.log_line("crawl.log", &format!("RETRY OK {} {} count={}", f.slug, f.list, lst.count));
                emit(&app, "log", done + 1, total, &current, &format!("重试成功：{}", current), Some(true), None);
            }
            Err((msg, att)) => {
                fail += 1;
                let is_empty = msg.starts_with("空榜单:");
                let is_captcha = msg.contains("验证码") || msg.contains("3781 字节");
                let is_network = msg.starts_with("网络错误") || msg.starts_with("HTTP 错误");
                if is_captcha { captcha_streak += 1; } else { captcha_streak = 0; }
                if is_network { network_streak += 1; } else { network_streak = 0; }
                let status = if is_empty { "empty" } else { "failed" };
                if is_empty {
                    remaining.retain(|x| !(x.slug == f.slug && x.list == f.list));
                } else if let Some(x) = remaining.iter_mut().find(|x| x.slug == f.slug && x.list == f.list) {
                    x.attempts = att;
                    x.error = msg.clone();
                }
                let lst = ListStatus {
                    status: status.to_string(),
                    count: 0,
                    attempts: att,
                    error: Some(msg.clone()),
                    fetched_at: Some(amazon::now_iso()),
                };
                apply_group(&mut snap, &f.list, &cat, &lst, vec![]);
                let rtag = if is_empty { "EMPTY" } else if is_network { "RETRY_NET" } else if is_captcha { "RETRY_CAPTCHA" } else { "FAIL" };
                st.log_line("crawl.log", &format!("{} {} {} err={}", rtag, f.slug, f.list, msg));
                emit(&app, "log", done + 1, total, &current, &format!("重试{}：{}（{}）", if is_empty { "空榜单" } else { "失败" }, current, msg), Some(is_empty), None);
            }
        }
        done += 1;
        snap.generated_at = amazon::now_iso();
        let _ = store::save_snapshot(&ddir, &snap);
    }
    let still = remaining.len();
    let summary_msg = format!("重试完成：成功 {} 页 / 仍失败 {} 页（剩余待重试 {}）", ok, fail, still);
    st.log_line("crawl.log", &format!("=== retry done ok={} fail={} remaining={} ===", ok, fail, still));
    {
        let mut cs = st.crawl.lock().unwrap();
        cs.running = false;
        cs.paused = false;
        cs.message = summary_msg.clone();
        cs.done = done;
        cs.total = total;
        if let Some(s) = cs.summary.as_mut() {
            s.pages_ok += ok;
            s.pages_failed = still;
            s.failures = remaining;
            s.message = summary_msg.clone();
        }
    }
    st.save_crawl_status();
    emit(&app, "done", done, total, "", &summary_msg, Some(still == 0), None);
    st.crawling.store(false, Ordering::SeqCst);
    done
}
