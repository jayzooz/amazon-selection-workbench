//! Potential score (heuristic, 0-100).
use crate::model::ScorePart;

pub struct ScoreInput {
    pub rank: u32,
    pub rating: Option<f64>,
    pub reviews: Option<u32>,
    pub price: Option<f64>,
    pub offers: bool,
    pub offers_count: Option<u32>,
    pub in_new: bool,
    pub prev_rank: Option<u32>,
    pub has_history: bool,
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

pub fn compute_score(inp: &ScoreInput) -> (f64, Vec<ScorePart>) {
    let mut parts: Vec<ScorePart> = Vec::new();

    let push = |key: &str,
                    label: &str,
                    weight: f64,
                    ratio: f64,
                    rule: &str,
                    note: String,
                    parts: &mut Vec<ScorePart>| {
        let r = clamp01(ratio);
        parts.push(ScorePart {
            key: key.to_string(),
            label: label.to_string(),
            weight,
            ratio: round2(r),
            points: round2(weight * r),
            rule: rule.to_string(),
            note,
        });
    };

    // 1) rank 30
    let rank_ratio = if inp.rank == 0 {
        0.0
    } else {
        clamp01(1.0 - (inp.rank as f64 - 1.0) / 30.0)
    };
    push(
        "rank",
        "榜单排名",
        30.0,
        rank_ratio,
        "1 - (名次-1)/30，第1名满分、第30名0分",
        format!("榜单第 {} 名 -> {:.2}", inp.rank, round2(rank_ratio)),
        &mut parts,
    );

    // 2) rating 15
    let (rating_ratio, rating_note) = match inp.rating {
        Some(r) => {
            let v = clamp01((r - 3.5) / 1.5);
            (v, format!("评分 {:.1} -> {:.2}", r, round2(v)))
        }
        None => (0.5, "评分未知，按中性0.5计".to_string()),
    };
    push(
        "rating",
        "评分",
        15.0,
        rating_ratio,
        "(评分-3.5)/1.5，5.0满分、3.5及以下0分；缺失按0.5",
        rating_note,
        &mut parts,
    );

    // 3) review hot 10
    let (hot_ratio, hot_note) = match inp.reviews {
        Some(n) => {
            let r = clamp01(((n as f64) + 1.0).log10() / 5.0);
            (r, format!("{} 条评论 -> {:.2}", n, round2(r)))
        }
        None => (0.15, "评论数未知，按0.15计".to_string()),
    };
    push(
        "review_hot",
        "评论热度",
        10.0,
        hot_ratio,
        "log10(评论数+1)/5，1万条约0.8、10万条满分；缺失按0.15",
        hot_note,
        &mut parts,
    );

    // 4) review sweet 10
    let (sweet_ratio, sweet_note) = match inp.reviews {
        None => (0.4, "评论数未知，按0.4计".to_string()),
        Some(n) if (50..=2000).contains(&n) => (1.0, format!("{} 条：处于50-2000甜区 -> 1.00", n)),
        Some(n) if (20..50).contains(&n) => (0.7, format!("{} 条：20-49，有验证但偏少 -> 0.70", n)),
        Some(n) if (2001..=5000).contains(&n) => (0.6, format!("{} 条：2001-5000，略饱和 -> 0.60", n)),
        Some(n) if n < 20 => (0.35, format!("{} 条：不足20，验证不足 -> 0.35", n)),
        Some(n) => (0.2, format!("{} 条：超过5000，高度饱和 -> 0.20", n)),
    };
    push(
        "review_sweet",
        "评论甜区",
        10.0,
        sweet_ratio,
        "50-2000条1.0；20-49条0.7；2001-5000条0.6；不足20条0.35；超过5000条0.2；缺失0.4",
        sweet_note,
        &mut parts,
    );

    // 5) price band 15
    let (price_ratio, price_note) = match inp.price {
        None => (0.5, "价格未知，按中性0.5计".to_string()),
        Some(p) if (15.0..=60.0).contains(&p) => {
            (1.0, format!("${:.2}：15-60美元冲动价位 -> 1.00", p))
        }
        Some(p) if (8.0..15.0).contains(&p) || (p > 60.0 && p <= 120.0) => {
            (0.6, format!("${:.2}：边缘价格带(8-15或60-120) -> 0.60", p))
        }
        Some(p) => (0.25, format!("${:.2}：低价(<8)或高价(>120) -> 0.25", p)),
    };
    push(
        "price",
        "价格带",
        15.0,
        price_ratio,
        "15-60美元1.0；8-15或60-120美元0.6；其余0.25；缺失0.5",
        price_note,
        &mut parts,
    );

    // 6) new releases 10
    let (new_ratio, new_note) = if inp.in_new {
        (1.0, "在New Releases新品榜 -> 1.00".to_string())
    } else {
        (0.25, "未进New Releases新品榜 -> 0.25".to_string())
    };
    push(
        "new",
        "新品榜",
        10.0,
        new_ratio,
        "在New Releases榜1.0；否则0.25",
        new_note,
        &mut parts,
    );

    // 7) offers 10
    let (offer_ratio, offer_note) = match inp.offers_count {
        Some(1) => (0.35, "1个offer：无跟卖竞争 -> 0.35".to_string()),
        Some(n) if (2..=3).contains(&n) => (0.65, format!("{}个offer：有竞争 -> 0.65", n)),
        Some(n) if (4..=9).contains(&n) => (0.85, format!("{}个offer：竞争活跃 -> 0.85", n)),
        Some(n) => (1.0, format!("{}个offer：多卖家跟卖 -> 1.00", n)),
        None => {
            if inp.offers {
                (0.6, "有多个offer但未解析到数量 -> 0.60".to_string())
            } else {
                (0.5, "offer数未知 -> 0.50".to_string())
            }
        }
    };
    push(
        "offers",
        "offer数",
        10.0,
        offer_ratio,
        "1个0.35；2-3个0.65；4-9个0.85；10个及以上1.0；未知0.5",
        offer_note,
        &mut parts,
    );

    // 8) rank change 10
    let (rise_ratio, rise_note) = if !inp.has_history {
        (0.5, "暂无历史快照，按中性0.5计".to_string())
    } else {
        match inp.prev_rank {
            None => (0.75, "有历史但上期未在热销榜(新上榜) -> 0.75".to_string()),
            Some(prev) => {
                let delta = prev as i32 - inp.rank as i32;
                if delta > 0 {
                    let r = 0.5 + 0.5 * (delta as f64 / 20.0).min(1.0);
                    (
                        r,
                        format!(
                            "上期第{} -> 本期第{}(升{}) -> {:.2}",
                            prev,
                            inp.rank,
                            delta,
                            round2(r)
                        ),
                    )
                } else {
                    let r = clamp01(0.5 + delta as f64 / 40.0);
                    (
                        r,
                        format!(
                            "上期第{} -> 本期第{}(降{}) -> {:.2}",
                            prev,
                            inp.rank,
                            -delta,
                            round2(r)
                        ),
                    )
                }
            }
        }
    };
    push(
        "rise",
        "排名变化",
        10.0,
        rise_ratio,
        "有历史：升20名及以上1.0、每降40名减1；无历史0.5；新上榜0.75",
        rise_note,
        &mut parts,
    );

    let total: f64 = parts.iter().map(|p| p.points).sum();
    ((total * 10.0).round() / 10.0, parts)
}
