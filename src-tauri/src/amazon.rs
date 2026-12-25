//! Amazon 美国站公开页面抓取与解析（自包含，无 Python 依赖）。
//! 策略：USD cookie 出美元价；随机 UA；不预热首页；节流 3–5 秒/页；
//! 验证码/异常页面退避 10–20 秒重试，最多 3 次。
use crate::model::{Category, ProductDetail, RawItem};
use regex::Regex;
use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const BASE: &str = "https://www.amazon.com";

const UA_POOL: [&str; 4] = [
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:126.0) Gecko/20100101 Firefox/126.0",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Safari/605.1.15",
];

#[derive(Debug)]
pub enum FetchError {
    Captcha(String),
    Http(String),
    Parse(String),
    Network(String),
    /// 页面 200 正常返回、但没有任何商品卡片（Amazon 该榜单为空）
    Empty(String),
}

impl FetchError {
    pub fn msg(&self) -> String {
        match self {
            FetchError::Captcha(s) => format!("验证码或异常页面: {}", s),
            FetchError::Http(s) => format!("HTTP 错误: {}", s),
            FetchError::Parse(s) => format!("解析失败: {}", s),
            FetchError::Network(s) => format!("网络错误: {}", s),
            FetchError::Empty(s) => format!("空榜单: {}", s),
        }
    }
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            FetchError::Captcha(_) | FetchError::Network(_) | FetchError::Http(_)
        )
    }
    pub fn is_empty(&self) -> bool {
        matches!(self, FetchError::Empty(_))
    }
}

fn pseudo_rand() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    nanos
}

fn pick_ua() -> &'static str {
    UA_POOL[(pseudo_rand() % UA_POOL.len() as u64) as usize]
}

