//! Minimal Markdown -> HTML renderer for the daily report.
//! Supports: #/##/### headings, "- " bullets, "1. " items, "> " quote, pipe tables.

pub fn md_to_html(md: &str, title: &str) -> String {
    let mut out = String::new();
    out.push_str("<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>");
    out.push_str(&title.replace('&', "&amp;").replace('<', "&lt;"));
    out.push_str("</title><style>");
    out.push_str("body{margin:0;background:#f5f7fb;color:#1e293b;font-family:'Microsoft YaHei','PingFang SC',system-ui,sans-serif;line-height:1.6}");
    out.push_str(".wrap{max-width:1080px;margin:0 auto;padding:32px 28px 60px;background:#fff;min-height:100vh}");
    out.push_str("h1{font-size:24px;margin:0 0 16px;color:#0f172a}");
    out.push_str("h2{font-size:18px;margin:28px 0 10px;padding-left:10px;border-left:4px solid #4f46e5}");
    out.push_str("h3{font-size:15px;margin:18px 0 8px;color:#334155}");
    out.push_str("table{border-collapse:collapse;width:100%;margin:10px 0 18px;font-size:13px}");
    out.push_str("th,td{border:1px solid #e2e8f0;padding:6px 8px;text-align:left;vertical-align:top}");
    out.push_str("th{background:#eef2ff;color:#1e1b4b;font-weight:600}");
    out.push_str("tr:nth-child(even) td{background:#fafbff}");
    out.push_str("ul{margin:6px 0 10px;padding-left:22px}li{margin:3px 0;font-size:14px}");
    out.push_str("blockquote{margin:8px 0;padding:8px 12px;background:#f8fafc;border-left:3px solid #94a3b8;color:#475569;font-size:13px}");
    out.push_str("p{font-size:14px;margin:6px 0}");
    out.push_str("</style></head><body><div class=\"wrap\">");

    let mut in_table = false;
    let mut table_first = true;
    let mut in_list = false;
    for raw in md.lines() {
        let line = raw.trim_end();
        let t = line.trim_start();
        if t.starts_with('|') {
            if in_list {
                out.push_str("</ul>");
                in_list = false;
            }
            if !in_table {
                out.push_str("<table>");
                in_table = true;
                table_first = true;
            }
            let cells: Vec<String> = t
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect();
            if cells.iter().all(|c| {
                !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')
            }) {
                continue;
            }
            if table_first {
                out.push_str("<tr>");
                for c in &cells {
                    out.push_str(&format!("<th>{}</th>", c));
                }
                out.push_str("</tr>");
                table_first = false;
            } else {
                out.push_str("<tr>");
                for c in &cells {
                    out.push_str(&format!("<td>{}</td>", c));
                }
                out.push_str("</tr>");
            }
            continue;
        }
        if in_table {
            out.push_str("</table>");
            in_table = false;
        }
        if t.is_empty() {
            if in_list {
                out.push_str("</ul>");
                in_list = false;
            }
            continue;
        }
        if let Some(h) = t.strip_prefix("### ") {
            if in_list {
                out.push_str("</ul>");
                in_list = false;
            }
            out.push_str(&format!("<h3>{}</h3>", h));
        } else if let Some(h) = t.strip_prefix("## ") {
            out.push_str(&format!("<h2>{}</h2>", h));
        } else if let Some(h) = t.strip_prefix("# ") {
            out.push_str(&format!("<h1>{}</h1>", h));
        } else if let Some(q) = t.strip_prefix("> ") {
            out.push_str(&format!("<blockquote>{}</blockquote>", q));
        } else if let Some(b) = t.strip_prefix("- ") {
            if !in_list {
                out.push_str("<ul>");
                in_list = true;
            }
            out.push_str(&format!("<li>{}</li>", b));
        } else if t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && t.contains(". ") {
            if !in_list {
                out.push_str("<ul>");
                in_list = true;
            }
            out.push_str(&format!("<li>{}</li>", t));
        } else {
            if in_list {
                out.push_str("</ul>");
                in_list = false;
            }
            out.push_str(&format!("<p>{}</p>", t));
        }
    }
    if in_table {
        out.push_str("</table>");
    }
    if in_list {
        out.push_str("</ul>");
    }
    out.push_str("</div></body></html>");
    out
}
