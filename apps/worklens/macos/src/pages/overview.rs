//! Native `Overview` page: diff stats, Apps & packages, Needs attention, Recent activity, Disk usage, Provenance.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::Value;
use worklens_desktop_core::{ActivePage, DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::theme::UiTheme;

/// Native AppKit implementation of Worklens `overview.tsx`.
pub(crate) struct OverviewView {
    container: Retained<FlippedView>,
    scroll: ScrollContainer,
    stats_card: CardView,
    stats_title: Retained<NSTextField>,
    stats_body: Retained<NSTextField>,
    apps_card: CardView,
    apps_title: Retained<NSTextField>,
    apps_rows: Retained<FlippedView>,
    app_buttons: Vec<ActionButton>,
    attention_card: CardView,
    attention_title: Retained<NSTextField>,
    attention_body: Retained<NSTextField>,
    trust_btn: ActionButton,
    activity_card: CardView,
    activity_title: Retained<NSTextField>,
    activity_body: Retained<NSTextField>,
    storage_card: CardView,
    storage_title: Retained<NSTextField>,
    storage_body: Retained<NSTextField>,
    _folder_sizes_btn: ActionButton,
    provenance_badges: Vec<BadgePill>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl OverviewView {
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
            ScrollContainer::new(mtm, NSRect::new(NSPoint::new(0.0, 0.0), frame.size), 920.0);
        container.addSubview(scroll.scroll_view());

        let w = (frame.size.width - 40.0).max(600.0);
        let stats_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(20.0, 14.0), NSSize::new(w, 108.0)),
            theme,
        );
        stats_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let stats_title = make_label(
            mtm,
            "Repository Overview",
            &UiTheme::bold_font(17.0),
            &theme.text_primary,
        );
        stats_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(360.0, 22.0),
        ));
        let stats_body = make_mono_label(mtm, "Loading summary…", 12.0, &theme.text_secondary);
        stats_body.setFrame(NSRect::new(
            NSPoint::new(16.0, 44.0),
            NSSize::new(w - 32.0, 48.0),
        ));
        stats_body.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        stats_card.view().addSubview(&stats_title);
        stats_card.view().addSubview(&stats_body);
        scroll.document_view().addSubview(stats_card.view());

        let half_w = ((w - 16.0) / 2.0).max(280.0);
        let attention_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(20.0, 136.0), NSSize::new(half_w, 168.0)),
            theme,
        );
        let attention_title = make_label(
            mtm,
            "Needs Attention",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        attention_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(240.0, 20.0),
        ));
        let attention_body = make_mono_label(mtm, "", 11.5, &theme.text_secondary);
        attention_body.setFrame(NSRect::new(
            NSPoint::new(16.0, 42.0),
            NSSize::new(half_w - 32.0, 74.0),
        ));
        let trust_s = sender.clone();
        let trust_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 124.0), NSSize::new(168.0, 28.0)),
            "Trust Repository",
            ButtonStyle::Primary,
            theme,
            move || trust_s.dispatch(DesktopEvent::SetWorkspaceTrust(true)),
        );
        attention_card.view().addSubview(&attention_title);
        attention_card.view().addSubview(&attention_body);
        attention_card.view().addSubview(trust_btn.view());
        scroll.document_view().addSubview(attention_card.view());

        let storage_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(20.0 + half_w + 16.0, 136.0),
                NSSize::new(half_w, 168.0),
            ),
            theme,
        );
        let storage_title = make_label(
            mtm,
            "Storage & Provenance",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        storage_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(260.0, 20.0),
        ));
        let storage_body = make_mono_label(mtm, "", 11.5, &theme.text_secondary);
        storage_body.setFrame(NSRect::new(
            NSPoint::new(16.0, 42.0),
            NSSize::new(half_w - 32.0, 74.0),
        ));
        let fs_s = sender.clone();
        let folder_sizes_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 124.0), NSSize::new(172.0, 28.0)),
            "Analyze Folder Sizes…",
            ButtonStyle::Secondary,
            theme,
            move || fs_s.dispatch(DesktopEvent::SetDialog(DialogKind::FolderSizes)),
        );
        storage_card.view().addSubview(&storage_title);
        storage_card.view().addSubview(&storage_body);
        storage_card.view().addSubview(folder_sizes_btn.view());
        scroll.document_view().addSubview(storage_card.view());

        let apps_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(20.0, 320.0), NSSize::new(w, 250.0)),
            theme,
        );
        apps_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let apps_title = make_label(
            mtm,
            "Apps & Packages",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        apps_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(300.0, 20.0),
        ));
        let apps_rows = FlippedView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 44.0), NSSize::new(w - 32.0, 192.0)),
        );
        apps_rows.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        apps_card.view().addSubview(&apps_title);
        apps_card.view().addSubview(&apps_rows);
        scroll.document_view().addSubview(apps_card.view());

        let activity_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(20.0, 586.0), NSSize::new(w, 220.0)),
            theme,
        );
        activity_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let activity_title = make_label(
            mtm,
            "Recent Activity",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        activity_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 14.0),
            NSSize::new(300.0, 20.0),
        ));
        let activity_body = make_mono_label(mtm, "", 11.5, &theme.text_secondary);
        activity_body.setFrame(NSRect::new(
            NSPoint::new(16.0, 44.0),
            NSSize::new(w - 32.0, 160.0),
        ));
        activity_body.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        activity_card.view().addSubview(&activity_title);
        activity_card.view().addSubview(&activity_body);
        scroll.document_view().addSubview(activity_card.view());

        Self {
            container,
            scroll,
            stats_card,
            stats_title,
            stats_body,
            apps_card,
            apps_title,
            apps_rows,
            app_buttons: Vec::new(),
            attention_card,
            attention_title,
            attention_body,
            trust_btn,
            activity_card,
            activity_title,
            activity_body,
            storage_card,
            storage_title,
            storage_body,
            _folder_sizes_btn: folder_sizes_btn,
            provenance_badges: Vec::new(),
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
        self.stats_card.apply_theme(theme);
        self.attention_card.apply_theme(theme);
        self.storage_card.apply_theme(theme);
        self.apps_card.apply_theme(theme);
        self.activity_card.apply_theme(theme);

        for lbl in [
            &self.stats_title,
            &self.attention_title,
            &self.storage_title,
            &self.apps_title,
            &self.activity_title,
        ] {
            lbl.setTextColor(Some(&theme.text_primary));
        }
        for lbl in [
            &self.stats_body,
            &self.attention_body,
            &self.storage_body,
            &self.activity_body,
        ] {
            lbl.setTextColor(Some(&theme.text_secondary));
        }

        self.trust_btn
            .set_enabled(!state.trusted && state.repository.is_some());
        self.trust_btn.set_title(if state.trusted {
            "Trusted Workspace ✓"
        } else {
            "Trust Repository"
        });

        let comp_count = state
            .component_graph
            .as_ref()
            .map_or(0, |cg| cg.nodes.len());
        let key = format!(
            "dark={};repo={:?};tr={};comp={};rev={};add={};del={};fs={}",
            theme.palette.is_dark,
            state.repository,
            state.trusted,
            comp_count,
            state.watcher_revision,
            state.diff_summary.additions,
            state.diff_summary.deletions,
            state.folder_sizes_report.is_some(),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        let local_count = state
            .component_graph
            .as_ref()
            .map_or(0, |cg| cg.nodes.iter().filter(|n| !n.external).count());
        let ds = state.diff_summary;
        self.stats_body.setStringValue(&NSString::from_str(&format!(
            "Branch: {}  |  Working diff: +{} / -{}  |  Staged: {} · Unstaged: {} · Conflicts: {}\nComponents: {} local / {} total  |  Worktrees: {}  |  Trust: {}",
            state.current_branch.as_deref().unwrap_or("-"),
            ds.additions,
            ds.deletions,
            ds.staged,
            ds.unstaged,
            ds.conflicted,
            local_count,
            comp_count,
            state.worktrees.len(),
            if state.trusted { "Trusted" } else { "Read-only" }
        )));

        let mut attention = Vec::new();
        if !state.trusted {
            attention.push(
                "• Workspace is Read-only: Nx plugins and local commands require explicit Trust.",
            );
        }
        if ds.conflicted > 0 {
            attention.push("• Merge conflicts detected in working tree (inspect in Git Studio).");
        }
        if let Some(vals) = &state.validations_payload
            && let Some(items) = vals.as_array()
            && !items.is_empty()
        {
            attention.push("• Architecture validation warnings reported.");
        }
        if attention.is_empty() {
            attention.push("• Workspace checks clean — no blockers reported.");
        }
        self.attention_body
            .setStringValue(&NSString::from_str(&attention.join("\n")));

        let storage_text = state.folder_sizes_report.as_ref().map_or_else(
            || "Click Analyze Folder Sizes… to scan files, directories & top offenders.".to_owned(),
            |rep| {
                format!(
                    "Disk footprint: {:.1} MB across {} files & {} dirs ({} ms).",
                    rep.total_bytes as f64 / (1024.0 * 1024.0),
                    rep.total_files,
                    rep.total_dirs,
                    rep.duration_ms
                )
            },
        );
        self.storage_body
            .setStringValue(&NSString::from_str(&storage_text));

        for badge in self.provenance_badges.drain(..) {
            badge.view().removeFromSuperview();
        }
        if let Some(cg) = &state.component_graph {
            let mut bx = 200.0;
            for src in cg.sources.iter().take(4) {
                let badge = BadgePill::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(bx, 127.0), NSSize::new(92.0, 22.0)),
                    &src.source,
                    &theme.accent_bg,
                    &theme.accent,
                    &theme.accent,
                );
                self.storage_card.view().addSubview(badge.view());
                self.provenance_badges.push(badge);
                bx += 98.0;
            }
        }

        let commits = state
            .status_payload
            .as_ref()
            .and_then(|s| s.get("commits"))
            .and_then(Value::as_array)
            .map_or_else(
                || "No commit history returned.".to_owned(),
                |arr| {
                    arr.iter()
                        .take(8)
                        .map(|c| {
                            let sha = c.get("sha").and_then(Value::as_str).unwrap_or("-");
                            let short = sha.get(..7).unwrap_or(sha);
                            let subj = c.get("subject").and_then(Value::as_str).unwrap_or("-");
                            let author = c.get("author").and_then(Value::as_str).unwrap_or("-");
                            format!("{short}  {subj}  — {author}")
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                },
            );
        self.activity_body
            .setStringValue(&NSString::from_str(&commits));

        for sub in self.apps_rows.subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.app_buttons.clear();
        if let Some(cg) = &state.component_graph {
            let mut y = 0.0;
            let row_w = self.apps_rows.frame().size.width;
            for comp in cg.nodes.iter().filter(|n| !n.external).take(24) {
                let title = make_label(
                    self.mtm,
                    &comp.name,
                    &UiTheme::medium_font(12.5),
                    &theme.text_primary,
                );
                title.setFrame(NSRect::new(
                    NSPoint::new(4.0, y + 4.0),
                    NSSize::new(200.0, 18.0),
                ));
                let meta = make_mono_label(
                    self.mtm,
                    &format!(
                        "{}  ·  {}  ·  {}",
                        comp.category.label(),
                        comp.root,
                        comp.ecosystem
                    ),
                    11.5,
                    &theme.text_muted,
                );
                meta.setFrame(NSRect::new(
                    NSPoint::new(212.0, y + 5.0),
                    NSSize::new((row_w - 320.0).max(160.0), 18.0),
                ));
                let s = self.sender.clone();
                let cid = comp.id.clone();
                let btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(row_w - 96.0, y), NSSize::new(88.0, 24.0)),
                    "Inspect",
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        s.dispatch(DesktopEvent::SelectComponent(Some(cid.clone())));
                        s.dispatch(DesktopEvent::Navigate(ActivePage::Architecture));
                    },
                );
                self.apps_rows.addSubview(&title);
                self.apps_rows.addSubview(&meta);
                self.apps_rows.addSubview(btn.view());
                self.app_buttons.push(btn);
                y += 30.0;
            }
            self.apps_card.view().setFrame(NSRect::new(
                NSPoint::new(20.0, 320.0),
                NSSize::new(
                    self.apps_card.view().frame().size.width,
                    (y + 60.0).clamp(140.0, 360.0),
                ),
            ));
            let next_y = 320.0 + self.apps_card.view().frame().size.height + 16.0;
            self.activity_card.view().setFrame(NSRect::new(
                NSPoint::new(20.0, next_y),
                self.activity_card.view().frame().size,
            ));
            self.scroll.set_document_height(next_y + 240.0);
        }
    }
}
