//! Reducer transitions and backend decoders for Git Studio, Code Editor, 3-Way Merge, and GitHub Governance.

use serde_json::{Value, json};
use worklens_core::{
    ConflictFileDetails, ConflictItem, DiffResult, FilePayload, GitSnapshot, LargeFileCandidate,
    LfsStatus, Operation, RebaseItem, RebaseStatus, ReflogEntry, SigningStatus, SshKeyInfo,
    StashEntry, SubmoduleEntry,
};

use crate::effects::DesktopEffect;
use crate::git_graph_layout::compute_git_graph_layout;
use crate::git_state::{GitEvent, GitTab};
use crate::reducer_settings::queue_op;
use crate::state::DesktopState;

pub(crate) fn reduce_git_event(state: &mut DesktopState, event: GitEvent) -> Vec<DesktopEffect> {
    let Some(repo) = state.repository.clone() else {
        return vec![];
    };
    let target = state.selected_worktree.clone().unwrap_or(repo);

    match event {
        GitEvent::SelectTab(tab) => {
            state.git.active_tab = tab;
            load_tab_effects(state, &target, tab)
        }
        GitEvent::SetDiffMode(mode) => {
            state.git.diff_mode = mode;
            vec![]
        }
        GitEvent::SelectChange { path, staged } => {
            state.git.selected_change_path = Some(path.clone());
            state.git.selected_change_staged = staged;
            vec![queue_op(
                state,
                Operation::Diff,
                Some(target),
                json!({ "path": path, "staged": staged }),
            )]
        }
        GitEvent::StageFile(path) => {
            run_git_action_and_refresh(state, &target, "stage_file", json!({ "path": path }))
        }
        GitEvent::UnstageFile(path) => {
            run_git_action_and_refresh(state, &target, "unstage_file", json!({ "path": path }))
        }
        GitEvent::DiscardFile { path, untracked } => run_git_action_and_refresh(
            state,
            &target,
            "discard_file",
            json!({ "path": path, "untracked": untracked }),
        ),
        GitEvent::StageAll => run_git_action_and_refresh(state, &target, "stage_all", json!({})),
        GitEvent::UnstageAll => {
            run_git_action_and_refresh(state, &target, "unstage_all", json!({}))
        }
        GitEvent::UpdateCommitMessage(msg) => {
            state.git.commit_message = msg;
            vec![]
        }
        GitEvent::ToggleCommitAmend => {
            state.git.commit_amend = !state.git.commit_amend;
            vec![]
        }
        GitEvent::CommitChanges => {
            let msg = state.git.commit_message.trim().to_owned();
            if msg.is_empty() && !state.git.commit_amend {
                return vec![];
            }
            let amend = state.git.commit_amend;
            state.git.commit_message.clear();
            run_git_action_and_refresh(
                state,
                &target,
                "commit",
                json!({ "message": msg, "amend": amend }),
            )
        }
        GitEvent::RunGitAction { action, params } => {
            run_git_action_and_refresh(state, &target, &action, params)
        }
        GitEvent::FilterGraph(q) => {
            state.git.graph_filter = q;
            rebuild_git_graph(state);
            vec![]
        }
        GitEvent::LoadMoreCommits => {
            let offset = state
                .git
                .snapshot
                .as_ref()
                .and_then(|s| s.next_offset)
                .unwrap_or(50);
            vec![queue_op(
                state,
                Operation::Git,
                Some(target),
                json!({ "offset": offset }),
            )]
        }
        GitEvent::SelectCommit(sha) => {
            state.git.selected_commit_sha = sha.clone();
            state.git.commit_files.clear();
            let Some(sha) = sha else {
                return vec![];
            };
            vec![
                queue_op(
                    state,
                    Operation::CommitFiles,
                    Some(target.clone()),
                    json!({ "sha": sha }),
                ),
                queue_op(
                    state,
                    Operation::Diff,
                    Some(target),
                    json!({ "base": format!("{sha}~1"), "head": sha }),
                ),
            ]
        }
        GitEvent::SelectConflict(path) => vec![queue_op(
            state,
            Operation::ConflictDetails,
            Some(target),
            json!({ "path": path }),
        )],
        GitEvent::ChooseConflictHunk { index, content } => {
            state.git.conflict_choices.insert(index, content);
            vec![]
        }
        GitEvent::ResolveConflict { path, content } => vec![
            queue_op(
                state,
                Operation::ResolveConflict,
                Some(target.clone()),
                json!({ "path": path, "content": content }),
            ),
            queue_op(
                state,
                Operation::ConflictList,
                Some(target.clone()),
                json!({}),
            ),
            queue_op(state, Operation::Status, Some(target), json!({})),
        ],
        GitEvent::FilterFiles(q) => {
            state.git.fuzzy_filter = q;
            vec![]
        }
        GitEvent::OpenFile(path) => vec![queue_op(
            state,
            Operation::FileRead,
            Some(target),
            json!({ "path": path }),
        )],
        GitEvent::UpdateEditorDraft(text) => {
            state.git.editor_dirty = true;
            state.git.editor_draft = text;
            vec![]
        }
        GitEvent::SaveOpenFile => {
            let Some(file) = &state.git.open_file else {
                return vec![];
            };
            let path = file.path.clone();
            let content = state.git.editor_draft.clone();
            vec![queue_op(
                state,
                Operation::FileWrite,
                Some(target),
                json!({ "path": path, "content": content }),
            )]
        }
        GitEvent::RefreshTabData => load_tab_effects(state, &target, state.git.active_tab),
        GitEvent::GithubAuthStart(client_id) => vec![queue_op(
            state,
            Operation::GithubAuthStart,
            None,
            json!({ "clientId": client_id }),
        )],
        GitEvent::GithubAuthPoll(id) => vec![queue_op(
            state,
            Operation::GithubAuthPoll,
            None,
            json!({ "id": id }),
        )],
        GitEvent::GithubLogout => vec![queue_op(state, Operation::GithubLogout, None, json!({}))],
        GitEvent::GithubPublishChecks { slug, name } => vec![queue_op(
            state,
            Operation::GithubPublishChecks,
            Some(target),
            json!({ "slug": slug, "name": name, "head_sha": state.git.snapshot.as_ref().and_then(|s| s.head.clone()).unwrap_or_else(|| "HEAD".to_owned()), "status": "completed", "conclusion": "success" }),
        )],
        GitEvent::GithubPostImpactComment { slug, number } => vec![queue_op(
            state,
            Operation::GithubPostImpactComment,
            Some(target),
            json!({ "slug": slug, "number": number }),
        )],
        GitEvent::GithubDispatchWorkflow {
            slug,
            workflow,
            ref_name,
        } => vec![queue_op(
            state,
            Operation::GithubDispatchWorkflow,
            Some(target),
            json!({ "slug": slug, "workflow": workflow, "ref": ref_name }),
        )],
        GitEvent::ValidateBoundaries => vec![queue_op(
            state,
            Operation::ValidateBoundaries,
            Some(target),
            json!({}),
        )],
    }
}

