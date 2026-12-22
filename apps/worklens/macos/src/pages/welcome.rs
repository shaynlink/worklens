//! Native `Welcome` page: repository path input, `Browse folders`, Multi-Repo cards, Recent Workspaces.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::Value;
use worklens_desktop_core::{DesktopEvent, DesktopState};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;

/// Retained subviews for the native Welcome workspace launcher.
pub(crate) struct WelcomeView {
    container: Retained<FlippedView>,
    scroll: ScrollContainer,
    hero_card: CardView,
    hero_title: Retained<NSTextField>,
    hero_sub: Retained<NSTextField>,
    path_input: TextInput,
    _open_path_btn: ActionButton,
    _browse_btn: ActionButton,
    multi_card: CardView,
    multi_title: Retained<NSTextField>,
    multi_buttons: Vec<ActionButton>,
    multi_empty: Retained<NSTextField>,
    recent_card: CardView,
    recent_title: Retained<NSTextField>,
    recent_rows: Retained<FlippedView>,
    recent_buttons: Vec<ActionButton>,
    recent_badges: Vec<BadgePill>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_render_key: String,
}

impl WelcomeView {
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

        let scroll =
            ScrollContainer::new(mtm, NSRect::new(NSPoint::new(0.0, 0.0), frame.size), 820.0);
        container.addSubview(scroll.scroll_view());

