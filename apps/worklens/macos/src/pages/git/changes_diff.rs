//! Git Changes, Stage/Unstage/Discard, Commit Composer, Unified Diff & Split Intra-Line Word Diff.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::syntax::compute_intra_line_diff;
use worklens_desktop_core::{DesktopEvent, DesktopState, GitDiffMode, GitEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SegmentControl;

pub(crate) struct ChangesDiffTabView {
    container: Retained<FlippedView>,
    list_card: CardView,
    _stage_all_btn: ActionButton,
    _unstage_all_btn: ActionButton,
    list_scroll: ScrollContainer,
    row_buttons: Vec<ActionButton>,
    commit_card: CardView,
    commit_input: TextInput,
    amend_btn: ActionButton,
    _commit_btn: ActionButton,
    diff_card: CardView,
    diff_title: Retained<NSTextField>,
    mode_segment: SegmentControl,
    diff_scroll: ScrollContainer,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl ChangesDiffTabView {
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

        let left_w = 340.0;
        let commit_h = 114.0;
        let list_h = (frame.size.height - commit_h - 12.0).max(200.0);

        let list_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(left_w, list_h)),
            theme,
        );
        list_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);

        let sa_s = sender.clone();
        let stage_all_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 10.0), NSSize::new(96.0, 26.0)),
            "Stage All",
            ButtonStyle::Secondary,
            theme,
            move || sa_s.dispatch(DesktopEvent::Git(GitEvent::StageAll)),
        );
        list_card.view().addSubview(stage_all_btn.view());

        let ua_s = sender.clone();
        let unstage_all_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(116.0, 10.0), NSSize::new(108.0, 26.0)),
            "Unstage All",
            ButtonStyle::Ghost,
            theme,
            move || ua_s.dispatch(DesktopEvent::Git(GitEvent::UnstageAll)),
        );
        list_card.view().addSubview(unstage_all_btn.view());

        let list_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(10.0, 44.0),
                NSSize::new(left_w - 20.0, list_h - 54.0),
            ),
            300.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let commit_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, list_h + 12.0),
                NSSize::new(left_w, commit_h),
            ),
            theme,
        );
        commit_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        let msg_s = sender.clone();
        let commit_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 14.0), NSSize::new(left_w - 24.0, 30.0)),
            "Commit message…",
            move |msg| {
                msg_s.dispatch(DesktopEvent::Git(GitEvent::UpdateCommitMessage(msg)));
                msg_s.dispatch(DesktopEvent::Git(GitEvent::CommitChanges));
            },
        );
        commit_card.view().addSubview(commit_input.view());

        let am_s = sender.clone();
        let amend_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 58.0), NSSize::new(116.0, 28.0)),
            "Amend: Off",
            ButtonStyle::Ghost,
            theme,
            move || am_s.dispatch(DesktopEvent::Git(GitEvent::ToggleCommitAmend)),
        );
        commit_card.view().addSubview(amend_btn.view());

        let cm_s = sender.clone();
        let msg_ref = commit_input.text_field().clone();
        let commit_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(left_w - 134.0, 58.0), NSSize::new(122.0, 28.0)),
            "Commit",
            ButtonStyle::Primary,
            theme,
            move || {
                cm_s.dispatch(DesktopEvent::Git(GitEvent::UpdateCommitMessage(
                    msg_ref.stringValue().to_string(),
                )));
                cm_s.dispatch(DesktopEvent::Git(GitEvent::CommitChanges));
            },
        );
        commit_card.view().addSubview(commit_btn.view());
        container.addSubview(commit_card.view());

        let right_w = (frame.size.width - left_w - 14.0).max(320.0);
        let diff_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(left_w + 14.0, 0.0),
                NSSize::new(right_w, frame.size.height),
            ),
            theme,
        );
        diff_card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let diff_title = make_label(
            mtm,
            "Diff Viewer",
            &UiTheme::heading_font(14.0),
            &theme.text_primary,
        );
        diff_title.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(right_w - 200.0, 20.0),
        ));
        diff_card.view().addSubview(&diff_title);

        let md_s = sender.clone();
        let mode_segment = SegmentControl::new(
            mtm,
            NSRect::new(NSPoint::new(right_w - 166.0, 8.0), NSSize::new(152.0, 26.0)),
            &["Unified", "Split"],
            0,
            move |idx| {
                md_s.dispatch(DesktopEvent::Git(GitEvent::SetDiffMode(if idx == 1 {
                    GitDiffMode::Split
                } else {
                    GitDiffMode::Unified
                })));
            },
        );
        mode_segment
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        diff_card.view().addSubview(mode_segment.view());

        let diff_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(14.0, 44.0),
                NSSize::new(right_w - 28.0, (frame.size.height - 56.0).max(200.0)),
            ),
            480.0,
        );
        diff_card.view().addSubview(diff_scroll.scroll_view());
        container.addSubview(diff_card.view());

        Self {
            container,
            list_card,
            _stage_all_btn: stage_all_btn,
            _unstage_all_btn: unstage_all_btn,
            list_scroll,
            row_buttons: Vec::new(),
            commit_card,
            commit_input,
            amend_btn,
            _commit_btn: commit_btn,
            diff_card,
            diff_title,
            mode_segment,
            diff_scroll,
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
        self.commit_card.apply_theme(theme);
        self.diff_card.apply_theme(theme);
        self.diff_title.setTextColor(Some(&theme.text_primary));
        self.amend_btn.set_title(if state.git.commit_amend {
            "Amend: On"
        } else {
            "Amend: Off"
        });
        if state.git.commit_message.is_empty() {
            self.commit_input.set_value("");
        }
        self.mode_segment.set_selected(match state.git.diff_mode {
            GitDiffMode::Unified => 0,
            GitDiffMode::Split => 1,
        });

        let changes_len = state.git.snapshot.as_ref().map_or(0, |s| s.changes.len());
        let diff_len = state.git.selected_diff.as_ref().map_or(0, |d| d.text.len());
        let key = format!(
            "dark={};chg={changes_len};sel={:?}:{};mode={:?};diff={diff_len}",
            theme.palette.is_dark,
            state.git.selected_change_path,
            state.git.selected_change_staged,
            state.git.diff_mode
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.row_buttons.clear();

        let mut y = 4.0;
        if let Some(snap) = &state.git.snapshot {
            for ch in &snap.changes {
                let is_staged = ch.index_status != " " && ch.index_status != "?";
                let status_badge = format!("{}{}", ch.index_status, ch.worktree_status);
                let label_s = self.sender.clone();
                let p = ch.path.clone();
                let row_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(0.0, y), NSSize::new(224.0, 24.0)),
                    &format!("[{status_badge}] {}", ch.path),
                    ButtonStyle::Ghost,
                    theme,
                    move || {
                        label_s.dispatch(DesktopEvent::Git(GitEvent::SelectChange {
                            path: p.clone(),
                            staged: is_staged,
                        }));
                    },
                );
                self.list_scroll.document_view().addSubview(row_btn.view());
                self.row_buttons.push(row_btn);

                let act_s = self.sender.clone();
                let ap = ch.path.clone();
                let toggle_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(230.0, y), NSSize::new(82.0, 24.0)),
                    if is_staged { "Unstage" } else { "Stage" },
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        act_s.dispatch(DesktopEvent::Git(if is_staged {
                            GitEvent::UnstageFile(ap.clone())
                        } else {
                            GitEvent::StageFile(ap.clone())
                        }));
                    },
                );
                self.list_scroll
                    .document_view()
                    .addSubview(toggle_btn.view());
                self.row_buttons.push(toggle_btn);
                y += 28.0;
            }
        }
        if y == 4.0 {
            let clean = make_label(
                self.mtm,
                "Working tree clean.",
                &UiTheme::body_font(12.0),
                &theme.success,
            );
            clean.setFrame(NSRect::new(
                NSPoint::new(4.0, 8.0),
                NSSize::new(240.0, 20.0),
            ));
            self.list_scroll.document_view().addSubview(&clean);
        }
        self.list_scroll.set_document_height(y.max(240.0));

        self.diff_title.setStringValue(&NSString::from_str(
            state
                .git
                .selected_change_path
                .as_deref()
                .unwrap_or("Diff Viewer"),
        ));
        for sub in self.diff_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        let doc = self.diff_scroll.document_view();
        let w = doc.frame().size.width.max(300.0);
        let diff_text = state.git.selected_diff.as_ref().map_or(
            "Select a modified file to inspect unified/split diff.",
            |d| d.text.as_str(),
        );
        let dy = render_diff_lines(self.mtm, doc, theme, w, diff_text, state.git.diff_mode);
        self.diff_scroll.set_document_height(dy.max(300.0));
    }
}

