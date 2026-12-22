use ferro_sdk::Application;
use serde_json::json;
use worklens_core::{Graph, Operation, Project};
use worklens_desktop_core::WorklensApp;
use worklens_desktop_core::effects::DesktopEffect;
use worklens_desktop_core::events::DesktopEvent;
use worklens_desktop_core::reducer_graph::compute_diff_stats;
use worklens_desktop_core::state::{ActivePage, DialogKind, SettingsSection};
use worklens_desktop_core::theme::ThemeMode;

#[test]
fn launch_loads_recent_preferences_and_multi_repo_groups() {
    let mut state = WorklensApp::initial_state();
    let effects = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Lifecycle(ferro_sdk::Lifecycle::Launched),
    );
    assert_eq!(effects.len(), 4);
    assert!(matches!(state.active_page, ActivePage::Welcome));
}

#[test]
fn opening_workspace_switches_to_overview_and_parses_search_and_folder_sizes() {
    let mut state = WorklensApp::initial_state();
    let effects = WorklensApp::reduce(
        &mut state,
        DesktopEvent::OpenWorkspace("/tmp/demo-repo".to_owned()),
    );
    assert_eq!(state.repository.as_deref(), Some("/tmp/demo-repo"));
    assert_eq!(state.active_page, ActivePage::Overview);
    assert!(effects.iter().any(
        |effect| matches!(effect, DesktopEffect::WatchRepository(p) if p == "/tmp/demo-repo")
    ));

    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::BackendCompleted {
            request_id: 2,
            operation: Operation::Search,
            result: Ok(json!({
                "scope": "local project names",
                "projects": [{ "name": "core-lib", "kind": "lib" }],
                "documents": [{ "path": "docs/arch.md" }],
                "agents": []
            })),
        },
    );
    assert_eq!(state.search_hits.len(), 2);
    assert_eq!(
        state.search_hits[1].reveal_path.as_deref(),
        Some("docs/arch.md")
    );

    let fs_effects =
        WorklensApp::reduce(&mut state, DesktopEvent::SetDialog(DialogKind::FolderSizes));
    assert!(fs_effects.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::FolderSizes,
            ..
        }
    )));
}

#[test]
fn settings_sections_and_theme_emit_expected_backend_requests() {
    let mut state = WorklensApp::initial_state();
    let effects = WorklensApp::reduce(&mut state, DesktopEvent::SetThemeMode(ThemeMode::Dark));
    assert!(state.palette().is_dark);
    assert!(effects.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::PreferencesSet,
            params,
            ..
        } if params["key"] == json!("appearance")
    )));

    let sec_effects = WorklensApp::reduce(
        &mut state,
        DesktopEvent::SelectSettingsSection(SettingsSection::TransportsAndEndpoints),
    );
    assert!(sec_effects.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::TransportsStatus,
            ..
        }
    )));
}

#[test]
fn graph_backend_schedules_layout_and_caches_component_metadata() {
    let mut state = WorklensApp::initial_state();
    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::OpenWorkspace("/tmp/repo".to_owned()),
    );

    let graph = Graph {
        nodes: vec![Project {
            id: "cargo:core".to_owned(),
            name: "core".to_owned(),
            root: "crates/core".to_owned(),
            kind: "crate".to_owned(),
            ecosystem: "cargo".to_owned(),
            manifest: "crates/core/Cargo.toml".to_owned(),
            external: false,
            targets: vec!["build".to_owned()],
            features: vec![],
        }],
        edges: vec![],
        sources: vec![],
        components: vec![],
    };

    let effects = WorklensApp::reduce(
        &mut state,
        DesktopEvent::BackendCompleted {
            request_id: 1,
            operation: Operation::Graph,
            result: Ok(serde_json::to_value(graph).expect("graph json")),
        },
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, DesktopEffect::ComputeDagLayout { .. }))
    );

    let sel_effects = WorklensApp::reduce(
        &mut state,
        DesktopEvent::SelectComponent(Some("cargo:core".to_owned())),
    );
    assert!(sel_effects.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::ComponentMetadata,
            ..
        }
    )));

    let (add, del) = compute_diff_stats(
        "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new\n+more\n",
    );
    assert_eq!((add, del), (2, 1));
}
