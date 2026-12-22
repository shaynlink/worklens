//! Git Studio secondary repository tools: History (reflog), Rebase, Stash, and Branches.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use serde_json::json;
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent, GitTab};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct GitRepoToolsView {
    card: CardView,
    scroll: ScrollContainer,
    buttons: Vec<ActionButton>,
    input: Option<TextInput>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl GitRepoToolsView {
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
            input: None,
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
            "dark={};tab={:?};rf={};st={};rb={};br={}",
            theme.palette.is_dark,
            state.git.active_tab,
            state.git.reflog.len(),
            state.git.stashes.len(),
            state.git.rebase_commits.len(),
            state.git.snapshot.as_ref().map_or(0, |s| s.branches.len()),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.buttons.clear();
        self.input = None;

        let doc = self.scroll.document_view();
        let w = doc.frame().size.width.max(360.0);
        let mut y = 6.0;

        match state.git.active_tab {
            GitTab::History => {
                y = add_title(self.mtm, doc, theme, y, "Reflog History");
                for entry in &state.git.reflog {
                    let s = format!(
                        "{}  {}  {}  — {}",
                        entry.selector,
                        &entry.sha[..entry.sha.len().min(7)],
                        entry.action,
                        entry.date
                    );
                    y = add_row(self.mtm, doc, theme, y, w, &s);
                }
                if state.git.reflog.is_empty() {
                    y = add_row(self.mtm, doc, theme, y, w, "No reflog entries returned.");
                }
            }
            GitTab::Rebase => {
                y = add_title(self.mtm, doc, theme, y, "Interactive Rebase Controls");
                let status = state.git.rebase_status.as_ref().map_or_else(
                    || "No rebase in progress.".to_owned(),
                    |rs| {
                        format!(
                            "In progress: {}  onto: {}  step {:?}/{:?}",
                            rs.in_progress,
                            rs.onto.as_deref().unwrap_or("-"),
                            rs.step,
                            rs.total
                        )
                    },
                );
                y = add_row(self.mtm, doc, theme, y, w, &status);
                let mut bx = 0.0;
                for (label, act) in [
                    ("Continue", "rebase_continue"),
                    ("Skip", "rebase_skip"),
                    ("Abort", "rebase_abort"),
                ] {
                    let s = self.sender.clone();
                    let btn = ActionButton::new(
                        self.mtm,
                        NSRect::new(NSPoint::new(bx, y), NSSize::new(98.0, 26.0)),
                        label,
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
                    bx += 106.0;
                }
                y += 34.0;
                for item in &state.git.rebase_commits {
                    y = add_row(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!(
                            "[{}] {} — {}",
                            item.action,
                            &item.sha[..item.sha.len().min(7)],
                            item.subject
                        ),
                    );
                }
            }
            GitTab::Stash => {
                y = add_title(self.mtm, doc, theme, y, "Git Stash Stack");
                let cs = self.sender.clone();
                let save_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(0.0, y), NSSize::new(130.0, 26.0)),
                    "Stash Changes",
                    ButtonStyle::Primary,
                    theme,
                    move || {
                        cs.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                            action: "stash_create".to_owned(),
                            params: json!({ "message": "WIP stash from Worklens" }),
                        }));
                    },
                );
                doc.addSubview(save_btn.view());
                self.buttons.push(save_btn);
                y += 34.0;

                for entry in &state.git.stashes {
                    y = add_row(
                        self.mtm,
                        doc,
                        theme,
                        y,
                        w,
                        &format!("{}  {}  ({})", entry.selector, entry.message, entry.date),
                    );
                    let mut bx = 0.0;
                    for (lbl, act) in [
                        ("Apply", "stash_apply"),
                        ("Pop", "stash_pop"),
                        ("Drop", "stash_drop"),
                    ] {
                        let s = self.sender.clone();
                        let sel = entry.selector.clone();
                        let b = ActionButton::new(
                            self.mtm,
                            NSRect::new(NSPoint::new(bx, y), NSSize::new(72.0, 22.0)),
                            lbl,
                            ButtonStyle::Secondary,
                            theme,
                            move || {
                                s.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                    action: act.to_owned(),
                                    params: json!({ "stash": sel }),
                                }));
                            },
                        );
                        doc.addSubview(b.view());
                        self.buttons.push(b);
                        bx += 78.0;
                    }
                    y += 28.0;
                }
            }
            GitTab::Branches => {
                y = add_title(self.mtm, doc, theme, y, "Branches & Checkout");
                let input = TextInput::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(0.0, y), NSSize::new(240.0, 26.0)),
                    "new-branch-name",
                    {
                        let s = self.sender.clone();
                        move |name| {
                            if !name.trim().is_empty() {
                                s.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                    action: "branch_create".to_owned(),
                                    params: json!({ "name": name.trim(), "checkout": true }),
                                }));
                            }
                        }
                    },
                );
                let field_ref = input.text_field().clone();
                doc.addSubview(input.view());
                self.input = Some(input);

                let cs = self.sender.clone();
                let create_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(248.0, y - 1.0), NSSize::new(146.0, 28.0)),
                    "Create & Checkout",
                    ButtonStyle::Primary,
                    theme,
                    move || {
                        let name = field_ref.stringValue().to_string();
                        if !name.trim().is_empty() {
                            cs.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                action: "branch_create".to_owned(),
                                params: json!({ "name": name.trim(), "checkout": true }),
                            }));
                        }
                    },
                );
                doc.addSubview(create_btn.view());
                self.buttons.push(create_btn);
                y += 38.0;

                if let Some(snap) = &state.git.snapshot {
                    for b in &snap.branches {
                        y = add_row(
                            self.mtm,
                            doc,
                            theme,
                            y,
                            w - 190.0,
                            &format!(
                                "{}  -> {}  {}",
                                b.name,
                                &b.head[..b.head.len().min(7)],
                                b.tracking
                            ),
                        );
                        let cs = self.sender.clone();
                        let bname = b.name.clone();
                        let ck = ActionButton::new(
                            self.mtm,
                            NSRect::new(NSPoint::new(0.0, y), NSSize::new(88.0, 22.0)),
                            "Checkout",
                            ButtonStyle::Secondary,
                            theme,
                            move || {
                                cs.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                    action: "checkout".to_owned(),
                                    params: json!({ "branch": bname }),
                                }));
                            },
                        );
                        doc.addSubview(ck.view());
                        self.buttons.push(ck);

                        let ms = self.sender.clone();
                        let mname = b.name.clone();
                        let mg = ActionButton::new(
                            self.mtm,
                            NSRect::new(NSPoint::new(96.0, y), NSSize::new(76.0, 22.0)),
                            "Merge",
                            ButtonStyle::Ghost,
                            theme,
                            move || {
                                ms.dispatch(DesktopEvent::Git(GitEvent::RunGitAction {
                                    action: "merge".to_owned(),
                                    params: json!({ "branch": mname }),
                                }));
                            },
                        );
                        doc.addSubview(mg.view());
                        self.buttons.push(mg);
                        y += 28.0;
                    }
                }
            }
            _ => {}
        }
        self.scroll.set_document_height(y.max(360.0));
    }
}

fn add_title(mtm: MainThreadMarker, doc: &FlippedView, theme: &UiTheme, y: f64, text: &str) -> f64 {
    let lbl: Retained<NSTextField> =
        make_label(mtm, text, &UiTheme::heading_font(14.5), &theme.text_primary);
    lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(400.0, 22.0)));
    doc.addSubview(&lbl);
    y + 28.0
}

fn add_row(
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
