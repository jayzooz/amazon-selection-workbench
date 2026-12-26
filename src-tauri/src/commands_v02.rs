//! v0.2 commands: subcategory tree + on-demand fetch + AI analysis pack.
use crate::model::CategoryView;
use crate::v02::SubNode;
use crate::state::AppState;
use crate::v02;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_subtree(
    state: State<'_, Arc<AppState>>,
    root: String,
    parent: String,
) -> Result<Vec<SubNode>, String> {
    Ok(v02::load_subtree(&state.data_dir(), &root, &parent)
        .map(|t| t.nodes)
        .unwrap_or_default())
}

#[tauri::command]
pub async fn fetch_subtree(
    state: State<'_, Arc<AppState>>,
    root: String,
    parent: String,
    level: Option<u8>,
) -> Result<Vec<SubNode>, String> {
    let st = state.inner().clone();
    let ddir = st.data_dir();
    if let Some(tree) = v02::load_subtree(&ddir, &root, &parent) {
        if !tree.nodes.is_empty() {
            return Ok(tree.nodes);
        }
    }
    let lv = level.unwrap_or(1);
    let tree = v02::fetch_subtree(&st.http(), &root, &parent, lv).await?;
    // merge cached status/counts
    let mut nodes = tree.nodes;
    for n in &mut nodes {
        if let Some(view) = v02::load_subnode_view(&ddir, &n.node) {
            n.best_count = view.bestsellers.len() as u32;
            n.new_count = view.new_releases.len() as u32;
            n.status = if n.best_count > 0 || n.new_count > 0 {
                "ok".into()
            } else {
                "empty".into()
            };
            n.fetched_at = Some(view.date.clone());
        }
    }
    v02::save_subtree(&ddir, &v02::SubTree {
        root: root.clone(),
        parent: parent.clone(),
        nodes: nodes.clone(),
    });
    Ok(nodes)
}

#[tauri::command]
pub fn get_subnode_data(
    state: State<'_, Arc<AppState>>,
    node: String,
) -> Result<Option<CategoryView>, String> {
    Ok(v02::load_subnode_view(&state.data_dir(), &node))
}

#[tauri::command]
pub async fn fetch_subnode(
    state: State<'_, Arc<AppState>>,
    root: String,
    node: String,
    name: String,
) -> Result<CategoryView, String> {
    let st = state.inner().clone();
    let ddir = st.data_dir();
    let cached = v02::load_subnode_view(&ddir, &node);
    if let Some(v) = cached {
        let fresh: String = v.date.chars().take(10).collect();
        if fresh == chrono::Local::now().format("%Y-%m-%d").to_string() {
            return Ok(v);
        }
    }
    let view = v02::fetch_subnode(&st.http(), &root, &node, &name).await?;
    v02::save_subnode_view(&ddir, &node, &view);
    st.log_line(
        "app.log",
        &format!(
            "subnode fetched: {} ({}) best={} new={}",
            node, name, view.bestsellers.len(), view.new_releases.len()
        ),
    );
    Ok(view)
}

#[tauri::command]
pub fn export_ai_pack(
    state: State<'_, Arc<AppState>>,
    asin: String,
) -> Result<v02::AiPackResult, String> {
    let r = v02::export_ai_pack(&state.data_dir(), &asin)?;
    state.log_line("app.log", &format!("ai pack exported: {}", r.dir));
    Ok(r)
}

#[tauri::command]
pub fn get_ai_result(
    state: State<'_, Arc<AppState>>,
    asin: String,
) -> Result<Option<serde_json::Value>, String> {
    Ok(v02::get_ai_result(&state.data_dir(), &asin))
}

#[tauri::command]
pub fn import_reviews(
    state: State<'_, Arc<AppState>>,
    asin: String,
    path: String,
) -> Result<usize, String> {
    let n = v02::import_reviews(&state.data_dir(), &asin, &path)?;
    state.log_line("app.log", &format!("reviews imported: {} ({} rows)", asin, n));
    Ok(n)
}

#[tauri::command]
pub fn pick_reviews_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter("评论表格 (xlsx/xls/csv)", &["xlsx", "xls", "csv"])
        .blocking_pick_file();
    Ok(picked.map(|p| p.to_string()))
}

#[tauri::command]
pub fn c2_env_check() -> serde_json::Value {
    let (ready, hint) = crate::c2::env_check();
    serde_json::json!({ "ready": ready, "hint": hint })
}

#[tauri::command]
pub fn fetch_c2_reviews(
    state: State<'_, Arc<AppState>>,
    asin: String,
) -> Result<serde_json::Value, String> {
    let ddir = state.data_dir();
    let (count, line) = crate::c2::fetch_reviews(&asin, &ddir)?;
    state.log_line("app.log", &format!("c2 reviews fetched: {} ({})", asin, line));
    Ok(serde_json::json!({
        "asin": asin,
        "count": count,
        "source": "c2",
        "message": line
    }))
}

#[tauri::command]
pub fn get_reviews(
    state: State<'_, Arc<AppState>>,
    asin: String,
) -> Option<serde_json::Value> {
    crate::c2::load_reviews(&state.data_dir(), &asin)
}

#[tauri::command]
pub async fn keyword_research(
    state: State<'_, Arc<AppState>>,
    input: String,
) -> Result<serde_json::Value, String> {
    let st = state.inner().clone();
    let ddir = st.data_dir();
    let res = crate::keyword::research(&st.http(), &ddir, &input).await?;
    state.log_line("app.log", &format!("keyword research: {} -> {} rows", input, res["result"]["count"]));
    Ok(res)
}

#[tauri::command]
pub fn get_review_charts(
    state: State<'_, Arc<AppState>>,
    asin: String,
) -> serde_json::Value {
    crate::review_charts::build(&state.data_dir(), &asin)
}
