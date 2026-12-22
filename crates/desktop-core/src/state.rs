//! Portable application state for the Worklens desktop cockpit.

use std::collections::{BTreeMap, BTreeSet};

use ferro_sdk::WindowId;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use worklens_core::{ComponentMetadata, FolderSizeReport, Graph};

use crate::dag_layout::DagLayout;
use crate::git_state::GitStudioState;
use crate::graph_model::{ComponentGraph, FilteredGraph, GraphFilter};
use crate::ops_state::OpsState;
use crate::theme::{ThemeMode, ThemePalette};
use crate::window_manager::WindowManagerState;

/// Primary routes inside the Worklens cockpit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivePage {
    #[default]
    Welcome,
    Overview,
    Architecture,
    Cloud,
    Git,
    Processes,
    Engines,
    Workspaces,
    Settings,
}

impl ActivePage {
    pub const ISLAND_PAGES: [Self; 7] = [
        Self::Overview,
        Self::Architecture,
        Self::Cloud,
        Self::Git,
        Self::Processes,
        Self::Engines,
        Self::Workspaces,
    ];

    pub const WORKSPACE_PAGES: [Self; 8] = [
        Self::Overview,
        Self::Architecture,
        Self::Cloud,
        Self::Git,
        Self::Processes,
        Self::Engines,
        Self::Workspaces,
        Self::Settings,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome",
            Self::Overview => "Overview",
            Self::Architecture => "Architecture",
            Self::Cloud => "Cloud",
            Self::Git => "Git",
            Self::Processes => "Processes",
            Self::Engines => "Engines",
            Self::Workspaces => "Workspaces",
            Self::Settings => "Settings",
        }
    }

    #[must_use]
    pub const fn shortcut_digit(self) -> Option<char> {
        match self {
            Self::Overview => Some('1'),
            Self::Architecture => Some('2'),
            Self::Cloud => Some('3'),
            Self::Git => Some('4'),
            Self::Processes => Some('5'),
            Self::Engines => Some('6'),
            Self::Workspaces => Some('7'),
            Self::Settings => Some(','),
            Self::Welcome => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArchitectureViewMode {
    #[default]
    Graph,
    List,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DialogKind {
    #[default]
    None,
    ProjectSwitcher,
    Search,
    FolderSizes,
    MultiRepo,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FolderSizesTab {
    #[default]
    Tree,
    TopFiles,
    TopFolders,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SettingsSection {
    #[default]
    General,
    Appearance,
    ProfilesAndSecurity,
    TransportsAndEndpoints,
    PermissionsAndAudit,
    PluginsAndEngines,
    Projects,
    Git,
    KeyboardShortcuts,
    About,
}

impl SettingsSection {
    pub const ALL: [Self; 10] = [
        Self::General,
        Self::Appearance,
        Self::ProfilesAndSecurity,
        Self::TransportsAndEndpoints,
        Self::PermissionsAndAudit,
        Self::PluginsAndEngines,
        Self::Projects,
        Self::Git,
        Self::KeyboardShortcuts,
        Self::About,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::ProfilesAndSecurity => "Profiles & Security",
            Self::TransportsAndEndpoints => "Transports & Endpoints",
            Self::PermissionsAndAudit => "Permissions & Audit",
            Self::PluginsAndEngines => "Plugins & Engines",
            Self::Projects => "Projects",
            Self::Git => "Git",
            Self::KeyboardShortcuts => "Keyboard shortcuts",
            Self::About => "About",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RecentWorkspaceEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub trusted: bool,
    pub last_opened: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorktreeSummary {
    pub path: String,
    pub branch: String,
    pub is_main: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchHit {
    pub category: String,
    pub label: String,
    pub detail: String,
    pub target_page: ActivePage,
    pub reveal_path: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenWindowRecord {
    pub id: WindowId,
    pub title: String,
    pub always_on_top: bool,
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiffSummary {
    pub additions: usize,
    pub deletions: usize,
    pub staged: usize,
    pub unstaged: usize,
    pub conflicted: usize,
}

#[derive(Clone, Debug)]
pub struct CachedMetadata {
    pub collected_epoch_secs: u64,
    pub data: ComponentMetadata,
}

/// Complete portable presentation state managed by [`crate::WorklensApp`].
#[derive(Clone, Debug)]
pub struct DesktopState {
    pub next_request_id: u64,
    pub active_page: ActivePage,
    pub active_dialog: DialogKind,
    pub settings_section: SettingsSection,
    pub sidebar_collapsed: bool,
    pub theme_mode: ThemeMode,
    pub system_is_dark: bool,
    pub reduce_motion: bool,
    pub repository: Option<String>,
    pub repository_name: Option<String>,
    pub path_input_draft: String,
    pub worktrees: Vec<WorktreeSummary>,
    pub selected_worktree: Option<String>,
    pub current_branch: Option<String>,
    pub trusted: bool,
    pub recent_workspaces: Vec<RecentWorkspaceEntry>,
    pub switcher_filter: String,
    pub open_payload: Option<Value>,
    pub status_payload: Option<Value>,
    pub diff_summary: DiffSummary,
    pub git: GitStudioState,
    pub ops: OpsState,
    pub validations_payload: Option<Value>,
    pub raw_graph: Option<Graph>,
    pub component_graph: Option<ComponentGraph>,
    pub graph_filter: GraphFilter,
    pub filtered_graph: FilteredGraph,
    pub graph_view_mode: ArchitectureViewMode,
    pub dag_layout: DagLayout,
    pub dag_revision: u64,
    pub selected_component_id: Option<String>,
    pub component_metadata_cache: BTreeMap<String, CachedMetadata>,
    pub selected_metadata: Option<ComponentMetadata>,
    pub component_tasks_payload: Option<Value>,
    pub nx_check_affected: bool,
    pub nx_base: String,
    pub nx_head: String,
    pub doctor_payload: Option<Value>,
    pub folder_sizes_report: Option<FolderSizeReport>,
    pub folder_sizes_tab: FolderSizesTab,
    pub folder_sizes_include_hidden: bool,
    pub search_query: String,
    pub search_scope: String,
    pub search_hits: Vec<SearchHit>,
    pub multi_repo_groups: Vec<Value>,
    pub config_profiles: Vec<Value>,
    pub transports_status: Option<Value>,
    pub permission_grants: Vec<Value>,
    pub permission_audit: Vec<Value>,
    pub plugins: Vec<Value>,
    pub engines: Vec<Value>,
    pub preferences: Map<String, Value>,
    pub in_flight_ops: BTreeSet<String>,
    pub banner_error: Option<String>,
    pub banner_info: Option<String>,
    pub watcher_revision: u64,
    pub terminal_drawer_open: bool,
    pub dock_drawer_open: bool,
    pub windows: BTreeMap<WindowId, OpenWindowRecord>,
    pub window_manager: WindowManagerState,
}

impl Default for DesktopState {
    fn default() -> Self {
        let mut windows = BTreeMap::new();
        windows.insert(
            WindowId::main(),
            OpenWindowRecord {
                id: WindowId::main(),
                title: "Worklens".to_owned(),
                always_on_top: false,
                focused: true,
            },
        );
        Self {
            next_request_id: 1,
            active_page: ActivePage::Welcome,
            active_dialog: DialogKind::None,
            settings_section: SettingsSection::General,
            sidebar_collapsed: false,
            theme_mode: ThemeMode::System,
            system_is_dark: true,
            reduce_motion: false,
            repository: None,
            repository_name: None,
            path_input_draft: String::new(),
            worktrees: Vec::new(),
            selected_worktree: None,
            current_branch: None,
            trusted: false,
            recent_workspaces: Vec::new(),
            switcher_filter: String::new(),
            open_payload: None,
            status_payload: None,
            diff_summary: DiffSummary::default(),
            git: GitStudioState::default(),
            ops: OpsState::default(),
            validations_payload: None,
            raw_graph: None,
            component_graph: None,
            graph_filter: GraphFilter::default(),
            filtered_graph: FilteredGraph::default(),
            graph_view_mode: ArchitectureViewMode::Graph,
            dag_layout: DagLayout::default(),
            dag_revision: 0,
            selected_component_id: None,
            component_metadata_cache: BTreeMap::new(),
            selected_metadata: None,
            component_tasks_payload: None,
            nx_check_affected: false,
            nx_base: "main".to_owned(),
            nx_head: "HEAD".to_owned(),
            doctor_payload: None,
            folder_sizes_report: None,
            folder_sizes_tab: FolderSizesTab::Tree,
            folder_sizes_include_hidden: true,
            search_query: String::new(),
            search_scope: String::new(),
            search_hits: Vec::new(),
            multi_repo_groups: Vec::new(),
            config_profiles: Vec::new(),
            transports_status: None,
            permission_grants: Vec::new(),
            permission_audit: Vec::new(),
            plugins: Vec::new(),
            engines: Vec::new(),
            preferences: Map::new(),
            in_flight_ops: BTreeSet::new(),
            banner_error: None,
            banner_info: None,
            watcher_revision: 0,
            terminal_drawer_open: false,
            dock_drawer_open: false,
            windows,
            window_manager: WindowManagerState::default(),
        }
    }
}

impl DesktopState {
    #[must_use]
    pub fn palette(&self) -> ThemePalette {
        let is_dark = match self.theme_mode {
            ThemeMode::System => self.system_is_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        ThemePalette::for_appearance(is_dark)
    }

    pub fn allocate_request_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        id
    }
}
