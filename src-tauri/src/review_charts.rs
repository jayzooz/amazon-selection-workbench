//! 评论分析图表数据（v0.6.0）：全部来自 reviews.json + result.json 真实内容，
//! 样本数明确标注，绝不编造数字；无评论返回 has_reviews=false。
use serde_json::{json, Value};
use std::collections::HashMap;

fn clean_word(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
        .collect::<String>()
}

fn is_stop(w: &str) -> bool {
    const STOP: [&str; 90] = [
        "the", "and", "for", "with", "this", "that", "but", "not", "you", "are", "was", "were",
        "it", "its", "is", "be", "been", "very", "just", "like", "really", "too", "so", "much",
        "have", "has", "had", "do", "does", "did", "i", "my", "me", "we", "our", "they", "them",
        "she", "he", "her", "his", "a", "an", "of", "to", "in", "on", "at", "by", "from", "as",
        "if", "or", "all", "one", "two", "only", "would", "could", "should", "can", "will", "get",
        "got", "bag", "purses", "purse", "bags", "reviewed", "united", "states", "december",
        "november", "october", "january", "2026", "2025", "review", "stars", "star", "buy",
        "bought", "love", "good", "great", "nice", "perfect", "quality", "price", "looks",
    ];
    STOP.contains(&w) || w.len() < 3
}

/// 预期差/主题类别关键词（命中评论条数，逐类统计，一条可命中多类）
const EXPECTATIONS: [(&str, &[&str]); 5] = [
    ("尺寸偏小 / 比图片小", &["smaller", "tiny", "small", "bigger", "photos", "picture", "pictures"]),
    ("材质偏薄 / 塑料感", &["thin", "pleather", "plastic", "sturdy", "material", "flimsy", "leather"]),
    ("肩带偏短", &["strap", "straps", "short"]),
    ("无拉链 / 开合预期差", &["zipper", "zip", "snap", "closure"]),
    ("颜色 / 实物不符", &["color", "colour", "darker", "different"]),
];

