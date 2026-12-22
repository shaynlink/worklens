//! Deterministic reducer translating [`DesktopEvent`]s into state mutations and effects.

use ferro_sdk::{Lifecycle, WindowDescriptor, WindowLifecycle, WindowStyle};
use serde_json::{Value, json};
use worklens_core::{FolderSizeReport, Operation};

use crate::effects::DesktopEffect;
use crate::events::DesktopEvent;
use crate::reducer_git::{apply_git_backend, reduce_git_event};
use crate::reducer_graph::{apply_graph_backend, compute_change_counts, reduce_graph_event};
use crate::reducer_ops::{apply_ops_backend, load_ops_page_effects, reduce_ops_event};
use crate::reducer_parse::{parse_recent_workspaces, parse_search_hits, parse_worktrees};
use crate::reducer_settings::{
    apply_settings_backend, queue_op, reduce_settings_event, refresh_section_effects,
};
use crate::state::{ActivePage, DesktopState, DialogKind, DiffSummary, OpenWindowRecord};

/// Applies `event` to `state` and returns ordered side effects for the platform host.
pub fn reduce(state: &mut DesktopState, event: DesktopEvent) -> Vec<DesktopEffect> {
    if let Some(effects) = reduce_graph_event(state, &event) {
        return effects;
    }
    if let DesktopEvent::Git(git_event) = event {
        return reduce_git_event(state, git_event);
    }
    if let DesktopEvent::Ops(ops_event) = event {
        return reduce_ops_event(state, ops_event);
    }
    if let Some(effects) = reduce_settings_event(state, event.clone()) {
        return effects;
    }

    match event {
        DesktopEvent::Lifecycle(Lifecycle::Launched) => handle_launch(state),
        DesktopEvent::WindowLifecycle(win_event) => handle_window_lifecycle(state, win_event),
        DesktopEvent::SystemAppearanceDetected(is_dark) => {
            state.system_is_dark = is_dark;
            vec![]
        }
        DesktopEvent::Navigate(page) => {
            if matches!(page, ActivePage::Welcome | ActivePage::Settings)
                || state.repository.is_some()
            {
                state.active_page = page;
            }
            if matches!(page, ActivePage::Settings) {
                return refresh_section_effects(state, state.settings_section);
            }
            if matches!(page, ActivePage::Git)
                && let Some(repo) = state.repository.clone()
            {
                let target = state.selected_worktree.clone().unwrap_or(repo);
                return crate::reducer_git::load_tab_effects(state, &target, state.git.active_tab);
            }
            if matches!(
                page,
                ActivePage::Cloud
                    | ActivePage::Processes
                    | ActivePage::Engines
                    | ActivePage::Workspaces
            ) {
                return load_ops_page_effects(state, page);
            }
            vec![]
        }
        DesktopEvent::ToggleSidebar => {
            state.sidebar_collapsed = !state.sidebar_collapsed;
            vec![]
        }
        DesktopEvent::SetDialog(dialog) => {
            state.active_dialog = dialog;
            if matches!(dialog, DialogKind::ProjectSwitcher) {
                state.switcher_filter.clear();
            }
            if matches!(dialog, DialogKind::FolderSizes) && state.folder_sizes_report.is_none() {
                return load_folder_sizes_effects(state);
            }
            vec![]
        }
        DesktopEvent::UpdatePathDraft(draft) => {
            state.path_input_draft = draft;
            vec![]
        }
        DesktopEvent::UpdateSwitcherFilter(filter) => {
            state.switcher_filter = filter;
            vec![]
        }
        DesktopEvent::RequestOpenFolderPicker => vec![DesktopEffect::PickWorkspaceFolder],
        DesktopEvent::FolderPicked(Some(path)) | DesktopEvent::OpenWorkspace(path) => {
            open_workspace_effects(state, path)
        }
        DesktopEvent::CloseWorkspace => {
            state.repository = None;
            state.repository_name = None;
            state.worktrees.clear();
            state.selected_worktree = None;
            state.current_branch = None;
            state.open_payload = None;
            state.status_payload = None;
            state.raw_graph = None;
            state.component_graph = None;
            state.filtered_graph = Default::default();
            state.dag_layout = Default::default();
            state.diff_summary = DiffSummary::default();
            state.git = Default::default();
            state.validations_payload = None;
            state.folder_sizes_report = None;
            state.selected_component_id = None;
            state.selected_metadata = None;
            state.active_page = ActivePage::Welcome;
            state.active_dialog = DialogKind::None;
            vec![DesktopEffect::UnwatchRepository]
        }
        DesktopEvent::SelectWorktree(worktree) => {
            let repo_to_open = worktree.clone();
            state.selected_worktree = worktree;
            repo_to_open
                .map(|wt| vec![queue_op(state, Operation::Status, Some(wt), json!({}))])
                .unwrap_or_default()
        }
        DesktopEvent::SetWorkspaceTrust(trusted) => {
            let Some(repo) = state.repository.clone() else {
                return vec![];
            };
            vec![
                queue_op(
                    state,
                    Operation::Trust,
                    Some(repo.clone()),
                    json!({ "trusted": trusted }),
                ),
                queue_op(
                    state,
                    Operation::Graph,
                    Some(repo),
                    json!({ "refresh": true }),
                ),
                queue_op(state, Operation::Recent, None, json!({})),
            ]
        }
        DesktopEvent::UpdateSearchQuery(query) => {
            state.search_query = query.clone();
            if query.trim().is_empty() {
                state.search_hits.clear();
                state.search_scope.clear();
                return vec![];
            }
            state
                .repository
                .clone()
                .map(|repo| {
                    vec![queue_op(
                        state,
                        Operation::Search,
                        Some(repo),
                        json!({ "query": query }),
                    )]
                })
                .unwrap_or_default()
        }
        DesktopEvent::RefreshWorkspace => refresh_workspace_effects(state),
        DesktopEvent::RunDoctor => vec![queue_op(
            state,
            Operation::Doctor,
            state.repository.clone(),
            json!({}),
        )],
        DesktopEvent::LoadFolderSizes => load_folder_sizes_effects(state),
        DesktopEvent::SetFolderSizesTab(tab) => {
            state.folder_sizes_tab = tab;
            vec![]
        }
        DesktopEvent::ToggleFolderSizesHidden => {
            state.folder_sizes_include_hidden = !state.folder_sizes_include_hidden;
            load_folder_sizes_effects(state)
        }
        DesktopEvent::OpenDetachedWindow {
            id,
            title,
            width,
            height,
            always_on_top,
        } => {
            let descriptor = WindowDescriptor::new(id.clone(), title.clone())
                .size(width, height)
                .min_size(320.0, 200.0)
                .always_on_top(always_on_top)
                .style(WindowStyle::Overlay {
                    traffic_light_offset: Some((18.0, 20.0)),
                });
            state.windows.insert(
                id.clone(),
                OpenWindowRecord {
                    id,
                    title,
                    always_on_top,
                    focused: true,
                },
            );
            vec![DesktopEffect::OpenWindow(descriptor)]
        }
        DesktopEvent::CloseDetachedWindow(id) => {
            if !id.is_main() {
                state.windows.remove(&id);
                return vec![DesktopEffect::CloseWindow(id)];
            }
            vec![]
        }
        DesktopEvent::FocusWindow(id) => vec![DesktopEffect::FocusWindow(id)],
        DesktopEvent::SetWindowAlwaysOnTop { id, always_on_top } => {
            if let Some(record) = state.windows.get_mut(&id) {
                record.always_on_top = always_on_top;
            }
            vec![DesktopEffect::SetWindowAlwaysOnTop { id, always_on_top }]
        }
        DesktopEvent::WindowManager(wm_event) => {
            crate::window_manager::reduce_window_manager(state, wm_event)
        }
        DesktopEvent::ToggleTerminalDrawer => {
            state.terminal_drawer_open = !state.terminal_drawer_open;
            vec![]
        }
        DesktopEvent::ToggleDockDrawer => {
            state.dock_drawer_open = !state.dock_drawer_open;
            vec![]
        }
        DesktopEvent::TerminalWakeup => vec![],
        DesktopEvent::OpenExternalUrl(url) => vec![DesktopEffect::OpenExternalUrl(url)],
        DesktopEvent::OpenSourcePath { path, in_editor } => state
            .repository
            .clone()
            .map(|repository| {
                vec![DesktopEffect::OpenSource {
                    repository,
                    path,
                    in_editor,
                }]
            })
            .unwrap_or_default(),
        DesktopEvent::CopyToClipboard(text) => vec![DesktopEffect::CopyClipboard(text)],
        DesktopEvent::DismissBanner => {
            state.banner_error = None;
            state.banner_info = None;
            vec![]
        }
        DesktopEvent::FilesChanged(events) => {
            if !events.is_empty() {
                state.watcher_revision = state.watcher_revision.saturating_add(1);
                return refresh_workspace_effects(state);
            }
            vec![]
        }
        DesktopEvent::BackendCompleted {
            operation, result, ..
        } => handle_backend_result(state, operation, result),
        _ => vec![],
    }
}

