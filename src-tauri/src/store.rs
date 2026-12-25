//! Snapshot storage and derived views.
use crate::model::*;
use crate::scoring::{compute_score, ScoreInput};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn snapshots_dir(d: &Path) -> PathBuf {
    d.join("snapshots")
}

pub fn snapshot_dates(d: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(snapshots_dir(d)) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if let Some(s) = n.strip_suffix(".json") {
                if s.len() == 10 && s.as_bytes()[4] == b'-' {
                    out.push(s.to_string());
                }
            }
        }
    }
    out.sort();
    out
}

pub fn latest_date(d: &Path) -> Option<String> {
    snapshot_dates(d).pop()
}

pub fn load_snapshot(d: &Path, date: &str) -> Option<Snapshot> {
    let p = snapshots_dir(d).join(format!("{}.json", date));
    let txt = std::fs::read_to_string(p).ok()?;
    serde_json::from_str::<Snapshot>(&txt).ok()
}

pub fn save_snapshot(d: &Path, snap: &Snapshot) -> Result<(), String> {
    let dir = snapshots_dir(d);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", snap.date));
    let tmp = dir.join(format!("{}.json.tmp", snap.date));
    let txt = serde_json::to_string_pretty(snap).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, txt).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn prev_snapshot(d: &Path, date: &str) -> Option<(String, Snapshot)> {
    let dates = snapshot_dates(d);
    for x in dates.iter().rev() {
        if x.as_str() < date {
            if let Some(s) = load_snapshot(d, x) {
                return Some((x.clone(), s));
            }
        }
    }
    None
}

pub fn cat_cache_path(d: &Path) -> PathBuf {
    d.join("categories.json")
}

pub fn save_cat_cache(d: &Path, cats: &[Category]) {
    let _ = std::fs::create_dir_all(d);
    if let Ok(t) = serde_json::to_string_pretty(cats) {
        let _ = std::fs::write(cat_cache_path(d), t);
    }
}

pub fn load_cat_cache(d: &Path) -> Vec<Category> {
    std::fs::read_to_string(cat_cache_path(d))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Category>>(&t).ok())
        .unwrap_or_default()
}

pub struct Derived {
    pub scored: Vec<ScoredItem>,
    pub by_asin: HashMap<String, ScoredItem>,
    pub has_history: bool,
    pub prev_date: Option<String>,
}

fn pick_opt_f64(entries: &[&RawItem], primary: &RawItem) -> Option<f64> {
    primary.price.or_else(|| entries.iter().find_map(|e| e.price))
}

fn pick_opt_rating(entries: &[&RawItem], primary: &RawItem) -> Option<f64> {
    primary.rating.or_else(|| entries.iter().find_map(|e| e.rating))
}

fn pick_opt_reviews(entries: &[&RawItem], primary: &RawItem) -> Option<u32> {
    primary.reviews.or_else(|| entries.iter().find_map(|e| e.reviews))
}

fn build_prev_ranks(prev: &Snapshot) -> HashMap<String, u32> {
    let mut map: HashMap<String, u32> = HashMap::new();
    for it in &prev.items {
        if it.list == "bestsellers" && !it.asin.is_empty() && it.rank > 0 {
            let e = map.entry(it.asin.clone()).or_insert(it.rank);
            if it.rank < *e {
                *e = it.rank;
            }
        }
    }
    map
}