fn run_git_action_and_refresh(
    state: &mut DesktopState,
    target: &str,
    action: &str,
    mut params: Value,
) -> Vec<DesktopEffect> {
    if let Some(obj) = params.as_object_mut() {
        obj.insert("action".to_owned(), Value::String(action.to_owned()));
    }
    vec![
        queue_op(state, Operation::GitAction, Some(target.to_owned()), params),
        queue_op(state, Operation::Status, Some(target.to_owned()), json!({})),
    ]
}

pub(crate) fn load_tab_effects(
    state: &mut DesktopState,
    target: &str,
    tab: GitTab,
) -> Vec<DesktopEffect> {
    match tab {
        GitTab::Changes | GitTab::Graph | GitTab::Branches => {
            vec![queue_op(
                state,
                Operation::Git,
                Some(target.to_owned()),
                json!({ "offset": 0 }),
            )]
        }
        GitTab::Merge => vec![queue_op(
            state,
            Operation::ConflictList,
            Some(target.to_owned()),
            json!({}),
        )],
        GitTab::Editor => vec![queue_op(
            state,
            Operation::FileList,
            Some(target.to_owned()),
            json!({}),
        )],
        GitTab::History => vec![queue_op(
            state,
            Operation::GitReflog,
            Some(target.to_owned()),
            json!({ "limit": 50 }),
        )],
        GitTab::Rebase => vec![
            queue_op(
                state,
                Operation::GitAction,
                Some(target.to_owned()),
                json!({ "action": "rebase_status" }),
            ),
            queue_op(
                state,
                Operation::GitAction,
                Some(target.to_owned()),
                json!({ "action": "rebase_commits" }),
            ),
        ],
        GitTab::Stash => vec![queue_op(
            state,
            Operation::GitAction,
            Some(target.to_owned()),
            json!({ "action": "stash_list" }),
        )],
        GitTab::Worktrees => vec![queue_op(
            state,
            Operation::Status,
            Some(target.to_owned()),
            json!({}),
        )],
        GitTab::Lfs => vec![queue_op(
            state,
            Operation::GitAction,
            Some(target.to_owned()),
            json!({ "action": "lfs_status" }),
        )],
        GitTab::Submodules => vec![queue_op(
            state,
            Operation::GitAction,
            Some(target.to_owned()),
            json!({ "action": "submodule_list" }),
        )],
        GitTab::Signing => vec![
            queue_op(
                state,
                Operation::GitAction,
                Some(target.to_owned()),
                json!({ "action": "signing_status" }),
            ),
            queue_op(
                state,
                Operation::GitAction,
                Some(target.to_owned()),
                json!({ "action": "ssh_keys_list" }),
            ),
        ],
        GitTab::Governance => vec![
            queue_op(state, Operation::GithubAuthStatus, None, json!({})),
            queue_op(state, Operation::Prs, Some(target.to_owned()), json!({})),
            queue_op(
                state,
                Operation::ValidateBoundaries,
                Some(target.to_owned()),
                json!({}),
            ),
        ],
    }
}

