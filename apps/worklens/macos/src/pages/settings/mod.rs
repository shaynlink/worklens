//! Native `Settings` view hosting all 10 preferences & administration categories.

pub mod admin;
pub mod sections;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, SettingsSection};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label};
use worklens_ui_kit::inputs::SeparatorLine;
use worklens_ui_kit::theme::UiTheme;

/// Retained AppKit controls for the native 10-category Settings page.
pub(crate) struct SettingsView {
    container: Retained<FlippedView>,
    nav_card: CardView,
    nav_title: Retained<NSTextField>,
    nav_buttons: Vec<ActionButton>,
    detail_card: CardView,
    section_title: Retained<NSTextField>,
    divider: SeparatorLine,
    detail_scroll: ScrollContainer,
    detail_buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_render_key: String,
}

impl SettingsView {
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

        let nav_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 16.0),
                NSSize::new(220.0, (frame.size.height - 32.0).max(400.0)),
            ),
            theme,
        );
        nav_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        let nav_title = make_label(
            mtm,
            "Settings",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        nav_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(180.0, 22.0),
        ));
        nav_card.view().addSubview(&nav_title);

        let mut nav_buttons = Vec::with_capacity(SettingsSection::ALL.len());
        let mut y = 46.0;
        for section in SettingsSection::ALL {
            let nav_sender = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(10.0, y), NSSize::new(200.0, 30.0)),
                section.title(),
                ButtonStyle::Ghost,
                theme,
                move || nav_sender.dispatch(DesktopEvent::SelectSettingsSection(section)),
            );
            nav_card.view().addSubview(btn.view());
            nav_buttons.push(btn);
            y += 34.0;
        }
        container.addSubview(nav_card.view());

        let detail_w = (frame.size.width - 280.0).max(440.0);
        let detail_h = (frame.size.height - 32.0).max(400.0);
        let detail_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(256.0, 16.0), NSSize::new(detail_w, detail_h)),
            theme,
        );
        detail_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let section_title = make_label(
            mtm,
            "General",
            &UiTheme::bold_font(18.0),
            &theme.text_primary,
        );
        section_title.setFrame(NSRect::new(
            NSPoint::new(20.0, 16.0),
            NSSize::new(400.0, 26.0),
        ));
        detail_card.view().addSubview(&section_title);

        let divider = SeparatorLine::horizontal(
            mtm,
            NSRect::new(NSPoint::new(20.0, 50.0), NSSize::new(detail_w - 40.0, 1.0)),
            theme,
        );
        detail_card.view().addSubview(divider.view());

        let detail_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 58.0),
                NSSize::new(detail_w - 40.0, detail_h - 74.0),
            ),
            640.0,
        );
        detail_card.view().addSubview(detail_scroll.scroll_view());
        container.addSubview(detail_card.view());

        Self {
            container,
            nav_card,
            nav_title,
            nav_buttons,
            detail_card,
            section_title,
            divider,
            detail_scroll,
            detail_buttons: Vec::new(),
            sender,
            mtm,
            last_render_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.nav_card.apply_theme(theme);
        self.nav_title.setTextColor(Some(&theme.text_primary));
        self.detail_card.apply_theme(theme);
        self.divider.apply_theme(theme);
        self.section_title
            .setStringValue(&NSString::from_str(state.settings_section.title()));
        self.section_title.setTextColor(Some(&theme.text_primary));

        for (idx, section) in SettingsSection::ALL.iter().enumerate() {
            if let Some(btn) = self.nav_buttons.get(idx) {
                btn.set_enabled(*section != state.settings_section);
            }
        }

        let key = format!(
            "dark={};sec={:?};theme={:?};rm={};prof={};tr={};gr={};au={};pl={};en={};rec={};doc={}",
            theme.palette.is_dark,
            state.settings_section,
            state.theme_mode,
            state.reduce_motion,
            state.config_profiles.len(),
            state.transports_status.is_some(),
            state.permission_grants.len(),
            state.permission_audit.len(),
            state.plugins.len(),
            state.engines.len(),
            state.recent_workspaces.len(),
            state.doctor_payload.is_some()
        );
        if key == self.last_render_key {
            return;
        }
        self.last_render_key = key;

        for sub in self.detail_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.detail_buttons.clear();

        let height = sections::render_section_content(
            self.mtm,
            self.detail_scroll.document_view(),
            &mut self.detail_buttons,
            state,
            theme,
            &self.sender,
        );
        self.detail_scroll.set_document_height(height);
    }
}
