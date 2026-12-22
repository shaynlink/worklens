//! Multi-Repo Workspaces page: workspace selector, import from recent, cross-repo status & batch operations.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{DesktopEvent, DesktopState, OpsEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct WorkspacesPageView {
    container: Retained<FlippedView>,
    header_card: CardView,
    title_lbl: Retained<NSTextField>,
    _create_btn: ActionButton,
    _fetch_all_btn: ActionButton,
    _pull_all_btn: ActionButton,
    _refresh_btn: ActionButton,
    list_card: CardView,
    list_scroll: ScrollContainer,
    ws_buttons: Vec<ActionButton>,
    detail_card: CardView,
    detail_scroll: ScrollContainer,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    last_key: String,
}

impl WorkspacesPageView {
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
            NSRect::new(NSPoint::new(16.0, 8.0), NSSize::new(w - 32.0, 56.0)),
            theme,
        );
        header_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let title_lbl = make_label(
            mtm,
            "Multi-Repo Workspaces",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        title_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 16.0),
            NSSize::new(260.0, 22.0),
        ));
        header_card.view().addSubview(&title_lbl);

        let cs = sender.clone();
        let create_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 492.0, 14.0), NSSize::new(136.0, 26.0)),
            "Import from Recent",
            ButtonStyle::Primary,
            theme,
            move || cs.dispatch(DesktopEvent::Ops(OpsEvent::WorkspaceCreateFromRecent)),
        );
        let fs = sender.clone();
        let fetch_all_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 348.0, 14.0), NSSize::new(88.0, 26.0)),
            "Batch Fetch",
            ButtonStyle::Secondary,
            theme,
            move || {
                fs.dispatch(DesktopEvent::Ops(OpsEvent::WorkspaceRunBatch(
                    "fetch".to_owned(),
                )))
            },
        );
        let ps = sender.clone();
        let pull_all_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 252.0, 14.0), NSSize::new(88.0, 26.0)),
            "Batch Pull",
            ButtonStyle::Secondary,
            theme,
            move || {
                ps.dispatch(DesktopEvent::Ops(OpsEvent::WorkspaceRunBatch(
                    "pull".to_owned(),
                )))
            },
        );
        let rs = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 156.0, 14.0), NSSize::new(112.0, 26.0)),
            "Refresh",
            ButtonStyle::Ghost,
            theme,
            move || rs.dispatch(DesktopEvent::Ops(OpsEvent::WorkspacesRefresh)),
        );
        for b in [
            create_btn.view(),
            fetch_all_btn.view(),
            pull_all_btn.view(),
            refresh_btn.view(),
        ] {
            b.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            header_card.view().addSubview(b);
        }
        container.addSubview(header_card.view());

        let left_w = 280.0;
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
            260.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let detail_w = (w - left_w - 44.0).max(320.0);
        let detail_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(left_w + 28.0, 72.0),
                NSSize::new(detail_w, body_h),
            ),
            theme,
        );
        detail_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let detail_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(detail_w - 16.0, body_h - 16.0),
            ),
            300.0,
        );
        detail_card.view().addSubview(detail_scroll.scroll_view());
        container.addSubview(detail_card.view());

        Self {
            container,
            header_card,
            title_lbl,
            _create_btn: create_btn,
            _fetch_all_btn: fetch_all_btn,
            _pull_all_btn: pull_all_btn,
            _refresh_btn: refresh_btn,
            list_card,
            list_scroll,
            ws_buttons: Vec::new(),
            detail_card,
            detail_scroll,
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
        self.detail_card.apply_theme(theme);
        self.title_lbl.setTextColor(Some(&theme.text_primary));

        let key = format!(
            "dark={};ws={};sel={:?};st={:?};bt={:?}",
            theme.palette.is_dark,
            state.ops.multi_workspaces.len(),
            state.ops.selected_workspace_id,
            state.ops.multi_status.as_ref().map(|s| s.repos.len()),
            state.ops.multi_batch_report.as_ref().map(|b| b.succeeded),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.ws_buttons.clear();
        let mut y = 6.0;
        for ws in &state.ops.multi_workspaces {
            let ss = self.sender.clone();
            let id = ws.id.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(4.0, y), NSSize::new(190.0, 26.0)),
                &format!("{} ({})", ws.name, ws.repos.len()),
                if state.ops.selected_workspace_id.as_deref() == Some(&ws.id) {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Secondary
                },
                theme,
                move || ss.dispatch(DesktopEvent::Ops(OpsEvent::WorkspaceSelect(id.clone()))),
            );
            let ds = self.sender.clone();
            let del_id = ws.id.clone();
            let del = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(198.0, y), NSSize::new(56.0, 26.0)),
                "Del",
                ButtonStyle::Ghost,
                theme,
                move || ds.dispatch(DesktopEvent::Ops(OpsEvent::WorkspaceDelete(del_id.clone()))),
            );
            self.list_scroll.document_view().addSubview(btn.view());
            self.list_scroll.document_view().addSubview(del.view());
            self.ws_buttons.push(btn);
            self.ws_buttons.push(del);
            y += 30.0;
        }
        self.list_scroll.set_document_height(y.max(240.0));

        let ddoc = self.detail_scroll.document_view();
        for sub in ddoc.subviews().to_vec() {
            sub.removeFromSuperview();
        }
        let mut dy = 8.0;
        let dw = ddoc.frame().size.width.max(300.0);
        if let Some(st) = &state.ops.multi_status {
            let hdr = make_label(
                self.mtm,
                &format!(
                    "Total: {}  ·  Clean: {}  ·  Dirty: {}  ·  Ahead: {}  ·  Behind: {}",
                    st.total_repos, st.clean_repos, st.dirty_repos, st.ahead_repos, st.behind_repos
                ),
                &UiTheme::heading_font(13.0),
                &theme.text_primary,
            );
            hdr.setFrame(NSRect::new(
                NSPoint::new(8.0, dy),
                NSSize::new(dw - 16.0, 20.0),
            ));
            ddoc.addSubview(&hdr);
            dy += 28.0;
            for r in &st.repos {
                let s = format!(
                    "{}  [{}]  dirty={} (+{}/~{}/?{})  ↑{} ↓{}  {}",
                    r.name,
                    r.current_branch.as_deref().unwrap_or("-"),
                    r.is_dirty,
                    r.staged_count,
                    r.unstaged_count,
                    r.untracked_count,
                    r.ahead,
                    r.behind,
                    r.last_commit_message.as_deref().unwrap_or("")
                );
                let lbl = make_mono_label(
                    self.mtm,
                    &s,
                    11.0,
                    if r.is_dirty {
                        &theme.warning
                    } else {
                        &theme.text_secondary
                    },
                );
                lbl.setFrame(NSRect::new(
                    NSPoint::new(8.0, dy),
                    NSSize::new(dw - 16.0, 18.0),
                ));
                ddoc.addSubview(&lbl);
                dy += 22.0;
            }
        }
        if let Some(br) = &state.ops.multi_batch_report {
            dy += 8.0;
            let b_hdr = make_label(
                self.mtm,
                &format!(
                    "Last Batch `{}`: {}/{} succeeded",
                    br.operation, br.succeeded, br.total
                ),
                &UiTheme::heading_font(12.5),
                &theme.accent,
            );
            b_hdr.setFrame(NSRect::new(
                NSPoint::new(8.0, dy),
                NSSize::new(dw - 16.0, 18.0),
            ));
            ddoc.addSubview(&b_hdr);
            dy += 22.0;
            for item in &br.results {
                let lbl = make_mono_label(
                    self.mtm,
                    &format!(
                        "  {} {} — {}",
                        if item.success { "✓" } else { "✗" },
                        item.repo_name,
                        item.message
                    ),
                    11.0,
                    if item.success {
                        &theme.success
                    } else {
                        &theme.destructive
                    },
                );
                lbl.setFrame(NSRect::new(
                    NSPoint::new(8.0, dy),
                    NSSize::new(dw - 16.0, 18.0),
                ));
                ddoc.addSubview(&lbl);
                dy += 20.0;
            }
        }
        self.detail_scroll.set_document_height(dy.max(240.0));
    }
}
