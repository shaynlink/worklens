//! Portable application events dispatched to [`crate::WorklensApp`].

use ferro_sdk::{Lifecycle, WindowId, WindowLifecycle};
use serde_json::Value;
use worklens_core::{FileChangeEvent, Operation};

use crate::dag_layout::DagLayout;
use crate::git_state::GitEvent;
use crate::graph_model::{ComponentCategory, GraphScope};
use crate::ops_state::OpsEvent;
use crate::state::{ActivePage, ArchitectureViewMode, DialogKind, FolderSizesTab, SettingsSection};
use crate::theme::ThemeMode;
use crate::window_manager::WindowManagerEvent;

/// Input events processed deterministically by [`crate::reducer::reduce`].
#[derive(Clone, Debug)]
pub enum DesktopEvent {
    Lifecycle(Lifecycle),
    WindowLifecycle(WindowLifecycle),
    SystemAppearanceDetected(bool),
    Navigate(ActivePage),
    SelectSettingsSection(SettingsSection),
    ToggleSidebar,
    SetThemeMode(ThemeMode),
    SetReduceMotion(bool),
    SetDialog(DialogKind),
    UpdatePathDraft(String),
    UpdateSwitcherFilter(String),
    RequestOpenFolderPicker,
    FolderPicked(Option<String>),
    OpenWorkspace(String),
    CloseWorkspace,
    SelectWorktree(Option<String>),
    SetWorkspaceTrust(bool),
    SetRepoTrust {
        path: String,
        trusted: bool,
    },
    UpdateSearchQuery(String),
    RefreshWorkspace,
    RunDoctor,
    LoadFolderSizes,
    SetFolderSizesTab(FolderSizesTab),
    ToggleFolderSizesHidden,
    SelectComponent(Option<String>),
    SetArchitectureViewMode(ArchitectureViewMode),
    SetGraphScope(GraphScope),
    SetGraphEcosystem(Option<String>),
    SetGraphFilterQuery(String),
    ToggleGraphVendors,
    ToggleGraphCategory(ComponentCategory),
    RefreshGraph,
    ToggleNxAffected(bool),
    SetNxRange {
        base: String,
        head: String,
    },
    RefreshComponentMetadata,
    LoadComponentTasks,
    DagLayoutReady {
        revision: u64,
        layout: DagLayout,
    },
    Git(GitEvent),
    Ops(OpsEvent),
    UpdatePreference {
        key: String,
        value: Value,
    },
    RefreshSettingsData(SettingsSection),
    ActivateConfigProfile(String),
    ControlTransport {
        transport: String,
        action: String,
    },
    TogglePlugin {
        id: String,
        enable: bool,
    },
    RevokePermissionGrant {
        plugin_id: String,
        permission_id: String,
    },
    OpenDetachedWindow {
        id: WindowId,
        title: String,
        width: f64,
        height: f64,
        always_on_top: bool,
    },
    CloseDetachedWindow(WindowId),
    FocusWindow(WindowId),
    SetWindowAlwaysOnTop {
        id: WindowId,
        always_on_top: bool,
    },
    WindowManager(WindowManagerEvent),
    ToggleTerminalDrawer,
    ToggleDockDrawer,
    TerminalWakeup,
    OpenExternalUrl(String),
    OpenSourcePath {
        path: String,
        in_editor: bool,
    },
    CopyToClipboard(String),
    DismissBanner,
    FilesChanged(Vec<FileChangeEvent>),
    BackendCompleted {
        request_id: u64,
        operation: Operation,
        result: Result<Value, String>,
    },
}