fn load_folder_sizes_effects(state: &mut DesktopState) -> Vec<DesktopEffect> {
    state
        .repository
        .clone()
        .map(|repo| {
            vec![queue_op(
                state,
                Operation::FolderSizes,
                Some(repo),
                json!({ "includeHidden": state.folder_sizes_include_hidden }),
            )]
        })
        .unwrap_or_default()
}

fn handle_launch(state: &mut DesktopState) -> Vec<DesktopEffect> {
    vec![
        queue_op(state, Operation::Recent, None, json!({})),
        queue_op(
            state,
            Operation::PreferencesGet,
            None,
            json!({ "key": "appearance" }),
        ),
        queue_op(
            state,
            Operation::PreferencesGet,
            None,
            json!({ "key": crate::window_manager::FROZEN_WINDOWS_PREF_KEY }),
        ),
        queue_op(state, Operation::MultiRepoList, None, json!({})),
    ]
}

fn handle_window_lifecycle(state: &mut DesktopState, event: WindowLifecycle) -> Vec<DesktopEffect> {
    match event {
        WindowLifecycle::Focused(id) => {
            for (win_id, record) in &mut state.windows {
                record.focused = win_id == &id;
            }
        }
        WindowLifecycle::Closed(id) if !id.is_main() => {
            state.windows.remove(&id);
            if let Some(entry) = state.window_manager.entries.get_mut(id.as_str())
                && matches!(
                    entry.state,
                    crate::window_manager::WindowLifecycleState::Visible
                )
            {
                entry.state = crate::window_manager::WindowLifecycleState::Hidden;
                entry.dock_mode = crate::window_manager::WindowDockMode::Docked;
            }
        }
        _ => {}
    }
    vec![]
}

