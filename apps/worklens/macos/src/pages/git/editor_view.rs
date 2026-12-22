//! Native Git Studio Code Editor tab with Fuzzy File Finder (`⌘P`) and `CodeEditorView`.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent};
use worklens_ui_kit::code_editor::CodeEditorView;
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SearchField;

pub(crate) struct CodeEditorTabView {
    container: Retained<FlippedView>,
    list_card: CardView,
    _filter_field: SearchField,
    list_scroll: ScrollContainer,
    file_buttons: Vec<ActionButton>,
    editor_card: CardView,
    file_title: Retained<NSTextField>,
    dirty_lbl: Retained<NSTextField>,
    save_btn: ActionButton,
    editor: CodeEditorView,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl CodeEditorTabView {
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

        let left_w = 280.0;
        let list_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(left_w, frame.size.height),
            ),
            theme,
        );
        list_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);

        let f_s = sender.clone();
        let filter_field = SearchField::new(
            mtm,
            NSRect::new(NSPoint::new(10.0, 10.0), NSSize::new(left_w - 20.0, 28.0)),
            "Quick Open file (⌘P)…",
            move |q| f_s.dispatch(DesktopEvent::Git(GitEvent::FilterFiles(q))),
        );
        list_card.view().addSubview(filter_field.view());

        let list_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, 46.0),
                NSSize::new(left_w - 20.0, (frame.size.height - 56.0).max(200.0)),
            ),
            400.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let right_w = (frame.size.width - left_w - 14.0).max(340.0);
        let editor_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(left_w + 14.0, 0.0),
                NSSize::new(right_w, frame.size.height),
            ),
            theme,
        );
        editor_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let file_title = make_label(
            mtm,
            "Select a file from workspace tree",
            &UiTheme::heading_font(13.5),
            &theme.text_primary,
        );
        file_title.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new((right_w - 220.0).max(120.0), 20.0),
        ));
        editor_card.view().addSubview(&file_title);

        let dirty_lbl = make_mono_label(mtm, "", 11.0, &theme.warning);
        dirty_lbl.setFrame(NSRect::new(
            NSPoint::new(right_w - 196.0, 14.0),
            NSSize::new(82.0, 16.0),
        ));
        dirty_lbl.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        editor_card.view().addSubview(&dirty_lbl);

        let sv_s = sender.clone();
        let save_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(right_w - 106.0, 8.0), NSSize::new(92.0, 26.0)),
            "Save (⌘S)",
            ButtonStyle::Primary,
            theme,
            move || sv_s.dispatch(DesktopEvent::Git(GitEvent::SaveOpenFile)),
        );
        save_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        editor_card.view().addSubview(save_btn.view());

        let ed_s = sender.clone();
        let editor = CodeEditorView::new(
            mtm,
            NSRect::new(
                NSPoint::new(12.0, 42.0),
                NSSize::new(right_w - 24.0, (frame.size.height - 54.0).max(220.0)),
            ),
            theme,
            move |text| ed_s.dispatch(DesktopEvent::Git(GitEvent::UpdateEditorDraft(text))),
        );
        editor_card.view().addSubview(editor.view());
        container.addSubview(editor_card.view());

        Self {
            container,
            list_card,
            _filter_field: filter_field,
            list_scroll,
            file_buttons: Vec::new(),
            editor_card,
            file_title,
            dirty_lbl,
            save_btn,
            editor,
            sender,
            mtm,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.list_card.apply_theme(theme);
        self.editor_card.apply_theme(theme);
        self.file_title.setTextColor(Some(&theme.text_primary));
        self.dirty_lbl.setTextColor(Some(&theme.warning));

        if let Some(file) = &state.git.open_file {
            self.file_title
                .setStringValue(&NSString::from_str(&file.path));
            self.dirty_lbl
                .setStringValue(&NSString::from_str(if state.git.editor_dirty {
                    "Modified"
                } else {
                    "Saved"
                }));
            self.save_btn.set_enabled(state.git.editor_dirty);
            self.editor
                .set_document(&file.path, &state.git.editor_draft, theme);
        } else {
            self.file_title
                .setStringValue(&NSString::from_str("Select a file from workspace tree"));
            self.dirty_lbl.setStringValue(&NSString::from_str(""));
            self.save_btn.set_enabled(false);
            self.editor.set_document("", "", theme);
        }

        let key = format!(
            "dark={};files={};q={};open={:?}",
            theme.palette.is_dark,
            state.git.repo_files.len(),
            state.git.fuzzy_filter,
            state.git.open_file.as_ref().map(|f| &f.path)
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.file_buttons.clear();

        let q = state.git.fuzzy_filter.trim().to_ascii_lowercase();
        let mut y = 4.0;
        let w = self
            .list_scroll
            .document_view()
            .frame()
            .size
            .width
            .max(200.0);
        for path in state
            .git
            .repo_files
            .iter()
            .filter(|p| q.is_empty() || p.to_ascii_lowercase().contains(&q))
            .take(200)
        {
            let s = self.sender.clone();
            let p = path.clone();
            let is_open = state
                .git
                .open_file
                .as_ref()
                .is_some_and(|f| f.path == *path);
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(2.0, y), NSSize::new(w - 6.0, 24.0)),
                path,
                if is_open {
                    ButtonStyle::Secondary
                } else {
                    ButtonStyle::Ghost
                },
                theme,
                move || s.dispatch(DesktopEvent::Git(GitEvent::OpenFile(p.clone()))),
            );
            self.list_scroll.document_view().addSubview(btn.view());
            self.file_buttons.push(btn);
            y += 27.0;
        }
        self.list_scroll.set_document_height(y.max(240.0));
    }
}
