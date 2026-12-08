//! Git Studio state, 13-view tab vocabulary, and events.

use std::collections::BTreeMap;

use serde_json::Value;
use worklens_core::{
    ConflictFileDetails, ConflictItem, DiffResult, FilePayload, GitSnapshot, LargeFileCandidate,
    LfsStatus, RebaseItem, RebaseStatus, ReflogEntry, SigningStatus, SshKeyInfo, StashEntry,
    SubmoduleEntry,
};

use crate::git_graph_layout::GitGraphLayout;

/// 13 views of Worklens Git Studio.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GitTab {
    #[default]
    Changes,
    Graph,
    Merge,
    Editor,
    History,
    Rebase,
    Stash,
    Worktrees,
    Lfs,
    Submodules,
    Signing,
    Branches,
    Governance,
}

impl GitTab {
    pub const ALL: [Self; 13] = [
        Self::Changes,
        Self::Graph,
        Self::Merge,
        Self::Editor,
        Self::History,
        Self::Rebase,
        Self::Stash,
        Self::Worktrees,
        Self::Lfs,
        Self::Submodules,
        Self::Signing,
        Self::Branches,
        Self::Governance,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Changes => "Changes",
            Self::Graph => "Graph",
            Self::Merge => "Merge",
            Self::Editor => "Editor",
            Self::History => "History",
            Self::Rebase => "Rebase",
            Self::Stash => "Stash",
            Self::Worktrees => "Worktrees",
            Self::Lfs => "LFS",
            Self::Submodules => "Submodules",
            Self::Signing => "Signing",
            Self::Branches => "Branches",
            Self::Governance => "Governance",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GitDiffMode {
    #[default]
    Unified,
    Split,
}

/// All Git Studio, Code Editor, Merge Tool, and GitHub Governance actions.
#[derive(Clone, Debug)]
pub enum GitEvent {
    SelectTab(GitTab),
    SetDiffMode(GitDiffMode),
    SelectChange {
        path: String,
        staged: bool,
    },
    StageFile(String),
    UnstageFile(String),
    DiscardFile {
        path: String,
        untracked: bool,
    },
    StageAll,
    UnstageAll,
    UpdateCommitMessage(String),
    ToggleCommitAmend,
    CommitChanges,
    RunGitAction {
        action: String,
        params: Value,
    },
    FilterGraph(String),
    LoadMoreCommits,
    SelectCommit(Option<String>),
    SelectConflict(String),
    ChooseConflictHunk {
        index: usize,
        content: String,
    },
    ResolveConflict {
        path: String,
        content: String,
    },
    FilterFiles(String),
    OpenFile(String),
    UpdateEditorDraft(String),
    SaveOpenFile,
    RefreshTabData,
    GithubAuthStart(String),
    GithubAuthPoll(String),
    GithubLogout,
    GithubPublishChecks {
        slug: Option<String>,
        name: String,
    },
    GithubPostImpactComment {
        slug: Option<String>,
        number: u64,
    },
    GithubDispatchWorkflow {
        slug: Option<String>,
        workflow: String,
        ref_name: String,
    },
    ValidateBoundaries,
}

#[derive(Clone, Debug, Default)]
pub struct GitStudioState {
    pub active_tab: GitTab,
    pub diff_mode: GitDiffMode,
    pub snapshot: Option<GitSnapshot>,
    pub selected_change_path: Option<String>,
    pub selected_change_staged: bool,
    pub selected_diff: Option<DiffResult>,
    pub commit_message: String,
    pub commit_amend: bool,
    pub graph_filter: String,
    pub graph_layout: GitGraphLayout,
    pub selected_commit_sha: Option<String>,
    pub commit_files: Vec<String>,
    pub conflicts: Vec<ConflictItem>,
    pub conflict_details: Option<ConflictFileDetails>,
    pub conflict_choices: BTreeMap<usize, String>,
    pub repo_files: Vec<String>,
    pub fuzzy_filter: String,
    pub open_file: Option<FilePayload>,
    pub editor_draft: String,
    pub editor_dirty: bool,
    pub reflog: Vec<ReflogEntry>,
    pub rebase_status: Option<RebaseStatus>,
    pub rebase_commits: Vec<RebaseItem>,
    pub stashes: Vec<StashEntry>,
    pub lfs_status: Option<LfsStatus>,
    pub lfs_candidates: Vec<LargeFileCandidate>,
    pub submodules: Vec<SubmoduleEntry>,
    pub signing_status: Option<SigningStatus>,
    pub ssh_keys: Vec<SshKeyInfo>,
    pub github_auth: Option<Value>,
    pub github_device: Option<Value>,
    pub prs: Vec<Value>,
    pub issues: Vec<Value>,
    pub boundaries: Option<Value>,
    pub action_feedback: Option<String>,
}
