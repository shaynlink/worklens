//! Git Studio infrastructure tools: Worktrees, Git LFS, Submodules, and Commit Signing / SSH Keys.

use ferro_macos_runtime::MacosEventSender;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use serde_json::json;
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent, GitTab};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct GitInfraToolsView {
    card: CardView,
    scroll: ScrollContainer,
    buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl GitInfraToolsView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let card = CardView::new(mtm, frame, theme);
        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(14.0, 12.0),
                NSSize::new(frame.size.width - 28.0, frame.size.height - 24.0),
            ),
            480.0,
        );
        card.view().addSubview(scroll.scroll_view());
        Self {
            card,
            scroll,
            buttons: Vec::new(),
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
        let key = format!(
            "dark={};tab={:?};wt={};lfs={};sub={};keys={}",
            theme.palette.is_dark,
            state.git.active_tab,
            state.worktrees.len(),
            state.git.lfs_status.as_ref().map_or(0, |l| l.files.len()),
            state.git.submodules.len(),
            state.git.ssh_keys.len(),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.buttons.clear();
        let doc = self.scroll.document_view();
        let w = doc.frame().size.width.max(360.0);
        let mut y = 6.0;

        match state.git.active_tab {
            GitTab::Worktrees => {
                y = heading(self.mtm, doc, theme, y, "Git Worktrees");
                let ps = self.sender.clone();
                let prune_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(0.0, y), NSSize::new(146.0, 26.0)),
                    "Prune Stale Worktrees",
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        ps.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                            action: "worktree_prune".to_owned(),
                            params: json!({}),
                        }));
                    },
                );
                doc.addSubview(prune_btn.view());
                self.buttons.push(prune_btn);
                y += 34.0;
                for wt in &state.worktrees {
                    y = line(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!("{}  ->  {}", wt.branch, wt.path),
                    );
                }
            }
            GitTab::Lfs => {
                y = heading(self.mtm, doc, theme, y, "Git Large File Storage (LFS)");
                let summary = state.git.lfs_status.as_ref().map_or_else(
                    || "Loading LFS status…".to_owned(),
                    |l| {
                        format!(
                            "Installed: {} ({})  |  Tracked files: {}  |  Locks: {}",
                            l.installed,
                            l.version,
                            l.files.len(),
                            l.locks.len()
                        )
                    },
                );
                y = line(self.mtm, doc, theme, y, w, &summary);
                let ss = self.sender.clone();
                let scan_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(0.0, y), NSSize::new(160.0, 26.0)),
                    "Scan Large Files",
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        ss.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                            action: "lfs_scan_large_files".to_owned(),
                            params: json!({}),
                        }));
                    },
                );
                doc.addSubview(scan_btn.view());
                self.buttons.push(scan_btn);
                y += 34.0;
                for cand in &state.git.lfs_candidates {
                    y = line(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!("{} ({})", cand.path, cand.formatted_size),
                    );
                }
            }
            GitTab::Submodules => {
                y = heading(self.mtm, doc, theme, y, "Git Submodules");
                let mut bx = 0.0;
                for (lbl, act) in [
                    ("Init All", "submodule_init"),
                    ("Update", "submodule_update"),
                    ("Sync", "submodule_sync"),
                ] {
                    let s = self.sender.clone();
                    let btn = ActionButton::new(
                        self.mtm,
                        NSRect::new(NSPoint::new(bx, y), NSSize::new(96.0, 26.0)),
                        lbl,
                        ButtonStyle::Secondary,
                        theme,
                        move || {
                            s.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                action: act.to_owned(),
                                params: json!({}),
                            }));
                        },
                    );
                    doc.addSubview(btn.view());
                    self.buttons.push(btn);
                    bx += 104.0;
                }
                y += 34.0;
                for sub in &state.git.submodules {
                    y = line(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!("{} ({}) — {} [{}]", sub.name, sub.path, sub.status, sub.url),
                    );
                }
            }
            GitTab::Signing => {
                y = heading(self.mtm, doc, theme, y, "Commit Signing & SSH Keys");
                let txt = state.git.signing_status.as_ref().map_or_else(
                    || "Loading signing config…".to_owned(),
                    |s| {
                        format!(
                            "Enabled: {}  |  Format: {}  |  User: {}  |  Key: {}",
                            s.gpg_sign,
                            s.format,
                            s.user_name.as_deref().unwrap_or("-"),
                            s.signing_key.as_deref().unwrap_or("-")
                        )
                    },
                );
                y = line(self.mtm, doc, theme, y, w, &txt);
                for k in &state.git.ssh_keys {
                    y = line(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!(
                            "• {} ({})  in-agent={}  signing={}",
                            k.name, k.fingerprint, k.in_agent, k.is_signing_key
                        ),
                    );
                }
            }
            _ => {}
        }
        self.scroll.set_document_height(y.max(300.0));
    }
}

fn heading(mtm: MainThreadMarker, doc: &FlippedView, theme: &UiTheme, y: f64, text: &str) -> f64 {
    let lbl = make_label(mtm, text, &UiTheme::heading_font(14.5), &theme.text_primary);
    lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(400.0, 22.0)));
    doc.addSubview(&lbl);
    y + 28.0
}

fn line(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    theme: &UiTheme,
    y: f64,
    w: f64,
    text: &str,
) -> f64 {
    let lbl = make_mono_label(mtm, text, 11.5, &theme.text_secondary);
    lbl.setFrame(NSRect::new(
        NSPoint::new(0.0, y),
        NSSize::new(w - 16.0, 18.0),
    ));
    doc.addSubview(&lbl);
    y + 22.0
}
