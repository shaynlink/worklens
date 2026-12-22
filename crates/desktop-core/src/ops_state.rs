//! Portable state and events for Cloud, Process Manager (with isolated localhost preview), Engines, and Multi-Repo Workspaces.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use worklens_core::{
    AutoKillEvent, AutoKillPolicy, BatchReport, CloudScanResult, DiscoveredCommand,
    EngineRealtimeStatus, EnvironmentProfile, MachineResources, MultiRepoStatus,
    MultiRepoWorkspace, ProcessInfo, ProcessJournalEntry, ScalewayLiveReport,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudTab {
    #[default]
    Topology,
    Resources,
    Cicd,
    Iac,
    ScalewayLive,
}

impl CloudTab {
    pub const ALL: [Self; 5] = [
        Self::Topology,
        Self::Resources,
        Self::Cicd,
        Self::Iac,
        Self::ScalewayLive,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Topology => "Topology",
            Self::Resources => "Resources",
            Self::Cicd => "CI/CD",
            Self::Iac => "IaC HCL",
            Self::ScalewayLive => "Scaleway Live",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PreviewViewport {
    #[default]
    Desktop,
    Tablet,
    Mobile,
}

impl PreviewViewport {
    #[must_use]
    pub const fn width_px(self) -> Option<f64> {
        match self {
            Self::Desktop => None,
            Self::Tablet => Some(540.0),
            Self::Mobile => Some(375.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EngineCategoryFilter {
    #[default]
    All,
    Docker,
    Oci,
    AppleContainer,
    Kubernetes,
    Devcontainer,
}

impl EngineCategoryFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Docker,
        Self::Oci,
        Self::AppleContainer,
        Self::Kubernetes,
        Self::Devcontainer,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Docker => "Docker",
            Self::Oci => "OCI",
            Self::AppleContainer => "Apple",
            Self::Kubernetes => "K8s",
            Self::Devcontainer => "Devcontainer",
        }
    }
}

#[derive(Clone, Debug)]
pub enum OpsEvent {
    // Cloud & Scaleway
    CloudRefresh(bool),
    CloudSelectTab(CloudTab),
    CloudFilterProvider(String),
    CloudToggleScalewayModal,
    CloudSaveScalewayAuth {
        secret_key: String,
        project_id: String,
    },
    CloudLogoutScaleway,
    CloudFetchScalewayLive,

    // Processes & DebugToolsDrawer
    ProcessRefresh,
    ProcessSelect(Option<String>),
    ProcessStartCommand {
        command: String,
        args: Vec<String>,
        debug_mode: String,
    },
    ProcessControl {
        id: String,
        action: String,
        command: Option<String>,
        args: Vec<String>,
    },
    ProcessSendInput {
        id: String,
        input: String,
    },
    ProcessClearLogs(String),
    ProcessToggleAutoKillModal,
    ProcessToggleAutoKillEnabled,
    ProcessToggleEnvModal,
    ProcessOpenDebug(String),
    ProcessCloseDebug,
    ProcessSetViewport(PreviewViewport),
    ProcessSetPreviewUrl(String),

    // Engines & Extensions
    EnginesRefresh,
    EngineSelectCategory(EngineCategoryFilter),
    EngineFilterQuery(String),
    EngineExecuteAction {
        engine_id: String,
        action: String,
        instance_id: String,
    },
    EngineCloseLogs,
    PluginInstallPath(String),

    // Multi-Repo Workspaces
    WorkspacesRefresh,
    WorkspaceSelect(String),
    WorkspaceCreateFromRecent,
    WorkspaceDelete(String),
    WorkspaceRunBatch(String),
}

#[derive(Clone, Debug, Default)]
pub struct OpsState {
    pub cloud_tab: CloudTab,
    pub cloud_provider_filter: String,
    pub cloud_scan: Option<CloudScanResult>,
    pub scaleway_auth: Option<Value>,
    pub scaleway_live: Option<ScalewayLiveReport>,
    pub scaleway_modal_open: bool,

    pub machine_resources: Option<MachineResources>,
    pub processes: Vec<ProcessInfo>,
    pub discovered_commands: Vec<DiscoveredCommand>,
    pub selected_process_id: Option<String>,
    pub process_logs: Vec<ProcessJournalEntry>,
    pub autokill_policy: Option<AutoKillPolicy>,
    pub autokill_events: Vec<AutoKillEvent>,
    pub autokill_modal_open: bool,
    pub env_profiles: Vec<EnvironmentProfile>,
    pub env_modal_open: bool,
    pub debug_drawer_open: bool,
    pub debug_viewport: PreviewViewport,
    pub debug_preview_url: String,

    pub engines_realtime: Vec<EngineRealtimeStatus>,
    pub engine_category: EngineCategoryFilter,
    pub engine_search: String,
    pub engine_logs_title: Option<String>,
    pub engine_logs_body: Option<String>,

    pub multi_workspaces: Vec<MultiRepoWorkspace>,
    pub selected_workspace_id: Option<String>,
    pub multi_status: Option<MultiRepoStatus>,
    pub multi_batch_report: Option<BatchReport>,

    pub feedback: Option<String>,
}