pub(crate) fn apply_git_backend(state: &mut DesktopState, op: &Operation, data: &Value) -> bool {
    match op {
        Operation::Status | Operation::Git => {
            if let Ok(snap) = serde_json::from_value::<GitSnapshot>(data.clone()) {
                if matches!(op, Operation::Git)
                    && let Some(prev) = &mut state.git.snapshot
                    && prev.repository.id == snap.repository.id
                    && !snap.commits.is_empty()
                    && snap.commits[0].sha != prev.commits.first().map_or("", |c| c.sha.as_str())
                {
                    let mut combined = prev.commits.clone();
                    for c in snap.commits {
                        if !combined.iter().any(|old| old.sha == c.sha) {
                            combined.push(c);
                        }
                    }
                    prev.commits = combined;
                    prev.next_offset = snap.next_offset;
                } else {
                    state.git.snapshot = Some(snap);
                }
                rebuild_git_graph(state);
            }
            false
        }
        Operation::Diff => {
            if let Ok(diff) = serde_json::from_value::<DiffResult>(data.clone()) {
                state.git.selected_diff = Some(diff);
            }
            false
        }
        Operation::CommitFiles => {
            state.git.commit_files = serde_json::from_value(data.clone()).unwrap_or_default();
            true
        }
        Operation::GitReflog => {
            state.git.reflog =
                serde_json::from_value::<Vec<ReflogEntry>>(data.clone()).unwrap_or_default();
            true
        }
        Operation::FileList => {
            state.git.repo_files = serde_json::from_value(data.clone()).unwrap_or_default();
            true
        }
        Operation::FileRead => {
            if let Ok(file) = serde_json::from_value::<FilePayload>(data.clone()) {
                state.git.editor_draft = file.content.clone();
                state.git.editor_dirty = false;
                state.git.open_file = Some(file);
            }
            true
        }
        Operation::FileWrite => {
            state.git.editor_dirty = false;
            state.git.action_feedback = Some("File saved".to_owned());
            true
        }
        Operation::ConflictList => {
            state.git.conflicts =
                serde_json::from_value::<Vec<ConflictItem>>(data.clone()).unwrap_or_default();
            true
        }
        Operation::ConflictDetails => {
            state.git.conflict_choices.clear();
            state.git.conflict_details =
                serde_json::from_value::<ConflictFileDetails>(data.clone()).ok();
            true
        }
        Operation::GitAction => {
            state.git.action_feedback = Some(
                data.get("output")
                    .or_else(|| data.get("action"))
                    .and_then(Value::as_str)
                    .unwrap_or("Git action completed")
                    .to_owned(),
            );
            decode_git_action_result(state, data);
            true
        }
        Operation::GithubAuthStatus | Operation::GithubLogout => {
            state.git.github_auth = Some(data.clone());
            true
        }
        Operation::GithubAuthStart | Operation::GithubAuthPoll => {
            state.git.github_device = Some(data.clone());
            if data.get("status").and_then(Value::as_str) == Some("connected") {
                state.git.github_auth = Some(json!({ "connected": true }));
            }
            true
        }
        Operation::Prs => {
            state.git.prs = data.as_array().cloned().unwrap_or_default();
            true
        }
        Operation::Issues => {
            state.git.issues = data.as_array().cloned().unwrap_or_default();
            true
        }
        Operation::ValidateBoundaries => {
            state.git.boundaries = Some(data.clone());
            true
        }
        Operation::GithubPublishChecks
        | Operation::GithubPostImpactComment
        | Operation::GithubDispatchWorkflow => {
            state.git.action_feedback = Some(format!("GitHub governance completed: {op:?}"));
            true
        }
        _ => false,
    }
}

