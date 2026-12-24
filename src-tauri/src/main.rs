#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod amazon;
mod commands;
mod crawler;
mod mdhtml;
mod model;
mod report;
mod scoring;
mod state;
mod store;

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

fn main() {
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
            commands::js_log
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