fn open_workspace_effects(state: &mut DesktopState, path: String) -> Vec<DesktopEffect> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return vec![];
    }
    let normalized = trimmed.to_owned();
    let fallback_name = std::path::Path::new(&normalized)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Workspace")
        .to_owned();

    state.repository = Some(normalized.clone());
    state.repository_name = Some(fallback_name);
    state.path_input_draft = normalized.clone();
    state.selected_worktree = None;
    state.folder_sizes_report = None;
    state.selected_component_id = None;
    state.selected_metadata = None;
    state.component_metadata_cache.clear();
    state.active_page = ActivePage::Overview;
    state.active_dialog = DialogKind::None;
    state.banner_error = None;

    vec![
        DesktopEffect::WatchRepository(normalized.clone()),
        queue_op(state, Operation::Open, Some(normalized.clone()), json!({})),
        queue_op(
            state,
            Operation::Status,
            Some(normalized.clone()),
            json!({}),
        ),
        queue_op(state, Operation::Graph, Some(normalized.clone()), json!({})),
        queue_op(state, Operation::Diff, Some(normalized.clone()), json!({})),
        queue_op(state, Operation::Validations, Some(normalized), json!({})),
        queue_op(state, Operation::Recent, None, json!({})),
    ]
}

fn refresh_workspace_effects(state: &mut DesktopState) -> Vec<DesktopEffect> {
    let Some(repo) = state.repository.clone() else {
        return vec![queue_op(state, Operation::Recent, None, json!({}))];
    };
    let target = state
        .selected_worktree
        .clone()
        .unwrap_or_else(|| repo.clone());
    vec![
        queue_op(state, Operation::Status, Some(target.clone()), json!({})),
        queue_op(state, Operation::Diff, Some(target), json!({})),
        queue_op(state, Operation::Graph, Some(repo), json!({})),
    ]
}

fn handle_backend_result(
    state: &mut DesktopState,
    operation: Operation,
    result: Result<Value, String>,
) -> Vec<DesktopEffect> {
    state.in_flight_ops.remove(&format!("{operation:?}"));
    let data = match result {
        Ok(value) => value,
        Err(message) => {
            state.banner_error = Some(message);
            return vec![];
        }
    };
    if apply_git_backend(state, &operation, &data) {
        return vec![];
    }
    if apply_ops_backend(state, &operation, &data) {
        return vec![];
    }
    if let Some(effects) = apply_graph_backend(state, &operation, &data) {
        return effects;
    }
    if let Some(effects) = apply_settings_backend(state, &operation, &data) {
        return effects;
    }
    match operation {
        Operation::Recent => state.recent_workspaces = parse_recent_workspaces(&data),
        Operation::Open => {
            if let Some(name) = data.get("name").and_then(Value::as_str) {
                state.repository_name = Some(name.to_owned());
            }
            if let Some(trusted) = data.get("trusted").and_then(Value::as_bool) {
                state.trusted = trusted;
            }
            state.open_payload = Some(data);
        }
        Operation::Status => {
            state.current_branch = data
                .get("branch")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            state.worktrees = parse_worktrees(&data);
            if let Some(changes) = data.get("changes").and_then(Value::as_array) {
                let (staged, unstaged, conflicted) = compute_change_counts(changes);
                state.diff_summary.staged = staged;
                state.diff_summary.unstaged = unstaged;
                state.diff_summary.conflicted = conflicted;
            }
            state.status_payload = Some(data);
        }
        Operation::Trust => {
            if let Some(trusted) = data.get("trusted").and_then(Value::as_bool)
                && data.get("path").and_then(Value::as_str) == state.repository.as_deref()
            {
                state.trusted = trusted;
            }
        }
        Operation::FolderSizes => {
            if let Ok(report) = serde_json::from_value::<FolderSizeReport>(data) {
                state.folder_sizes_report = Some(report);
            }
        }
        Operation::Search => {
            state.search_scope = data
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            state.search_hits = parse_search_hits(&data);
        }
        Operation::MultiRepoList => {
            state.multi_repo_groups = data
                .get("groups")
                .and_then(Value::as_array)
                .cloned()
                .or_else(|| data.as_array().cloned())
                .unwrap_or_default();
        }
        _ => {}
    }
    vec![]
}
