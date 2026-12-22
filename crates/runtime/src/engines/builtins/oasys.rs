//! Read-only Oasys integration for local development environments.

use crate::{
    Result, command,
    engines::traits::{EngineContext, ToolingEngine},
};
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use worklens_core::{
    EngineKind, EngineRealtimeInstance, EngineRealtimeStatus, Repository, ToolStatus,
};

const OASYS_STATUS_COMMANDS: [(&str, &[&str]); 13] = [
    ("doctor", &["doctor"]),
    ("manifest-validate", &["validate", "--file", "oasys.yaml"]),
    ("service-status", &["service", "status"]),
    ("cluster-status", &["cluster", "status"]),
    ("cri-status", &["cri", "status"]),
    (
        "cri-recover-network-dry-run",
        &["cri", "recover-network", "--dry-run"],
    ),
    ("platform-status", &["platform", "status"]),
    ("platform-tools", &["platform", "tools"]),
    ("gateway-routes", &["gateway", "routes"]),
    ("dns-list", &["dns", "list"]),
    ("state-status", &["state", "status"]),
    ("auth-whoami", &["auth", "whoami"]),
    (
        "env-apply-dry-run",
        &["env", "apply", "--file", "oasys.yaml", "--dry-run"],
    ),
];

pub struct OasysEngine;

#[async_trait]
impl ToolingEngine for OasysEngine {
    fn id(&self) -> &str {
        "oasys"
    }

    fn name(&self) -> &str {
        "Oasys Local Development Platform"
    }

    fn kind(&self) -> EngineKind {
        EngineKind::Oasys
    }

    fn binaries(&self) -> Vec<String> {
        vec!["oasys".into()]
    }

    fn manifest_patterns(&self) -> Vec<String> {
        vec!["oasys.yaml".into()]
    }

    fn supported_actions(&self) -> Vec<String> {
        OASYS_STATUS_COMMANDS
            .iter()
            .map(|(action, _)| (*action).into())
            .collect()
    }

    async fn detect(&self, root: &Path) -> Result<bool> {
        if root.join("oasys.yaml").is_file() {
            return Ok(true);
        }
        Ok(command::run(&PathBuf::from("/"), "oasys", &["--version"])
            .await
            .is_ok())
    }

    async fn diagnose(&self) -> ToolStatus {
        let output = command::run(&PathBuf::from("/"), "oasys", &["--version"]).await;
        ToolStatus {
            tool: "oasys".into(),
            available: output.is_ok(),
            version: output
                .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
                .unwrap_or_else(|error| error.to_string()),
        }
    }

    async fn collect_realtime_status(
        &self,
        repo: Option<&Repository>,
    ) -> Result<Option<EngineRealtimeStatus>> {
        let diagnostic = self.diagnose().await;
        if !diagnostic.available {
            return Ok(Some(unavailable_status(self, diagnostic.version)));
        }

        let root = repo
            .map(|repository| PathBuf::from(&repository.path))
            .unwrap_or_else(|| PathBuf::from("/"));
        let report = command::run(&root, "oasys", &["doctor", "--json"]).await;
        let mut instances = manifest_instance(&root).into_iter().collect::<Vec<_>>();
        instances.extend(
            report
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|value| value["checks"].as_array().cloned())
                .unwrap_or_default()
                .iter()
                .map(|check| EngineRealtimeInstance {
                    id: check["name"].as_str().unwrap_or("unknown").to_owned(),
                    name: check["name"].as_str().unwrap_or("unknown").to_owned(),
                    status: check["status"].as_str().unwrap_or("unknown").to_owned(),
                    image: check["detail"].as_str().unwrap_or("").to_owned(),
                    created_at: String::new(),
                    ports: Vec::new(),
                    cpu_percent: None,
                    memory_usage_bytes: None,
                    memory_limit_bytes: None,
                }),
        );
        let healthy = instances
            .iter()
            .filter(|check| check.status == "ok")
            .count();
        let is_running = instances
            .iter()
            .any(|check| check.name == "container apiserver" && check.status == "ok");
        let summary = if instances.is_empty() {
            "Oasys doctor did not return a diagnostic report".into()
        } else {
            format!(
                "{healthy} healthy diagnostics · {} Oasys resources",
                instances.len()
            )
        };

        Ok(Some(EngineRealtimeStatus {
            engine_id: self.id().into(),
            engine_name: self.name().into(),
            kind: self.kind(),
            available: true,
            is_running,
            version: diagnostic.version,
            endpoint_or_context: "~/.oasys".into(),
            instances,
            summary,
            updated_at: worklens_core::now(),
        }))
    }

    async fn execute_action(
        &self,
        repo: &Repository,
        action: &str,
        _params: &serde_json::Value,
        _context: &EngineContext,
    ) -> Result<serde_json::Value> {
        let args = OASYS_STATUS_COMMANDS
            .iter()
            .find_map(|(name, args)| (*name == action).then_some(*args))
            .ok_or_else(|| crate::error(format!("Unsupported Oasys action: {action}")))?;
        let output = command::run(Path::new(&repo.path), "oasys", args).await?;
        Ok(
            serde_json::json!({ "action": action, "output": String::from_utf8_lossy(&output).trim() }),
        )
    }
}

fn manifest_instance(root: &Path) -> Option<EngineRealtimeInstance> {
    let path = root.join("oasys.yaml");
    let content = std::fs::read(&path).ok()?;
    let manifest = serde_yaml_ng::from_slice::<serde_yaml_ng::Value>(&content).ok()?;
    let project = manifest["project"].as_str().unwrap_or("Oasys project");
    let environment = manifest["environment"].as_str().unwrap_or("default");
    let tld = manifest["tld"].as_str().unwrap_or("oasys");
    Some(EngineRealtimeInstance {
        id: "manifest".into(),
        name: format!("{project} ({environment})"),
        status: "declared".into(),
        image: format!("oasys.yaml · .{tld}"),
        created_at: String::new(),
        ports: Vec::new(),
        cpu_percent: None,
        memory_usage_bytes: None,
        memory_limit_bytes: None,
    })
}

fn unavailable_status(engine: &OasysEngine, version: String) -> EngineRealtimeStatus {
    EngineRealtimeStatus {
        engine_id: engine.id().into(),
        engine_name: engine.name().into(),
        kind: engine.kind(),
        available: false,
        is_running: false,
        version,
        endpoint_or_context: "~/.oasys".into(),
        instances: Vec::new(),
        summary: "Oasys CLI not found on system PATH".into(),
        updated_at: worklens_core::now(),
    }
}
