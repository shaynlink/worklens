use ferro_sdk::Application;
use serde_json::json;
use worklens_core::Operation;
use worklens_desktop_core::effects::DesktopEffect;
use worklens_desktop_core::events::DesktopEvent;
use worklens_desktop_core::{
    ActivePage, CloudTab, EngineCategoryFilter, OpsEvent, PreviewViewport, WorklensApp,
};

#[test]
fn ops_navigation_and_cloud_process_engine_workspace_transitions() {
    let mut state = WorklensApp::initial_state();
    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::OpenWorkspace("/tmp/demo-ws".to_owned()),
    );

    let cloud_fx = WorklensApp::reduce(&mut state, DesktopEvent::Navigate(ActivePage::Cloud));
    assert_eq!(state.active_page, ActivePage::Cloud);
    assert!(cloud_fx.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::CloudScan,
            ..
        }
    )));

    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::CloudSelectTab(CloudTab::ScalewayLive)),
    );
    assert_eq!(state.ops.cloud_tab, CloudTab::ScalewayLive);

    let scw_fx = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::CloudSaveScalewayAuth {
            secret_key: "scw-secret-placeholder".to_owned(),
            project_id: "proj-123".to_owned(),
        }),
    );
    assert!(scw_fx.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::ScalewayAuthSet,
            ..
        }
    )));

    let proc_fx = WorklensApp::reduce(&mut state, DesktopEvent::Navigate(ActivePage::Processes));
    assert!(proc_fx.iter().any(|e| matches!(
        e,
        DesktopEffect::QueryBackend {
            operation: Operation::MachineResourcesGet,
            ..
        }
    )));

    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::ProcessOpenDebug("proc-1".to_owned())),
    );
    assert!(state.ops.debug_drawer_open);
    assert_eq!(state.ops.debug_preview_url, "http://localhost:5173");

    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::ProcessSetViewport(PreviewViewport::Mobile)),
    );
    assert_eq!(state.ops.debug_viewport.width_px(), Some(375.0));

    let eng_fx = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::EngineSelectCategory(EngineCategoryFilter::Oasys)),
    );
    assert!(eng_fx.is_empty());
    assert_eq!(state.ops.engine_category, EngineCategoryFilter::Oasys);

    let oasys_fx = WorklensApp::reduce(
        &mut state,
        DesktopEvent::Ops(OpsEvent::EngineExecuteAction {
            engine_id: "oasys".to_owned(),
            action: "doctor".to_owned(),
            instance_id: String::new(),
        }),
    );
    assert!(oasys_fx.iter().any(|effect| matches!(
        effect,
        DesktopEffect::QueryBackend { operation: Operation::EngineExecute, params, .. }
        if params["callerId"] == "worklens" && params["action"] == "doctor"
    )));

    let _ = WorklensApp::reduce(
        &mut state,
        DesktopEvent::BackendCompleted {
            request_id: 99,
            operation: Operation::MultiRepoList,
            result: Ok(json!([{
                "id": "ws-1",
                "name": "Group One",
                "description": null,
                "repos": [],
                "createdAt": "2026-11-25T00:00:00Z",
                "updatedAt": "2026-11-25T00:00:00Z"
            }])),
        },
    );
    assert_eq!(state.ops.selected_workspace_id.as_deref(), Some("ws-1"));
}
