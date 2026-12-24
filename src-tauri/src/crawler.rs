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
            items_total: 0,
            unique_asins: 0,
            price_missing: 0,
            failures: vec![],
            aborted: true,
            message: "已有抓取任务在运行".to_string(),
        };
    }
    let started = Instant::now();
    let started_at = amazon::now_iso();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let ddir = st.data_dir();
    let _ = std::fs::create_dir_all(&ddir);
    st.log_line("crawl.log", &format!("=== start {} auto={} ===", today, auto));
    emit(&app, "start", 0, 0, "", "正在获取类目导航...", None, None);

    let cats = match amazon::fetch_categories(&st.client).await {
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
    let mut failures: Vec<CrawlFailure> = Vec::new();
    let mut aborted = false;
    let mut abort_msg = String::new();

    'outer: for c in &cats {
        for (kind, kind_zh) in [("bestsellers", "热销榜"), ("new-releases", "新品榜")] {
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
            match amazon::fetch_list_with_retry(&st.client, kind, c, 3).await {
                Ok(lf) => {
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
                    pages_failed += 1;
                    failures.push(CrawlFailure {
                        slug: c.slug.clone(),
                        zh: c.zh.clone(),
                        list: kind.to_string(),
                        attempts: att,
                        error: msg.clone(),
                    });
                    st.log_line(
                        "crawl.log",
                        &format!("FAIL {} {} attempts={} err={}", c.slug, kind, att, msg),
                    );
                    emit(
                        &app,
                        "log",
                        done + 1,
                        total,
                        &current,
                        &format!("失败：{}（{}）", current, msg),
                        Some(false),
                        None,
                    );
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
        format!("抓取完成，{} 页失败", pages_failed)
    };
    let summary = CrawlSummary {
        date: today.clone(),
        started_at: started_at.clone(),
        finished_at: finished_at.clone(),
        duration_secs,
        total_categories: cats.len(),
        pages_ok,
        pages_failed,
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
            "=== done ok={} failed={} items={} unique={} price_missing={} duration={}s msg={} ===",
            pages_ok, pages_failed, items_total, unique_asins, price_missing, duration_secs, msg
        ),
    );
    emit(&app, "done", done, total, "", &msg, Some(!aborted), Some(summary.clone()));
    st.crawling.store(false, Ordering::SeqCst);
    summary
}



