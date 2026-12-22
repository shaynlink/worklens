//! Engines & Extensions page: realtime Oasys and local-engine telemetry, actions, logs & plugin installer.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_core::EngineKind;
use worklens_desktop_core::{DesktopEvent, DesktopState, EngineCategoryFilter, OpsEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SearchField;

pub(crate) struct EnginesPageView {
    container: Retained<FlippedView>,
    header_card: CardView,
    kpi_lbl: Retained<NSTextField>,
    _search: SearchField,
    plugin_input: TextInput,
    _install_btn: ActionButton,
    _refresh_btn: ActionButton,
    scroll: ScrollContainer,
    action_buttons: Vec<ActionButton>,
    logs_card: CardView,
    logs_title: Retained<NSTextField>,
    logs_body: Retained<NSTextField>,
    _logs_close_btn: ActionButton,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    last_key: String,
}

impl EnginesPageView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let container = FlippedView::new(mtm, frame);
        container.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let w = frame.size.width.max(700.0);

        let header_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 8.0), NSSize::new(w - 32.0, 82.0)),
            theme,
        );
        header_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let kpi_lbl = make_label(
            mtm,
            "Engines & Extensions",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        kpi_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 10.0),
            NSSize::new(420.0, 20.0),
        ));
        header_card.view().addSubview(&kpi_lbl);

        let ss = sender.clone();
        let search = SearchField::new(
            mtm,
            NSRect::new(NSPoint::new(w - 390.0, 8.0), NSSize::new(260.0, 26.0)),
            "Filter Oasys and local engines…",
            move |q| ss.dispatch(DesktopEvent::Ops(OpsEvent::EngineFilterQuery(q))),
        );
        search
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(search.view());

        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 122.0, 8.0), NSSize::new(80.0, 26.0)),
            "Refresh",
            ButtonStyle::Primary,
            theme,
            move || rf_s.dispatch(DesktopEvent::Ops(OpsEvent::EnginesRefresh)),
        );
        refresh_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(refresh_btn.view());

        let mut cx = 14.0;
        let mut cat_btns = Vec::new();
        for cat in EngineCategoryFilter::ALL {
            let cs = sender.clone();
            let b = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(cx, 44.0), NSSize::new(78.0, 24.0)),
                cat.title(),
                ButtonStyle::Secondary,
                theme,
                move || cs.dispatch(DesktopEvent::Ops(OpsEvent::EngineSelectCategory(cat))),
            );
            header_card.view().addSubview(b.view());
            cat_btns.push(b);
            cx += 82.0;
        }
        let plugin_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(w - 390.0, 44.0), NSSize::new(240.0, 24.0)),
            "extensions/hello-worklens-plugin",
            |_| {},
        );
        plugin_input.set_value("./extensions/hello-worklens-plugin");
        plugin_input
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(plugin_input.view());

        let is = sender.clone();
        let pf = plugin_input.text_field().clone();
        let install_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 142.0, 44.0), NSSize::new(100.0, 24.0)),
            "Install Plugin",
            ButtonStyle::Secondary,
            theme,
            move || {
                is.dispatch(DesktopEvent::Ops(OpsEvent::PluginInstallPath(
                    pf.stringValue().to_string(),
                )))
            },
        );
        install_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(install_btn.view());
        container.addSubview(header_card.view());

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(16.0, 98.0),
                NSSize::new(w - 32.0, (frame.size.height - 166.0).max(260.0)),
            ),
            380.0,
        );
        container.addSubview(scroll.scroll_view());

        let logs_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((w - 560.0) * 0.5, 110.0),
                NSSize::new(560.0, 320.0),
            ),
            theme,
        );
        logs_card.view().setHidden(true);
        let logs_title = make_label(
            mtm,
            "Engine Output",
            &UiTheme::heading_font(13.5),
            &theme.text_primary,
        );
        logs_title.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(420.0, 20.0),
        ));
        let logs_body = make_mono_label(mtm, "", 11.0, &theme.text_secondary);
        logs_body.setFrame(NSRect::new(
            NSPoint::new(14.0, 42.0),
            NSSize::new(532.0, 260.0),
        ));
        let lc_s = sender.clone();
        let logs_close_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(476.0, 8.0), NSSize::new(70.0, 24.0)),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || lc_s.dispatch(DesktopEvent::Ops(OpsEvent::EngineCloseLogs)),
        );
        logs_card.view().addSubview(&logs_title);
        logs_card.view().addSubview(&logs_body);
        logs_card.view().addSubview(logs_close_btn.view());
        container.addSubview(logs_card.view());

        Self {
            container,
            header_card,
            kpi_lbl,
            _search: search,
            plugin_input,
            _install_btn: install_btn,
            _refresh_btn: refresh_btn,
            scroll,
            action_buttons: cat_btns,
            logs_card,
            logs_title,
            logs_body,
            _logs_close_btn: logs_close_btn,
            mtm,
            sender,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.header_card.apply_theme(theme);
        self.logs_card.apply_theme(theme);
        self.kpi_lbl.setTextColor(Some(&theme.text_primary));
        self.logs_card
            .view()
            .setHidden(state.ops.engine_logs_body.is_none());
        if let Some(body) = &state.ops.engine_logs_body {
            self.logs_title.setStringValue(&NSString::from_str(
                state
                    .ops
                    .engine_logs_title
                    .as_deref()
                    .unwrap_or("Engine Output"),
            ));
            self.logs_body.setStringValue(&NSString::from_str(body));
        }

        let running = state
            .ops
            .engines_realtime
            .iter()
            .filter(|e| e.is_running)
            .count();
        let inst: usize = state
            .ops
            .engines_realtime
            .iter()
            .map(|e| e.instances.len())
            .sum();
        self.kpi_lbl.setStringValue(&NSString::from_str(&format!(
            "Engines: {}  ·  Running: {}  ·  Instances: {}  ·  Plugins: {}",
            state.ops.engines_realtime.len(),
            running,
            inst,
            state.plugins.len()
        )));

        let key = format!(
            "dark={};eng={};cat={:?};q={};pl={}",
            theme.palette.is_dark,
            state.ops.engines_realtime.len(),
            state.ops.engine_category,
            state.ops.engine_search,
            state.plugins.len(),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;
        let _ = &self.plugin_input;

        let doc = self.scroll.document_view();
        for sub in doc.subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.action_buttons
            .truncate(EngineCategoryFilter::ALL.len());

        let q = state.ops.engine_search.trim().to_ascii_lowercase();
        let w = doc.frame().size.width.max(480.0);
        let mut y = 6.0;
        for eng in &state.ops.engines_realtime {
            if !matches_category(state.ops.engine_category, &eng.engine_id, &eng.kind) {
                continue;
            }
            let title = make_label(
                self.mtm,
                &format!(
                    "{} ({}) — {} · {}",
                    eng.engine_name,
                    eng.version,
                    if eng.is_running { "Running" } else { "Idle" },
                    eng.summary
                ),
                &UiTheme::heading_font(13.0),
                if eng.is_running {
                    &theme.success
                } else {
                    &theme.text_secondary
                },
            );
            title.setFrame(NSRect::new(
                NSPoint::new(8.0, y),
                NSSize::new(w - 16.0, 20.0),
            ));
            doc.addSubview(&title);
            y += 24.0;

            if eng.engine_id == "oasys" {
                for (idx, &(label, action)) in oasys_actions().iter().enumerate() {
                    let column = idx % 4;
                    let row = idx / 4;
                    let s = self.sender.clone();
                    let eid = eng.engine_id.clone();
                    let button = ActionButton::new(
                        self.mtm,
                        NSRect::new(
                            NSPoint::new(
                                8.0 + f64::from(column as u32) * 92.0,
                                y + f64::from(row as u32) * 26.0,
                            ),
                            NSSize::new(86.0, 22.0),
                        ),
                        label,
                        ButtonStyle::Secondary,
                        theme,
                        move || {
                            s.dispatch(DesktopEvent::Ops(OpsEvent::EngineExecuteAction {
                                engine_id: eid.clone(),
                                action: (*action).to_owned(),
                                instance_id: String::new(),
                            }));
                        },
                    );
                    doc.addSubview(button.view());
                    self.action_buttons.push(button);
                }
                let rows = oasys_actions().len().div_ceil(4);
                y += f64::from(rows as u32) * 26.0;
            }

            for inst in eng.instances.iter().filter(|i| {
                q.is_empty()
                    || i.name.to_ascii_lowercase().contains(&q)
                    || i.image.to_ascii_lowercase().contains(&q)
            }) {
                let lbl = make_mono_label(
                    self.mtm,
                    &format!("  {}  [{}]  {}", inst.name, inst.status, inst.image),
                    11.5,
                    &theme.text_primary,
                );
                lbl.setFrame(NSRect::new(
                    NSPoint::new(8.0, y),
                    NSSize::new(w - 240.0, 18.0),
                ));
                doc.addSubview(&lbl);

                if eng.engine_id != "oasys" {
                    for (act_lbl, act, ox) in engine_actions() {
                        let s = self.sender.clone();
                        let eid = eng.engine_id.clone();
                        let iid = inst.id.clone();
                        let btn = ActionButton::new(
                            self.mtm,
                            NSRect::new(NSPoint::new(w - ox, y - 2.0), NSSize::new(66.0, 22.0)),
                            act_lbl,
                            ButtonStyle::Secondary,
                            theme,
                            move || {
                                s.dispatch(DesktopEvent::Ops(OpsEvent::EngineExecuteAction {
                                    engine_id: eid.clone(),
                                    action: act.to_owned(),
                                    instance_id: iid.clone(),
                                }));
                            },
                        );
                        doc.addSubview(btn.view());
                        self.action_buttons.push(btn);
                    }
                }
                y += 26.0;
            }
            y += 8.0;
        }
        self.scroll.set_document_height(y.max(260.0));
    }
}