pub fn build(data_dir: &std::path::Path, asin: &str) -> Value {
    // 1) 找 reviews.json（与 c2.rs::load_reviews 同逻辑：ai_packs/<ASIN>_*/reviews.json 取最新）
    let packs = data_dir.join("ai_packs");
    let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(&packs)
        .ok()
        .map(|rd| rd.filter_map(|e| e.ok().map(|x| x.path())).collect())
        .unwrap_or_default();
    dirs.retain(|p| {
        p.is_dir()
            && p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(&format!("{}_", asin)))
                .unwrap_or(false)
    });
    dirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    let reviews: Option<Value> = dirs.iter().find_map(|d| {
        std::fs::read_to_string(d.join("reviews.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    });

    // 2) result.json
    let result: Option<Value> = std::fs::read_to_string(data_dir.join("ai_results").join(asin).join("result.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());

    let items: Vec<Value> = reviews
        .as_ref()
        .and_then(|r| r.get("items"))
        .and_then(|i| i.as_array())
        .cloned()
        .unwrap_or_default();
    let sample_n = items.len();
    let has_reviews = sample_n > 0;

    // 星级分布 5..1
    let mut stars = [0usize; 5];
    for it in &items {
        if let Some(s) = it.get("star").and_then(|x| x.as_i64()) {
            if (1..=5).contains(&s) {
                stars[(5 - s) as usize] += 1;
            }
        }
    }
    let star_dist: Vec<Value> = (1..=5)
        .rev()
        .map(|s| json!({ "star": format!("{} 星", s), "count": stars[(5 - s) as usize] }))
        .collect();

    // 主题/关键词频次（标题+正文真实词频）
    let mut freq: HashMap<String, usize> = HashMap::new();
    for it in &items {
        let text = format!(
            "{} {}",
            it.get("title").and_then(|x| x.as_str()).unwrap_or(""),
            it.get("body").and_then(|x| x.as_str()).unwrap_or("")
        );
        for w in clean_word(&text).split_whitespace() {
            if !is_stop(w) {
                *freq.entry(w.to_string()).or_insert(0) += 1;
            }
        }
    }
    let mut words: Vec<(String, usize)> = freq.into_iter().collect();
    words.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let top_words: Vec<Value> = words
        .into_iter()
        .take(12)
        .map(|(k, v)| json!({ "word": k, "count": v }))
        .collect();

    // 预期差类提及次数（真实评论命中条数）
    let expectations: Vec<Value> = EXPECTATIONS
        .iter()
        .map(|(label, keys)| {
            let mut n = 0usize;
            for it in &items {
                let text = format!(
                    "{} {}",
                    it.get("title").and_then(|x| x.as_str()).unwrap_or(""),
                    it.get("body").and_then(|x| x.as_str()).unwrap_or("")
                )
                .to_lowercase();
                if keys.iter().any(|k| text.contains(k)) {
                    n += 1;
                }
            }
            json!({ "label": label, "count": n })
        })
        .collect();

    // 痛点 Top（来自 result.json review_insights.pain_points，保留真实 frequency 与样本描述）
    let mut pain_points: Vec<Value> = Vec::new();
    let mut positive: Vec<String> = Vec::new();
    let mut negative: Vec<String> = Vec::new();
    if let Some(ri) = result.as_ref().and_then(|r| r.get("review_insights")) {
        if let Some(pp) = ri.get("pain_points").and_then(|x| x.as_array()) {
            for p in pp {
                let point = p.get("point").and_then(|x| x.as_str()).unwrap_or("");
                let freq_s = p.get("frequency").and_then(|x| x.as_str()).unwrap_or("");
                // 从 point/evidence 里提取「样本 X/10」的真实分子
                let cnt = point
                    .split('/')
                    .next()
                    .and_then(|s| s.rsplit(' ').next())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                pain_points.push(json!({
                    "point": point,
                    "frequency": freq_s,
                    "mentions": cnt,
                    "evidence": p.get("evidence").and_then(|x| x.as_str()).unwrap_or("")
                }));
            }
        }
        positive = ri.get("positive").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        negative = ri.get("negative").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
    }

    // 一屏看懂摘要：一句话结论 + 要点
    let mut bullets: Vec<String> = Vec::new();
    if let Some(sug) = result.as_ref().and_then(|r| r.get("suggestions")).and_then(|x| x.as_array()) {
        // 最该改什么：取第一条高优先级建议的标题
        if let Some(first) = sug.first() {
            let p = first.get("priority").and_then(|x| x.as_str()).unwrap_or("");
            let t = first.get("title").and_then(|x| x.as_str()).unwrap_or("");
            bullets.push(format!("【最该改·{}】{}", p, t));
        }
    }
    if let Some(p) = pain_points.first() {
        let short = p.get("point").and_then(|x| x.as_str()).unwrap_or("").split('（').next().unwrap_or("");
        bullets.push(format!("【最大槽点·{}】{}", p.get("frequency").and_then(|x| x.as_str()).unwrap_or(""), short));
    }
    if let Some(pos) = positive.first() {
        let short = pos.split('（').next().unwrap_or("").split('：').next().unwrap_or("");
        bullets.push(format!("【最大优点】{}", short));
    }
    if let Some(neg) = negative.first() {
        let short = neg.split('（').next().unwrap_or("").split('：').next().unwrap_or("");
        bullets.push(format!("【买家抱怨】{}", short));
    }

    let headline = if !has_reviews {
        "暂无真实评论样本，无法给出评论结论；先看数据缺口，补抓评论后再分析。".to_string()
    } else {
        let avg: f64 = stars
            .iter()
            .enumerate()
            .map(|(i, c)| (5 - i) as f64 * *c as f64)
            .sum::<f64>()
            / sample_n as f64;
        let rating_s = reviews.as_ref().and_then(|r| r.get("rating")).and_then(|x| x.as_str()).unwrap_or("");
        let total_s = reviews.as_ref().and_then(|r| r.get("total")).and_then(|x| x.as_str()).unwrap_or("");
        let base = format!("{} 条评论样本均分 {:.1}", sample_n, avg);
        let overall = if !rating_s.is_empty() {
            format!("（页面总评 {}★ / {} 条）", rating_s, total_s)
        } else {
            String::new()
        };
        let risk = pain_points
            .first()
            .and_then(|p| p.get("point").and_then(|x| x.as_str()))
            .map(|s| s.split('（').next().unwrap_or(""))
            .unwrap_or("");
        format!("{}{}；主要短板：{}。先解决最该改项再放量。", base, overall, risk)
    };

    let disclaimer = if has_reviews {
        format!("图表与频次全部来自 {} 条真实评论（reviews.json）与 AI 分析结果（result.json）；样本仅 {} 条，频次代表该小样本，不代表全量评论。", sample_n, sample_n)
    } else {
        "无评论数据（reviews.json 缺失或 0 条）；请在详情页点「抓评论」或「导入评论(xlsx)」后再来查看图表。".to_string()
    };

    json!({
        "asin": asin,
        "has_reviews": has_reviews,
        "sample_n": sample_n,
        "rating": reviews.as_ref().and_then(|r| r.get("rating")).and_then(|x| x.as_str()).unwrap_or(""),
        "total": reviews.as_ref().and_then(|r| r.get("total")).and_then(|x| x.as_str()).unwrap_or(""),
        "summary": { "headline": headline, "bullets": bullets },
        "charts": {
            "star_dist": star_dist,
            "top_words": top_words,
            "expectations": expectations,
            "pain_points": pain_points,
            "positive_count": positive.len(),
            "negative_count": negative.len()
        },
        "disclaimer": disclaimer
    })
}
