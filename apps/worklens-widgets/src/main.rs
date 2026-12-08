//! Worklens Widgets: native macOS `NSStatusItem` Menu Bar popover + Floating Desktop HUD.

use ferro_macos_runtime::status_bar::{StatusBarConfig, StatusBarController};
use ferro_macos_runtime::{MacosCapabilities, MacosEventSender, MacosHost, run};
use ferro_sdk::{
    AppEventProxy, Application, ApplicationDescriptor, Lifecycle, MenuItem, MenuSection,
    MenuShortcut, WindowDescriptor, WindowId, WindowStyle,
};
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearanceNameDarkAqua, NSApplication, NSAutoresizingMaskOptions, NSTextField,
    NSViewController, NSWindow,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::{Value, json};
use worklens_client_sdk::WorklensClient;
use worklens_core::{EngineRealtimeStatus, MachineResources, Operation, ProcessInfo};
use worklens_desktop_core::theme::ThemePalette;
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::target_action::ActionTarget;
use worklens_ui_kit::theme::UiTheme;

#[derive(Clone, Debug, Default)]
pub struct WidgetsState {
    pub is_dark: bool,
    pub always_on_top: bool,
    pub toggle_popover_seq: u64,
    pub resources: Option<MachineResources>,
    pub repos: Vec<String>,
    pub processes: Vec<ProcessInfo>,
    pub engines: Vec<EngineRealtimeStatus>,
}

#[derive(Clone, Debug)]
pub enum WidgetsEvent {
    Lifecycle(Lifecycle),
    SystemDark(bool),
    RefreshTelemetry,
    TogglePopover,
    ToggleAlwaysOnTop,
    TelemetryLoaded {
        resources: Option<MachineResources>,
        repos: Vec<String>,
        processes: Vec<ProcessInfo>,
        engines: Vec<EngineRealtimeStatus>,
    },
}

#[derive(Clone, Debug)]
pub enum WidgetsEffect {
    FetchTelemetry,
    SetAlwaysOnTop(bool),
}

pub struct WorklensWidgetsApp;

impl Application for WorklensWidgetsApp {
    type State = WidgetsState;
    type Event = WidgetsEvent;
    type Effect = WidgetsEffect;

    fn descriptor() -> ApplicationDescriptor {
        ApplicationDescriptor::new("Worklens Widgets", "dev.worklens.widgets")
    }

    fn initial_state() -> Self::State {
        WidgetsState {
            is_dark: true,
            always_on_top: true,
            ..Default::default()
        }
    }

    fn reduce(state: &mut Self::State, event: Self::Event) -> Vec<Self::Effect> {
        match event {
            WidgetsEvent::Lifecycle(Lifecycle::Launched) | WidgetsEvent::RefreshTelemetry => {
                vec![WidgetsEffect::FetchTelemetry]
            }
            WidgetsEvent::SystemDark(dark) => {
                state.is_dark = dark;
                vec![]
            }
            WidgetsEvent::TogglePopover => {
                state.toggle_popover_seq = state.toggle_popover_seq.saturating_add(1);
                vec![]
            }
            WidgetsEvent::ToggleAlwaysOnTop => {
                state.always_on_top = !state.always_on_top;
                vec![WidgetsEffect::SetAlwaysOnTop(state.always_on_top)]
            }
            WidgetsEvent::TelemetryLoaded {
                resources,
                repos,
                processes,
                engines,
            } => {
                state.resources = resources;
                state.repos = repos;
                state.processes = processes;
                state.engines = engines;
                vec![]
            }
            WidgetsEvent::Lifecycle(_) => vec![],
        }
    }
}

struct WidgetsHost {
    client: WorklensClient,
    proxy: Option<AppEventProxy<WidgetsEvent>>,
    mtm: Option<MainThreadMarker>,
    status_bar: Option<StatusBarController>,
    _status_target: Option<Retained<ActionTarget>>,
    popover_vc: Option<Retained<NSViewController>>,
    popover_lbl: Option<Retained<NSTextField>>,
    hud_card: Option<CardView>,
    hud_scroll: Option<ScrollContainer>,
    pin_btn: Option<ActionButton>,
    _sync_btn: Option<ActionButton>,
    last_popover_seq: u64,
    last_hud_key: String,
}