fn score_row(
    asin: &str,
    entries: &[&RawItem],
    prev_ranks: &HashMap<String, u32>,
    has_history: bool,
) -> Option<ScoredItem> {
    let primary = entries
        .iter()
        .filter(|e| e.list == "bestsellers")
        .min_by_key(|e| e.rank)
        .or_else(|| entries.iter().min_by_key(|e| e.rank))?;
    let in_best = entries.iter().any(|e| e.list == "bestsellers");
    let in_new = entries.iter().any(|e| e.list == "new-releases");
    let best_rank = entries
        .iter()
        .filter(|e| e.list == "bestsellers")
        .map(|e| e.rank)
        .min();
    let new_rank = entries
        .iter()
        .filter(|e| e.list == "new-releases")
        .map(|e| e.rank)
        .min();

    let price = pick_opt_f64(entries, primary);
    let rating = pick_opt_rating(entries, primary);
    let reviews = pick_opt_reviews(entries, primary);
    let offers = entries.iter().any(|e| e.offers);
    let offers_count = entries.iter().filter_map(|e| e.offers_count).max();
    let image = entries
        .iter()
        .map(|e| e.image.clone())
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    let title = if !primary.title.is_empty() {
        primary.title.clone()
    } else {
        entries
            .iter()
            .map(|e| e.title.clone())
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| asin.to_string())
    };

    let prev_rank = prev_ranks.get(asin).copied();
    let inp = ScoreInput {
        rank: primary.rank,
        rating,
        reviews,
        price,
        offers,
        offers_count,
        in_new,
        prev_rank,
        has_history,
    };
    let (score, breakdown) = compute_score(&inp);

    let mut tags: Vec<String> = Vec::new();
    if has_history && prev_rank.is_none() && in_best {
        tags.push("新上榜".to_string());
    }
    if in_best
        && best_rank.unwrap_or(99) <= 30
        && rating.map(|r| r >= 4.3).unwrap_or(false)
        && reviews.map(|n| n >= 200).unwrap_or(false)
    {
        tags.push("稳销".to_string());
    }
    if offers_count.map(|n| n >= 2).unwrap_or(false) {
        tags.push("起价·多offer".to_string());
    }
    if in_new && !in_best {
        tags.push("新品榜".to_string());
    }

    let change_text = if !has_history {
        "—".to_string()
    } else {
        match prev_rank {
            None => "新上榜".to_string(),
            Some(p) => {
                let d = p as i32 - primary.rank as i32;
                if d > 0 {
                    format!("↑{}", d)
                } else if d < 0 {
                    format!("↓{}", -d)
                } else {
                    "—".to_string()
                }
            }
        }
    };
    let rank_change = if has_history {
        prev_rank.map(|p| p as i32 - primary.rank as i32)
    } else {
        None
    };

    Some(ScoredItem {
        asin: asin.to_string(),
        title,
        price,
        offers,
        offers_count,
        rating,
        reviews,
        rank: primary.rank,
        image,
        link: if primary.link.is_empty() {
            format!("https://www.amazon.com/dp/{}", asin)
        } else {
            primary.link.clone()
        },
        category_slug: primary.category_slug.clone(),
        category: primary.category.clone(),
        category_zh: primary.category_zh.clone(),
        list: primary.list.clone(),
        in_best,
        in_new,
        best_rank,
        new_rank,
        score,
        breakdown,
        tags,
        prev_rank,
        rank_change,
        change_text,
        has_price: price.is_some(),
        has_rating: rating.is_some(),
    })
}

pub fn derive(snap: &Snapshot, prev: Option<&Snapshot>, prev_date: Option<String>) -> Derived {
    let prev_ranks = match prev {
        Some(p) => build_prev_ranks(p),
        None => HashMap::new(),
    };
    let has_history = match prev {
        Some(p) => p.items.iter().any(|i| i.list == "bestsellers"),
        None => false,
    };
    let mut groups: HashMap<String, Vec<&RawItem>> = HashMap::new();
    for it in &snap.items {
        if !it.asin.is_empty() {
            groups.entry(it.asin.clone()).or_default().push(it);
        }
    }
    let mut scored: Vec<ScoredItem> = Vec::new();
    for (asin, entries) in groups.iter() {
        if let Some(row) = score_row(asin, entries, &prev_ranks, has_history) {
            scored.push(row);
        }
    }
    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.reviews.unwrap_or(0).cmp(&a.reviews.unwrap_or(0)))
            .then_with(|| a.asin.cmp(&b.asin))
    });
    let mut by_asin = HashMap::new();
    for s in &scored {
        by_asin.insert(s.asin.clone(), s.clone());
    }
    Derived {
        scored,
        by_asin,
        has_history,
        prev_date,
    }
}

pub fn derive_at(d: &Path, date: &str) -> Result<(Snapshot, Derived), String> {
    let snap = load_snapshot(d, date).ok_or_else(|| "快照不存在".to_string())?;
    let (pd, prev) = match prev_snapshot(d, date) {
        Some((x, s)) => (Some(x), Some(s)),
        None => (None, None),
    };
    let dv = derive(&snap, prev.as_ref(), pd);
    Ok((snap, dv))
}

