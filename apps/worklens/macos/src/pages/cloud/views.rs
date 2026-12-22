//! Cloud secondary panels: Resources & Config, CI/CD pipelines, IaC HCL modules & variables, Scaleway Live.

use ferro_macos_runtime::MacosEventSender;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_core::CloudProvider;
use worklens_desktop_core::{CloudTab, DesktopEvent, DesktopState, OpsEvent};
use worklens_ui_kit::containers::{FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

pub(crate) fn render_cloud_list_tab(
    mtm: MainThreadMarker,
    scroll: &ScrollContainer,
    state: &DesktopState,
    theme: &UiTheme,
    sender: &MacosEventSender<DesktopEvent>,
    action_btns: &mut Vec<ActionButton>,
) {
    let tab = state.ops.cloud_tab;
    let provider_filter = &state.ops.cloud_provider_filter;
    let scan = state.ops.cloud_scan.as_ref();
    let live = state.ops.scaleway_live.as_ref();
    let doc = scroll.document_view();
    for sub in doc.subviews().to_vec() {
        sub.removeFromSuperview();
    }
    action_btns.clear();

    let w = doc.frame().size.width.max(460.0);
    let mut y = 8.0;

    let add_hdr = |txt: &str, y: &mut f64| {
        let lbl = make_label(mtm, txt, &UiTheme::heading_font(13.5), &theme.text_primary);
        lbl.setFrame(NSRect::new(
            NSPoint::new(8.0, *y),
            NSSize::new(w - 16.0, 20.0),
        ));
        doc.addSubview(&lbl);
        *y += 24.0;
    };
    let add_row = |txt: &str, color: &objc2_app_kit::NSColor, y: &mut f64| {
        let lbl = make_mono_label(mtm, txt, 11.5, color);
        lbl.setFrame(NSRect::new(
            NSPoint::new(10.0, *y),
            NSSize::new(w - 20.0, 18.0),
        ));
        doc.addSubview(&lbl);
        *y += 20.0;
    };

    match tab {
        CloudTab::Topology => {}
        CloudTab::Resources => {
            let Some(s) = scan else {
                add_row(
                    "Run Cloud Scan to inspect discovered resources.",
                    &theme.text_muted,
                    &mut y,
                );
                scroll.set_document_height(240.0);
                return;
            };
            add_hdr(&format!("Cloud Resources ({})", s.resources.len()), &mut y);
            for r in s
                .resources
                .iter()
                .filter(|res| provider_matches(&res.provider, provider_filter))
                .take(160)
            {
                let env = r.environment.as_deref().unwrap_or("-");
                let reg = r.region.as_deref().unwrap_or("-");
                add_row(
                    &format!(
                        "[{:?}/{:?}] {} ({})  env={env}  reg={reg}  @ {}:{}",
                        r.provider,
                        r.category,
                        r.name,
                        r.resource_type,
                        r.source_file,
                        r.line_number.unwrap_or(0)
                    ),
                    &theme.text_secondary,
                    &mut y,
                );
            }
            if !s.variables.is_empty() || !s.outputs.is_empty() {
                y += 8.0;
                add_hdr(
                    &format!(
                        "Variables ({}) & Outputs ({})",
                        s.variables.len(),
                        s.outputs.len()
                    ),
                    &mut y,
                );
                for v in s.variables.iter().take(40) {
                    let val = if v.sensitive {
                        "[SENSITIVE]".to_owned()
                    } else {
                        v.default_value
                            .clone()
                            .unwrap_or_else(|| "<required>".to_owned())
                    };
                    add_row(
                        &format!(
                            "var.{} : {} = {val}",
                            v.name,
                            v.var_type.as_deref().unwrap_or("any")
                        ),
                        &theme.text_muted,
                        &mut y,
                    );
                }
                for o in s.outputs.iter().take(40) {
                    add_row(
                        &format!("output.{} ({})", o.name, o.source_file),
                        &theme.accent,
                        &mut y,
                    );
                }
            }
        }
        CloudTab::Cicd => {
            let Some(s) = scan else {
                add_row(
                    "No CI/CD deployment workflows discovered yet.",
                    &theme.text_muted,
                    &mut y,
                );
                scroll.set_document_height(240.0);
                return;
            };
            add_hdr(
                &format!("Deployment Workflows & Pipelines ({})", s.pipelines.len()),
                &mut y,
            );
            for p in &s.pipelines {
                add_row(
                    &format!(
                        "{}  ({})  triggers=[{}]  envs=[{}]",
                        p.name,
                        p.file_path,
                        p.triggers.join(","),
                        p.environments.join(",")
                    ),
                    &theme.text_primary,
                    &mut y,
                );
                if !p.deploy_jobs.is_empty() {
                    add_row(
                        &format!("   jobs: {}", p.deploy_jobs.join(", ")),
                        &theme.accent,
                        &mut y,
                    );
                }
            }
            if s.pipelines.is_empty() {
                add_row(
                    "No deployment workflows detected.",
                    &theme.text_muted,
                    &mut y,
                );
            }
        }
        CloudTab::Iac => {
            let Some(s) = scan else {
                add_row(
                    "No Terraform / OpenTofu modules scanned.",
                    &theme.text_muted,
                    &mut y,
                );
                scroll.set_document_height(240.0);
                return;
            };
            add_hdr(
                &format!(
                    "IaC Modules ({}) & State Backends ({})",
                    s.modules.len(),
                    s.backends.len()
                ),
                &mut y,
            );
            for m in &s.modules {
                add_row(
                    &format!(
                        "module \"{}\" -> {} ({})",
                        m.name,
                        m.source,
                        m.version.as_deref().unwrap_or("unpinned")
                    ),
                    &theme.text_secondary,
                    &mut y,
                );
            }
            for b in &s.backends {
                add_row(
                    &format!(
                        "backend \"{}\" -> {} ({})",
                        b.backend_type,
                        b.bucket_or_path.as_deref().unwrap_or("-"),
                        b.source_file
                    ),
                    &theme.accent,
                    &mut y,
                );
            }
            if !s.warnings.is_empty() {
                y += 8.0;
                add_hdr("Scanner Warnings", &mut y);
                for warn in &s.warnings {
                    add_row(warn, &theme.warning, &mut y);
                }
            }
        }
        CloudTab::ScalewayLive => {
            let fs = sender.clone();
            let fetch_btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(8.0, y), NSSize::new(156.0, 26.0)),
                "Fetch Scaleway Live",
                ButtonStyle::Primary,
                theme,
                move || fs.dispatch(DesktopEvent::Ops(OpsEvent::CloudFetchScalewayLive)),
            );
            doc.addSubview(fetch_btn.view());
            action_btns.push(fetch_btn);
            y += 34.0;

            let rep = live.or_else(|| scan.and_then(|s| s.scaleway_live.as_ref()));
            let Some(r) = rep else {
                add_row(
                    "Configure Scaleway Secret Key (Keychain) and click Fetch Scaleway Live.",
                    &theme.text_muted,
                    &mut y,
                );
                scroll.set_document_height(240.0);
                return;
            };
            if let Some(err) = &r.error {
                add_row(&format!("Error: {err}"), &theme.destructive, &mut y);
            }
            add_row(
                &format!(
                    "Connected: {}  auth={}  project={}  fetched={}",
                    r.connected,
                    r.auth_source,
                    r.project_id.as_deref().unwrap_or("-"),
                    r.fetched_at
                ),
                if r.connected {
                    &theme.success
                } else {
                    &theme.warning
                },
                &mut y,
            );
            add_hdr(
                &format!(
                    "Instances ({}) · Databases ({}) · K8s ({}) · VPCs ({})",
                    r.servers.len(),
                    r.databases.len(),
                    r.k8s_clusters.len(),
                    r.private_networks.len()
                ),
                &mut y,
            );
            for srv in &r.servers {
                add_row(
                    &format!(
                        "[Instance] {}  {}  zone={}  ip={}",
                        srv.name,
                        srv.status,
                        srv.zone,
                        srv.public_ip.as_deref().unwrap_or("-")
                    ),
                    &theme.text_secondary,
                    &mut y,
                );
            }
            for db in &r.databases {
                add_row(
                    &format!(
                        "[DB] {} ({})  {}  region={}",
                        db.name, db.engine, db.status, db.region
                    ),
                    &theme.text_secondary,
                    &mut y,
                );
            }
            for k8s in &r.k8s_clusters {
                add_row(
                    &format!(
                        "[K8s] {} v{}  nodes={}  {}",
                        k8s.name, k8s.version, k8s.node_count, k8s.status
                    ),
                    &theme.accent,
                    &mut y,
                );
            }
            for net in &r.private_networks {
                add_row(
                    &format!(
                        "[VPC] {} ({})  subnets={}",
                        net.name,
                        net.region,
                        net.subnets.join(",")
                    ),
                    &theme.text_muted,
                    &mut y,
                );
            }
        }
    }
    let _touch: Option<&FlippedView> = None;
    scroll.set_document_height(y.max(240.0));
}

fn provider_matches(provider: &CloudProvider, filter: &str) -> bool {
    match filter {
        "" | "all" => true,
        "aws" => matches!(provider, CloudProvider::Aws),
        "gcp" => matches!(provider, CloudProvider::Gcp),
        "scaleway" => matches!(provider, CloudProvider::Scaleway),
        "azure" => matches!(provider, CloudProvider::Azure),
        _ => true,
    }
}
