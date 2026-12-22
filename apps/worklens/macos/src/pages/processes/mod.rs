//! Process & Command Manager: Machine Resources, Discovered Scripts, Active Processes, Logs & AutoKill/Env Modals.

pub mod debug_drawer;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, OpsEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;

use self::debug_drawer::DebugToolsDrawerView;

pub(crate) struct ProcessesPageView {
    container: Retained<FlippedView>,
    resources_card: CardView,
    res_lbl: Retained<NSTextField>,
    _autokill_btn: ActionButton,
    _env_btn: ActionButton,
    _refresh_btn: ActionButton,
    list_card: CardView,
    list_scroll: ScrollContainer,
    list_btns: Vec<ActionButton>,
    logs_card: CardView,
    logs_scroll: ScrollContainer,
    stdin_input: TextInput,
    _send_btn: ActionButton,
    _clear_btn: ActionButton,
    drawer: DebugToolsDrawerView,
    modal_card: CardView,
    modal_scroll: ScrollContainer,
    modal_btns: Vec<ActionButton>,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    last_key: String,
    last_modal_key: String,
}

impl ProcessesPageView {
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

        let resources_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 8.0), NSSize::new(w - 32.0, 56.0)),
            theme,
        );
        resources_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let res_lbl = make_mono_label(
            mtm,
            "Machine Resources: loading…",
            11.5,
            &theme.text_primary,
        );
        res_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 18.0),
            NSSize::new(w - 360.0, 18.0),
        ));
        resources_card.view().addSubview(&res_lbl);

        let ak_s = sender.clone();
        let autokill_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 336.0, 14.0), NSSize::new(102.0, 26.0)),
            "AutoKill",
            ButtonStyle::Secondary,
            theme,
            move || ak_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessToggleAutoKillModal)),
        );
        let env_s = sender.clone();
        let env_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 226.0, 14.0), NSSize::new(108.0, 26.0)),
            "Env Profiles",
            ButtonStyle::Secondary,
            theme,
            move || env_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessToggleEnvModal)),
        );
        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 110.0, 14.0), NSSize::new(82.0, 26.0)),
            "Refresh",
            ButtonStyle::Primary,
            theme,
            move || rf_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessRefresh)),
        );
        for b in [autokill_btn.view(), env_btn.view(), refresh_btn.view()] {
            b.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            resources_card.view().addSubview(b);
        }
        container.addSubview(resources_card.view());

        let left_w = ((w - 44.0) * 0.52).max(340.0);
        let body_h = (frame.size.height - 134.0).max(240.0);
        let list_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 72.0), NSSize::new(left_w, body_h)),
            theme,
        );
        list_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        let list_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(left_w - 16.0, body_h - 16.0),
            ),
            360.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let right_x = left_w + 28.0;
        let right_w = (w - right_x - 16.0).max(300.0);
        let logs_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(right_x, 72.0), NSSize::new(right_w, body_h)),
            theme,
        );
        logs_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let logs_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(right_w - 16.0, body_h - 52.0),
            ),
            320.0,
        );
        logs_card.view().addSubview(logs_scroll.scroll_view());

        let stdin_input = TextInput::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, body_h - 36.0),
                NSSize::new(right_w - 178.0, 26.0),
            ),
            "Send stdin to process…",
            |_| {},
        );
        stdin_input.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        logs_card.view().addSubview(stdin_input.view());

        let send_s = sender.clone();
        let st_tf = stdin_input.text_field().clone();
        let send_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(right_w - 162.0, body_h - 36.0),
                NSSize::new(74.0, 26.0),
            ),
            "Send",
            ButtonStyle::Secondary,
            theme,
            move || {
                let txt = st_tf.stringValue().to_string();
                st_tf.setStringValue(&NSString::from_str(""));
                send_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessSendInput {
                    id: String::new(),
                    input: txt,
                }));
            },
        );
        send_btn.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        let clr_s = sender.clone();
        let clear_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(right_w - 82.0, body_h - 36.0),
                NSSize::new(72.0, 26.0),
            ),
            "Clear",
            ButtonStyle::Ghost,
            theme,
            move || {
                clr_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessClearLogs(String::new())));
            },
        );
        clear_btn.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        logs_card.view().addSubview(send_btn.view());
        logs_card.view().addSubview(clear_btn.view());
        container.addSubview(logs_card.view());

        let drawer = DebugToolsDrawerView::new(mtm, frame.size, theme, sender.clone());
        container.addSubview(drawer.view());

        let modal_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((w - 420.0) * 0.5, 84.0),
                NSSize::new(420.0, 320.0),
            ),
            theme,
        );
        modal_card.view().setHidden(true);
        let modal_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(NSPoint::new(10.0, 10.0), NSSize::new(400.0, 300.0)),
            300.0,
        );
        modal_card.view().addSubview(modal_scroll.scroll_view());
        container.addSubview(modal_card.view());

        Self {
            container,
            resources_card,
            res_lbl,
            _autokill_btn: autokill_btn,
            _env_btn: env_btn,
            _refresh_btn: refresh_btn,
            list_card,
            list_scroll,
            list_btns: Vec::new(),
            logs_card,
            logs_scroll,
            stdin_input,
            _send_btn: send_btn,
            _clear_btn: clear_btn,
            drawer,
            modal_card,
            modal_scroll,
            modal_btns: Vec::new(),
            mtm,
            sender,
            last_key: String::new(),
            last_modal_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.resources_card.apply_theme(theme);
        self.list_card.apply_theme(theme);
        self.logs_card.apply_theme(theme);
        self.modal_card.apply_theme(theme);
        self.res_lbl.setTextColor(Some(&theme.text_primary));
        let _ = &self.stdin_input;

        if let Some(mr) = &state.ops.machine_resources {
            let gb_used = mr.used_memory_bytes as f64 / 1_073_741_824.0;
            let gb_tot = mr.total_memory_bytes as f64 / 1_073_741_824.0;
            let disk = mr
                .disks
                .first()
                .map_or(0.0, |d| d.available_bytes as f64 / 1_073_741_824.0);
            self.res_lbl.setStringValue(&NSString::from_str(&format!(
                "CPU: {:.1}% ({} cores)  ·  RAM: {:.1}/{:.1} GB  ·  Disk Free: {:.0} GB  ·  Load: {:.2}",
                mr.cpu_global_percent, mr.cpu_count, gb_used, gb_tot, disk, mr.load_average[0]
            )));
        }

        self.drawer.render(state, theme);
        self.render_modals(state, theme);

        let key = format!(
            "dark={};pr={};cmd={};sel={:?};logs={}",
            theme.palette.is_dark,
            state.ops.processes.len(),
            state.ops.discovered_commands.len(),
            state.ops.selected_process_id,
            state.ops.process_logs.len()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.list_btns.clear();
        let doc = self.list_scroll.document_view();
        let lw = doc.frame().size.width.max(300.0);
        let mut y = 4.0;

        let p_hdr = make_label(
            self.mtm,
            &format!("Active Processes ({})", state.ops.processes.len()),
            &UiTheme::heading_font(13.0),
            &theme.text_primary,
        );
        p_hdr.setFrame(NSRect::new(
            NSPoint::new(4.0, y),
            NSSize::new(lw - 8.0, 18.0),
        ));
        doc.addSubview(&p_hdr);
        y += 24.0;

        for p in &state.ops.processes {
            let ss = self.sender.clone();
            let pid = p.id.clone();
            let sel = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(4.0, y), NSSize::new(lw - 230.0, 24.0)),
                &format!(
                    "{} · PID {} · {:?} ({:.1}% CPU)",
                    p.name, p.pid, p.status, p.cpu_percent
                ),
                if state.ops.selected_process_id.as_deref() == Some(&p.id) {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Ghost
                },
                theme,
                move || {
                    ss.dispatch(DesktopEvent::Ops(OpsEvent::ProcessSelect(Some(
                        pid.clone(),
                    ))))
                },
            );
            doc.addSubview(sel.view());
            self.list_btns.push(sel);

            let db_s = self.sender.clone();
            let db_id = p.id.clone();
            let dbg_btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(lw - 220.0, y), NSSize::new(66.0, 24.0)),
                "Debug",
                ButtonStyle::Secondary,
                theme,
                move || db_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessOpenDebug(db_id.clone()))),
            );
            let st_s = self.sender.clone();
            let st_id = p.id.clone();
            let stp_btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(lw - 150.0, y), NSSize::new(68.0, 24.0)),
                "Stop",
                ButtonStyle::Secondary,
                theme,
                move || {
                    st_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessControl {
                        id: st_id.clone(),
                        action: "stop".to_owned(),
                        command: None,
                        args: vec![],
                    }))
                },
            );
            let kl_s = self.sender.clone();
            let kl_id = p.id.clone();
            let kill_btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(lw - 78.0, y), NSSize::new(68.0, 24.0)),
                "Kill",
                ButtonStyle::Destructive,
                theme,
                move || {
                    kl_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessControl {
                        id: kl_id.clone(),
                        action: "kill".to_owned(),
                        command: None,
                        args: vec![],
                    }))
                },
            );
            for b in [dbg_btn, stp_btn, kill_btn] {
                doc.addSubview(b.view());
                self.list_btns.push(b);
            }
            y += 28.0;
        }

        y += 10.0;
        let c_hdr = make_label(
            self.mtm,
            &format!(
                "Discovered Commands ({})",
                state.ops.discovered_commands.len()
            ),
            &UiTheme::heading_font(13.0),
            &theme.text_primary,
        );
        c_hdr.setFrame(NSRect::new(
            NSPoint::new(4.0, y),
            NSSize::new(lw - 8.0, 18.0),
        ));
        doc.addSubview(&c_hdr);
        y += 24.0;
        for c in state.ops.discovered_commands.iter().take(40) {
            let cs = self.sender.clone();
            let cmd = c.command.clone();
            let args = c.args.clone();
            let dbg = format!("{:?}", c.suggested_debug_mode).to_ascii_lowercase();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(4.0, y), NSSize::new(lw - 12.0, 24.0)),
                &format!("▶ [{}] {} ({})", c.ecosystem, c.name, c.command),
                ButtonStyle::Secondary,
                theme,
                move || {
                    cs.dispatch(DesktopEvent::Ops(OpsEvent::ProcessStartCommand {
                        command: cmd.clone(),
                        args: args.clone(),
                        debug_mode: dbg.clone(),
                    }))
                },
            );
            doc.addSubview(btn.view());
            self.list_btns.push(btn);
            y += 28.0;
        }
        self.list_scroll.set_document_height(y.max(240.0));

        let ldoc = self.logs_scroll.document_view();
        for sub in ldoc.subviews().to_vec() {
            sub.removeFromSuperview();
        }
        let mut ly = 4.0;
        let lwidth = ldoc.frame().size.width.max(280.0);
        for entry in state.ops.process_logs.iter().rev().take(150).rev() {
            let lbl = make_mono_label(self.mtm, &entry.text, 11.0, &theme.text_secondary);
            lbl.setFrame(NSRect::new(
                NSPoint::new(4.0, ly),
                NSSize::new(lwidth - 10.0, 16.0),
            ));
            ldoc.addSubview(&lbl);
            ly += 18.0;
        }
        self.logs_scroll.set_document_height(ly.max(240.0));
    }

    fn render_modals(&mut self, state: &DesktopState, theme: &UiTheme) {
        let open = state.ops.autokill_modal_open || state.ops.env_modal_open;
        self.modal_card.view().setHidden(!open);
        if !open {
            return;
        }
        let mkey = format!(
            "dark={};ak={}:{:?};ev={}:{}",
            theme.palette.is_dark,
            state.ops.autokill_modal_open,
            state.ops.autokill_policy.as_ref().map(|p| p.enabled),
            state.ops.env_modal_open,
            state.ops.env_profiles.len()
        );
        if mkey == self.last_modal_key {
            return;
        }
        self.last_modal_key = mkey;

        let doc = self.modal_scroll.document_view();
        for sub in doc.subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.modal_btns.clear();
        let mut y = 6.0;
        if state.ops.autokill_modal_open {
            let enabled = state
                .ops
                .autokill_policy
                .as_ref()
                .is_some_and(|p| p.enabled);
            let ts = self.sender.clone();
            let toggle = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(6.0, y), NSSize::new(210.0, 26.0)),
                if enabled {
                    "AutoKill: ON (Click to Pause)"
                } else {
                    "AutoKill: OFF (Enable)"
                },
                ButtonStyle::Primary,
                theme,
                move || ts.dispatch(DesktopEvent::Ops(OpsEvent::ProcessToggleAutoKillEnabled)),
            );
            doc.addSubview(toggle.view());
            self.modal_btns.push(toggle);
            let cs = self.sender.clone();
            let cl = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(306.0, y), NSSize::new(80.0, 26.0)),
                "Close",
                ButtonStyle::Ghost,
                theme,
                move || cs.dispatch(DesktopEvent::Ops(OpsEvent::ProcessToggleAutoKillModal)),
            );
            doc.addSubview(cl.view());
            self.modal_btns.push(cl);
            y += 34.0;
            for ev in &state.ops.autokill_events {
                let lbl = make_mono_label(
                    self.mtm,
                    &format!("{} · {} — {}", ev.process_name, ev.pid, ev.reason),
                    11.0,
                    &theme.warning,
                );
                lbl.setFrame(NSRect::new(NSPoint::new(6.0, y), NSSize::new(380.0, 18.0)));
                doc.addSubview(&lbl);
                y += 20.0;
            }
        } else {
            let cs = self.sender.clone();
            let cl = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(306.0, y), NSSize::new(80.0, 26.0)),
                "Close",
                ButtonStyle::Ghost,
                theme,
                move || cs.dispatch(DesktopEvent::Ops(OpsEvent::ProcessToggleEnvModal)),
            );
            doc.addSubview(cl.view());
            self.modal_btns.push(cl);
            y += 34.0;
            for prof in &state.ops.env_profiles {
                let lbl = make_mono_label(
                    self.mtm,
                    &format!("{} ({} vars)", prof.name, prof.variables.len()),
                    11.5,
                    &theme.text_primary,
                );
                lbl.setFrame(NSRect::new(NSPoint::new(6.0, y), NSSize::new(380.0, 18.0)));
                doc.addSubview(&lbl);
                y += 22.0;
            }
        }
        self.modal_scroll.set_document_height(y.max(260.0));
    }
}