pub fn build_dashboard(d: &Path, threshold: f64) -> Result<Dashboard, String> {
    let date = latest_date(d).ok_or_else(|| "暂无快照数据，请先点击「刷新数据」".to_string())?;
    let (snap, dv) = derive_at(d, &date)?;

    let crawled = snap
        .categories
        .iter()
        .filter(|c| c.best.status == "ok" || c.new_rel.status == "ok")
        .count();
    let unique_items = dv.scored.len();
    let priced = dv.scored.iter().filter(|s| s.has_price).count();
    let rated = dv.scored.iter().filter(|s| s.has_rating).count();
    let new_today = if dv.has_history {
        Some(
            dv.scored
                .iter()
                .filter(|s| s.tags.iter().any(|t| t == "新上榜"))
                .count(),
        )
    } else {
        None
    };
    let avg_score = if unique_items > 0 {
        let sum: f64 = dv.scored.iter().map(|s| s.score).sum();
        ((sum / unique_items as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };
    let qualified = dv.scored.iter().filter(|s| s.score >= threshold).count();
    let overview = Overview {
        date: date.clone(),
        prev_date: dv.prev_date.clone(),
        has_history: dv.has_history,
        total_categories: snap.categories.len(),
        crawled_categories: crawled,
        unique_items,
        priced_items: priced,
        unpriced_items: unique_items - priced,
        new_today,
        avg_score,
        qualified,
        threshold,
        rated_items: rated,
        rated_unknown: unique_items - rated,
    };

    // max potential score per category (over all list entries)
    let mut cat_best: HashMap<String, (f64, String, String, String, String)> = HashMap::new();
    for it in &snap.items {
        if let Some(s) = dv.by_asin.get(&it.asin) {
            let e = cat_best.entry(it.category_slug.clone()).or_insert((
                s.score,
                s.asin.clone(),
                s.title.clone(),
                it.category.clone(),
                it.category_zh.clone(),
            ));
            if s.score > e.0 {
                e.0 = s.score;
                e.1 = s.asin.clone();
                e.2 = s.title.clone();
            }
        }
    }
    let mut cat_top: Vec<CatMax> = cat_best
        .into_iter()
        .map(|(slug, (score, asin, title, name, zh))| CatMax {
            slug,
            name,
            zh,
            score,
            asin,
            title,
        })
        .collect();
    cat_top.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    cat_top.truncate(10);

    // price bands
    let mut pb = [0usize; 5];
    let mut unknown_price = 0usize;
    for s in &dv.scored {
        match s.price {
            None => unknown_price += 1,
            Some(p) if p < 7.0 => pb[0] += 1,
            Some(p) if p < 15.0 => pb[1] += 1,
            Some(p) if p < 30.0 => pb[2] += 1,
            Some(p) if p < 50.0 => pb[3] += 1,
            Some(_) => pb[4] += 1,
        }
    }
    let price_labels = ["$0-7", "$7-15", "$15-30", "$30-50", "$50+"];
    let price_bands: Vec<Band> = price_labels
        .iter()
        .enumerate()
        .map(|(i, l)| Band {
            label: l.to_string(),
            count: pb[i],
        })
        .collect();

    // rating distribution
    let mut rd = [0usize; 6];
    let mut unknown_rating = 0usize;
    for s in &dv.scored {
        match s.rating {
            None => unknown_rating += 1,
            Some(r) if r < 4.0 => rd[0] += 1,
            Some(r) if r < 4.2 => rd[1] += 1,
            Some(r) if r < 4.4 => rd[2] += 1,
            Some(r) if r < 4.6 => rd[3] += 1,
            Some(r) if r < 4.8 => rd[4] += 1,
            Some(_) => rd[5] += 1,
        }
    }
    let rating_labels = ["<4.0", "4.0-4.2", "4.2-4.4", "4.4-4.6", "4.6-4.8", "≥4.8"];
    let rating_dist: Vec<Band> = rating_labels
        .iter()
        .enumerate()
        .map(|(i, l)| Band {
            label: l.to_string(),
            count: rd[i],
        })
        .collect();

    // trend: last 7 snapshots up to today
    let mut all_dates: Vec<String> = snapshot_dates(d)
        .into_iter()
        .filter(|x| x.as_str() <= date.as_str())
        .collect();
    let start = all_dates.len().saturating_sub(7);
    all_dates = all_dates[start..].to_vec();
    let mut trend: Vec<TrendPoint> = Vec::new();
    let mut prev_set: Option<HashSet<String>> = None;
    for x in &all_dates {
        if let Some(s) = load_snapshot(d, x) {
            let cur: HashSet<String> = s
                .items
                .iter()
                .filter(|i| !i.asin.is_empty())
                .map(|i| i.asin.clone())
                .collect();
            let new_count = prev_set.as_ref().map(|ps| cur.difference(ps).count());
            trend.push(TrendPoint {
                date: x.clone(),
                items: cur.len(),
                new_count,
            });
            prev_set = Some(cur);
        }
    }
    let trend_enough = trend.len() >= 2;

    let top20: Vec<ScoredItem> = dv.scored.iter().take(20).cloned().collect();
    let wall: Vec<ScoredItem> = dv
        .scored
        .iter()
        .filter(|s| !s.image.is_empty())
        .take(12)
        .cloned()
        .collect();

    Ok(Dashboard {
        overview,
        cat_top,
        price_bands,
        rating_dist,
        unknown_price,
        unknown_rating,
        trend,
        trend_enough,
        top20,
        wall,
        updated_at: snap.generated_at.clone(),
    })
}

pub fn build_category_view(d: &Path, slug: &str) -> Result<CategoryView, String> {
    let date = latest_date(d).ok_or_else(|| "暂无快照数据，请先刷新数据".to_string())?;
    let (snap, dv) = derive_at(d, &date)?;
    let mut name = slug.to_string();
    let mut zh = slug.to_string();
    let mut best_status = ListStatus::default();
    let mut new_status = ListStatus::default();
    if let Some(c) = snap.categories.iter().find(|c| c.slug == slug) {
        name = c.name.clone();
        zh = c.zh.clone();
        best_status = c.best.clone();
        new_status = c.new_rel.clone();
    }
    let mut best: Vec<ScoredItem> = Vec::new();
    let mut newr: Vec<ScoredItem> = Vec::new();
    for it in &snap.items {
        if it.category_slug != slug {
            continue;
        }
        if let Some(base) = dv.by_asin.get(&it.asin) {
            let mut row = base.clone();
            row.rank = it.rank;
            row.list = it.list.clone();
            if it.list == "bestsellers" {
                best.push(row);
            } else if it.list == "new-releases" {
                newr.push(row);
            }
            if snap.categories.iter().all(|c| c.slug != slug) && !it.category_zh.is_empty() {
                name = it.category.clone();
                zh = it.category_zh.clone();
            }
        }
    }
    best.sort_by_key(|r| r.rank);
    newr.sort_by_key(|r| r.rank);
    Ok(CategoryView {
        slug: slug.to_string(),
        name,
        zh,
        date,
        best_status,
        new_status,
        bestsellers: best,
        new_releases: newr,
    })
}

pub fn find_item(d: &Path, asin: &str) -> Result<(ScoredItem, String), String> {
    let date = latest_date(d).ok_or_else(|| "暂无快照数据".to_string())?;
    let (_, dv) = derive_at(d, &date)?;
    if let Some(s) = dv.by_asin.get(asin) {
        return Ok((s.clone(), date));
    }
    // 回退：子类目/任意节点的榜单数据单独存在 subnodes/<node>.json（CategoryView），
    // 主快照不包含这些 ASIN。扫描所有节点视图，命中即可进详情。
    let sub_dir = d.join("subnodes");
    if let Ok(entries) = std::fs::read_dir(&sub_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        files.sort();
        for p in files {
            if let Ok(txt) = std::fs::read_to_string(&p) {
                if let Ok(view) = serde_json::from_str::<CategoryView>(&txt) {
                    for s in view.bestsellers.iter().chain(view.new_releases.iter()) {
                        if s.asin == asin {
                            return Ok((s.clone(), view.date.clone()));
                        }
                    }
                }
            }
        }
    }
    Err(format!("最新快照中未找到 ASIN {}", asin))
}

pub fn load_watchlist(d: &Path) -> Vec<WatchEntry> {
    std::fs::read_to_string(d.join("watchlist.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<WatchEntry>>(&t).ok())
        .unwrap_or_default()
}

pub fn save_watchlist(d: &Path, list: &[WatchEntry]) -> Result<(), String> {
    let _ = std::fs::create_dir_all(d);
    let t = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(d.join("watchlist.json"), t).map_err(|e| e.to_string())
}

pub fn watch_rows(d: &Path) -> Vec<WatchRow> {
    let list = load_watchlist(d);
    let latest = latest_date(d);
    let dv = match latest.as_deref() {
        Some(dt) => derive_at(d, dt).ok().map(|(_, dv)| dv),
        None => None,
    };
    let mut rows = Vec::new();
    for e in list {
        let cur = dv.as_ref().and_then(|x| x.by_asin.get(&e.asin));
        let (title, image, cur_price, cur_rating, cur_reviews, score, change_text, tags, cat_zh) =
            match cur {
                Some(s) => (
                    if e.title.is_empty() { s.title.clone() } else { e.title.clone() },
                    if e.image.is_empty() { s.image.clone() } else { e.image.clone() },
                    s.price,
                    s.rating,
                    s.reviews,
                    Some(s.score),
                    s.change_text.clone(),
                    s.tags.clone(),
                    s.category_zh.clone(),
                ),
                None => (
                    if e.title.is_empty() { e.asin.clone() } else { e.title.clone() },
                    e.image.clone(),
                    None,
                    None,
                    None,
                    None,
                    "—".to_string(),
                    Vec::new(),
                    String::new(),
                ),
            };
        rows.push(WatchRow {
            asin: e.asin.clone(),
            priority: if e.priority.is_empty() {
                "B".to_string()
            } else {
                e.priority.clone()
            },
            note: e.note.clone(),
            added_at: e.added_at.clone(),
            title,
            image,
            category_zh: cat_zh,
            price_at_add: e.price_at_add,
            rating_at_add: e.rating_at_add,
            reviews_at_add: e.reviews_at_add,
            cur_price,
            cur_rating,
            cur_reviews,
            score,
            change_text,
            tags,
            missing_latest: cur.is_none(),
        });
    }
    rows
}
