//! Rule-driven daily selection report (Markdown + self-contained HTML).
use crate::model::*;
use crate::store;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone, Debug)]
pub struct ReportResult {
    pub date: String,
    pub md: String,
    pub html: String,
    pub md_path: String,
    pub html_path: String,
    pub generated_at: String,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
}

fn fp(p: Option<f64>) -> String {
    match p {
        Some(v) => format!("${:.2}", v),
        None => "未知".to_string(),
    }
}

fn fr(r: Option<f64>) -> String {
    match r {
        Some(v) => format!("{:.1}", v),
        None => "未知".to_string(),
    }
}

fn fnm(n: Option<u32>) -> String {
    match n {
        Some(v) => v.to_string(),
        None => "未知".to_string(),
    }
}

fn fb(b: bool) -> String {
    if b {
        "是".to_string()
    } else {
        "否".to_string()
    }
}

pub fn generate(d: &Path, threshold: f64) -> Result<ReportResult, String> {
    let dash = store::build_dashboard(d, threshold)?;
    let date = dash.overview.date.clone();
    let (snap, dv) = store::derive_at(d, &date)?;
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let ov = &dash.overview;
    let mut md = String::new();

    md.push_str(&format!("# Amazon 选品工作台 · 每日选品报告（{}）\n\n", date));
    md.push_str(&format!(
        "- 数据日期：{}（Amazon 美国站 Best Sellers / New Releases 公开榜单快照）\n",
        date
    ));
    md.push_str(&format!("- 报告生成时间：{}\n", now));
    md.push_str(&format!("- 达标线（潜力分阈值）：{:.0} 分\n\n", ov.threshold));

    md.push_str("## 一、概览\n\n");
    md.push_str("| 指标 | 数值 |\n|---|---|\n");
    md.push_str(&format!("| 已抓类目数 | {} / {} |\n", ov.crawled_categories, ov.total_categories));
    md.push_str(&format!("| 商品总数（去重 ASIN） | {} |\n", ov.unique_items));
    md.push_str(&format!("| 有价商品数 | {} |\n", ov.priced_items));
    md.push_str(&format!("| 缺价商品数 | {} |\n", ov.unpriced_items));
    md.push_str(&format!("| 有评分商品数 / 缺评分 | {} / {} |\n", ov.rated_items, ov.rated_unknown));
    let new_txt = match ov.new_today {
        Some(n) => format!("{}", n),
        None => "未知（暂无历史快照对比）".to_string(),
    };
    md.push_str(&format!("| 今日新上榜数 | {} |\n", new_txt));
    md.push_str(&format!("| 平均潜力分 | {:.1} |\n", ov.avg_score));
    md.push_str(&format!("| 达标商品数（≥{:.0} 分） | {} |\n\n", ov.threshold, ov.qualified));

    md.push_str("## 二、规则驱动的选品建议\n\n");
    md.push_str("> 以下内容由固定规则按当日快照数字直接生成，不含大模型自由发挥；缺数据处标注“未知”。\n\n");
    if ov.qualified > 0 {
        md.push_str(&format!(
            "- 潜力分达到 {:.0} 分的商品共 {} 个，建议优先逐个核对供应链与利润；前 5 名如下：\n",
            ov.threshold, ov.qualified
        ));
        for (i, s) in dv.scored.iter().filter(|s| s.score >= threshold).take(5).enumerate() {
            md.push_str(&format!(
                "  {}. {}（{}，潜力分 {:.1}，价格 {}，评分 {}，评论 {}，BSR #{}）\n",
                i + 1,
                esc(&s.title),
                s.category_zh,
                s.score,
                fp(s.price),
                fr(s.rating),
                fnm(s.reviews),
                s.rank
            ));
        }
    } else {
        md.push_str(&format!(
            "- 今日没有潜力分达到 {:.0} 分的商品；可下调阈值或从潜力榜前列人工复核。\n",
            ov.threshold
        ));
    }
    let sweet: Vec<&ScoredItem> = dv
        .scored
        .iter()
        .filter(|s| {
            s.rating.map(|r| r >= 4.5).unwrap_or(false)
                && s.reviews.map(|n| (50..=2000).contains(&n)).unwrap_or(false)
                && s.price.map(|p| (15.0..=60.0).contains(&p)).unwrap_or(false)
        })
        .collect();
    md.push_str(&format!(
        "- 价格 15-60 美元、评分不低于 4.5、评论 50-2000 条的“评论甜区”商品共 {} 个（有口碑但未饱和）：\n",
        sweet.len()
    ));
    for (i, s) in sweet.iter().take(3).enumerate() {
        md.push_str(&format!(
            "  {}. {}（潜力分 {:.1}，价格 {}，评分 {}，评论 {}）\n",
            i + 1,
            esc(&s.title),
            s.score,
            fp(s.price),
            fr(s.rating),
            fnm(s.reviews)
        ));
    }
    let multi: Vec<&ScoredItem> = dv
        .scored
        .iter()
        .filter(|s| s.offers_count.map(|n| n >= 2).unwrap_or(false))
        .collect();
    md.push_str(&format!(
        "- 存在 2 个及以上 offer 的商品 {} 个（多卖家跟卖，通常说明需求已被验证，但需评估价格战风险）。\n",
        multi.len()
    ));
    if let Some(top_band) = dash.price_bands.iter().max_by_key(|b| b.count) {
        md.push_str(&format!(
            "- 商品数最多的价格带为 {}，共 {} 个商品。\n",
            top_band.label, top_band.count
        ));
    }
    if ov.unpriced_items > 0 {
        md.push_str(&format!(
            "- 有 {} 个商品未解析到价格（缺价），价格带统计不含这些未知项。\n",
            ov.unpriced_items
        ));
    }
    if !ov.has_history {
        md.push_str("- 今日仅有 1 天快照，暂无“新上榜 / 排名变化 / 近 7 日趋势”对比；明日起自动具备。\n");
    }
    md.push_str("\n");

    md.push_str("## 三、潜力 Top20 商品\n\n");
    md.push_str("| 排名 | ASIN | 标题 | 类目 | 价格 | 评分 | 评论数 | BSR | 潜力分 | 标签 | 变化 |\n");
    md.push_str("|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (i, s) in dash.top20.iter().enumerate() {
        let tags = if s.tags.is_empty() { "-".to_string() } else { s.tags.join(" / ") };
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | #{} | {:.1} | {} | {} |\n",
            i + 1,
            s.asin,
            esc(&s.title),
            esc(&s.category_zh),
            fp(s.price),
            fr(s.rating),
            fnm(s.reviews),
            s.rank,
            s.score,
            tags,
            s.change_text
        ));
    }
    md.push_str("\n");

    md.push_str("## 四、各类目亮点\n\n");
    md.push_str("| 类目 | 榜单状态(热销/新品) | 抓取条数(热销/新品) | 该类最高潜力分 | 最高分商品 |\n");
    md.push_str("|---|---|---|---|---|\n");
    let mut cats = snap.categories.clone();
    cats.sort_by(|a, b| b.best.count.cmp(&a.best.count));
    for c in &cats {
        let max = dash.cat_top.iter().find(|m| m.slug == c.slug);
        let (sc, ttl) = match max {
            Some(m) => (format!("{:.1}", m.score), esc(&m.title)),
            None => ("未知".to_string(), "-".to_string()),
        };
        md.push_str(&format!(
            "| {}（{}） | {}/{} | {}/{} | {} | {} |\n",
            esc(&c.zh),
            c.slug,
            if c.best.status == "ok" { "成功" } else { "失败" },
            if c.new_rel.status == "ok" { "成功" } else { "失败" },
            c.best.count,
            c.new_rel.count,
            sc,
            ttl
        ));
    }
    md.push_str("\n");

    md.push_str("### 各类目最高潜力分 Top10\n\n");
    md.push_str("| 名次 | 类目 | 最高潜力分 | 代表商品 |\n|---|---|---|---|\n");
    for (i, m) in dash.cat_top.iter().enumerate() {
        md.push_str(&format!(
            "| {} | {}（{}） | {:.1} | {} |\n",
            i + 1,
            esc(&m.zh),
            m.slug,
            m.score,
            esc(&m.title)
        ));
    }
    md.push_str("\n");

    md.push_str("## 五、今日新上榜\n\n");
    if ov.has_history {
        let fresh: Vec<&ScoredItem> = dv
            .scored
            .iter()
            .filter(|s| s.tags.iter().any(|t| t == "新上榜"))
            .collect();
        md.push_str(&format!("对比上一份快照（{}），今日新进热销榜的商品共 {} 个：\n\n", dv.prev_date.clone().unwrap_or_default(), fresh.len()));
        if fresh.is_empty() {
            md.push_str("- 无\n");
        } else {
            for s in fresh.iter().take(20) {
                md.push_str(&format!(
                    "- {}（{}，价格 {}，评分 {}，评论 {}，热销榜第 {} 名，潜力分 {:.1}）\n",
                    esc(&s.title),
                    s.asin,
                    fp(s.price),
                    fr(s.rating),
                    fnm(s.reviews),
                    s.rank,
                    s.score
                ));
            }
        }
    } else {
        md.push_str("- 未知：暂无历史快照可对比（需要至少 2 天快照）。\n");
    }
    md.push_str("\n");

    md.push_str("## 六、价格带与评分分布\n\n");
    md.push_str("| 价格带 | 商品数 |\n|---|---|\n");
    for b in &dash.price_bands {
        md.push_str(&format!("| {} | {} |\n", b.label, b.count));
    }
    md.push_str(&format!("| 价格未知 | {} |\n\n", dash.unknown_price));
    md.push_str("| 评分区间 | 商品数 |\n|---|---|\n");
    for b in &dash.rating_dist {
        md.push_str(&format!("| {} | {} |\n", b.label, b.count));
    }
    md.push_str(&format!("| 评分未知 | {} |\n\n", dash.unknown_rating));

    md.push_str("## 七、数据质量\n\n");
    md.push_str(&format!(
        "- 榜单页：成功 {} 页，失败 {} 页（共 {} 个类目 × 2 榜单）。\n",
        snap.categories.iter().filter(|c| c.best.status == "ok").count()
            + snap.categories.iter().filter(|c| c.new_rel.status == "ok").count(),
        snap.categories.iter().filter(|c| c.best.status != "ok").count()
            + snap.categories.iter().filter(|c| c.new_rel.status != "ok").count(),
        snap.categories.len()
    ));
    md.push_str(&format!(
        "- 缺价商品 {} 个、缺评分商品 {} 个；报告中一律显示“未知”，未做任何估算填充。\n",
        ov.unpriced_items, ov.rated_unknown
    ));
    let mut any_fail = false;
    for c in &snap.categories {
        for (k, st) in [("热销榜", &c.best), ("新品榜", &c.new_rel)] {
            if st.status != "ok" {
                any_fail = true;
                md.push_str(&format!(
                    "- 失败：{}（{}）· {}，尝试 {} 次，原因：{}\n",
                    c.zh,
                    c.slug,
                    k,
                    st.attempts,
                    st.error.clone().unwrap_or_else(|| "未知".to_string())
                ));
            }
        }
    }
    if !any_fail {
        md.push_str("- 无失败页。\n");
    }
    md.push_str("\n");

    md.push_str("## 八、潜力分规则说明（满分 100）\n\n");
    md.push_str("| 维度 | 权重 | 规则 |\n|---|---|---|\n");
    md.push_str("| 榜单排名 | 30 | 1-(名次-1)/30，第1名满分、第30名0分 |\n");
    md.push_str("| 评分 | 15 | (评分-3.5)/1.5，5.0满分；缺失按0.5 |\n");
    md.push_str("| 评论热度 | 10 | log10(评论数+1)/5；缺失按0.15 |\n");
    md.push_str("| 评论甜区 | 10 | 50-2000条1.0；20-49条0.7；2001-5000条0.6；不足20条0.35；超过5000条0.2 |\n");
    md.push_str("| 价格带 | 15 | 15-60美元1.0；8-15或60-120美元0.6；其余0.25；缺失0.5 |\n");
    md.push_str("| 新品榜 | 10 | 在New Releases榜1.0；否则0.25 |\n");
    md.push_str("| offer数 | 10 | 1个0.35；2-3个0.65；4-9个0.85；>=10个1.0；未知0.5 |\n");
    md.push_str("| 排名变化 | 10 | 升20名及以上1.0、每降40名减1；新上榜0.75；无历史0.5 |\n\n");
    md.push_str("说明：榜单排名只代表相对热度，不等于销量；评分是启发式排序工具，不构成投资或经营承诺。\n");

    let html = crate::mdhtml::md_to_html(&md, &format!("Amazon 选品工作台 · 每日选品报告（{}）", date));
    let dir = d.join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let md_path = dir.join(format!("选品报告_{}.md", date));
    let html_path = dir.join(format!("选品报告_{}.html", date));
    std::fs::write(&md_path, &md).map_err(|e| e.to_string())?;
    std::fs::write(&html_path, &html).map_err(|e| e.to_string())?;
    Ok(ReportResult {
        date,
        md,
        html,
        md_path: md_path.to_string_lossy().to_string(),
        html_path: html_path.to_string_lossy().to_string(),
        generated_at: now,
    })
}



