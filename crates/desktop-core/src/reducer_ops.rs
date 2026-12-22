//! Reducers and backend decoders for Cloud, Process Manager, Engines, Plugins, and Multi-Repo Workspaces.

use serde_json::{Value, json};
use worklens_core::{
    AutoKillEvent, AutoKillPolicy, BatchReport, CloudScanResult, DiscoveredCommand,
    EngineRealtimeStatus, EnvironmentProfile, MachineResources, MultiRepoStatus,
    MultiRepoWorkspace, Operation, ProcessInfo, ProcessJournalEntry, ScalewayLiveReport,
};

use crate::effects::DesktopEffect;
use crate::ops_state::OpsEvent;
use crate::reducer_settings::queue_op;
use crate::state::{ActivePage, DesktopState};

pub(crate) fn load_ops_page_effects(
    state: &mut DesktopState,
    page: ActivePage,
) -> Vec<DesktopEffect> {
    let repo = state
        .selected_worktree
        .clone()
        .or_else(|| state.repository.clone());
    match page {
        ActivePage::Cloud => {
            let Some(repo) = repo else {
                return vec![];
            };
            vec![
                queue_op(
                    state,
                    Operation::CloudScan,
                    Some(repo),
                    json!({ "refresh": false }),
                ),
                queue_op(state, Operation::ScalewayAuthStatus, None, json!({})),
            ]
        }
        ActivePage::Processes => {
            let Some(repo) = repo else {
                return vec![];
            };
            let mut fx = vec![
                queue_op(state, Operation::MachineResourcesGet, None, json!({})),
                queue_op(state, Operation::ProcessList, Some(repo.clone()), json!({})),
                queue_op(
                    state,
                    Operation::DiscoveredCommandsList,
                    Some(repo),
                    json!({}),
                ),
                queue_op(state, Operation::AutoKillPolicyGet, None, json!({})),
                queue_op(state, Operation::AutoKillEventsList, None, json!({})),
                queue_op(state, Operation::EnvironmentProfilesList, None, json!({})),
            ];
            if let Some(pid) = state.ops.selected_process_id.clone() {
                fx.push(queue_op(
                    state,
                    Operation::ProcessLogs,
                    None,
                    json!({ "id": pid, "limit": 200 }),
                ));
            }
            fx
        }
        ActivePage::Engines => vec![
            queue_op(state, Operation::EngineRealtimeList, repo, json!({})),
            queue_op(state, Operation::PluginList, None, json!({})),
        ],
        ActivePage::Workspaces => {
            let mut fx = vec![
                queue_op(state, Operation::MultiRepoList, None, json!({})),
                queue_op(state, Operation::Recent, None, json!({})),
            ];
            if let Some(wid) = state.ops.selected_workspace_id.clone() {
                fx.push(queue_op(
                    state,
                    Operation::MultiRepoStatus,
                    None,
                    json!({ "id": wid }),
                ));
            }
            fx
        }
        _ => vec![],
    }
}