fn render_diff_lines(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    theme: &UiTheme,
    width: f64,
    text: &str,
    mode: GitDiffMode,
) -> f64 {
    let lines: Vec<&str> = text.lines().take(600).collect();
    let mut y = 4.0;
    if matches!(mode, GitDiffMode::Unified) {
        for line in lines {
            let color = if line.starts_with('+') && !line.starts_with("+++") {
                &theme.success
            } else if line.starts_with('-') && !line.starts_with("---") {
                &theme.destructive
            } else if line.starts_with("@@") {
                &theme.accent
            } else {
                &theme.text_secondary
            };
            let lbl = make_mono_label(mtm, line, 11.5, color);
            lbl.setFrame(NSRect::new(
                NSPoint::new(4.0, y),
                NSSize::new(width - 12.0, 17.0),
            ));
            doc.addSubview(&lbl);
            y += 18.0;
        }
        return y + 12.0;
    }

    let half = ((width - 20.0) * 0.5).max(140.0);
    let mut idx = 0_usize;
    while idx < lines.len() {
        let cur = lines[idx];
        if cur.starts_with('-')
            && !cur.starts_with("---")
            && idx + 1 < lines.len()
            && lines[idx + 1].starts_with('+')
            && !lines[idx + 1].starts_with("+++")
        {
            let next = lines[idx + 1];
            let (old_sp, new_sp) = compute_intra_line_diff(cur, next);
            let old_txt: String = old_sp
                .iter()
                .map(|s| {
                    if s.changed {
                        format!("«{}»", s.text)
                    } else {
                        s.text.clone()
                    }
                })
                .collect();
            let new_txt: String = new_sp
                .iter()
                .map(|s| {
                    if s.changed {
                        format!("«{}»", s.text)
                    } else {
                        s.text.clone()
                    }
                })
                .collect();
            let left = make_mono_label(mtm, &old_txt, 11.0, &theme.destructive);
            left.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(half, 17.0)));
            let right = make_mono_label(mtm, &new_txt, 11.0, &theme.success);
            right.setFrame(NSRect::new(
                NSPoint::new(half + 12.0, y),
                NSSize::new(half, 17.0),
            ));
            doc.addSubview(&left);
            doc.addSubview(&right);
            y += 18.0;
            idx += 2;
            continue;
        }
        let color = if cur.starts_with('+') && !cur.starts_with("+++") {
            &theme.success
        } else if cur.starts_with('-') && !cur.starts_with("---") {
            &theme.destructive
        } else {
            &theme.text_secondary
        };
        let lbl = make_mono_label(mtm, cur, 11.0, color);
        lbl.setFrame(NSRect::new(
            NSPoint::new(4.0, y),
            NSSize::new(width - 12.0, 17.0),
        ));
        doc.addSubview(&lbl);
        y += 18.0;
        idx += 1;
    }
    y + 12.0
}
