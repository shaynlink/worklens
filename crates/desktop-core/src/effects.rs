//! Portable side effects emitted by [`crate::reducer::reduce`] and executed by native hosts.

use ferro_sdk::{WindowDescriptor, WindowId};
use serde_json::Value;
use worklens_core::Operation;

use crate::dag_layout::{DagInputEdge, DagInputNode};
use crate::theme::ThemeMode;

/// Target capability effects executed asynchronously or natively by the platform host.
#[derive(Clone, Debug)]
pub enum DesktopEffect {
    QueryBackend {
        request_id: u64,
        operation: Operation,
        repository: Option<String>,
        params: Value,
    },
    ComputeDagLayout {
        revision: u64,
        nodes: Vec<DagInputNode>,
        edges: Vec<DagInputEdge>,
    },
    PickWorkspaceFolder,
    WatchRepository(String),
    UnwatchRepository,
    OpenExternalUrl(String),
    OpenSource {
        repository: String,
        path: String,
        in_editor: bool,
    },
    CopyClipboard(String),
    SetAppearance(ThemeMode),
    OpenWindow(WindowDescriptor),
    CloseWindow(WindowId),
    FocusWindow(WindowId),
    SetWindowAlwaysOnTop {
        id: WindowId,
        always_on_top: bool,
    },
}