pub(crate) fn reduce_ops_event(state: &mut DesktopState, event: OpsEvent) -> Vec<DesktopEffect> {
    let repo = state
        .selected_worktree
        .clone()
        .or_else(|| state.repository.clone());
    match event {
        OpsEvent::CloudRefresh(refresh) => repo
            .map(|r| {
                vec![queue_op(
                    state,
                    Operation::CloudScan,
                    Some(r),
                    json!({ "refresh": refresh }),
                )]
            })
            .unwrap_or_default(),
        OpsEvent::CloudSelectTab(tab) => {
            state.ops.cloud_tab = tab;
            vec![]
        }
        OpsEvent::CloudFilterProvider(p) => {
            state.ops.cloud_provider_filter = p;
            vec![]
        }
        OpsEvent::CloudToggleScalewayModal => {
            state.ops.scaleway_modal_open = !state.ops.scaleway_modal_open;
            vec![]
        }
        OpsEvent::CloudSaveScalewayAuth {
            secret_key,
            project_id,
        } => {
            state.ops.scaleway_modal_open = false;
            vec![
                queue_op(
                    state,
                    Operation::ScalewayAuthSet,
                    None,
                    json!({ "secretKey": secret_key, "projectId": project_id }),
                ),
                queue_op(state, Operation::ScalewayAuthStatus, None, json!({})),
                queue_op(
                    state,
                    Operation::ScalewayLiveFetch,
                    None,
                    json!({ "projectId": project_id }),
                ),
            ]
        }
        OpsEvent::CloudLogoutScaleway => vec![
            queue_op(state, Operation::ScalewayAuthLogout, None, json!({})),
            queue_op(state, Operation::ScalewayAuthStatus, None, json!({})),
        ],
        OpsEvent::CloudFetchScalewayLive => vec![queue_op(
            state,
            Operation::ScalewayLiveFetch,
            None,
            json!({}),
        )],

        OpsEvent::ProcessRefresh => load_ops_page_effects(state, ActivePage::Processes),
        OpsEvent::ProcessSelect(id) => {
            state.ops.selected_process_id = id.clone();
            id.map(|pid| {
                vec![queue_op(
                    state,
                    Operation::ProcessLogs,
                    None,
                    json!({ "id": pid, "limit": 200 }),
                )]
            })
            .unwrap_or_default()
        }
        OpsEvent::ProcessStartCommand {
            command,
            args,
            debug_mode,
        } => {
            let Some(r) = repo else {
                return vec![];
            };
            vec![
                queue_op(
                    state,
                    Operation::ProcessStart,
                    Some(r.clone()),
                    json!({ "command": command, "args": args, "cwd": r, "debugMode": debug_mode }),
                ),
                queue_op(state, Operation::ProcessList, Some(r), json!({})),
            ]
        }
        OpsEvent::ProcessControl {
            id,
            action,
            command,
            args,
        } => {
            let op = match action.as_str() {
                "stop" => Operation::ProcessStop,
                "kill" => Operation::ProcessKill,
                "restart" => Operation::ProcessRestart,
                _ => return vec![],
            };
            let params = if matches!(op, Operation::ProcessRestart) {
                json!({ "id": id, "command": command.unwrap_or_default(), "args": args })
            } else {
                json!({ "id": id })
            };
            let mut fx = vec![queue_op(state, op, repo.clone(), params)];
            if let Some(r) = repo {
                fx.push(queue_op(state, Operation::ProcessList, Some(r), json!({})));
            }
            fx
        }
        OpsEvent::ProcessSendInput { id, input } => {
            let pid = if id.is_empty() {
                let Some(sel) = state.ops.selected_process_id.clone() else {
                    return vec![];
                };
                sel
            } else {
                id
            };
            vec![
                queue_op(
                    state,
                    Operation::ProcessSendInput,
                    None,
                    json!({ "id": pid, "input": format!("{input}\n") }),
                ),
                queue_op(
                    state,
                    Operation::ProcessLogs,
                    None,
                    json!({ "id": pid, "limit": 200 }),
                ),
            ]
        }
        OpsEvent::ProcessClearLogs(id) => {
            let pid = if id.is_empty() {
                let Some(sel) = state.ops.selected_process_id.clone() else {
                    return vec![];
                };
                sel
            } else {
                id
            };
            vec![
                queue_op(
                    state,
                    Operation::ProcessClearLogs,
                    None,
                    json!({ "id": pid }),
                ),
                queue_op(
                    state,
                    Operation::ProcessLogs,
                    None,
                    json!({ "id": pid, "limit": 200 }),
                ),
            ]
        }
        OpsEvent::ProcessToggleAutoKillModal => {
            state.ops.autokill_modal_open = !state.ops.autokill_modal_open;
            vec![]
        }
        OpsEvent::ProcessToggleAutoKillEnabled => {
            let mut pol = state.ops.autokill_policy.clone().unwrap_or_default();
            pol.enabled = !pol.enabled;
            state.ops.autokill_policy = Some(pol.clone());
            vec![queue_op(
                state,
                Operation::AutoKillPolicySet,
                None,
                serde_json::to_value(pol).unwrap_or_default(),
            )]
        }
        OpsEvent::ProcessToggleEnvModal => {
            state.ops.env_modal_open = !state.ops.env_modal_open;
            vec![]
        }
        OpsEvent::ProcessOpenDebug(id) => {
            state.ops.selected_process_id = Some(id.clone());
            state.ops.debug_drawer_open = true;
            let port = state
                .ops
                .processes
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.ports.first().copied())
                .unwrap_or(5173);
            state.ops.debug_preview_url = format!("http://localhost:{port}");
            vec![queue_op(
                state,
                Operation::ProcessLogs,
                None,
                json!({ "id": id, "limit": 200 }),
            )]
        }
        OpsEvent::ProcessCloseDebug => {
            state.ops.debug_drawer_open = false;
            vec![]
        }
        OpsEvent::ProcessSetViewport(vp) => {
            state.ops.debug_viewport = vp;
            vec![]
        }
        OpsEvent::ProcessSetPreviewUrl(url) => {
            state.ops.debug_preview_url = url;
            vec![]
        }

        OpsEvent::EnginesRefresh => load_ops_page_effects(state, ActivePage::Engines),
        OpsEvent::EngineSelectCategory(cat) => {
            state.ops.engine_category = cat;
            vec![]
        }
        OpsEvent::EngineFilterQuery(q) => {
            state.ops.engine_search = q;
            vec![]
        }
        OpsEvent::EngineExecuteAction {
            engine_id,
            action,
            instance_id,
        } => {
            let caller_id = if engine_id == "oasys" {
                "worklens"
            } else {
                "client"
            };
            let params = if instance_id.is_empty() {
                json!({})
            } else {
                json!({ "containerId": instance_id, "podId": instance_id })
            };
            vec![
                queue_op(
                    state,
                    Operation::EngineExecute,
                    repo.clone(),
                    json!({ "engineId": engine_id, "action": action, "params": params, "callerId": caller_id }),
                ),
                queue_op(state, Operation::EngineRealtimeList, repo, json!({})),
            ]
        }
        OpsEvent::EngineCloseLogs => {
            state.ops.engine_logs_title = None;
            state.ops.engine_logs_body = None;
            vec![]
        }
        OpsEvent::PluginInstallPath(path) => vec![
            queue_op(
                state,
                Operation::PluginInstall,
                None,
                json!({ "path": path }),
            ),
            queue_op(state, Operation::PluginList, None, json!({})),
            queue_op(state, Operation::EngineRealtimeList, repo, json!({})),
        ],

        OpsEvent::WorkspacesRefresh => load_ops_page_effects(state, ActivePage::Workspaces),
        OpsEvent::WorkspaceSelect(id) => {
            state.ops.selected_workspace_id = Some(id.clone());
            vec![queue_op(
                state,
                Operation::MultiRepoStatus,
                None,
                json!({ "id": id }),
            )]
        }
        OpsEvent::WorkspaceCreateFromRecent => {
            let repos: Vec<Value> = state
                .recent_workspaces
                .iter()
                .map(|r| json!({ "id": r.id, "name": r.name, "path": r.path, "defaultBranch": "main" }))
                .collect();
            let now = chrono::Utc::now().to_rfc3339();
            let ws = json!({
                "id": format!("ws-{}", state.allocate_request_id()),
                "name": "All Recent Repos",
                "description": "Created from Worklens recent workspaces",
                "repos": repos,
                "createdAt": now,
                "updatedAt": now,
            });
            vec![
                queue_op(
                    state,
                    Operation::MultiRepoSave,
                    None,
                    json!({ "workspace": ws }),
                ),
                queue_op(state, Operation::MultiRepoList, None, json!({})),
            ]
        }
        OpsEvent::WorkspaceDelete(id) => vec![
            queue_op(state, Operation::MultiRepoDelete, None, json!({ "id": id })),
            queue_op(state, Operation::MultiRepoList, None, json!({})),
        ],
        OpsEvent::WorkspaceRunBatch(action) => {
            let Some(id) = state
                .ops
                .selected_workspace_id
                .clone()
                .or_else(|| state.ops.multi_workspaces.first().map(|w| w.id.clone()))
            else {
                return vec![];
            };
            vec![
                queue_op(
                    state,
                    Operation::MultiRepoBatch,
                    None,
                    json!({ "id": id, "action": action }),
                ),
                queue_op(state, Operation::MultiRepoStatus, None, json!({ "id": id })),
            ]
        }
    }
}