fn matches_category(filter: EngineCategoryFilter, id: &str, kind: &EngineKind) -> bool {
    let lower = id.to_ascii_lowercase();
    match filter {
        EngineCategoryFilter::All => true,
        EngineCategoryFilter::Oci => {
            lower.contains("podman") || matches!(kind, EngineKind::Container)
        }
        EngineCategoryFilter::AppleContainer => lower.contains("apple"),
        EngineCategoryFilter::Oasys => matches!(kind, EngineKind::Oasys) || lower == "oasys",
    }
}

fn engine_actions() -> [(&'static str, &'static str, f64); 3] {
    [
        ("Stop", "stop", 220.0),
        ("Restart", "restart", 148.0),
        ("Logs", "logs", 76.0),
    ]
}

fn oasys_actions() -> [(&'static str, &'static str); 13] {
    [
        ("Doctor", "doctor"),
        ("Manifest", "manifest-validate"),
        ("Services", "service-status"),
        ("Cluster", "cluster-status"),
        ("CRI", "cri-status"),
        ("Network", "cri-recover-network-dry-run"),
        ("Platform", "platform-status"),
        ("Tools", "platform-tools"),
        ("Routes", "gateway-routes"),
        ("DNS", "dns-list"),
        ("State", "state-status"),
        ("Identity", "auth-whoami"),
        ("Plan", "env-apply-dry-run"),
    ]
}
