//! Backend payload parsers for Worklens reducer state updates.

use serde_json::Value;

use crate::state::{ActivePage, RecentWorkspaceEntry, SearchHit, WorktreeSummary};

pub(crate) fn parse_worktrees(data: &Value) -> Vec<WorktreeSummary> {
    let Some(items) = data.get("worktrees").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let path = item.get("path").and_then(Value::as_str)?.to_owned();
            let branch = item
                .get("branch")
                .and_then(Value::as_str)
                .unwrap_or("detached")
                .to_owned();
            Some(WorktreeSummary {
                path,
                branch,
                is_main: idx == 0,
            })
        })
        .collect()
}

pub(crate) fn parse_search_hits(data: &Value) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    for (key, category, page) in [
        ("projects", "Project", ActivePage::Architecture),
        ("agents", "Agent", ActivePage::Overview),
        ("documents", "Document", ActivePage::Overview),
        ("notes", "Note", ActivePage::Overview),
        ("logs", "Log", ActivePage::Processes),
    ] {
        let Some(arr) = data.get(key).and_then(Value::as_array) else {
            continue;
        };
        for item in arr {
            let label = item
                .get("name")
                .or_else(|| item.get("objective"))
                .or_else(|| item.get("path"))
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("(item)")
                .to_owned();
            let detail = item
                .get("path")
                .or_else(|| item.get("kind"))
                .or_else(|| item.get("tool"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let reveal_path = (key == "documents")
                .then(|| {
                    item.get("path")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned)
                })
                .flatten();
            hits.push(SearchHit {
                category: category.to_owned(),
                label,
                detail,
                target_page: page,
                reveal_path,
            });
        }
    }
    hits
}

pub(crate) fn parse_recent_workspaces(data: &Value) -> Vec<RecentWorkspaceEntry> {
    let items = data
        .get("repositories")
        .or_else(|| data.get("items"))
        .and_then(Value::as_array)
        .or_else(|| data.as_array());
    let Some(list) = items else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|item| {
            let path = item.get("path").and_then(Value::as_str)?.to_owned();
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Workspace")
                .to_owned();
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or(&path)
                .to_owned();
            let trusted = item
                .get("trusted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let last_opened = item
                .get("lastOpened")
                .or_else(|| item.get("last_opened"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            Some(RecentWorkspaceEntry {
                id,
                name,
                path,
                trusted,
                last_opened,
            })
        })
        .collect()
}
