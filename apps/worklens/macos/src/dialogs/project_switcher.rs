//! Native `⌘O` Project Switcher dialog sheet.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SearchField;

/// Modal Project Switcher (`⌘O`) filtering recent workspaces and launching `NSOpenPanel`.
pub(crate) struct ProjectSwitcherDialog {
    card: CardView,
    title: Retained<NSTextField>,
    search: SearchField,
    _browse_btn: ActionButton,
    _close_btn: ActionButton,
    scroll: ScrollContainer,
    row_buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl ProjectSwitcherDialog {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let card = CardView::new(mtm, frame, theme);
        let title = make_label(
            mtm,
            "Switch Repository (⌘O)",
            &UiTheme::heading_font(16.0),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(20.0, 16.0),
            NSSize::new(320.0, 24.0),
        ));
        card.view().addSubview(&title);

        let browse_sender = sender.clone();
        let browse_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 230.0, 12.0),
                NSSize::new(134.0, 28.0),
            ),
            "Browse Folder…",
            ButtonStyle::Primary,
            theme,
            move || browse_sender.dispatch(DesktopEvent::RequestOpenFolderPicker),
        );
        card.view().addSubview(browse_btn.view());

        let close_sender = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 86.0, 12.0),
                NSSize::new(70.0, 28.0),
            ),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || close_sender.dispatch(DesktopEvent::SetDialog(DialogKind::None)),
        );
        card.view().addSubview(close_btn.view());

        let filter_sender = sender.clone();
        let search = SearchField::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 50.0),
                NSSize::new(frame.size.width - 40.0, 28.0),
            ),
            "Filter recent repositories by name or path…",
            move |q| filter_sender.dispatch(DesktopEvent::UpdateSwitcherFilter(q)),
        );
        card.view().addSubview(search.view());

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 90.0),
                NSSize::new(frame.size.width - 40.0, frame.size.height - 108.0),
            ),
            360.0,
        );
        card.view().addSubview(scroll.scroll_view());

        Self {
            card,
            title,
            search,
            _browse_btn: browse_btn,
            _close_btn: close_btn,
            scroll,
            row_buttons: Vec::new(),
            sender,
            mtm,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.card.view()
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.card.apply_theme(theme);
        self.title.setTextColor(Some(&theme.text_primary));
        if state.switcher_filter.is_empty() {
            self.search.set_text("");
        }

        let key = format!(
            "dark={};q={};n={}",
            theme.palette.is_dark,
            state.switcher_filter,
            state.recent_workspaces.len()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.row_buttons.clear();

        let query = state.switcher_filter.to_ascii_lowercase();
        let width = self.scroll.document_view().frame().size.width;
        let mut y = 4.0;
        for entry in state.recent_workspaces.iter().filter(|item| {
            query.is_empty()
                || item.name.to_ascii_lowercase().contains(&query)
                || item.path.to_ascii_lowercase().contains(&query)
        }) {
            let name_lbl = make_label(
                self.mtm,
                &entry.name,
                &UiTheme::medium_font(13.0),
                &theme.text_primary,
            );
            name_lbl.setFrame(NSRect::new(
                NSPoint::new(4.0, y + 6.0),
                NSSize::new(170.0, 20.0),
            ));
            self.scroll.document_view().addSubview(&name_lbl);

            let path_lbl = make_mono_label(self.mtm, &entry.path, 11.5, &theme.text_muted);
            path_lbl.setFrame(NSRect::new(
                NSPoint::new(180.0, y + 7.0),
                NSSize::new((width - 280.0).max(160.0), 18.0),
            ));
            self.scroll.document_view().addSubview(&path_lbl);

            let s = self.sender.clone();
            let path = entry.path.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(width - 92.0, y + 2.0), NSSize::new(84.0, 26.0)),
                "Open",
                ButtonStyle::Secondary,
                theme,
                move || s.dispatch(DesktopEvent::OpenWorkspace(path.clone())),
            );
            self.scroll.document_view().addSubview(btn.view());
            self.row_buttons.push(btn);
            y += 36.0;
        }
        self.scroll.set_document_height(y.max(300.0));
    }
}
