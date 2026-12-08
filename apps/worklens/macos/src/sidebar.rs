//! Retractable macOS vibrancy Sidebar (`224px`) and centered Bottom Navigation Island (7 routes).

use ferro_macos_runtime::MacosEventSender;
use ferro_macos_runtime::view_host::create_vibrancy_view;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSTextField, NSVisualEffectMaterial, NSVisualEffectView,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{ActivePage, DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::controls::{ActionButton, BadgePill, ButtonStyle, make_label};
use worklens_ui_kit::theme::UiTheme;

pub(crate) const SIDEBAR_WIDTH: f64 = 224.0;

pub(crate) struct WorkspaceSidebar {
    view: Retained<NSVisualEffectView>,
    repo_title: Retained<NSTextField>,
    trust_badge: BadgePill,
    nav_buttons: Vec<ActionButton>,
    _switcher_btn: ActionButton,
    _close_btn: ActionButton,
}

impl WorkspaceSidebar {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        window_height: f64,
        theme: &UiTheme,
        sender: &MacosEventSender<DesktopEvent>,
    ) -> Self {
        let view = create_vibrancy_view(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(SIDEBAR_WIDTH, window_height - 16.0),
            ),
            NSVisualEffectMaterial::Sidebar,
        );
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            layer.setCornerRadius(16.0);
        }
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);

        let repo_title = make_label(
            mtm,
            "Worklens",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        repo_title.setFrame(NSRect::new(
            NSPoint::new(14.0, 56.0),
            NSSize::new(SIDEBAR_WIDTH - 28.0, 22.0),
        ));
        view.addSubview(&repo_title);

        let trust_badge = BadgePill::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 84.0), NSSize::new(92.0, 20.0)),
            "Read-only",
            &theme.surface_subtle,
            &theme.text_muted,
            &theme.border_default,
        );
        view.addSubview(trust_badge.view());

        let mut nav_buttons = Vec::with_capacity(ActivePage::WORKSPACE_PAGES.len());
        let mut y = 122.0;
        for page in ActivePage::WORKSPACE_PAGES {
            let s = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(
                    NSPoint::new(10.0, y),
                    NSSize::new(SIDEBAR_WIDTH - 20.0, 30.0),
                ),
                page.title(),
                ButtonStyle::Ghost,
                theme,
                move || s.dispatch(DesktopEvent::Navigate(page)),
            );
            view.addSubview(btn.view());
            nav_buttons.push(btn);
            y += 34.0;
        }

        let sw_s = sender.clone();
        let switcher_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, window_height - 88.0),
                NSSize::new(SIDEBAR_WIDTH - 20.0, 28.0),
            ),
            "Switch Repo (⌘O)",
            ButtonStyle::Secondary,
            theme,
            move || sw_s.dispatch(DesktopEvent::SetDialog(DialogKind::ProjectSwitcher)),
        );
        switcher_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        view.addSubview(switcher_btn.view());

        let cl_s = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, window_height - 52.0),
                NSSize::new(SIDEBAR_WIDTH - 20.0, 28.0),
            ),
            "Close Repository",
            ButtonStyle::Ghost,
            theme,
            move || cl_s.dispatch(DesktopEvent::CloseWorkspace),
        );
        close_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        view.addSubview(close_btn.view());

        Self {
            view,
            repo_title,
            trust_badge,
            nav_buttons,
            _switcher_btn: switcher_btn,
            _close_btn: close_btn,
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &NSVisualEffectView {
        &self.view
    }

    pub(crate) fn render(&self, state: &DesktopState, theme: &UiTheme, visible: bool) {
        self.view.setHidden(!visible);
        self.repo_title.setStringValue(&NSString::from_str(
            state.repository_name.as_deref().unwrap_or("Worklens"),
        ));
        self.repo_title.setTextColor(Some(&theme.text_primary));
        self.trust_badge.update(
            if state.trusted {
                "Trusted"
            } else {
                "Read-only"
            },
            if state.trusted {
                &theme.accent_bg
            } else {
                &theme.destructive_bg
            },
            if state.trusted {
                &theme.success
            } else {
                &theme.warning
            },
            if state.trusted {
                &theme.success
            } else {
                &theme.warning
            },
        );
        for (idx, page) in ActivePage::WORKSPACE_PAGES.iter().enumerate() {
            if let Some(btn) = self.nav_buttons.get(idx) {
                btn.set_enabled(*page != state.active_page);
            }
        }
    }
}

pub(crate) struct BottomDockIsland {
    view: Retained<NSVisualEffectView>,
    buttons: Vec<ActionButton>,
}

impl BottomDockIsland {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        window_size: NSSize,
        theme: &UiTheme,
        sender: &MacosEventSender<DesktopEvent>,
    ) -> Self {
        let island_w = 720.0;
        let view = create_vibrancy_view(
            mtm,
            NSRect::new(
                NSPoint::new(
                    (window_size.width - island_w) / 2.0,
                    window_size.height - 56.0,
                ),
                NSSize::new(island_w, 42.0),
            ),
            NSVisualEffectMaterial::Popover,
        );
        view.setWantsLayer(true);
        if let Some(layer) = view.layer() {
            layer.setCornerRadius(21.0);
        }
        view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewMaxXMargin
                | NSAutoresizingMaskOptions::ViewMinYMargin,
        );

        let mut buttons = Vec::with_capacity(ActivePage::ISLAND_PAGES.len());
        let mut x = 14.0;
        for page in ActivePage::ISLAND_PAGES {
            let s = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(x, 6.0), NSSize::new(94.0, 30.0)),
                page.title(),
                ButtonStyle::Ghost,
                theme,
                move || s.dispatch(DesktopEvent::Navigate(page)),
            );
            view.addSubview(btn.view());
            buttons.push(btn);
            x += 99.0;
        }
        let _touch: Option<&FlippedView> = None;
        Self { view, buttons }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &NSVisualEffectView {
        &self.view
    }

    pub(crate) fn render(&self, state: &DesktopState, visible: bool) {
        self.view.setHidden(!visible);
        for (idx, page) in ActivePage::ISLAND_PAGES.iter().enumerate() {
            if let Some(btn) = self.buttons.get(idx) {
                btn.set_enabled(*page != state.active_page);
            }
        }
    }
}
