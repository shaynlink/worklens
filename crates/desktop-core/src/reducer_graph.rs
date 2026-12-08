//! Architecture graph state transitions, 30s metadata cache, diff stats, and DAG layout scheduling.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use worklens_core::{ComponentMetadata, DiffResult, Graph, Operation};

use crate::dag_layout::{DagInputEdge, DagInputNode, DagLayout};
use crate::effects::DesktopEffect;
use crate::events::DesktopEvent;
use crate::graph_model::{ComponentCategory, ComponentGraph};
use crate::reducer_settings::queue_op;
use crate::state::{CachedMetadata, DesktopState, DiffSummary};

const METADATA_TTL_SECS: u64 = 30;

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn compute_diff_stats(text: &str) -> (usize, usize) {
    let mut additions = 0_usize;
    let mut deletions = 0_usize;
    for line in text.lines() {
        if line.starts_with("diff ")
            || line.starts_with("index ")
            || line.starts_with("--- ")
            || line.starts_with("+++ ")
            || line.starts_with('\\')
            || line.starts_with("new file ")
            || line.starts_with("deleted file ")
            || line.starts_with("rename ")
            || line.starts_with("similarity ")
            || line.starts_with("@@ ")
        {
            continue;
        }
        if line.starts_with('+') {
            additions += 1;
        } else if line.starts_with('-') {
            deletions += 1;
        }
    }
    (additions, deletions)
}

pub(crate) fn compute_change_counts(changes: &[Value]) -> (usize, usize, usize) {
    let mut staged = 0_usize;
    let mut unstaged = 0_usize;
    let mut conflicted = 0_usize;
    for change in changes {
        let idx = change
            .get("indexStatus")
            .and_then(Value::as_str)
            .unwrap_or(" ");
        let wt = change
            .get("worktreeStatus")
            .and_then(Value::as_str)
            .unwrap_or(" ");
        let pair = format!("{idx}{wt}");
        if matches!(
            pair.as_str(),
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU"
        ) {
            conflicted += 1;
        } else {
            if idx != " " && idx != "?" {
                staged += 1;
            }
            if wt != " " {
                unstaged += 1;
            }
        }
    }
    (staged, unstaged, conflicted)
}

pub(crate) fn rebuild_filtered_and_schedule_layout(state: &mut DesktopState) -> Vec<DesktopEffect> {
    let Some(cg) = &state.component_graph else {
        state.filtered_graph = Default::default();
        state.dag_layout = DagLayout::default();
        return vec![];
    };
    state.filtered_graph = cg.apply_filter(&state.graph_filter);
    state.dag_revision = state.dag_revision.saturating_add(1);
    let ext_ids: BTreeSet<&str> = state
        .filtered_graph
        .nodes
        .iter()
        .filter(|n| n.external)
        .map(|n| n.id.as_str())
        .collect();
    let nodes = state
        .filtered_graph
        .nodes
        .iter()
        .map(DagInputNode::from_component)
        .collect();
    let edges = state
        .filtered_graph
        .edges
        .iter()
        .map(|e| DagInputEdge::from_edge(e, ext_ids.contains(e.target.as_str())))
        .collect();
    vec![DesktopEffect::ComputeDagLayout {
        revision: state.dag_revision,
        nodes,
        edges,
    }]
}

pub(crate) fn reduce_graph_event(
    state: &mut DesktopState,
    event: &DesktopEvent,
) -> Option<Vec<DesktopEffect>> {
    match event {
        DesktopEvent::SetArchitectureViewMode(mode) => {
            state.graph_view_mode = *mode;
            Some(vec![])
        }
        DesktopEvent::SetGraphScope(scope) => {
            state.graph_filter.scope = *scope;
            Some(rebuild_filtered_and_schedule_layout(state))
        }
        DesktopEvent::SetGraphEcosystem(eco) => {
            state.graph_filter.ecosystem = eco.clone();
            Some(rebuild_filtered_and_schedule_layout(state))
        }
        DesktopEvent::SetGraphFilterQuery(query) => {
            state.graph_filter.query = query.clone();
            Some(rebuild_filtered_and_schedule_layout(state))
        }
        DesktopEvent::ToggleGraphVendors => {
            state.graph_filter.include_vendors = !state.graph_filter.include_vendors;
            Some(rebuild_filtered_and_schedule_layout(state))
        }
        DesktopEvent::ToggleGraphCategory(cat) => {
            if !state.graph_filter.hidden_categories.remove(cat) {
                state.graph_filter.hidden_categories.insert(*cat);
            }
            Some(rebuild_filtered_and_schedule_layout(state))
        }
        DesktopEvent::RefreshGraph => {
            let Some(repo) = state.repository.clone() else {
                return Some(vec![]);
            };
            Some(vec![queue_op(
                state,
                Operation::Graph,
                Some(repo),
                json!({ "refresh": true }),
            )])
        }
        DesktopEvent::SelectComponent(id) => {
            state.selected_component_id = id.clone();
            state.component_tasks_payload = None;
            let Some(comp_id) = id.as_deref() else {
                state.selected_metadata = None;
                return Some(vec![]);
            };
            Some(fetch_component_details(state, comp_id, false))
        }
        DesktopEvent::ToggleNxAffected(enabled) => {
            state.nx_check_affected = *enabled;
            if let Some(comp_id) = state.selected_component_id.clone() {
                return Some(fetch_component_details(state, &comp_id, true));
            }
            Some(vec![])
        }
        DesktopEvent::SetNxRange { base, head } => {
            state.nx_base = base.clone();
            state.nx_head = head.clone();
            if state.nx_check_affected
                && let Some(comp_id) = state.selected_component_id.clone()
            {
                return Some(fetch_component_details(state, &comp_id, true));
            }
            Some(vec![])
        }
        DesktopEvent::RefreshComponentMetadata => {
            if let Some(comp_id) = state.selected_component_id.clone() {
                return Some(fetch_component_details(state, &comp_id, true));
            }
            Some(vec![])
        }
        DesktopEvent::LoadComponentTasks => {
            let Some(repo) = state.repository.clone() else {
                return Some(vec![]);
            };
            let Some(comp_id) = state.selected_component_id.clone() else {
                return Some(vec![]);
            };
            let (project_name, target_name) = state
                .component_graph
                .as_ref()
                .and_then(|cg| cg.nodes.iter().find(|n| n.id == comp_id))
                .map_or_else(
                    || (comp_id, "build".to_owned()),
                    |n| {
                        let target = n
                            .targets
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "build".to_owned());
                        (n.name.clone(), target)
                    },
                );
            Some(vec![queue_op(
                state,
                Operation::Tasks,
                Some(repo),
                json!({ "project": project_name, "target": target_name }),
            )])
        }
        DesktopEvent::DagLayoutReady { revision, layout } => {
            if *revision == state.dag_revision {
                state.dag_layout = layout.clone();
            }
            Some(vec![])
        }
        _ => None,
    }
}

