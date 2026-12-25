//! 关键词研究（v0.5.0）：Amazon 搜索联想长尾词 + 本地标题/BSR 词，
//! 搜索量 Amazon 无官方公开接口，仅按联想词序与长度做相对热度分档（估算），绝不编造具体数字。
use serde_json::{json, Value};
use std::collections::HashSet;

const MID: &str = "ATVPDKIKX0DER";

fn clean_word(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '&' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// 请求 Amazon 搜索联想接口（直连可达，无需代理、无验证码）
pub async fn suggest(client: &reqwest::Client, prefix: &str) -> Vec<String> {
    let url = format!(
        "https://completion.amazon.com/api/2017/suggestions?mid={}&alias=aps&prefix={}&limit=15",
        MID,
        url_encode(prefix)
    );
    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(_) => return vec![],
    };
    if !resp.status().is_success() {
        return vec![];
    }
    let body = match resp.text().await {
        Ok(t) => t,
        Err(_) => return vec![],
    };
    let v: Value = match serde_json::from_str(&body) {
        Ok(x) => x,
        Err(_) => return vec![],
    };
    v.get("suggestions")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("value").and_then(|s| s.as_str()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// 从本地快照/详情取与 ASIN 相关的标题词作为种子
fn title_seeds(data_dir: &std::path::Path, asin: &str) -> Vec<String> {
    let mut seeds = Vec::new();
    if let Ok(t) = std::fs::read_to_string(data_dir.join("details").join(format!("{}.json", asin))) {
        if let Ok(d) = serde_json::from_str::<Value>(&t) {
            if let Some(title) = d.get("title").and_then(|x| x.as_str()) {
                for w in clean_word(title).split_whitespace() {
                    if w.len() >= 3 && !is_stop(w) {
                        seeds.push(w.to_string());
                    }
                }
            }
        }
    }
    // 快照中该 ASIN 的标题
    let dates = crate::store::snapshot_dates(data_dir);
    if let Some(dt) = dates.last() {
        if let Some(snap) = crate::store::load_snapshot(data_dir, dt) {
            if let Some(it) = snap.items.iter().find(|i| i.asin == asin) {
                for w in clean_word(&it.title).split_whitespace() {
                    if w.len() >= 3 && !is_stop(w) {
                        seeds.push(w.to_string());
                    }
                }
                // 类目词
                if !it.category_zh.is_empty() {
                    seeds.push(it.category_slug.clone());
                }
            }
        }
    }
    // 子类目视图
    if let Ok(entries) = std::fs::read_dir(data_dir.join("subnodes")) {
        for e in entries.flatten() {
            if let Ok(t) = std::fs::read_to_string(e.path()) {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    for key in ["bestsellers", "new_releases"] {
                        if let Some(items) = v.get(key).and_then(|x| x.as_array()) {
                            if let Some(it) = items.iter().find(|x| x.get("asin").and_then(|a| a.as_str()) == Some(asin)) {
                                if let Some(title) = it.get("title").and_then(|x| x.as_str()) {
                                    for w in clean_word(title).split_whitespace() {
                                        if w.len() >= 3 && !is_stop(w) {
                                            seeds.push(w.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    seeds
}

fn is_stop(w: &str) -> bool {
    const STOP: [&str; 28] = [
        "for", "with", "and", "the", "women", "womens", "bag", "bags", "purse", "purses",
        "new", "latest", "large", "small", "mini", "soft", "cute", "women's",
        "style", "fashion", "travel", "work", "school", "gift", "gifts", "shoulder", "handbag", "tote",
    ];
    STOP.contains(&w)
}

/// 相对热度分档（估算）：基于联想返回顺序（Amazon 按搜索热度排序）与种子覆盖次数
fn heat_tier(rank: usize, hits: usize) -> &'static str {
    if rank <= 3 || hits >= 3 {
        "高（估算）"
    } else if rank <= 8 || hits >= 2 {
        "中（估算）"
    } else {
        "低（估算）"
    }
}

/// 竞争度分档（估算）：词越短、越泛、含品牌词，竞争越高
fn competition_tier(kw: &str) -> &'static str {
    let words: Vec<&str> = kw.split_whitespace().collect();
    let brandy = ["coach", "tory", "dooney", "kate", "michael", "gucci", "louis", "chanel", "nike", "apple"];
    if words.len() <= 2 || words.iter().any(|w| brandy.contains(w)) {
        "高（估算）"
    } else if words.len() <= 4 {
        "中（估算）"
    } else {
        "低（估算）"
    }
}

fn usage(kw: &str, rank: usize) -> &'static str {
    let words: Vec<&str> = kw.split_whitespace().collect();
    if words.len() >= 5 {
        "长尾精准词（转化意图强，适合 Listing/广告精准匹配）"
    } else if words.len() <= 2 {
        "核心大词（流量大竞争高，适合广泛匹配/类目埋词）"
    } else if rank <= 5 {
        "主推词（搜索热度高，适合标题前段与 SP 主投）"
    } else {
        "次级词（适合五点描述与广告拓词）"
    }
}

/// 关键词研究主入口。input 为 ASIN（10 位）或关键词。
pub async fn research(client: &reqwest::Client, data_dir: &std::path::Path, input: &str) -> Result<Value, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("请输入 ASIN 或关键词".to_string());
    }
    let is_asin = input.len() == 10 && input.chars().all(|c| c.is_ascii_alphanumeric());
    let mut seeds: Vec<String> = Vec::new();
    let source_note;
    if is_asin {
        source_note = format!("ASIN {} 标题词 + Amazon 搜索联想", input);
        seeds.extend(title_seeds(data_dir, input));
        if seeds.is_empty() {
            return Err(format!("本地未找到 ASIN {} 的标题数据，请先抓取详情或改输关键词", input));
        }
    } else {
        source_note = format!("关键词「{}」+ Amazon 搜索联想", input);
        seeds.push(clean_word(input));
        // 自动补常见修饰词扩展
        for modw in ["for women", "bag", "tote", "with", "and"] {
            seeds.push(format!("{} {}", clean_word(input), modw));
        }
    }

    // 去重种子，限制数量，避免请求过多
    let mut seen_seed = HashSet::new();
    let mut seed_list: Vec<String> = Vec::new();
    for s in seeds {
        if s.len() >= 2 && seen_seed.insert(s.clone()) {
            seed_list.push(s);
        }
        if seed_list.len() >= 10 {
            break;
        }
    }

    // 抓联想词，记录出现次数与最佳名次
    let mut order: Vec<String> = Vec::new();
    let mut rank_map: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut hit_map: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut api_ok = 0usize;
    for seed in &seed_list {
        let list = suggest(client, seed).await;
        if !list.is_empty() {
            api_ok += 1;
        }
        for (i, kw) in list.iter().enumerate() {
            let k = clean_word(kw);
            if k.is_empty() {
                continue;
            }
            if !rank_map.contains_key(&k) {
                order.push(k.clone());
                rank_map.insert(k.clone(), i);
            }
            *hit_map.entry(k).or_insert(0) += 1;
        }
    }

    // 本地标题词补充（ASIN 模式）
    if is_asin {
        for s in title_seeds(data_dir, input) {
            if s.split_whitespace().count() >= 2 && !rank_map.contains_key(&s) {
                order.push(s.clone());
                rank_map.insert(s.clone(), 99);
                hit_map.insert(s, 1);
            }
        }
    }

    let rows: Vec<Value> = order
        .iter()
        .enumerate()
        .map(|(idx, kw)| {
            let best_rank = rank_map.get(kw).copied().unwrap_or(99);
            let hits = hit_map.get(kw).copied().unwrap_or(1);
            json!({
                "keyword": kw,
                "volume_tier": heat_tier(best_rank.min(idx), hits),
                "competition": competition_tier(kw),
                "usage": usage(kw, best_rank),
                "seed_hits": hits,
                "source": if best_rank < 99 { "Amazon 搜索联想" } else { "本地商品标题词" }
            })
        })
        .collect();

    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let tag = if is_asin { input.to_string() } else { clean_word(input).replace(' ', "_") };
    let dir = data_dir.join("keywords");
    let _ = std::fs::create_dir_all(&dir);
    let saved = dir.join(format!("{}_{}.json", tag, today));
    let payload = json!({
        "input": input,
        "is_asin": is_asin,
        "date": today,
        "source_note": source_note,
        "api_calls_ok": api_ok,
        "api_calls_total": seed_list.len(),
        "disclaimer": "搜索量与竞争度均为估算分档（基于 Amazon 搜索联想词序与词长），Amazon 无官方公开搜索量接口，不代表真实搜索量；仅供选品与埋词参考。",
        "count": rows.len(),
        "items": rows
    });
    let _ = std::fs::write(&saved, serde_json::to_string_pretty(&payload).unwrap_or_default());

    Ok(json!({
        "result": payload,
        "saved_path": saved.to_string_lossy()
    }))
}
