//! v0.2 minimal closed loop: L1 subcategory tree + on-demand node data + AI analysis pack.
use crate::{amazon, model::*, store};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SubNode {
    pub node: String,
    pub root: String,
    pub name: String,
    pub level: u8,
    pub parent: String,
    pub status: String, // pending | ok | empty | failed
    pub best_count: u32,
    pub new_count: u32,
    pub fetched_at: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SubTree {
    pub root: String,
    pub parent: String,
    pub nodes: Vec<SubNode>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AiPackResult {
    pub dir: String,
    pub prompt: String,
    pub files: Vec<String>,
}

fn tree_dir(d: &Path) -> PathBuf {
    d.join("subtree")
}
fn subnode_dir(d: &Path) -> PathBuf {
    d.join("subnodes")
}

pub fn load_subtree(d: &Path, root: &str, parent: &str) -> Option<SubTree> {
    let key = format!("{}_{}", root, if parent.is_empty() { "root" } else { parent });
    std::fs::read_to_string(tree_dir(d).join(format!("{}.json", key)))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

pub fn save_subtree(d: &Path, tree: &SubTree) {
    let _ = std::fs::create_dir_all(tree_dir(d));
    let key = format!(
        "{}_{}",
        tree.root,
        if tree.parent.is_empty() { "root" } else { &tree.parent }
    );
    if let Ok(t) = serde_json::to_string_pretty(tree) {
        let _ = std::fs::write(tree_dir(d).join(format!("{}.json", key)), t);
    }
}

pub fn load_subnode_view(d: &Path, node: &str) -> Option<CategoryView> {
    std::fs::read_to_string(subnode_dir(d).join(format!("{}.json", node)))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

pub fn save_subnode_view(d: &Path, node: &str, view: &CategoryView) {
    let _ = std::fs::create_dir_all(subnode_dir(d));
    if let Ok(t) = serde_json::to_string_pretty(view) {
        let _ = std::fs::write(subnode_dir(d).join(format!("{}.json", node)), t);
    }
}

/// Parse left-nav subcategory links from a Best Sellers page.
/// Matches `href=".../zgbs/<root>/<node>/.../ref=zg_bs_nav_<root>_<lvl>[_<parent>][^"]*" ...>Name</a>`
/// and keeps links whose parent suffix matches `parent` (empty = L1).
pub fn parse_subnodes(html: &str, parent: &str) -> Vec<SubNode> {
    let re = Regex::new(
        r#"(?s)href="[^"]*?/zgbs/([a-z0-9-]+)/(\d+)/[^"]*?ref=zg_bs_nav_([a-z0-9-]+)_(\d+)(?:_(\d+))?[^"]*"[^>]*>\s*([^<]+?)\s*</a>"#,
    )
    .unwrap();
    let mut out: Vec<SubNode> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for c in re.captures_iter(html) {
        let root = c[1].to_string();
        let node = c[2].to_string();
        let nav_parent = c.get(5).map(|m| m.as_str()).unwrap_or("");
        if nav_parent != parent {
            continue;
        }
        if root != c[3] {
            continue;
        }
        if !seen.insert(node.clone()) {
            continue;
        }
        let name = amazon::collapse_ws(&amazon::unescape_html(&c[6]));
        if name.is_empty() || name.eq_ignore_ascii_case("Any Department") {
            continue;
        }
        out.push(SubNode {
            node,
            root,
            name,
            level: if parent.is_empty() { 1 } else { 2 },
            parent: parent.to_string(),
            status: "pending".to_string(),
            best_count: 0,
            new_count: 0,
            fetched_at: None,
        });
    }
    out
}

async fn fetch_with_retry(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let mut last = String::new();
    for attempt in 0..3 {
        match amazon::fetch_html(client, url).await {
            Ok(html) => return Ok(html),
            Err(e) => {
                last = e.msg();
                if attempt < 2 {
                    amazon::sleep_rand(10.0, 10.0).await;
                }
            }
        }
    }
    Err(last)
}

/// Enumerate children of a top category (parent empty) or a L1 node (parent=node id).
pub async fn fetch_subtree(
    client: &reqwest::Client,
    root: &str,
    parent: &str,
    level: u8,
) -> Result<SubTree, String> {
    let url = if parent.is_empty() {
        format!("{}/gp/bestsellers/{}/", amazon::BASE, root)
    } else {
        format!("{}/gp/bestsellers/{}/{}/", amazon::BASE, root, parent)
    };
    let html = fetch_with_retry(client, &url).await?;
    let mut nodes = parse_subnodes(&html, parent);
    for n in &mut nodes {
        n.level = level;
    }
    Ok(SubTree {
        root: root.to_string(),
        parent: parent.to_string(),
        nodes,
    })
}

/// Fetch both lists for a subcategory node, score them, and return a CategoryView
/// (same shape as top-level category view; `slug` = "node:<node>").
pub async fn fetch_subnode(
    client: &reqwest::Client,
    root: &str,
    node: &str,
    name: &str,
) -> Result<CategoryView, String> {
    let cat = Category {
        slug: root.to_string(),
        name: name.to_string(),
        zh: name.to_string(),
    };
    let best_url = format!("{}/gp/bestsellers/{}/{}/", amazon::BASE, root, node);
    let new_url = format!("{}/gp/new-releases/{}/{}/", amazon::BASE, root, node);
    let best_html = fetch_with_retry(client, &best_url).await.ok();
    let new_html = fetch_with_retry(client, &new_url).await.ok();
    let mut raw: Vec<RawItem> = Vec::new();
    let mut best_status = ListStatus {
        status: "failed".to_string(),
        attempts: 3,
        ..Default::default()
    };
    let mut new_status = ListStatus {
        status: "failed".to_string(),
        attempts: 3,
        ..Default::default()
    };
    if let Some(h) = best_html {
        let items = parse_guarded(&h, "bestsellers", &cat);
        best_status.count = items.len();
        best_status.status = if items.is_empty() {
            "empty".to_string()
        } else {
            "ok".to_string()
        };
        raw.extend(items);
    }
    if let Some(h) = new_html {
        let items = parse_guarded(&h, "new-releases", &cat);
        new_status.count = items.len();
        new_status.status = if items.is_empty() {
            "empty".to_string()
        } else {
            "ok".to_string()
        };
        raw.extend(items);
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let snap = Snapshot {
        date: today.clone(),
        generated_at: amazon::now_iso(),
        categories: Vec::new(),
        items: raw,
    };
    let dv = store::derive(&snap, None, None);
    let mut best: Vec<ScoredItem> = Vec::new();
    let mut newr: Vec<ScoredItem> = Vec::new();
    for it in &snap.items {
        if let Some(row) = dv.by_asin.get(&it.asin) {
            let mut r = row.clone();
            r.rank = it.rank;
            r.list = it.list.clone();
            if it.list == "bestsellers" {
                best.push(r);
            } else {
                newr.push(r);
            }
        }
    }
    best.sort_by_key(|r| r.rank);
    newr.sort_by_key(|r| r.rank);
    Ok(CategoryView {
        slug: format!("node:{}", node),
        name: name.to_string(),
        zh: name.to_string(),
        date: today,
        best_status,
        new_status,
        bestsellers: best,
        new_releases: newr,
    })
}

fn parse_guarded(html: &str, kind: &str, cat: &Category) -> Vec<RawItem> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        amazon::parse_list_page(html, kind, cat)
    })) {
        Ok(v) => v,
        Err(_) => Vec::new(),
    }
}

/// Export an analysis package for an ASIN (meta/detail/keywords_seed/reviews/prompt).
pub fn export_ai_pack(d: &Path, asin: &str) -> Result<AiPackResult, String> {
    let (item, snap_date) = store::find_item(d, asin)?;
    let detail: ProductDetail = std::fs::read_to_string(d.join("details").join(format!("{}.json", asin)))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let threshold = 70.0;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let dir = d.join("ai_packs").join(format!("{}_{}", asin, today));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // keyword seeds: top items in the same category from the latest snapshot
    let mut seeds: Vec<serde_json::Value> = Vec::new();
    if let Some(snap) = store::load_snapshot(d, &snap_date) {
        let mut peers: Vec<&RawItem> = snap
            .items
            .iter()
            .filter(|i| i.category_slug == item.category_slug && i.list == "bestsellers")
            .collect();
        peers.sort_by_key(|i| i.rank);
        for p in peers.into_iter().take(15) {
            seeds.push(serde_json::json!({
                "asin": p.asin, "title": p.title, "rank": p.rank,
                "price": p.price, "rating": p.rating, "reviews": p.reviews
            }));
        }
    }
    let meta = serde_json::json!({
        "asin": asin, "title": item.title, "brand": detail.brand,
        "price": item.price, "rating": item.rating, "reviews": item.reviews,
        "bsr_rank": detail.bsr_rank, "bsr_category": detail.bsr_category,
        "bsr_sub_rank": detail.bsr_sub_rank, "bsr_sub_category": detail.bsr_sub_category,
        "category": item.category, "category_zh": item.category_zh,
        "category_slug": item.category_slug, "rank": item.rank, "list": item.list,
        "in_best": item.in_best, "in_new": item.in_new,
        "score": item.score, "breakdown": item.breakdown, "tags": item.tags,
        "snapshot_date": snap_date, "detail_fetched_at": detail.fetched_at,
        "detail_error": detail.error, "link": item.link, "image": item.image,
        "threshold": threshold, "reviews_source": "missing",
        "generated_at": amazon::now_iso()
    });
    let mut detail_md = format!(
        "# {} ({})\n\n- 品牌: {}\n- 价格: ${}\n- 评分: {} / 评论数: {}\n- BSR: {} in {}\n- 类目路径: {}\n- 主图: {}\n\n## 五点描述\n",
        item.title,
        asin,
        detail.brand.clone().unwrap_or_else(|| "未知".into()),
        item.price.map(|p| p.to_string()).unwrap_or_else(|| "未知".into()),
        item.rating.map(|p| p.to_string()).unwrap_or_else(|| "未知".into()),
        item.reviews.map(|p| p.to_string()).unwrap_or_else(|| "未知".into()),
        detail.bsr_rank.map(|p| p.to_string()).unwrap_or_else(|| "未知".into()),
        detail.bsr_category.clone().unwrap_or_else(|| "未知".into()),
        if detail.breadcrumb.is_empty() { "未知".into() } else { detail.breadcrumb.join(" > ") },
        item.image
    );
    if detail.bullets.is_empty() {
        detail_md.push_str("（未抓到五点描述，可能详情页遇验证码）\n");
    } else {
        for (i, b) in detail.bullets.iter().enumerate() {
            detail_md.push_str(&format!("{}. {}\n", i + 1, b));
        }
    }
    let result_rel = format!("data/ai_results/{}/result.json", asin);
    let prompt = format!(
        "请分析 Amazon 商品 {}（{}）。\n\
         数据目录: {}\n\
         包含 meta.json、detail.md、keywords_seed.json、reviews.json（当前无评论正文）。\n\
         请按需调用技能：amazon-review-analyzer（评论）、amazon-listing-optimization（Listing 诊断）、amazon-keyword-research（关键词）、amazon-product-research（产品机会）。\n\
         把结构化结果写到应用数据目录下的 {}，字段参考 v0.2方案.md 的 C.3 schema（review_insights / listing_audit / keywords / suggestions / skills_used / generated_at / data_gaps）。\n\
         缺失数据一律标注未知，不要编造。",
        asin,
        item.title,
        dir.display(),
        result_rel
    );
    let files = vec![
        "meta.json".to_string(),
        "detail.md".to_string(),
        "keywords_seed.json".to_string(),
        "reviews.json".to_string(),
        "prompt.txt".to_string(),
    ];
    let _ = std::fs::write(dir.join("meta.json"), serde_json::to_string_pretty(&meta).unwrap_or_default());
    let _ = std::fs::write(dir.join("detail.md"), detail_md);
    let _ = std::fs::write(
        dir.join("keywords_seed.json"),
        serde_json::to_string_pretty(&seeds).unwrap_or_default(),
    );
    let _ = std::fs::write(
        dir.join("reviews.json"),
        "{\"source\":\"missing\",\"note\":\"应用未抓取评论正文；请用 WorkBuddy 技能或付费导出 xlsx 补充\",\"items\":[]}\n",
    );
    let _ = std::fs::write(dir.join("prompt.txt"), &prompt);
    Ok(AiPackResult {
        dir: dir.to_string_lossy().to_string(),
        prompt,
        files,
    })
}

pub fn get_ai_result(d: &Path, asin: &str) -> Option<serde_json::Value> {
    std::fs::read_to_string(d.join("ai_results").join(asin).join("result.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}