pub(crate) fn apply_ops_backend(state: &mut DesktopState, op: &Operation, data: &Value) -> bool {
    match op {
        Operation::CloudScan => {
            state.ops.cloud_scan = serde_json::from_value::<CloudScanResult>(data.clone()).ok();
            true
        }
        Operation::ScalewayAuthStatus
        | Operation::ScalewayAuthSet
        | Operation::ScalewayAuthLogout => {
            state.ops.scaleway_auth = Some(data.clone());
            true
        }
        Operation::ScalewayLiveFetch => {
            state.ops.scaleway_live =
                serde_json::from_value::<ScalewayLiveReport>(data.clone()).ok();
            true
        }
        Operation::MachineResourcesGet => {
            state.ops.machine_resources =
                serde_json::from_value::<MachineResources>(data.clone()).ok();
            true
        }
        Operation::ProcessList => {
            state.ops.processes =
                serde_json::from_value::<Vec<ProcessInfo>>(data.clone()).unwrap_or_default();
            if state.ops.selected_process_id.is_none() {
                state.ops.selected_process_id = state.ops.processes.first().map(|p| p.id.clone());
            }
            true
        }
        Operation::ProcessStart => {
            if let Ok(proc) = serde_json::from_value::<ProcessInfo>(data.clone()) {
                state.ops.selected_process_id = Some(proc.id.clone());
                state.ops.feedback = Some(format!("Started `{}` (PID {})", proc.name, proc.pid));
            }
            true
        }
        Operation::DiscoveredCommandsList => {
            state.ops.discovered_commands =
                serde_json::from_value::<Vec<DiscoveredCommand>>(data.clone()).unwrap_or_default();
            true
        }
        Operation::ProcessLogs => {
            state.ops.process_logs =
                serde_json::from_value::<Vec<ProcessJournalEntry>>(data.clone())
                    .unwrap_or_default();
            true
        }
        Operation::AutoKillPolicyGet => {
            state.ops.autokill_policy = serde_json::from_value::<AutoKillPolicy>(data.clone()).ok();
            true
        }
        Operation::AutoKillEventsList => {
            state.ops.autokill_events =
                serde_json::from_value::<Vec<AutoKillEvent>>(data.clone()).unwrap_or_default();
            true
        }
        Operation::EnvironmentProfilesList => {
            state.ops.env_profiles =
                serde_json::from_value::<Vec<EnvironmentProfile>>(data.clone()).unwrap_or_default();
            true
        }
        Operation::EngineRealtimeList => {
            state.ops.engines_realtime =
                serde_json::from_value::<Vec<EngineRealtimeStatus>>(data.clone())
                    .unwrap_or_default();
            true
        }
        Operation::EngineExecute => {
            let stdout = data.get("stdout").and_then(Value::as_str).unwrap_or("");
            let logs = data
                .get("data")
                .and_then(|d| d.get("logs"))
                .or_else(|| data.get("data").and_then(|d| d.get("output")))
                .and_then(Value::as_str)
                .unwrap_or(stdout);
            if !logs.is_empty() {
                state.ops.engine_logs_title = Some("Engine Output".to_owned());
                state.ops.engine_logs_body = Some(logs.to_owned());
            }
            state.ops.feedback = Some("Engine command executed".to_owned());
            true
        }
        Operation::MultiRepoList => {
            let list =
                serde_json::from_value::<Vec<MultiRepoWorkspace>>(data.clone()).unwrap_or_default();
            if state.ops.selected_workspace_id.is_none() {
                state.ops.selected_workspace_id = list.first().map(|w| w.id.clone());
            }
            state.ops.multi_workspaces = list;
            true
        }
        Operation::MultiRepoStatus => {
            state.ops.multi_status = serde_json::from_value::<MultiRepoStatus>(data.clone()).ok();
            true
        }
        Operation::MultiRepoBatch => {
            state.ops.multi_batch_report = serde_json::from_value::<BatchReport>(data.clone()).ok();
            state.ops.feedback = Some("Batch workspace operation finished".to_owned());
            true
        }
        Operation::MultiRepoSave => {
            if let Ok(ws) = serde_json::from_value::<MultiRepoWorkspace>(data.clone()) {
                state.ops.selected_workspace_id = Some(ws.id);
            }
            true
        }
        Operation::PluginInstall => {
            state.ops.feedback = Some("Plugin installed".to_owned());
            true
        }
        _ => false,
    }
}
