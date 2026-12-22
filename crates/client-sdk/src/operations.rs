//! Typed convenience wrappers over Worklens protocol [`Operation`] variants.

use serde_json::{Value, json};
use worklens_core::Operation;

use crate::{Result, WorklensClient};

impl WorklensClient {
    /// Opens and indexes a workspace path via `Operation::Open`.
    pub async fn open_workspace(&self, repository: &str) -> Result<Value> {
        self.request(Operation::Open, Some(repository), json!({}))
            .await
    }

    /// Lists recently opened workspaces stored in LiliaDB.
    pub async fn recent_workspaces(&self) -> Result<Value> {
        self.request(Operation::Recent, None, json!({})).await
    }

    /// Marks or checks trust on a repository (`Operation::Trust`).
    pub async fn trust_workspace(&self, repository: &str, trusted: bool) -> Result<Value> {
        self.request(
            Operation::Trust,
            Some(repository),
            json!({ "trusted": trusted }),
        )
        .await
    }

    /// Fetches workspace status summary (`Operation::Status`).
    pub async fn workspace_status(&self, repository: &str) -> Result<Value> {
        self.request(Operation::Status, Some(repository), json!({}))
            .await
    }

    /// Fetches workspace diagnostics (`Operation::Doctor`).
    pub async fn doctor(&self, repository: Option<&str>) -> Result<Value> {
        self.request(Operation::Doctor, repository, json!({})).await
    }

    /// Reads persisted preferences (`Operation::PreferencesGet`) for `key`.
    pub async fn preferences_get(&self, key: &str) -> Result<Value> {
        self.request(Operation::PreferencesGet, None, json!({ "key": key }))
            .await
    }

    /// Saves persisted preferences (`Operation::PreferencesSet`) for `key`.
    pub async fn preferences_set(&self, key: &str, value: Value) -> Result<Value> {
        self.request(
            Operation::PreferencesSet,
            None,
            json!({ "key": key, "value": value }),
        )
        .await
    }

    /// Searches projects, documents, agents, notes, and logs (`Operation::Search`).
    pub async fn search(&self, repository: &str, query: &str) -> Result<Value> {
        self.request(
            Operation::Search,
            Some(repository),
            json!({ "query": query }),
        )
        .await
    }

    /// Computes folder sizes breakdown (`Operation::FolderSizes`).
    pub async fn folder_sizes(&self, repository: &str, include_hidden: bool) -> Result<Value> {
        self.request(
            Operation::FolderSizes,
            Some(repository),
            json!({ "includeHidden": include_hidden }),
        )
        .await
    }

    /// Lists multi-repo groups (`Operation::MultiRepoList`).
    pub async fn multi_repo_list(&self) -> Result<Value> {
        self.request(Operation::MultiRepoList, None, json!({}))
            .await
    }

    /// Lists saved network/transport configuration profiles.
    pub async fn config_profiles(&self) -> Result<Value> {
        self.request(Operation::ConfigProfileList, None, json!({}))
            .await
    }

    /// Returns live status for `sock`, `pipe`, `api`, and `mcp` transports.
    pub async fn transports_status(&self) -> Result<Value> {
        self.request(Operation::TransportsStatus, None, json!({}))
            .await
    }

    /// Lists plugin permission grants and recent audit logs.
    pub async fn permission_grants(&self) -> Result<Value> {
        self.request(Operation::PermissionGrantsList, None, json!({}))
            .await
    }

    /// Lists installed plugins.
    pub async fn plugins_list(&self) -> Result<Value> {
        self.request(Operation::PluginList, None, json!({})).await
    }

    /// Lists available execution engines.
    pub async fn engines_list(&self) -> Result<Value> {
        self.request(Operation::EnginesList, None, json!({})).await
    }
}