        let content_w = (frame.size.width - 96.0).clamp(620.0, 980.0);
        let hero_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(48.0, 28.0), NSSize::new(content_w, 174.0)),
            theme,
        );
        hero_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);

        let hero_title = make_label(
            mtm,
            "Open a Workspace",
            &UiTheme::bold_font(22.0),
            &theme.text_primary,
        );
        hero_title.setFrame(NSRect::new(
            NSPoint::new(24.0, 20.0),
            NSSize::new(360.0, 28.0),
        ));
        hero_card.view().addSubview(&hero_title);

        let hero_sub = make_label(
            mtm,
            "Enter a local Git repository path or browse macOS folders. Reads only until trusted.",
            &UiTheme::body_font(13.0),
            &theme.text_secondary,
        );
        hero_sub.setFrame(NSRect::new(
            NSPoint::new(24.0, 52.0),
            NSSize::new(content_w - 48.0, 20.0),
        ));
        hero_sub.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        hero_card.view().addSubview(&hero_sub);

        let submit_sender = sender.clone();
        let path_input = TextInput::new(
            mtm,
            NSRect::new(
                NSPoint::new(24.0, 88.0),
                NSSize::new((content_w - 310.0).max(260.0), 30.0),
            ),
            "/path/to/repository",
            move |value| {
                submit_sender.dispatch(DesktopEvent::OpenWorkspace(value));
            },
        );
        path_input
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        hero_card.view().addSubview(path_input.view());

        let open_sender = sender.clone();
        let path_ref = path_input.text_field().clone();
        let open_path_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(content_w - 274.0, 87.0),
                NSSize::new(96.0, 32.0),
            ),
            "Open",
            ButtonStyle::Primary,
            theme,
            move || {
                let path = path_ref.stringValue().to_string();
                open_sender.dispatch(DesktopEvent::OpenWorkspace(path));
            },
        );
        open_path_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        hero_card.view().addSubview(open_path_btn.view());

        let browse_sender = sender.clone();
        let browse_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(content_w - 168.0, 87.0),
                NSSize::new(144.0, 32.0),
            ),
            "Browse folders…",
            ButtonStyle::Secondary,
            theme,
            move || browse_sender.dispatch(DesktopEvent::RequestOpenFolderPicker),
        );
        browse_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        hero_card.view().addSubview(browse_btn.view());
        scroll.document_view().addSubview(hero_card.view());

        let multi_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(48.0, 220.0), NSSize::new(content_w, 128.0)),
            theme,
        );
        multi_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let multi_title = make_label(
            mtm,
            "Multi-Repo Workspaces",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        multi_title.setFrame(NSRect::new(
            NSPoint::new(24.0, 16.0),
            NSSize::new(280.0, 22.0),
        ));
        multi_card.view().addSubview(&multi_title);

        let multi_empty = make_label(
            mtm,
            "No multi-repo workspaces configured yet. Manage groups in Workspaces.",
            &UiTheme::body_font(12.5),
            &theme.text_muted,
        );
        multi_empty.setFrame(NSRect::new(
            NSPoint::new(24.0, 54.0),
            NSSize::new(content_w - 48.0, 20.0),
        ));
        multi_card.view().addSubview(&multi_empty);
        scroll.document_view().addSubview(multi_card.view());

        let recent_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(48.0, 366.0), NSSize::new(content_w, 360.0)),
            theme,
        );
        recent_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let recent_title = make_label(
            mtm,
            "Recent Workspaces",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        recent_title.setFrame(NSRect::new(
            NSPoint::new(24.0, 16.0),
            NSSize::new(240.0, 22.0),
        ));
        recent_card.view().addSubview(&recent_title);

        let recent_rows = FlippedView::new(
            mtm,
            NSRect::new(
                NSPoint::new(16.0, 48.0),
                NSSize::new(content_w - 32.0, 296.0),
            ),
        );
        recent_rows.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        recent_card.view().addSubview(&recent_rows);
        scroll.document_view().addSubview(recent_card.view());

        Self {
            container,
            scroll,
            hero_card,
            hero_title,
            hero_sub,
            path_input,
            _open_path_btn: open_path_btn,
            _browse_btn: browse_btn,
            multi_card,
            multi_title,
            multi_buttons: Vec::new(),
            multi_empty,
            recent_card,
            recent_title,
            recent_rows,
            recent_buttons: Vec::new(),
            recent_badges: Vec::new(),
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
        self.hero_card.apply_theme(theme);
        self.hero_title.setTextColor(Some(&theme.text_primary));
        self.hero_sub.setTextColor(Some(&theme.text_secondary));
        self.multi_card.apply_theme(theme);
        self.multi_title.setTextColor(Some(&theme.text_primary));
        self.multi_empty.setTextColor(Some(&theme.text_muted));
        self.recent_card.apply_theme(theme);
        self.recent_title.setTextColor(Some(&theme.text_primary));
        if !state.path_input_draft.is_empty() {
            self.path_input.set_value(&state.path_input_draft);
        }

        let key = format!(
            "dark={};r={};m={}",
            theme.palette.is_dark,
            state.recent_workspaces.len(),
            state.multi_repo_groups.len()
        );
        if key == self.last_render_key {
            return;
        }
        self.last_render_key = key;
        self.rebuild_multi_repo(state, theme);
        self.rebuild_recent_list(state, theme);
    }

    fn rebuild_multi_repo(&mut self, state: &DesktopState, theme: &UiTheme) {
        for btn in self.multi_buttons.drain(..) {
            btn.view().removeFromSuperview();
        }
        self.multi_empty
            .setHidden(!state.multi_repo_groups.is_empty());
        let mut cursor_x = 24.0;
        for group in state.multi_repo_groups.iter().take(4) {
            let name = group.get("name").and_then(Value::as_str).unwrap_or("Group");
            let first_path = group
                .get("repos")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(|r| r.get("path"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            let sender = self.sender.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(cursor_x, 52.0), NSSize::new(190.0, 34.0)),
                name,
                ButtonStyle::Secondary,
                theme,
                move || {
                    if let Some(path) = &first_path {
                        sender.dispatch(DesktopEvent::OpenWorkspace(path.clone()));
                    }
                },
            );
            self.multi_card.view().addSubview(btn.view());
            self.multi_buttons.push(btn);
            cursor_x += 202.0;
        }
    }

    fn rebuild_recent_list(&mut self, state: &DesktopState, theme: &UiTheme) {
        for view in self.recent_rows.subviews().to_vec() {
            view.removeFromSuperview();
        }
        self.recent_buttons.clear();
        self.recent_badges.clear();

        let width = self.recent_rows.frame().size.width;
        if state.recent_workspaces.is_empty() {
            let empty = make_label(
                self.mtm,
                "No recent repositories yet. Use Open or Browse folders… above.",
                &UiTheme::body_font(12.5),
                &theme.text_muted,
            );
            empty.setFrame(NSRect::new(
                NSPoint::new(8.0, 12.0),
                NSSize::new(480.0, 20.0),
            ));
            self.recent_rows.addSubview(&empty);
            return;
        }

        let mut y = 0.0;
        for entry in state.recent_workspaces.iter().take(12) {
            let name_lbl = make_label(
                self.mtm,
                &entry.name,
                &UiTheme::medium_font(13.5),
                &theme.text_primary,
            );
            name_lbl.setFrame(NSRect::new(
                NSPoint::new(8.0, y + 6.0),
                NSSize::new(200.0, 20.0),
            ));
            self.recent_rows.addSubview(&name_lbl);

            let truncated = truncate_middle(&entry.path, 58);
            let path_lbl = make_mono_label(self.mtm, &truncated, 11.5, &theme.text_muted);
            path_lbl.setFrame(NSRect::new(
                NSPoint::new(214.0, y + 7.0),
                NSSize::new((width - 420.0).max(160.0), 18.0),
            ));
            path_lbl.setToolTip(Some(&NSString::from_str(&entry.path)));
            path_lbl.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
            self.recent_rows.addSubview(&path_lbl);

            let badge = BadgePill::new(
                self.mtm,
                NSRect::new(
                    NSPoint::new(width - 196.0, y + 5.0),
                    NSSize::new(84.0, 22.0),
                ),
                if entry.trusted {
                    "Trusted"
                } else {
                    "Read-only"
                },
                if entry.trusted {
                    &theme.accent_bg
                } else {
                    &theme.surface_subtle
                },
                if entry.trusted {
                    &theme.success
                } else {
                    &theme.text_muted
                },
                if entry.trusted {
                    &theme.success
                } else {
                    &theme.border_default
                },
            );
            badge
                .view()
                .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            self.recent_rows.addSubview(badge.view());
            self.recent_badges.push(badge);

            let open_sender = self.sender.clone();
            let repo_path = entry.path.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(
                    NSPoint::new(width - 100.0, y + 2.0),
                    NSSize::new(88.0, 28.0),
                ),
                "Open",
                ButtonStyle::Secondary,
                theme,
                move || open_sender.dispatch(DesktopEvent::OpenWorkspace(repo_path.clone())),
            );
            btn.view()
                .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            self.recent_rows.addSubview(btn.view());
            self.recent_buttons.push(btn);

            y += 38.0;
        }
        let mut r_frame = self.recent_rows.frame();
        r_frame.size.height = y.max(200.0);
        self.recent_rows.setFrame(r_frame);
        self.scroll.set_document_height((430.0 + y).max(760.0));
    }
}

fn truncate_middle(value: &str, max_chars: usize) -> String {
    let count = value.chars().count();
    if count <= max_chars || max_chars < 10 {
        return value.to_owned();
    }
    let head = (max_chars - 3) / 2;
    let tail = max_chars - 3 - head;
    let start: String = value.chars().take(head).collect();
    let end: String = value.chars().skip(count - tail).collect();
    format!("{start}...{end}")
}