fn decode_git_action_result(state: &mut DesktopState, data: &Value) {
    if let Ok(rs) = serde_json::from_value::<RebaseStatus>(data.clone()) {
        state.git.rebase_status = Some(rs);
    } else if let Ok(items) = serde_json::from_value::<Vec<StashEntry>>(data.clone()) {
        state.git.stashes = items;
    } else if let Ok(items) = serde_json::from_value::<Vec<RebaseItem>>(data.clone()) {
        state.git.rebase_commits = items;
    } else if let Ok(lfs) = serde_json::from_value::<LfsStatus>(data.clone()) {
        state.git.lfs_status = Some(lfs);
    } else if let Ok(cands) = serde_json::from_value::<Vec<LargeFileCandidate>>(data.clone()) {
        state.git.lfs_candidates = cands;
    } else if let Ok(subs) = serde_json::from_value::<Vec<SubmoduleEntry>>(data.clone()) {
        state.git.submodules = subs;
    } else if let Ok(sig) = serde_json::from_value::<SigningStatus>(data.clone()) {
        state.git.signing_status = Some(sig);
    } else if let Ok(keys) = serde_json::from_value::<Vec<SshKeyInfo>>(data.clone()) {
        state.git.ssh_keys = keys;
    }
}

fn rebuild_git_graph(state: &mut DesktopState) {
    let Some(snap) = &state.git.snapshot else {
        state.git.graph_layout = Default::default();
        return;
    };
    let q = state.git.graph_filter.trim().to_ascii_lowercase();
    let commits: Vec<_> = snap
        .commits
        .iter()
        .filter(|c| {
            q.is_empty()
                || c.subject.to_ascii_lowercase().contains(&q)
                || c.author.to_ascii_lowercase().contains(&q)
                || c.sha.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    state.git.graph_layout =
        compute_git_graph_layout(&commits, snap.head.as_deref(), &snap.branches, &snap.tags);
}