fn fetch_component_details(
    state: &mut DesktopState,
    comp_id: &str,
    force_refresh: bool,
) -> Vec<DesktopEffect> {
    let Some(repo) = state.repository.clone() else {
        return vec![];
    };
    let member_ids: Vec<String> = state
        .component_graph
        .as_ref()
        .and_then(|cg| cg.nodes.iter().find(|n| n.id == comp_id))
        .map_or_else(
            || vec![comp_id.to_owned()],
            |n| {
                let mut ids: Vec<String> = n.members.iter().map(|m| m.id.clone()).collect();
                ids.sort();
                ids
            },
        );
    let cache_key = format!(
        "{}:{}:{}:{}",
        comp_id,
        state.nx_check_affected && state.trusted,
        state.nx_base,
        state.nx_head
    );
    let now = epoch_secs();
    if !force_refresh
        && let Some(cached) = state.component_metadata_cache.get(&cache_key)
        && now.saturating_sub(cached.collected_epoch_secs) <= METADATA_TTL_SECS
    {
        state.selected_metadata = Some(cached.data.clone());
        return vec![];
    }

    vec![queue_op(
        state,
        Operation::ComponentMetadata,
        Some(repo),
        json!({
            "memberIds": member_ids,
            "checkAffected": state.nx_check_affected && state.trusted,
            "base": state.nx_base,
            "head": state.nx_head,
        }),
    )]
}

pub(crate) fn apply_graph_backend(
    state: &mut DesktopState,
    operation: &Operation,
    data: &Value,
) -> Option<Vec<DesktopEffect>> {
    match operation {
        Operation::Graph => {
            if let Ok(graph) = serde_json::from_value::<Graph>(data.clone()) {
                state.component_graph = Some(ComponentGraph::from_graph(&graph));
                state.raw_graph = Some(graph);
                return Some(rebuild_filtered_and_schedule_layout(state));
            }
            Some(vec![])
        }
        Operation::Diff => {
            if let Ok(diff) = serde_json::from_value::<DiffResult>(data.clone()) {
                let (additions, deletions) = compute_diff_stats(&diff.text);
                state.diff_summary = DiffSummary {
                    additions,
                    deletions,
                    ..state.diff_summary
                };
            }
            Some(vec![])
        }
        Operation::Validations => {
            state.validations_payload = Some(data.clone());
            Some(vec![])
        }
        Operation::ComponentMetadata => {
            if let Ok(meta) = serde_json::from_value::<ComponentMetadata>(data.clone()) {
                if let Some(comp_id) = state.selected_component_id.clone() {
                    let key = format!(
                        "{}:{}:{}:{}",
                        comp_id,
                        state.nx_check_affected && state.trusted,
                        state.nx_base,
                        state.nx_head
                    );
                    state.component_metadata_cache.insert(
                        key,
                        CachedMetadata {
                            collected_epoch_secs: epoch_secs(),
                            data: meta.clone(),
                        },
                    );
                }
                state.selected_metadata = Some(meta);
            }
            Some(vec![])
        }
        Operation::Tasks => {
            state.component_tasks_payload = Some(data.clone());
            Some(vec![])
        }
        _ => None,
    }
}

pub fn available_ecosystems(state: &DesktopState) -> Vec<String> {
    let mut set = BTreeSet::new();
    if let Some(cg) = &state.component_graph {
        for n in &cg.nodes {
            for e in n.ecosystems() {
                set.insert(e);
            }
        }
    }
    set.into_iter().collect()
}

pub fn category_counts(state: &DesktopState) -> Vec<(ComponentCategory, usize)> {
    ComponentCategory::ALL
        .into_iter()
        .map(|cat| {
            let count = state
                .filtered_graph
                .nodes
                .iter()
                .filter(|n| n.category == cat)
                .count();
            (cat, count)
        })
        .collect()
}
