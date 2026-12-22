//! Git Studio root page: Control Bar + Sidebar (`Live tracking` + 13 views) + Active Subview.

pub mod changes_diff;
pub mod editor_view;
pub mod github_governance;
pub mod graph_view;
pub mod merge_view;
pub mod tools_infra;
pub mod tools_repo;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::json;
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent, GitTab};
use worklens_ui_kit::containers::{CardView, FlippedView};
use worklens_ui_kit::controls::{ActionButton, BadgePill, ButtonStyle, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

use self::changes_diff::ChangesDiffTabView;
use self::editor_view::CodeEditorTabView;
use self::github_governance::GitHubGovernanceTabView;
use self::graph_view::GitGraphTabView;
use self::merge_view::MergeConflictTabView;
use self::tools_infra::GitInfraToolsView;
use self::tools_repo::GitRepoToolsView;

const GIT_SIDEBAR_W: f64 = 166.0;

pub(crate) struct GitStudioView {
    container: Retained<FlippedView>,
    control_card: CardView,
    live_badge: BadgePill,
    feedback_lbl: Retained<NSTextField>,
    _fetch_btn: ActionButton,
    _pull_btn: ActionButton,
    _push_btn: ActionButton,
    _refresh_btn: ActionButton,
    sidebar_card: CardView,
    tab_buttons: Vec<ActionButton>,
    changes_view: ChangesDiffTabView,
    graph_view: GitGraphTabView,
    merge_view: MergeConflictTabView,
    editor_view: CodeEditorTabView,
    repo_tools_view: GitRepoToolsView,
    infra_tools_view: GitInfraToolsView,
    governance_view: GitHubGovernanceTabView,
}

impl GitStudioView {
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
        let control_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 8.0), NSSize::new(w - 32.0, 44.0)),
            theme,
        );
        control_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);

        let live_badge = BadgePill::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 11.0), NSSize::new(132.0, 22.0)),
            "Live tracking",
            &theme.accent_bg,
            &theme.success,
            &theme.success,
        );
        control_card.view().addSubview(live_badge.view());

        let mut bx = 156.0;
        let mk_action_btn = |title: &str, act: &'static str, x: f64| {
            let s = sender.clone();
            ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(x, 8.0), NSSize::new(76.0, 28.0)),
                title,
                ButtonStyle::Secondary,
                theme,
                move || {
                    s.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                        action: act.to_owned(),
                        params: json!({}),
                    }));
                },
            )
        };
        let fetch_btn = mk_action_btn("Fetch", "fetch", bx);
        bx += 82.0;
        let pull_btn = mk_action_btn("Pull", "pull", bx);
        bx += 82.0;
        let push_btn = mk_action_btn("Push", "push", bx);
        bx += 82.0;

        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(bx, 8.0), NSSize::new(82.0, 28.0)),
            "Refresh",
            ButtonStyle::Ghost,
            theme,
            move || rf_s.dispatch(DesktopEvent::Git(GitEvent::RefreshTabData)),
        );

        for b in [
            fetch_btn.view(),
            pull_btn.view(),
            push_btn.view(),
            refresh_btn.view(),
        ] {
            control_card.view().addSubview(b);
        }

        let feedback_lbl = make_mono_label(mtm, "", 11.0, &theme.text_muted);
        feedback_lbl.setFrame(NSRect::new(
            NSPoint::new(bx + 94.0, 13.0),
            NSSize::new((w - bx - 140.0).max(120.0), 18.0),
        ));
        feedback_lbl.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        control_card.view().addSubview(&feedback_lbl);
        container.addSubview(control_card.view());

        let body_y = 60.0;
        let body_h = (frame.size.height - body_y - 68.0).max(260.0);
        let sidebar_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(16.0, body_y),
                NSSize::new(GIT_SIDEBAR_W, body_h),
            ),
            theme,
        );
        sidebar_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);

        let mut tab_buttons = Vec::with_capacity(GitTab::ALL.len());
        let mut ty = 10.0;
        for tab in GitTab::ALL {
            let ts = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(
                    NSPoint::new(8.0, ty),
                    NSSize::new(GIT_SIDEBAR_W - 16.0, 26.0),
                ),
                tab.title(),
                ButtonStyle::Ghost,
                theme,
                move || ts.dispatch(DesktopEvent::Git(GitEvent::SelectTab(tab))),
            );
            sidebar_card.view().addSubview(btn.view());
            tab_buttons.push(btn);
            ty += 29.0;
        }
        container.addSubview(sidebar_card.view());

        let stage_x = 16.0 + GIT_SIDEBAR_W + 12.0;
        let stage_frame = NSRect::new(
            NSPoint::new(stage_x, body_y),
            NSSize::new((w - stage_x - 16.0).max(400.0), body_h),
        );

        let changes_view = ChangesDiffTabView::new(mtm, stage_frame, theme, sender.clone());
        let graph_view = GitGraphTabView::new(mtm, stage_frame, theme, sender.clone());
        let merge_view = MergeConflictTabView::new(mtm, stage_frame, theme, sender.clone());
        let editor_view = CodeEditorTabView::new(mtm, stage_frame, theme, sender.clone());
        let repo_tools_view = GitRepoToolsView::new(mtm, stage_frame, theme, sender.clone());
        let infra_tools_view = GitInfraToolsView::new(mtm, stage_frame, theme, sender.clone());
        let governance_view = GitHubGovernanceTabView::new(mtm, stage_frame, theme, sender);

        for v in [
            changes_view.view(),
            graph_view.view(),
            merge_view.view(),
            editor_view.view(),
            repo_tools_view.view(),
            infra_tools_view.view(),
            governance_view.view(),
        ] {
            v.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable,
            );
            v.setHidden(true);
            container.addSubview(v);
        }

        Self {
            container,
            control_card,
            live_badge,
            feedback_lbl,
            _fetch_btn: fetch_btn,
            _pull_btn: pull_btn,
            _push_btn: push_btn,
            _refresh_btn: refresh_btn,
            sidebar_card,
            tab_buttons,
            changes_view,
            graph_view,
            merge_view,
            editor_view,
            repo_tools_view,
            infra_tools_view,
            governance_view,
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.control_card.apply_theme(theme);
        self.sidebar_card.apply_theme(theme);
        self.live_badge.update(
            &format!("Live · rev #{}", state.watcher_revision),
            &theme.accent_bg,
            &theme.success,
            &theme.success,
        );
        self.feedback_lbl.setStringValue(&NSString::from_str(
            state.git.action_feedback.as_deref().unwrap_or(""),
        ));

        for (idx, tab) in GitTab::ALL.iter().enumerate() {
            if let Some(btn) = self.tab_buttons.get(idx) {
                btn.set_enabled(*tab != state.git.active_tab);
            }
        }

        let active = state.git.active_tab;
        self.changes_view
            .view()
            .setHidden(!matches!(active, GitTab::Changes));
        self.graph_view
            .view()
            .setHidden(!matches!(active, GitTab::Graph));
        self.merge_view
            .view()
            .setHidden(!matches!(active, GitTab::Merge));
        self.editor_view
            .view()
            .setHidden(!matches!(active, GitTab::Editor));
        self.repo_tools_view.view().setHidden(!matches!(
            active,
            GitTab::History | GitTab::Rebase | GitTab::Stash | GitTab::Branches
        ));
        self.infra_tools_view.view().setHidden(!matches!(
            active,
            GitTab::Worktrees | GitTab::Lfs | GitTab::Submodules | GitTab::Signing
        ));
        self.governance_view
            .view()
            .setHidden(!matches!(active, GitTab::Governance));

        match active {
            GitTab::Changes => self.changes_view.render(state, theme),
            GitTab::Graph => self.graph_view.render(state, theme),
            GitTab::Merge => self.merge_view.render(state, theme),
            GitTab::Editor => self.editor_view.render(state, theme),
            GitTab::History | GitTab::Rebase | GitTab::Stash | GitTab::Branches => {
                self.repo_tools_view.render(state, theme);
            }
            GitTab::Worktrees | GitTab::Lfs | GitTab::Submodules | GitTab::Signing => {
                self.infra_tools_view.render(state, theme);
            }
            GitTab::Governance => self.governance_view.render(state, theme),
        }
    }
}
