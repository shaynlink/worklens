//! Portable application core for Worklens desktop hosts.
//!
//! This crate has zero AppKit, Metal, or OS-window dependencies so every reducer
//! transition and view-model computation can be tested deterministically across platforms.

pub mod commands;
pub mod dag_layout;
pub mod effects;
pub mod events;
pub mod git_graph_layout;
pub mod git_state;
pub mod graph_model;
pub mod ops_state;
pub mod reducer;
pub mod reducer_git;
pub mod reducer_graph;
pub mod reducer_ops;
pub mod reducer_parse;
pub mod reducer_settings;
pub mod state;
pub mod syntax;
pub mod theme;
pub mod window_manager;

use ferro_sdk::{Application, ApplicationDescriptor};

pub use effects::DesktopEffect;
pub use events::DesktopEvent;
pub use git_state::{GitDiffMode, GitEvent, GitStudioState, GitTab};
pub use ops_state::{CloudTab, EngineCategoryFilter, OpsEvent, OpsState, PreviewViewport};
pub use state::{
    ActivePage, ArchitectureViewMode, DesktopState, DialogKind, DiffSummary, FolderSizesTab,
    OpenWindowRecord, RecentWorkspaceEntry, SearchHit, SettingsSection, WorktreeSummary,
};
pub use theme::{ComponentHue, RgbaColor, ThemeMode, ThemePalette};
pub use window_manager::{
    ManagedWindowEntry, ManagedWindowKind, WindowCloseMode, WindowDockMode, WindowLifecycleState,
    WindowManagerEvent, WindowManagerState,
};

/// Root Ferro application marker for the Worklens desktop cockpit.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorklensApp;

impl Application for WorklensApp {
    type State = DesktopState;
    type Event = DesktopEvent;
    type Effect = DesktopEffect;

    fn descriptor() -> ApplicationDescriptor {
        ApplicationDescriptor::new("Worklens", "dev.worklens.desktop")
    }

    fn initial_state() -> Self::State {
        DesktopState::default()
    }

    fn reduce(state: &mut Self::State, event: Self::Event) -> Vec<Self::Effect> {
        reducer::reduce(state, event)
    }
}
