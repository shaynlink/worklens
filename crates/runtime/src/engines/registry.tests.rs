use super::*;
use std::path::Path;
use worklens_core::{EngineKind, EngineRealtimeStatus, ToolStatus};

struct FailingEngine;

#[async_trait::async_trait]
impl ToolingEngine for FailingEngine {
    fn id(&self) -> &str {
        "failing"
    }
    fn name(&self) -> &str {
        "Failing"
    }
    fn kind(&self) -> EngineKind {
        EngineKind::Container
    }
    fn binaries(&self) -> Vec<String> {
        Vec::new()
    }
    fn manifest_patterns(&self) -> Vec<String> {
        Vec::new()
    }
    fn supported_actions(&self) -> Vec<String> {
        Vec::new()
    }
    async fn detect(&self, _root: &Path) -> Result<bool> {
        Ok(false)
    }
    async fn diagnose(&self) -> ToolStatus {
        ToolStatus {
            tool: "failing".into(),
            available: false,
            version: String::new(),
        }
    }
    async fn collect_realtime_status(
        &self,
        _repo: Option<&Repository>,
    ) -> Result<Option<EngineRealtimeStatus>> {
        Err(error("probe failed"))
    }
}

#[tokio::test]
async fn realtime_list_reports_failed_probes_as_unavailable() {
    let registry = EngineRegistry::new();
    registry.register(Arc::new(FailingEngine));

    let statuses = registry.realtime_list(None).await;

    assert_eq!(statuses.len(), 1);
    let status = &statuses[0];
    assert_eq!(status.engine_id, "failing");
    assert_eq!(status.kind, EngineKind::Container);
    assert!(!status.available);
    assert!(!status.is_running);
    assert!(status.summary.contains("probe failed"));
}
