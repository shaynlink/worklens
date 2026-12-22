use tempfile::tempdir;
use worklens_core::{EngineKind, Repository};
use worklens_runtime::{
    engines::{EngineRegistry, builtins},
    permissions::PermissionManager,
};

#[tokio::test]
async fn test_realtime_engines_registration_and_discovery() {
    let registry = EngineRegistry::new();
    builtins::register_all(&registry);

    let oci = registry.get("oci").expect("oci engine must be registered");
    assert_eq!(oci.id(), "oci");
    assert_eq!(oci.kind(), EngineKind::Container);
    assert!(oci.binaries().contains(&"podman".to_string()));

    let apple = registry
        .get("apple-container")
        .expect("apple-container engine must be registered");
    assert_eq!(apple.id(), "apple-container");
    assert_eq!(apple.kind(), EngineKind::Container);

    let oasys = registry
        .get("oasys")
        .expect("oasys engine must be registered");
    assert_eq!(oasys.id(), "oasys");
    assert_eq!(oasys.kind(), EngineKind::Oasys);
    assert!(oasys.binaries().contains(&"oasys".to_string()));
    assert!(
        oasys
            .supported_actions()
            .contains(&"gateway-routes".to_string())
    );
    assert!(
        oasys
            .supported_actions()
            .contains(&"env-apply-dry-run".to_string())
    );
    assert!(
        oasys
            .supported_actions()
            .contains(&"cri-recover-network-dry-run".to_string())
    );
}

#[tokio::test]
async fn test_realtime_status_collection() {
    let registry = EngineRegistry::new();
    builtins::register_all(&registry);

    let dir = tempdir().unwrap();
    let repo = Repository {
        id: "repo_test".into(),
        name: "test-repo".into(),
        path: dir.path().to_string_lossy().to_string(),
        common_dir: dir.path().join(".git").to_string_lossy().to_string(),
        trusted: true,
    };

    // Test realtime_list collects without hanging or blocking
    let realtime_statuses = registry.realtime_list(Some(&repo)).await;
    assert!(!realtime_statuses.is_empty());

    let oasys_status = realtime_statuses.iter().find(|s| s.engine_id == "oasys");
    assert!(oasys_status.is_some(), "oasys status must be collected");
    assert_eq!(oasys_status.unwrap().kind, EngineKind::Oasys);

    let oci_status = registry.realtime_status("oci", Some(&repo)).await.unwrap();
    assert_eq!(oci_status.engine_id, "oci");
}

#[tokio::test]
async fn test_oasys_detection_with_manifest() {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("oasys.yaml"), "project: worklens\n").unwrap();

    let registry = EngineRegistry::new();
    builtins::register_all(&registry);

    let oasys = registry.get("oasys").unwrap();
    assert!(
        oasys.detect(dir.path()).await.unwrap(),
        "Oasys must be detected from oasys.yaml"
    );
}

#[tokio::test]
async fn test_engine_permissions_and_mutating_actions() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("perms.sqlite3");
    let pm = PermissionManager::open(&db_path).unwrap();

    let registry = EngineRegistry::new();
    builtins::register_all(&registry);

    // Untrusted repository
    let untrusted_repo = Repository {
        id: "repo_untrusted".into(),
        name: "untrusted-repo".into(),
        path: dir.path().to_string_lossy().to_string(),
        common_dir: dir.path().join(".git").to_string_lossy().to_string(),
        trusted: false,
    };

    // Even the Worklens system caller cannot execute tools for an untrusted repository.
    let res = registry
        .execute(
            "oasys",
            "doctor",
            &serde_json::json!({}),
            &untrusted_repo,
            "worklens",
            &pm,
        )
        .await;

    assert!(res.is_err(), "Untrusted repository command must be denied");

    let trusted_repo = Repository {
        trusted: true,
        ..untrusted_repo
    };
    let res = registry
        .execute(
            "oasys",
            "not-a-command",
            &serde_json::json!({}),
            &trusted_repo,
            "worklens",
            &pm,
        )
        .await;
    assert!(
        res.unwrap_err()
            .to_string()
            .contains("Unsupported Oasys action"),
        "The Worklens Oasys caller should reach the builtin action dispatcher"
    );
}
