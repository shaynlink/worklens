//! Cloud & Infrastructure cockpit page (`Topology`, `Resources`, `CI/CD`, `IaC`, `Scaleway Live` + Keychain modal).

pub mod topology_view;
pub mod views;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::Value;
use worklens_desktop_core::{CloudTab, DesktopEvent, DesktopState, OpsEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SegmentControl;

use self::topology_view::CloudTopologyView;
use self::views::render_cloud_list_tab;

pub(crate) struct CloudPageView {
    container: Retained<FlippedView>,
    header_card: CardView,
    title_lbl: Retained<NSTextField>,
    kpi_lbl: Retained<NSTextField>,
    scaleway_badge: BadgePill,
    _scw_btn: ActionButton,
    _refresh_btn: ActionButton,
    provider_seg: SegmentControl,
    tab_buttons: Vec<ActionButton>,
    topology: CloudTopologyView,
    list_card: CardView,
    list_scroll: ScrollContainer,
    list_actions: Vec<ActionButton>,
    scw_modal: CardView,
    scw_proj_input: TextInput,
    scw_secret_input: TextInput,
    _scw_save_btn: ActionButton,
    _scw_logout_btn: ActionButton,
    _scw_close_btn: ActionButton,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    last_key: String,
}

impl CloudPageView {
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
            NSRect::new(NSPoint::new(16.0, 8.0), NSSize::new(w - 32.0, 76.0)),
            theme,
        );
        header_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);

        let title_lbl = make_label(
            mtm,
            "Cloud & Infrastructure",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        title_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 10.0),
            NSSize::new(220.0, 22.0),
        ));
        header_card.view().addSubview(&title_lbl);

        let kpi_lbl = make_mono_label(mtm, "Loading cloud scan…", 11.0, &theme.text_muted);
        kpi_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 34.0),
            NSSize::new(w - 40.0, 16.0),
        ));
        header_card.view().addSubview(&kpi_lbl);

        let scaleway_badge = BadgePill::new(
            mtm,
            NSRect::new(NSPoint::new(230.0, 10.0), NSSize::new(138.0, 20.0)),
            "Scaleway: Disconnected",
            &theme.surface_subtle,
            &theme.text_muted,
            &theme.border_default,
        );
        header_card.view().addSubview(scaleway_badge.view());

        let providers = ["all", "aws", "gcp", "scaleway", "azure"];
        let ps = sender.clone();
        let provider_seg = SegmentControl::new(
            mtm,
            NSRect::new(NSPoint::new(380.0, 8.0), NSSize::new(280.0, 24.0)),
            &["All", "AWS", "GCP", "Scaleway", "Azure"],
            0,
            move |idx| {
                ps.dispatch(DesktopEvent::Ops(OpsEvent::CloudFilterProvider(
                    providers[idx].to_owned(),
                )))
            },
        );
        header_card.view().addSubview(provider_seg.view());

        let sw_s = sender.clone();
        let scw_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 244.0, 6.0), NSSize::new(112.0, 26.0)),
            "Scaleway Auth",
            ButtonStyle::Secondary,
            theme,
            move || sw_s.dispatch(DesktopEvent::Ops(OpsEvent::CloudToggleScalewayModal)),
        );
        scw_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(scw_btn.view());

        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 124.0, 6.0), NSSize::new(82.0, 26.0)),
            "Scan Live",
            ButtonStyle::Primary,
            theme,
            move || rf_s.dispatch(DesktopEvent::Ops(OpsEvent::CloudRefresh(true))),
        );
        refresh_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        header_card.view().addSubview(refresh_btn.view());

        let mut tab_buttons = Vec::with_capacity(CloudTab::ALL.len());
        let mut tx = 14.0;
        for tab in CloudTab::ALL {
            let ts = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(tx, 50.0), NSSize::new(112.0, 22.0)),
                tab.title(),
                ButtonStyle::Ghost,
                theme,
                move || ts.dispatch(DesktopEvent::Ops(OpsEvent::CloudSelectTab(tab))),
            );
            header_card.view().addSubview(btn.view());
            tab_buttons.push(btn);
            tx += 116.0;
        }
        container.addSubview(header_card.view());

        let body_rect = NSRect::new(
            NSPoint::new(16.0, 92.0),
            NSSize::new(w - 32.0, (frame.size.height - 160.0).max(260.0)),
        );
        let topology = CloudTopologyView::new(mtm, body_rect, theme);
        container.addSubview(topology.view());

        let list_card = CardView::new(mtm, body_rect, theme);
        list_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        list_card.view().setHidden(true);
        let list_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(body_rect.size.width - 16.0, body_rect.size.height - 16.0),
            ),
            360.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let scw_modal = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((w - 420.0) * 0.5, 110.0),
                NSSize::new(420.0, 178.0),
            ),
            theme,
        );
        scw_modal.view().setHidden(true);
        let mlbl = make_label(
            mtm,
            "Scaleway Credentials (OS Keychain)",
            &UiTheme::heading_font(13.5),
            &theme.text_primary,
        );
        mlbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(360.0, 20.0),
        ));
        scw_modal.view().addSubview(&mlbl);
        let scw_proj_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 42.0), NSSize::new(392.0, 28.0)),
            "Scaleway Project ID (UUID)…",
            |_| {},
        );
        let scw_secret_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 80.0), NSSize::new(392.0, 28.0)),
            "SCW_SECRET_KEY (stored cleanly in Keychain)…",
            |_| {},
        );
        scw_modal.view().addSubview(scw_proj_input.view());
        scw_modal.view().addSubview(scw_secret_input.view());

        let p_tf = scw_proj_input.text_field().clone();
        let s_tf = scw_secret_input.text_field().clone();
        let sv_s = sender.clone();
        let scw_save_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 126.0), NSSize::new(130.0, 28.0)),
            "Save to Keychain",
            ButtonStyle::Primary,
            theme,
            move || {
                let project_id = p_tf.stringValue().to_string();
                let secret_key = s_tf.stringValue().to_string();
                s_tf.setStringValue(&NSString::from_str(""));
                sv_s.dispatch(DesktopEvent::Ops(OpsEvent::CloudSaveScalewayAuth {
                    secret_key,
                    project_id,
                }));
            },
        );
        let lo_s = sender.clone();
        let scw_logout_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(154.0, 126.0), NSSize::new(112.0, 28.0)),
            "Remove Key",
            ButtonStyle::Destructive,
            theme,
            move || lo_s.dispatch(DesktopEvent::Ops(OpsEvent::CloudLogoutScaleway)),
        );
        let cl_s = sender.clone();
        let scw_close_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(320.0, 126.0), NSSize::new(86.0, 28.0)),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || cl_s.dispatch(DesktopEvent::Ops(OpsEvent::CloudToggleScalewayModal)),
        );
        for v in [
            scw_save_btn.view(),
            scw_logout_btn.view(),
            scw_close_btn.view(),
        ] {
            scw_modal.view().addSubview(v);
        }
        container.addSubview(scw_modal.view());

        Self {
            container,
            header_card,
            title_lbl,
            kpi_lbl,
            scaleway_badge,
            _scw_btn: scw_btn,
            _refresh_btn: refresh_btn,
            provider_seg,
            tab_buttons,
            topology,
            list_card,
            list_scroll,
            list_actions: Vec::new(),
            scw_modal,
            scw_proj_input,
            scw_secret_input,
            _scw_save_btn: scw_save_btn,
            _scw_logout_btn: scw_logout_btn,
            _scw_close_btn: scw_close_btn,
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
        self.list_card.apply_theme(theme);
        self.scw_modal.apply_theme(theme);
        self.title_lbl.setTextColor(Some(&theme.text_primary));
        self.kpi_lbl.setTextColor(Some(&theme.text_muted));
        self.scw_modal
            .view()
            .setHidden(!state.ops.scaleway_modal_open);
        let _ = (
            &self.scw_proj_input,
            &self.scw_secret_input,
            &self.provider_seg,
        );

        let scw_connected = state
            .ops
            .scaleway_auth
            .as_ref()
            .and_then(|v| v.get("connected"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.scaleway_badge.update(
            if scw_connected {
                "Scaleway: Connected"
            } else {
                "Scaleway: Keychain"
            },
            if scw_connected {
                &theme.accent_bg
            } else {
                &theme.surface_subtle
            },
            if scw_connected {
                &theme.success
            } else {
                &theme.text_muted
            },
            if scw_connected {
                &theme.success
            } else {
                &theme.border_default
            },
        );

        for (idx, t) in CloudTab::ALL.iter().enumerate() {
            if let Some(btn) = self.tab_buttons.get(idx) {
                btn.set_enabled(*t != state.ops.cloud_tab);
            }
        }
        if let Some(scan) = &state.ops.cloud_scan {
            self.kpi_lbl.setStringValue(&NSString::from_str(&format!(
                "Resources: {}  ·  IaC files: {}  ·  Modules: {}  ·  CI/CD Pipelines: {}  ·  Scaleway Live: {}",
                scan.stats.total_resources,
                scan.stats.iac_files_count,
                scan.stats.modules_count,
                scan.stats.pipelines_count,
                scan.stats.live_scaleway_resources
            )));
        }

        let is_topo = matches!(state.ops.cloud_tab, CloudTab::Topology);
        self.topology.view().setHidden(!is_topo);
        self.list_card.view().setHidden(is_topo);

        if is_topo {
            self.topology.render(
                state.ops.cloud_scan.as_ref().map(|s| &s.architecture),
                theme.palette,
            );
            return;
        }

        let key = format!(
            "dark={};tab={:?};pf={};res={};live={:?}",
            theme.palette.is_dark,
            state.ops.cloud_tab,
            state.ops.cloud_provider_filter,
            state
                .ops
                .cloud_scan
                .as_ref()
                .map_or(0, |s| s.resources.len()),
            state.ops.scaleway_live.as_ref().map(|l| &l.fetched_at),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;
        render_cloud_list_tab(
            self.mtm,
            &self.list_scroll,
            state,
            theme,
            &self.sender,
            &mut self.list_actions,
        );
    }
}
