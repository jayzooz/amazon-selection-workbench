#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod amazon;
mod c2;
mod keyword;
mod review_charts;
mod commands;
mod commands_v02;
mod crawler;
mod mdhtml;
mod model;
mod report;
mod scoring;
mod state;
mod store;
mod v02;

use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::Manager;

fn spawn_scheduler(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<Arc<state::AppState>>().inner().clone();
        loop {
            if !st.crawling.load(Ordering::SeqCst) {
                let now = chrono::Local::now();
                let today = now.format("%Y-%m-%d").to_string();
                let hhmm = now.format("%H:%M").to_string();
                let ddir = st.data_dir();
                let dates = store::snapshot_dates(&ddir);
                let has_today = dates.iter().any(|d| d == &today);
                let (auto_crawl, crawl_time) = {
                    let s = st.settings.lock().unwrap();
                    (s.auto_crawl, s.crawl_time.clone())
                };
                let first_run = dates.is_empty();
                let due = hhmm.as_str() >= crawl_time.as_str();
                if auto_crawl && !has_today && (first_run || due) {
                    crawler::run_crawl(app.clone(), st.clone(), true).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        }
    });
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        use std::io::Write;
        let base = std::env::var("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_default()
            .join("com.putaoli.selectionworkbench")
            .join("logs");
        let _ = std::fs::create_dir_all(&base);
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".to_string()
        };
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let bt = std::backtrace::Backtrace::force_capture();
        let entry = format!("[{}] PANIC {} at {}\n{}\n", ts, payload, loc, bt);
        for name in ["panic.log", "app.log"] {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(base.join(name))
            {
                let _ = writeln!(f, "{}", entry);
            }
        }
    }));
}

fn main() {
    install_panic_hook();
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let base = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app_data_dir: {}", e))?;
            std::fs::create_dir_all(&base).ok();
            let st = Arc::new(state::AppState::load(base));
            app.manage(st);
            spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_dashboard,
            commands::get_categories,
            commands::get_category,
            commands::get_item,
            commands::get_crawl_status,
            commands::start_crawl,
            commands::pause_crawl,
            commands::resume_crawl,
            commands::cancel_crawl,
            commands::retry_failed,
            commands::get_watchlist,
            commands::watch_add,
            commands::watch_update,
            commands::watch_remove,
            commands::save_export,
            commands::open_path,
            commands::open_url,
            commands::generate_report,
            commands::get_logs,
            commands::check_update,
            commands::install_update,
            commands::js_log,
            commands::probe_crawl_proxy,
            commands_v02::fetch_subtree,
            commands_v02::get_subnode_data,
            commands_v02::fetch_subnode,
            commands_v02::export_ai_pack,
            commands_v02::get_ai_result,
            commands_v02::import_reviews,
            commands_v02::pick_reviews_file,
            commands_v02::c2_env_check,
            commands_v02::fetch_c2_reviews,
            commands_v02::get_reviews,
            commands_v02::keyword_research,
            commands_v02::get_review_charts
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
