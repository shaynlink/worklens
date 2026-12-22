//! Native `GitGraph` tab: CoreGraphics lane graph + search filter + +50 pagination + commit inspector.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::git_graph_canvas::GitGraphCanvas;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SearchField;

pub(crate) struct GitGraphTabView {
    container: Retained<FlippedView>,
    _filter_field: SearchField,
    _more_btn: ActionButton,
    canvas: GitGraphCanvas,
    details_card: CardView,
    details_title: Retained<NSTextField>,
    details_scroll: ScrollContainer,
    file_buttons: Vec<ActionButton>,
    _cherry_pick_btn: ActionButton,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl GitGraphTabView {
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

        let f_s = sender.clone();
        let filter_field = SearchField::new(
            mtm,
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(280.0, 28.0)),
            "Filter commits by message, author, SHA…",
            move |q| f_s.dispatch(DesktopEvent::Git(GitEvent::FilterGraph(q))),
        );
        container.addSubview(filter_field.view());

        let m_s = sender.clone();
        let more_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(290.0, 0.0), NSSize::new(116.0, 28.0)),
            "Load +50",
            ButtonStyle::Secondary,
            theme,
            move || m_s.dispatch(DesktopEvent::Git(GitEvent::LoadMoreCommits)),
        );
        container.addSubview(more_btn.view());

        let left_w = (frame.size.width * 0.62).max(320.0);
        let right_w = (frame.size.width - left_w - 12.0).max(240.0);
        let body_h = (frame.size.height - 38.0).max(200.0);

        let c_s = sender.clone();
        let canvas = GitGraphCanvas::new(
            mtm,
            NSRect::new(NSPoint::new(0.0, 36.0), NSSize::new(left_w, body_h)),
            theme.palette,
            move |sha| c_s.dispatch(DesktopEvent::Git(GitEvent::SelectCommit(sha))),
        );
        container.addSubview(canvas.view());

        let details_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(left_w + 12.0, 36.0),
                NSSize::new(right_w, body_h),
            ),
            theme,
        );
        details_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let details_title = make_label(
            mtm,
            "Commit Details",
            &UiTheme::heading_font(14.0),
            &theme.text_primary,
        );
        details_title.setFrame(NSRect::new(
            NSPoint::new(12.0, 10.0),
            NSSize::new(right_w - 110.0, 20.0),
        ));
        details_card.view().addSubview(&details_title);

        let cp_s = sender.clone();
        let cherry_pick_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(right_w - 102.0, 6.0), NSSize::new(92.0, 24.0)),
            "Cherry-pick",
            ButtonStyle::Secondary,
            theme,
            move || {
                cp_s.dispatch(DesktopEvent::Git(GitEvent::RefreshTabData));
            },
        );
        details_card.view().addSubview(cherry_pick_btn.view());

        let details_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(12.0, 38.0),
                NSSize::new(right_w - 24.0, (body_h - 48.0).max(120.0)),
            ),
            400.0,
        );
        details_card.view().addSubview(details_scroll.scroll_view());
        container.addSubview(details_card.view());

        Self {
            container,
            _filter_field: filter_field,
            _more_btn: more_btn,
            canvas,
            details_card,
            details_title,
            details_scroll,
            file_buttons: Vec::new(),
            _cherry_pick_btn: cherry_pick_btn,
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
        self.details_card.apply_theme(theme);
        self.details_title.setTextColor(Some(&theme.text_primary));

        let key = format!(
            "dark={};nodes={};sel={:?};files={}",
            theme.palette.is_dark,
            state.git.graph_layout.nodes.len(),
            state.git.selected_commit_sha,
            state.git.commit_files.len()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        self.canvas.update(
            &state.git.graph_layout,
            theme.palette,
            state.git.selected_commit_sha.as_deref(),
        );

        for sub in self.details_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.file_buttons.clear();

        let doc = self.details_scroll.document_view();
        let w = doc.frame().size.width.max(200.0);
        let Some(sha) = state.git.selected_commit_sha.as_deref() else {
            let empty = make_label(
                self.mtm,
                "Select a commit row in the graph to inspect parents, signature, and files.",
                &UiTheme::body_font(12.0),
                &theme.text_muted,
            );
            empty.setFrame(NSRect::new(
                NSPoint::new(0.0, 8.0),
                NSSize::new(w - 8.0, 36.0),
            ));
            doc.addSubview(&empty);
            return;
        };

        let mut y = 4.0;
        if let Some(node) = state
            .git
            .graph_layout
            .nodes
            .iter()
            .find(|n| n.commit.sha == sha)
        {
            let sig = node
                .commit
                .signature_status
                .as_deref()
                .unwrap_or("unsigned");
            let info = format!(
                "SHA: {}\nAuthor: {} <{}>\nDate: {}\nSignature: {} {}\n\n{}\n{}",
                node.commit.sha,
                node.commit.author,
                node.commit.author_email,
                node.commit.date,
                sig,
                node.commit.signer.as_deref().unwrap_or(""),
                node.commit.subject,
                node.commit.body
            );
            let lines = info.lines().count().max(4) as f64;
            let h = (lines * 16.0 + 8.0).clamp(90.0, 220.0);
            let lbl = make_mono_label(self.mtm, &info, 11.0, &theme.text_secondary);
            lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 8.0, h)));
            doc.addSubview(&lbl);
            y += h + 8.0;

            let cp_s = self.sender.clone();
            let cp_sha = sha.to_owned();
            let cp = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(0.0, y), NSSize::new(140.0, 24.0)),
                "Cherry-pick Commit",
                ButtonStyle::Secondary,
                theme,
                move || {
                    cp_s.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                        action: "cherry_pick".to_owned(),
                        params: serde_json::json!({ "commit": cp_sha }),
                    }));
                },
            );
            doc.addSubview(cp.view());
            self.file_buttons.push(cp);
            y += 30.0;
        }

        for path in &state.git.commit_files {
            let s = self.sender.clone();
            let p = path.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 8.0, 22.0)),
                &format!("📄 {path}"),
                ButtonStyle::Ghost,
                theme,
                move || {
                    s.dispatch(DesktopEvent::Git(GitEvent::OpenFile(p.clone())));
                    s.dispatch(DesktopEvent::Git(GitEvent::SelectTab(
                        worklens_desktop_core::GitTab::Editor,
                    )));
                },
            );
            doc.addSubview(btn.view());
            self.file_buttons.push(btn);
            y += 24.0;
        }
        self.details_scroll.set_document_height(y.max(280.0));
    }
}
