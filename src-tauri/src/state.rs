//! Application state and settings.
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, RwLock};

fn def_time() -> String {
    "04:00".to_string()
}

fn def_threshold() -> f64 {
    70.0
}

fn def_throttle() -> u32 {
    6
}

fn def_proxy() -> Option<String> {
    Some("http://127.0.0.1:7890".to_string())
}

fn def_true() -> bool {
    true
}

/// 按抓取代理设置构建 reqwest 客户端；proxy 为 None/空 = 直连
pub fn build_client(proxy: &Option<String>) -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .gzip(true)
        .timeout(std::time::Duration::from_secs(40));
    if let Some(p) = proxy {
        let p = p.trim();
        if !p.is_empty() {
            if let Ok(pr) = reqwest::Proxy::all(p) {
                b = b.proxy(pr);
            }
        }
    }
    b.build().unwrap_or_else(|_| reqwest::Client::new())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(default = "def_time")]
    pub crawl_time: String,
    #[serde(default)]
    pub data_dir: Option<String>,
    #[serde(default = "def_threshold")]
    pub threshold: f64,
    #[serde(default)]
    pub update_endpoint: Option<String>,
    #[serde(default = "def_true")]
    pub auto_crawl: bool,
    /// 页间节流下限秒数（3-15），实际等待 throttle_sec ~ throttle_sec+4 秒
    #[serde(default = "def_throttle")]
    pub throttle_sec: u32,
    /// 抓取代理（默认 http://127.0.0.1:7890；留空 = 直连）
    #[serde(default = "def_proxy")]
    pub crawl_proxy: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            crawl_time: def_time(),
            data_dir: None,
            threshold: def_threshold(),
            update_endpoint: None,
            auto_crawl: true,
            throttle_sec: def_throttle(),
            crawl_proxy: def_proxy(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct SettingsView {
    pub settings: Settings,
    pub version: String,
    pub base_dir: String,
    pub default_data_dir: String,
    pub data_dir: String,
    pub default_endpoint: String,
    pub app_name: String,
}

pub struct AppState {
    pub base: PathBuf,
    pub settings: Mutex<Settings>,
    pub crawling: AtomicBool,
    pub paused: AtomicBool,
    pub cancel: AtomicBool,
    pub crawl: Mutex<CrawlStatus>,
    pub client: RwLock<reqwest::Client>,
}

impl AppState {
    pub fn load(base: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&base);
        let settings = std::fs::read_to_string(base.join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
            .unwrap_or_default();
        let mut crawl = std::fs::read_to_string(base.join("crawl_status.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<CrawlStatus>(&t).ok())
            .unwrap_or_default();
        crawl.running = false;
        let client = build_client(&settings.crawl_proxy);
        AppState {
            base,
            settings: Mutex::new(settings),
            crawling: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            crawl: Mutex::new(crawl),
            client: RwLock::new(client),
        }
    }

    pub fn set_client(&self, c: reqwest::Client) {
        if let Ok(mut guard) = self.client.write() {
            *guard = c;
        }
    }

    /// 取当前客户端的廉价克隆（reqwest::Client 内部 Arc），避免 RwLock guard 跨 await
    pub fn http(&self) -> reqwest::Client {
        self.client.read().unwrap().clone()
    }

    pub fn data_dir(&self) -> PathBuf {
        let s = self.settings.lock().unwrap();
        match &s.data_dir {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p.trim()),
            _ => self.base.join("data"),
        }
    }

    pub fn default_data_dir(&self) -> PathBuf {
        self.base.join("data")
    }

    pub fn save_settings(&self) -> Result<(), String> {
        let s = self.settings.lock().unwrap().clone();
        let t = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
        std::fs::write(self.base.join("settings.json"), t).map_err(|e| e.to_string())
    }

    pub fn save_crawl_status(&self) {
        let c = self.crawl.lock().unwrap().clone();
        if let Ok(t) = serde_json::to_string_pretty(&c) {
            let _ = std::fs::write(self.base.join("crawl_status.json"), t);
        }
    }

    pub fn log_line(&self, file: &str, line: &str) {
        let dir = self.base.join("logs");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join(file);
        let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            use std::io::Write;
            let _ = writeln!(f, "[{}] {}", ts, line);
        }
    }
}
