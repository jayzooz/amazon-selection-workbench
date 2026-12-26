//! Shared data structures.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RawItem {
    pub asin: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub offers: bool,
    #[serde(default)]
    pub offers_count: Option<u32>,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub reviews: Option<u32>,
    #[serde(default)]
    pub rank: u32,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub category_slug: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub category_zh: String,
    pub list: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ListStatus {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub fetched_at: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CategoryStatus {
    pub slug: String,
    pub name: String,
    pub zh: String,
    #[serde(default)]
    pub best: ListStatus,
    #[serde(default)]
    pub new_rel: ListStatus,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Snapshot {
    pub date: String,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub categories: Vec<CategoryStatus>,
    #[serde(default)]
    pub items: Vec<RawItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Category {
    pub slug: String,
    pub name: String,
    pub zh: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScorePart {
    pub key: String,
    pub label: String,
    pub weight: f64,
    pub ratio: f64,
    pub points: f64,
    pub rule: String,
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScoredItem {
    pub asin: String,
    pub title: String,
    pub price: Option<f64>,
    pub offers: bool,
    pub offers_count: Option<u32>,
    pub rating: Option<f64>,
    pub reviews: Option<u32>,
    pub rank: u32,
    pub image: String,
    pub link: String,
    pub category_slug: String,
    pub category: String,
    pub category_zh: String,
    pub list: String,
    pub in_best: bool,
    pub in_new: bool,
    pub best_rank: Option<u32>,
    pub new_rank: Option<u32>,
    pub score: f64,
    pub breakdown: Vec<ScorePart>,
    pub tags: Vec<String>,
    pub prev_rank: Option<u32>,
    pub rank_change: Option<i32>,
    pub change_text: String,
    pub has_price: bool,
    pub has_rating: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Overview {
    pub date: String,
    pub prev_date: Option<String>,
    pub has_history: bool,
    pub total_categories: usize,
    pub crawled_categories: usize,
    pub unique_items: usize,
    pub priced_items: usize,
    pub unpriced_items: usize,
    pub new_today: Option<usize>,
    pub avg_score: f64,
    pub qualified: usize,
    pub threshold: f64,
    pub rated_items: usize,
    pub rated_unknown: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct Band {
    pub label: String,
    pub count: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct CatMax {
    pub slug: String,
    pub name: String,
    pub zh: String,
    pub score: f64,
    pub asin: String,
    pub title: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct TrendPoint {
    pub date: String,
    pub items: usize,
    pub new_count: Option<usize>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Dashboard {
    pub overview: Overview,
    pub cat_top: Vec<CatMax>,
    pub price_bands: Vec<Band>,
    pub rating_dist: Vec<Band>,
    pub unknown_price: usize,
    pub unknown_rating: usize,
    pub trend: Vec<TrendPoint>,
    pub trend_enough: bool,
    pub top20: Vec<ScoredItem>,
    pub wall: Vec<ScoredItem>,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CategoryView {
    pub slug: String,
    pub name: String,
    pub zh: String,
    pub date: String,
    pub best_status: ListStatus,
    pub new_status: ListStatus,
    pub bestsellers: Vec<ScoredItem>,
    pub new_releases: Vec<ScoredItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ProductDetail {
    pub asin: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub reviews: Option<u32>,
    #[serde(default)]
    pub bullets: Vec<String>,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub bsr_rank: Option<u32>,
    #[serde(default)]
    pub bsr_category: Option<String>,
    #[serde(default)]
    pub bsr_sub_rank: Option<u32>,
    #[serde(default)]
    pub bsr_sub_category: Option<String>,
    #[serde(default)]
    pub breadcrumb: Vec<String>,
    #[serde(default)]
    pub fetched_at: String,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ItemView {
    pub item: ScoredItem,
    pub detail: ProductDetail,
    pub detail_date: String,
    pub snapshot_date: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct WatchEntry {
    pub asin: String,
    #[serde(default)]
    pub priority: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub price_at_add: Option<f64>,
    #[serde(default)]
    pub rating_at_add: Option<f64>,
    #[serde(default)]
    pub reviews_at_add: Option<u32>,
}

#[derive(Serialize, Clone, Debug)]
pub struct WatchRow {
    pub asin: String,
    pub priority: String,
    pub note: String,
    pub added_at: String,
    pub title: String,
    pub image: String,
    pub category_zh: String,
    pub price_at_add: Option<f64>,
    pub rating_at_add: Option<f64>,
    pub reviews_at_add: Option<u32>,
    pub cur_price: Option<f64>,
    pub cur_rating: Option<f64>,
    pub cur_reviews: Option<u32>,
    pub score: Option<f64>,
    pub change_text: String,
    pub tags: Vec<String>,
    pub missing_latest: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CrawlSummary {
    pub date: String,
    pub started_at: String,
    pub finished_at: String,
    pub duration_secs: u64,
    pub total_categories: usize,
    pub pages_ok: usize,
    pub pages_failed: usize,
    #[serde(default)]
    pub pages_empty: usize,
    #[serde(default)]
    pub pages_captcha: usize,
    #[serde(default)]
    pub pages_network: usize,
    pub items_total: usize,
    pub unique_asins: usize,
    pub price_missing: usize,
    pub failures: Vec<CrawlFailure>,
    pub aborted: bool,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CrawlFailure {
    pub slug: String,
    pub zh: String,
    pub list: String,
    pub attempts: u32,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CrawlStatus {
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub done: usize,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub current: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub summary: Option<CrawlSummary>,
}

#[derive(Serialize, Clone, Debug)]
pub struct CrawlEvent {
    pub kind: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub message: String,
    pub ok: Option<bool>,
    pub summary: Option<CrawlSummary>,
}