pub async fn sleep_rand(lo: f64, span: f64) {
    let r = (pseudo_rand() % 1000) as f64 / 1000.0;
    let ms = ((lo + r * span) * 1000.0) as u64;
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

pub async fn fetch_html(client: &reqwest::Client, url: &str) -> Result<String, FetchError> {
    let resp = client
        .get(url)
        .header(reqwest::header::USER_AGENT, pick_ua())
        .header(
            reqwest::header::ACCEPT,
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        )
        .header(reqwest::header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
        .header(reqwest::header::COOKIE, "i18n-prefs=USD; lc-main=en_US")
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| FetchError::Network(e.to_string()))?;
    if !status.is_success() {
        return Err(FetchError::Http(format!("HTTP {}", status.as_u16())));
    }
    let lower = text.to_lowercase();
    if lower.contains("captcha")
        || lower.contains("enter the characters you see below")
        || text.len() < 20000
    {
        return Err(FetchError::Captcha(format!(
            "页面疑似验证码或过短（{} 字节）",
            text.len()
        )));
    }
    Ok(text)
}

// ---------- 文本工具 ----------

pub fn unescape_html(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' {
            let mut j = i + 1;
            let limit = (i + 12).min(chars.len());
            let mut found = None;
            while j < limit {
                if chars[j] == ';' {
                    found = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(j) = found {
                let ent: String = chars[i + 1..j].iter().collect();
                let repl: Option<String> = match ent.as_str() {
                    "amp" => Some("&".into()),
                    "lt" => Some("<".into()),
                    "gt" => Some(">".into()),
                    "quot" => Some("\"".into()),
                    "apos" => Some("'".into()),
                    "nbsp" => Some(" ".into()),
                    "hellip" => Some("…".into()),
                    "ndash" => Some("–".into()),
                    "mdash" => Some("—".into()),
                    "rsquo" => Some("’".into()),
                    "lsquo" => Some("‘".into()),
                    "ldquo" => Some("“".into()),
                    "rdquo" => Some("”".into()),
                    other => {
                        if let Some(hex) = other
                            .strip_prefix("#x")
                            .or_else(|| other.strip_prefix("#X"))
                        {
                            u32::from_str_radix(hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                        } else if let Some(dec) = other.strip_prefix('#') {
                            dec.parse::<u32>()
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                        } else {
                            None
                        }
                    }
                };
                if let Some(r) = repl {
                    out.push_str(&r);
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn strip_tags(s: &str) -> String {
    let re = Regex::new(r"(?s)<[^>]*>").unwrap();
    re.replace_all(s, " ").to_string()
}

pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 去标签 + 反转义 + 压缩空白
pub fn clean_text(s: &str) -> String {
    collapse_ws(&unescape_html(&strip_tags(s)))
}

fn to_int(s: &str) -> Option<u32> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    t.parse::<u32>().ok()
}

fn to_f64(s: &str) -> Option<f64> {
    s.trim().replace(',', "").parse::<f64>().ok()
}

pub fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

// ---------- 类目 ----------

pub fn zh_name(slug: &str, en: &str) -> String {
    let zh = match slug {
        "amazon-devices" => "亚马逊设备与配件",
        "amazon-renewed" => "亚马逊翻新",
        "appliances" => "家用电器",
        "mobile-apps" => "应用与游戏",
        "arts-crafts" => "手工艺与缝纫",
        "audible" => "有声书",
        "automotive" => "汽车用品",
        "baby-products" => "母婴用品",
        "beauty" => "美妆个护",
        "books" => "图书",
        "photo" => "摄影摄像",
        "music" => "CD 与黑胶",
        "wireless" => "手机与配件",
        "fashion" => "服饰鞋包与珠宝",
        "coins" => "收藏钱币",
        "pc" => "电脑与配件",
        "digital-educational-resources" => "数字教育资源",
        "dmusic" => "数字音乐",
        "electronics" => "电子产品",
        "entertainment-collectibles" => "娱乐收藏品",
        "gift-cards" => "礼品卡",
        "grocery" => "食品杂货",
        "handmade" => "手工艺品",
        "hpc" => "健康与家居护理",
        "home-garden" => "家居与厨房",
        "industrial" => "工业与科学用品",
        "digital-text" => "Kindle 电子书",
        "kitchen" => "厨房与餐饮",
        "movies-tv" => "电影与电视",
        "musical-instruments" => "乐器",
        "office-products" => "办公用品",
        "lawn-garden" => "庭院与园艺",
        "pet-supplies" => "宠物用品",
        "software" => "软件",
        "sporting-goods" => "运动与户外",
        "sports-collectibles" => "体育收藏品",
        "hi" => "工具与家装",
        "toys-and-games" => "玩具与游戏",
        "boost" => "特色好物",
        "videogames" => "电子游戏",
        _ => "",
    };
    if zh.is_empty() {
        en.to_string()
    } else {
        zh.to_string()
    }
}

/// 兜底类目表（2026-12-25 从 Best Sellers 根页实测获取的 40 个 top-level 类目）
pub fn fallback_categories() -> Vec<Category> {
    let raw: [(&str, &str); 40] = [
        ("amazon-devices", "Amazon Devices & Accessories"),
        ("amazon-renewed", "Amazon Renewed"),
        ("appliances", "Appliances"),
        ("mobile-apps", "Apps & Games"),
        ("arts-crafts", "Arts, Crafts & Sewing"),
        ("audible", "Audible Books & Originals"),
        ("automotive", "Automotive"),
        ("baby-products", "Baby"),
        ("beauty", "Beauty & Personal Care"),
        ("books", "Books"),
        ("photo", "Camera & Photo Products"),
        ("music", "CDs & Vinyl"),
        ("wireless", "Cell Phones & Accessories"),
        ("fashion", "Clothing, Shoes & Jewelry"),
        ("coins", "Collectible Coins"),
        ("pc", "Computers & Accessories"),
        ("digital-educational-resources", "Digital Educational Resources"),
        ("dmusic", "Digital Music"),
        ("electronics", "Electronics"),
        ("entertainment-collectibles", "Entertainment Collectibles"),
        ("gift-cards", "Gift Cards"),
        ("grocery", "Grocery & Gourmet Food"),
        ("handmade", "Handmade Products"),
        ("hpc", "Health & Household"),
        ("home-garden", "Home & Kitchen"),
        ("industrial", "Industrial & Scientific"),
        ("digital-text", "Kindle Store"),
        ("kitchen", "Kitchen & Dining"),
        ("movies-tv", "Movies & TV"),
        ("musical-instruments", "Musical Instruments"),
        ("office-products", "Office Products"),
        ("lawn-garden", "Patio, Lawn & Garden"),
        ("pet-supplies", "Pet Supplies"),
        ("software", "Software"),
        ("sporting-goods", "Sports & Outdoors"),
        ("sports-collectibles", "Sports Collectibles"),
        ("hi", "Tools & Home Improvement"),
        ("toys-and-games", "Toys & Games"),
        ("boost", "Unique Finds"),
        ("videogames", "Video Games"),
    ];
    raw.iter()
        .map(|(s, n)| Category {
            slug: s.to_string(),
            name: n.to_string(),
            zh: zh_name(s, n),
        })
        .collect()
}

/// 从 Best Sellers 根页的部门导航动态获取全部 top-level 类目。
pub async fn fetch_categories(client: &reqwest::Client) -> Result<Vec<Category>, FetchError> {
    let url = format!("{}/gp/bestsellers/", BASE);
    let html = fetch_html(client, &url).await?;
    let re = Regex::new(
        r#"href="([^"]*?/zgbs/([a-z0-9-]+)/ref=zg_bs_nav_[^"]*)"[^>]*>([^<]+)</a>"#,
    )
    .unwrap();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for c in re.captures_iter(&html) {
        let slug = c[2].to_string();
        if !seen.insert(slug.clone()) {
            continue;
        }
        let name = clean_text(&c[3]);
        if name.is_empty() {
            continue;
        }
        let zh = zh_name(&slug, &name);
        out.push(Category { slug, name, zh });
    }
    if out.is_empty() {
        return Err(FetchError::Parse(
            "根页未解析到类目导航（页面结构可能改版）".into(),
        ));
    }
    Ok(out)
}

// ---------- 榜单页解析 ----------

fn rank_map_from(text: &str) -> std::collections::HashMap<String, u32> {
    let mut map = std::collections::HashMap::new();
    let re = Regex::new(r#"data-client-recs-list="([^"]+)""#).unwrap();
    for c in re.captures_iter(text) {
        let raw = unescape_html(&c[1]);
        if let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(&raw)
        {
            for it in arr {
                let id = it.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
                let rank = it
                    .get("metadataMap")
                    .and_then(|m| m.get("render.zg.rank"))
                    .and_then(|v| v.as_str())
                    .and_then(to_int);
                if let (Some(id), Some(rank)) = (id, rank) {
                    if !id.is_empty() {
                        map.insert(id, rank);
                    }
                }
            }
        }
    }
    map
}

fn parse_price(card: &str) -> Option<f64> {
    // 1) a-price-whole + a-price-fraction
    let wm = Regex::new(r#"a-price-whole">(\d[\d,]*)"#).unwrap();
    let fm = Regex::new(r#"a-price-fraction">(\d+)"#).unwrap();
    if let Some(w) = wm.captures(card) {
        let whole = to_int(&w[1]);
        let frac = fm
            .captures(card)
            .and_then(|c| to_int(&c[1]))
            .unwrap_or(0)
            .min(99);
        if let Some(whole) = whole {
            return Some(whole as f64 + frac as f64 / 100.0);
        }
    }
    // 2) a-offscreen "$12.34"
    let om = Regex::new(r#"a-offscreen">\s*\$([\d,.]+)"#).unwrap();
    if let Some(c) = om.captures(card) {
        if let Some(p) = to_f64(&c[1]) {
            return Some(p);
        }
    }
    // 3) _cDEzb_p13n-sc-price_xxx "$12.34" / a-color-price
    let pm = Regex::new(r#"_cDEzb_p13n-sc-price_[A-Za-z0-9]+">\s*\$([\d,.]+)"#).unwrap();
    if let Some(c) = pm.captures(card) {
        if let Some(p) = to_f64(&c[1]) {
            return Some(p);
        }
    }
    let cm = Regex::new(r#"a-color-price">\s*\$([\d,.]+)"#).unwrap();
    if let Some(c) = cm.captures(card) {
        if let Some(p) = to_f64(&c[1]) {
            return Some(p);
        }
    }
    None
}

/// 解析榜单页 HTML（Best Sellers / New Releases）。
pub fn parse_list_page(text: &str, kind: &str, cat: &Category) -> Vec<RawItem> {
    let rank_map = rank_map_from(text);
    let re_title = Regex::new(
        r#"(?s)_cDEzb_p13n-sc-css-line-clamp-\d+_[A-Za-z0-9]+">(.*?)</div>"#,
    )
    .unwrap();
    let re_img_alt = Regex::new(r#"<img[^>]+alt="([^"]+)""#).unwrap();
    let re_asin1 = Regex::new(r#"data-asin="([A-Z0-9]{10})""#).unwrap();
    let re_asin2 = Regex::new(r#"id="(B[A-Z0-9]{9})""#).unwrap();
    let re_rating = Regex::new(r#"([0-9.]+) out of 5 stars"#).unwrap();
    let re_rev1 =
        Regex::new(r#"<span[^>]*class="a-size-small"[^>]*>\s*([\d,]+)\s*</span>"#).unwrap();
    let re_rev2 = Regex::new(r#"([\d,]+)\s+ratings"#).unwrap();
    let re_img = Regex::new(r#"<img[^>]+src="([^"]+)""#).unwrap();
    let re_offers = Regex::new(r#"\b(\d+)\s+offers?\s+from\b"#).unwrap();

    let parts: Vec<&str> = text.split(r#"id="gridItemRoot""#).skip(1).collect();
    let mut items: Vec<RawItem> = Vec::new();
    for (idx, chunk) in parts.iter().enumerate() {
        let card: &str = match chunk.find("</li>") {
            Some(p) => slice_range(chunk, 0, p),
            None => chunk,
        };
        let asin = match re_asin1
            .captures(card)
            .or_else(|| re_asin2.captures(card))
        {
            Some(c) => c[1].to_string(),
            None => continue,
        };

        let mut title = re_title
            .captures(card)
            .map(|c| clean_text(&c[1]))
            .filter(|s| !s.is_empty());
        if title.is_none() {
            title = re_img_alt
                .captures(card)
                .map(|c| clean_text(&c[1]))
                .filter(|s| !s.is_empty());
        }
        let title = title.unwrap_or_else(|| asin.clone());

        let rating = re_rating.captures(card).and_then(|c| to_f64(&c[1]));
        let mut reviews = re_rev1.captures(card).and_then(|c| to_int(&c[1]));
        if reviews.is_none() {
            reviews = re_rev2.captures(card).and_then(|c| to_int(&c[1]));
        }
        let price = parse_price(card);
        let image = re_img
            .captures(card)
            .map(|c| unescape_html(&c[1]))
            .unwrap_or_default();
        let offers_c = re_offers.captures(card);
        let offers = offers_c.is_some();
        let offers_count = offers_c.and_then(|c| to_int(&c[1]));

        let rank = *rank_map.get(&asin).unwrap_or(&((idx + 1) as u32));
        items.push(RawItem {
            asin: asin.clone(),
            title,
            price,
            offers,
            offers_count,
            rating,
            reviews,
            rank,
            image,
            link: format!("{}/dp/{}", BASE, asin),
            category_slug: cat.slug.clone(),
            category: cat.name.clone(),
            category_zh: cat.zh.clone(),
            list: kind.to_string(),
        });
    }

    items.sort_by_key(|i| i.rank);
    let mut dedup = HashSet::new();
    items.retain(|i| dedup.insert(i.asin.clone()));
    items
}

pub struct ListFetch {
    pub items: Vec<RawItem>,
    pub attempts: u32,
}

/// 抓取一个榜单页，遇验证码/网络错误退避重试（最多 retries 次），成功后节流 3–5 秒。
pub async fn fetch_list_with_retry(
    client: &reqwest::Client,
    kind: &str,
    cat: &Category,
    retries: u32,
) -> Result<ListFetch, (String, u32)> {
    let url = format!("{}/gp/{}/{}/", BASE, kind, cat.slug);
    let mut attempts = 0u32;
    let mut last_err = String::new();
    for attempt in 0..retries {
        attempts += 1;
        let res: Result<Vec<RawItem>, FetchError> = match fetch_html(client, &url).await {
            Ok(html) => {
                let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    parse_list_page(&html, kind, cat)
                }));
                let items = parsed.unwrap_or_else(|_| Vec::new());
                if items.is_empty() {
                    // fetch_html 已排除验证码/过短页面：能走到这里是 200 正常页但 0 张卡片
                    Err(FetchError::Empty("页面正常但无商品卡片".into()))
                } else {
                    Ok(items)
                }
            }
            Err(e) => Err(e),
        };
        match res {
            Ok(items) => {
                sleep_rand(3.0, 2.0).await;
                return Ok(ListFetch { items, attempts });
            }
            Err(e) => {
                last_err = e.msg();
                if e.is_empty() {
                    // 空榜单是确定性的，无需重试
                    break;
                }
                if attempt + 1 < retries {
                    if e.is_transient() {
                        sleep_rand(10.0, 10.0).await;
                    } else {
                        sleep_rand(3.0, 2.0).await;
                    }
                }
            }
        }
    }
    Err((last_err, attempts))
}

// ---------- 商品详情页 ----------


/// Slice a byte range safely: never panics when an offset lands inside a
/// multi-byte UTF-8 character (fixed-size windows over real HTML can).
pub fn slice_range(s: &str, start: usize, len: usize) -> &str {
    let n = s.len();
    let mut a = start.min(n);
    while a < n && !s.is_char_boundary(a) {
        a += 1;
    }
    let mut b = a.saturating_add(len).min(n);
    while b > a && !s.is_char_boundary(b) {
        b -= 1;
    }
    &s[a..b]
}

/// 解析商品详情页（/dp/ASIN）。缺失字段返回 None，不编造。
pub fn parse_detail_page(html: &str, asin: &str) -> ProductDetail {
    let mut d = ProductDetail {
        asin: asin.to_string(),
        fetched_at: now_iso(),
        ..Default::default()
    };

    // 标题
    if let Some(c) = Regex::new(r#"id="productTitle"[^>]*>\s*([^<]+)"#)
        .unwrap()
        .captures(html)
    {
        let t = collapse_ws(&unescape_html(&c[1]));
        if !t.is_empty() {
            d.title = Some(t);
        }
    }

    // 品牌
    if let Some(c) = Regex::new(r#"id="bylineInfo"[^>]*>([^<]+)<"#).unwrap().captures(html) {
        let mut b = collapse_ws(&unescape_html(&c[1]));
        if b.is_empty() {
            // 嵌套写法：<a id="bylineInfo" ...>Visit the STANLEY Store</a>
            if let Some(c2) = Regex::new(r#"(?s)id="bylineInfo"[^>]*>(.*?)</a>"#)
                .unwrap()
                .captures(html)
            {
                b = clean_text(&c2[1]);
            }
        }
        if let Some(rest) = b.strip_prefix("Visit the ") {
            if let Some(name) = rest.strip_suffix(" Store") {
                b = name.trim().to_string();
            }
        }
        if let Some(rest) = b.strip_prefix("Brand: ") {
            b = rest.trim().to_string();
        }
        if !b.is_empty() && b != "Brand" {
            d.brand = Some(b);
        }
    }

    // 评分
    let rating = Regex::new(r#"id="acrPopover"[^>]*title="([0-9.]+) out of 5 stars""#)
        .unwrap()
        .captures(html)
        .and_then(|c| to_f64(&c[1]))
        .or_else(|| {
            Regex::new(r#"([0-9.]+) out of 5 stars"#)
                .unwrap()
                .captures(html)
                .and_then(|c| to_f64(&c[1]))
        });
    d.rating = rating;

    // 评论数
    d.reviews = Regex::new(r#"id="acrCustomerReviewText"[^>]*>\s*([\d,]+)"#)
        .unwrap()
        .captures(html)
        .and_then(|c| to_int(&c[1]));

    // 价格：优先 corePrice 区块
    let price_section = if let Some(pos) = html.find("id=\"corePrice") {
        slice_range(html, pos, 40000)
    } else {
        html
    };
    d.price = parse_price(price_section).or_else(|| parse_price(html));

    // 五点描述
    if let Some(pos) = html.find("id=\"feature-bullets\"") {
        let block = slice_range(html, pos, 30000);
        let re_li = Regex::new(r#"(?s)<span class="a-list-item">(.*?)</span>"#).unwrap();
        let mut bullets: Vec<String> = Vec::new();
        for c in re_li.captures_iter(block) {
            let t = clean_text(&c[1]);
            if t.len() < 4 {
                continue;
            }
            let low = t.to_lowercase();
            if low.contains("see more")
                || low.contains("report an issue")
                || low.starts_with("about this item")
            {
                continue;
            }
            if !bullets.contains(&t) {
                bullets.push(t);
            }
            if bullets.len() >= 8 {
                break;
            }
        }
        d.bullets = bullets;
    }

    // 副图：从 colorImages 区块取 hiRes
    let mut images: Vec<String> = Vec::new();
    if let Some(start) = html.find("'colorImages'") {
        let block = match html[start..].find("'colorToAsin'") {
            Some(p) => slice_range(html, start, p),
            None => slice_range(html, start, 80000),
        };
        let re_hi = Regex::new(r#""hiRes":"([^"]+)""#).unwrap();
        for c in re_hi.captures_iter(block) {
            let u = c[1].replace("\\/", "/");
            if !images.contains(&u) {
                images.push(u);
            }
            if images.len() >= 9 {
                break;
            }
        }
    }
    if images.is_empty() {
        // 兜底：landingImage 的 data-a-dynamic-image
        if let Some(c) = Regex::new(r#"data-a-dynamic-image="([^"]+)""#)
            .unwrap()
            .captures(html)
        {
            let raw = unescape_html(&c[1]);
            let re_u = Regex::new(r#""(https://[^"]+)""#).unwrap();
            for u in re_u.captures_iter(&raw) {
                let url = u[1].replace("\\/", "/");
                if !images.contains(&url) {
                    images.push(url);
                }
            }
        }
    }
    d.images = images;

    // BSR（Best Sellers Rank）
    if let Some(pos) = html.find("Best Sellers Rank") {
        let block = slice_range(html, pos, 2500);
        let text_clean = clean_text(block);
        let re_bsr = Regex::new(r#"#([\d,]+)\s+in\s+([^#(]+?)(?=\s*\(|\s*#|\s+ASIN|$)"#).unwrap();
        let mut found: Vec<(u32, String)> = Vec::new();
        for c in re_bsr.captures_iter(&text_clean) {
            if let Some(rank) = to_int(&c[1]) {
                let cat = collapse_ws(c[2].trim())
                    .trim_end_matches("See Top 100 in")
                    .trim()
                    .to_string();
                if !cat.is_empty() {
                    found.push((rank, cat));
                }
            }
            if found.len() >= 2 {
                break;
            }
        }
        if let Some((r, c)) = found.get(0) {
            d.bsr_rank = Some(*r);
            d.bsr_category = Some(c.clone());
        }
        if let Some((r, c)) = found.get(1) {
            d.bsr_sub_rank = Some(*r);
            d.bsr_sub_category = Some(c.clone());
        }
    }

    // 类目路径（面包屑）
    if let Some(pos) = html.find("id=\"wayfinding-breadcrumbs_feature_div\"") {
        let block = slice_range(html, pos, 6000);
        let re_a = Regex::new(r#"class="a-link-normal a-color-tertiary"[^>]*>\s*([^<]+?)\s*</a>"#)
            .unwrap();
        let mut crumbs: Vec<String> = Vec::new();
        for c in re_a.captures_iter(block) {
            let t = collapse_ws(&unescape_html(&c[1]));
            if !t.is_empty() && !crumbs.contains(&t) {
                crumbs.push(t);
            }
        }
        d.breadcrumb = crumbs;
    }

    d.ok = d.title.is_some()
        || !d.bullets.is_empty()
        || !d.images.is_empty()
        || d.price.is_some()
        || d.bsr_rank.is_some();
    if !d.ok {
        d.error = Some("详情页未解析到有效字段".into());
    }
    d
}

/// 抓取商品详情（最多重试 2 次）。
pub async fn fetch_detail(client: &reqwest::Client, asin: &str) -> ProductDetail {
    let url = format!("{}/dp/{}", BASE, asin);
    let mut last_err = String::new();
    for attempt in 0..3 {
        match fetch_html(client, &url).await {
            Ok(html) => {
                sleep_rand(2.5, 2.0).await;
                let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    parse_detail_page(&html, asin)
                }));
                return match parsed {
                    Ok(d) => d,
                    Err(_) => ProductDetail {
                        asin: asin.to_string(),
                        fetched_at: now_iso(),
                        ok: false,
                        error: Some("详情页解析异常（已兜底，不影响使用）".to_string()),
                        ..Default::default()
                    },
                };
            }
            Err(e) => {
                last_err = e.msg();
                if attempt < 2 {
                    sleep_rand(8.0, 7.0).await;
                }
            }
        }
    }
    ProductDetail {
        asin: asin.to_string(),
        fetched_at: now_iso(),
        ok: false,
        error: Some(last_err),
        ..Default::default()
    }
}
