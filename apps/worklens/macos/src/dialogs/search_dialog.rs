//! Native `⌘K` Search Workspace dialog sheet.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SearchField;

/// Modal global workspace search (`⌘K`) backed by `Operation::Search`.
pub(crate) struct SearchDialog {
    card: CardView,
    title: Retained<NSTextField>,
    scope_lbl: Retained<NSTextField>,
    _search: SearchField,
    _close_btn: ActionButton,
    scroll: ScrollContainer,
    hit_buttons: Vec<ActionButton>,
    hit_badges: Vec<BadgePill>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl SearchDialog {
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
            "Search Workspace (⌘K)",
            &UiTheme::heading_font(16.0),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(20.0, 16.0),
            NSSize::new(320.0, 24.0),
        ));
        card.view().addSubview(&title);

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

        let search_sender = sender.clone();
        let search = SearchField::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 50.0),
                NSSize::new(frame.size.width - 40.0, 28.0),
            ),
            "Search projects, documents, agents, notes, and logs…",
            move |query| search_sender.dispatch(DesktopEvent::UpdateSearchQuery(query)),
        );
        card.view().addSubview(search.view());

        let scope_lbl = make_label(
            mtm,
            "Type to query indexed projects, documents, agents, notes, and logs.",
            &UiTheme::body_font(11.5),
            &theme.text_muted,
        );
        scope_lbl.setFrame(NSRect::new(
            NSPoint::new(20.0, 84.0),
            NSSize::new(frame.size.width - 40.0, 18.0),
        ));
        card.view().addSubview(&scope_lbl);

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0, 108.0),
                NSSize::new(frame.size.width - 40.0, frame.size.height - 126.0),
            ),
            340.0,
        );
        card.view().addSubview(scroll.scroll_view());

        Self {
            card,
            title,
            scope_lbl,
            _search: search,
            _close_btn: close_btn,
            scroll,
            hit_buttons: Vec::new(),
            hit_badges: Vec::new(),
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
        self.scope_lbl.setTextColor(Some(&theme.text_muted));
        if !state.search_scope.is_empty() {
            self.scope_lbl
                .setStringValue(&NSString::from_str(&state.search_scope));
        }

        let key = format!(
            "dark={};q={};hits={}",
            theme.palette.is_dark,
            state.search_query,
            state.search_hits.len()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.hit_buttons.clear();
        self.hit_badges.clear();

        if state.search_hits.is_empty() {
            let msg = if state.search_query.trim().is_empty() {
                "Enter at least 1 character and press Return to search."
            } else {
                "No matches returned."
            };
            let empty = make_label(self.mtm, msg, &UiTheme::body_font(12.5), &theme.text_muted);
            empty.setFrame(NSRect::new(
                NSPoint::new(4.0, 12.0),
                NSSize::new(480.0, 20.0),
            ));
            self.scroll.document_view().addSubview(&empty);
            return;
        }

        let width = self.scroll.document_view().frame().size.width;
        let mut y = 4.0;
        for hit in &state.search_hits {
            let badge = BadgePill::new(
                self.mtm,
                NSRect::new(NSPoint::new(4.0, y + 6.0), NSSize::new(82.0, 20.0)),
                &hit.category,
                &theme.accent_bg,
                &theme.accent,
                &theme.accent,
            );
            self.scroll.document_view().addSubview(badge.view());
            self.hit_badges.push(badge);

            let label = make_label(
                self.mtm,
                &hit.label,
                &UiTheme::medium_font(12.5),
                &theme.text_primary,
            );
            label.setFrame(NSRect::new(
                NSPoint::new(96.0, y + 6.0),
                NSSize::new(220.0, 20.0),
            ));
            self.scroll.document_view().addSubview(&label);

            let detail = make_mono_label(self.mtm, &hit.detail, 11.5, &theme.text_muted);
            detail.setFrame(NSRect::new(
                NSPoint::new(324.0, y + 7.0),
                NSSize::new((width - 436.0).max(120.0), 18.0),
            ));
            self.scroll.document_view().addSubview(&detail);

            let s = self.sender.clone();
            let page = hit.target_page;
            let reveal = hit.reveal_path.clone();
            let action_title = if reveal.is_some() { "Reveal" } else { "Open" };
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(width - 96.0, y + 2.0), NSSize::new(84.0, 26.0)),
                action_title,
                ButtonStyle::Secondary,
                theme,
                move || {
                    if let Some(path) = &reveal {
                        s.dispatch(DesktopEvent::OpenSourcePath {
                            path: path.clone(),
                            in_editor: false,
                        });
                    } else {
                        s.dispatch(DesktopEvent::SetDialog(DialogKind::None));
                        s.dispatch(DesktopEvent::Navigate(page));
                    }
                },
            );
            self.scroll.document_view().addSubview(btn.view());
            self.hit_buttons.push(btn);
            y += 34.0;
        }
        self.scroll.set_document_height(y.max(300.0));
    }
}