impl WidgetsHost {
    fn detect_dark(mtm: MainThreadMarker) -> bool {
        let app = NSApplication::sharedApplication(mtm);
        let name = app.effectiveAppearance().name().to_string();
        let dark = unsafe { NSAppearanceNameDarkAqua }.to_string();
        name.contains(&dark) || name.contains("Dark")
    }
}

impl MacosHost<WorklensWidgetsApp> for WidgetsHost {
    fn main_window_descriptor(&self) -> WindowDescriptor {
        WindowDescriptor::new(WindowId::main(), "Worklens HUD")
            .size(380.0, 440.0)
            .min_size(320.0, 300.0)
            .always_on_top(true)
            .style(WindowStyle::Overlay {
                traffic_light_offset: Some((16.0, 18.0)),
            })
    }

    fn build(&mut self, _w: &NSWindow, _mtm: MainThreadMarker, _s: MacosEventSender<WidgetsEvent>) {
    }

    fn build_window(
        &mut self,
        id: &WindowId,
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<WidgetsEvent>,
        proxy: AppEventProxy<WidgetsEvent>,
    ) {
        if !id.is_main() {
            return;
        }
        self.mtm = Some(mtm);
        self.proxy = Some(proxy);
        let dark = Self::detect_dark(mtm);
        sender.dispatch(WidgetsEvent::SystemDark(dark));

        let theme = UiTheme::from_palette(ThemePalette::for_appearance(dark));
        let bounds = window.contentView().map_or_else(
            || NSRect::new(NSPoint::ZERO, NSSize::new(380.0, 440.0)),
            |v| v.bounds(),
        );
        let root = FlippedView::new(mtm, bounds);
        root.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        root.setWantsLayer(true);
        if let Some(layer) = root.layer() {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }

        let hud_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, 38.0),
                NSSize::new(bounds.size.width - 20.0, bounds.size.height - 48.0),
            ),
            &theme,
        );
        hud_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let ps = sender.clone();
        let pin_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(82.0, 8.0), NSSize::new(88.0, 24.0)),
            "HUD: Pinned",
            ButtonStyle::Secondary,
            &theme,
            move || ps.dispatch(WidgetsEvent::ToggleAlwaysOnTop),
        );
        let ss = sender.clone();
        let sync_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(178.0, 8.0), NSSize::new(86.0, 24.0)),
            "Sync Now",
            ButtonStyle::Primary,
            &theme,
            move || ss.dispatch(WidgetsEvent::RefreshTelemetry),
        );
        root.addSubview(pin_btn.view());
        root.addSubview(sync_btn.view());

        let hud_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, 10.0),
                NSSize::new(bounds.size.width - 40.0, bounds.size.height - 68.0),
            ),
            360.0,
        );
        hud_card.view().addSubview(hud_scroll.scroll_view());
        root.addSubview(hud_card.view());
        window.setContentView(Some(&root));

        let status = StatusBarController::new(
            mtm,
            &StatusBarConfig::new("⌘ Worklens").tooltip("Worklens Live Telemetry & Processes"),
        );
        let ts = sender;
        let target = ActionTarget::new(mtm, move || ts.dispatch(WidgetsEvent::TogglePopover));
        // SAFETY: `_status_target` outlives `status_bar` inside `WidgetsHost`.
        unsafe {
            status.set_action(mtm, &target, ActionTarget::selector());
        }

        let pop_root = FlippedView::new(mtm, NSRect::new(NSPoint::ZERO, NSSize::new(300.0, 190.0)));
        let pop_title = make_label(
            mtm,
            "Worklens Live Widget",
            &UiTheme::heading_font(13.0),
            &theme.text_primary,
        );
        pop_title.setFrame(NSRect::new(
            NSPoint::new(12.0, 10.0),
            NSSize::new(270.0, 20.0),
        ));
        let pop_lbl = make_mono_label(
            mtm,
            "Syncing with worklens-runtime…",
            11.0,
            &theme.text_secondary,
        );
        pop_lbl.setFrame(NSRect::new(
            NSPoint::new(12.0, 36.0),
            NSSize::new(276.0, 140.0),
        ));
        pop_root.addSubview(&pop_title);
        pop_root.addSubview(&pop_lbl);

        let vc = NSViewController::initWithNibName_bundle(NSViewController::alloc(mtm), None, None);
        vc.setView(&pop_root);

        self.status_bar = Some(status);
        self._status_target = Some(target);
        self.popover_vc = Some(vc);
        self.popover_lbl = Some(pop_lbl);
        self.hud_card = Some(hud_card);
        self.hud_scroll = Some(hud_scroll);
        self.pin_btn = Some(pin_btn);
        self._sync_btn = Some(sync_btn);
    }

    fn render(&mut self, state: &WidgetsState) {
        let Some(mtm) = self.mtm else {
            return;
        };
        let theme = UiTheme::from_palette(ThemePalette::for_appearance(state.is_dark));

        if let Some(pin) = &self.pin_btn {
            pin.set_title(if state.always_on_top {
                "HUD: Pinned"
            } else {
                "HUD: Normal"
            });
        }
        if let Some(sb) = &self.status_bar {
            let cpu = state
                .resources
                .as_ref()
                .map_or(0.0, |r| r.cpu_global_percent);
            sb.set_title(
                mtm,
                &format!("⌘ Worklens {:.0}% · {}p", cpu, state.processes.len()),
            );
            if state.toggle_popover_seq != self.last_popover_seq {
                self.last_popover_seq = state.toggle_popover_seq;
                if let (Some(sb_mut), Some(vc)) =
                    (self.status_bar.as_mut(), self.popover_vc.as_ref())
                {
                    sb_mut.toggle_popover(mtm, vc);
                }
            }
        }

        let summary = format!(
            "Repos: {}\nProcesses: {}\nEngines Running: {}/{}\nCPU: {:.1}%",
            state.repos.len(),
            state.processes.len(),
            state.engines.iter().filter(|e| e.is_running).count(),
            state.engines.len(),
            state
                .resources
                .as_ref()
                .map_or(0.0, |r| r.cpu_global_percent)
        );
        if let Some(plbl) = &self.popover_lbl {
            plbl.setStringValue(&NSString::from_str(&summary));
        }

        let key = format!("dark={};{summary}", state.is_dark);
        if key == self.last_hud_key {
            return;
        }
        self.last_hud_key = key;

        if let (Some(card), Some(scroll)) = (&self.hud_card, &self.hud_scroll) {
            card.apply_theme(&theme);
            let doc = scroll.document_view();
            for sub in doc.subviews().to_vec() {
                sub.removeFromSuperview();
            }
            let mut y = 8.0;
            let mut add = |text: &str, bold: bool| {
                let lbl = if bold {
                    make_label(mtm, text, &UiTheme::heading_font(12.5), &theme.text_primary)
                } else {
                    make_mono_label(mtm, text, 11.0, &theme.text_secondary)
                };
                lbl.setFrame(NSRect::new(NSPoint::new(6.0, y), NSSize::new(320.0, 18.0)));
                doc.addSubview(&lbl);
                y += 22.0;
            };
            if let Some(mr) = &state.resources {
                add(
                    &format!(
                        "System: CPU {:.1}% · RAM {:.1}/{:.1} GB",
                        mr.cpu_global_percent,
                        mr.used_memory_bytes as f64 / 1_073_741_824.0,
                        mr.total_memory_bytes as f64 / 1_073_741_824.0
                    ),
                    true,
                );
            } else {
                add("System: waiting for worklens-runtime…", true);
            }
            add(
                &format!("Active Processes ({})", state.processes.len()),
                true,
            );
            for p in state.processes.iter().take(6) {
                add(
                    &format!("  {} · PID {} ({:.1}%)", p.name, p.pid, p.cpu_percent),
                    false,
                );
            }
            add(
                &format!("Container/K8s Engines ({})", state.engines.len()),
                true,
            );
            for e in state.engines.iter().take(6) {
                add(
                    &format!(
                        "  {} — {}",
                        e.engine_name,
                        if e.is_running { "Running" } else { "Idle" }
                    ),
                    false,
                );
            }
            add(&format!("Recent Workspaces ({})", state.repos.len()), true);
            for r in state.repos.iter().take(6) {
                add(&format!("  {r}"), false);
            }
            scroll.set_document_height(y.max(300.0));
        }
    }

    fn menu_sections(&self, _state: &WidgetsState) -> Vec<MenuSection<WidgetsEvent>> {
        vec![MenuSection::new(
            "Widgets",
            vec![
                MenuItem::command(
                    "widgets.sync",
                    "Sync Telemetry",
                    WidgetsEvent::RefreshTelemetry,
                )
                .shortcut(MenuShortcut::cmd('r')),
            ],
        )]
    }

    fn lifecycle_event(&mut self, lifecycle: Lifecycle) -> Option<WidgetsEvent> {
        if matches!(lifecycle, Lifecycle::AppearanceChanged)
            && let Some(mtm) = self.mtm
        {
            return Some(WidgetsEvent::SystemDark(Self::detect_dark(mtm)));
        }
        Some(WidgetsEvent::Lifecycle(lifecycle))
    }

    fn handle_effect(
        &mut self,
        effect: WidgetsEffect,
        capabilities: MacosCapabilities<WidgetsEvent>,
    ) {
        match effect {
            WidgetsEffect::SetAlwaysOnTop(aot) => {
                capabilities.set_window_always_on_top(&WindowId::main(), aot)
            }
            WidgetsEffect::FetchTelemetry => {
                let Some(proxy) = self.proxy.clone() else {
                    return;
                };
                let client = self.client.clone();
                self.client.spawn(async move {
                    let res = client
                        .request(Operation::MachineResourcesGet, None, json!({}))
                        .await
                        .ok()
                        .and_then(|v| serde_json::from_value(v).ok());
                    let recent_val = client
                        .request(Operation::Recent, None, json!({}))
                        .await
                        .ok();
                    let repos: Vec<String> = recent_val
                        .as_ref()
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|v| {
                            v.get("name").and_then(Value::as_str).map(ToOwned::to_owned)
                        })
                        .collect();
                    let repo_path = recent_val
                        .as_ref()
                        .and_then(Value::as_array)
                        .and_then(|a| a.first())
                        .and_then(|v| v.get("path"))
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                    let procs = if let Some(rp) = repo_path.as_deref() {
                        client
                            .request(Operation::ProcessList, Some(rp), json!({}))
                            .await
                            .ok()
                            .and_then(|v| serde_json::from_value(v).ok())
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let engines = client
                        .request(
                            Operation::EngineRealtimeList,
                            repo_path.as_deref(),
                            json!({}),
                        )
                        .await
                        .ok()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default();
                    let _ = proxy.send(WidgetsEvent::TelemetryLoaded {
                        resources: res,
                        repos,
                        processes: procs,
                        engines,
                    });
                });
            }
        }
    }
}

fn main() {
    if let Some(code) = worklens_client_sdk::maybe_run_service_from_args() {
        std::process::exit(code);
    }
    let client = WorklensClient::new().expect("failed to init WorklensClient");
    let _ = client.ensure_service();
    run::<WorklensWidgetsApp, _>(WidgetsHost {
        client,
        proxy: None,
        mtm: None,
        status_bar: None,
        _status_target: None,
        popover_vc: None,
        popover_lbl: None,
        hud_card: None,
        hud_scroll: None,
        pin_btn: None,
        _sync_btn: None,
        last_popover_seq: 0,
        last_hud_key: String::new(),
    });
}
