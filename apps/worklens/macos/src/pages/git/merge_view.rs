//! Native 3-Way Merge Tool (`conflict_list`, `conflict_details`, Ours / Theirs / Both / Resolve).

use std::cell::RefCell;
use std::rc::Rc;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct MergeConflictTabView {
    container: Retained<FlippedView>,
    list_card: CardView,
    list_scroll: ScrollContainer,
    list_buttons: Vec<ActionButton>,
    detail_card: CardView,
    detail_title: Retained<NSTextField>,
    resolve_btn: ActionButton,
    pending_resolve: Rc<RefCell<Option<(String, String)>>>,
    detail_scroll: ScrollContainer,
    hunk_buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl MergeConflictTabView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let container = FlippedView::new(mtm, frame);
        container.setAutoresizingMask(all_resize_mask());

        let list_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(260.0, frame.size.height),
            ),
            theme,
        );
        let list_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 8.0),
                NSSize::new(244.0, frame.size.height - 16.0),
            ),
            320.0,
        );
        list_card.view().addSubview(list_scroll.scroll_view());
        container.addSubview(list_card.view());

        let detail_w = (frame.size.width - 274.0).max(320.0);
        let detail_card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(274.0, 0.0),
                NSSize::new(detail_w, frame.size.height),
            ),
            theme,
        );
        let detail_title = make_label(
            mtm,
            "3-Way Merge Resolver",
            &UiTheme::heading_font(14.5),
            &theme.text_primary,
        );
        detail_title.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(detail_w - 190.0, 20.0),
        ));
        detail_card.view().addSubview(&detail_title);

        let pending_resolve: Rc<RefCell<Option<(String, String)>>> = Rc::new(RefCell::new(None));
        let p_res_cb = Rc::clone(&pending_resolve);
        let hdr_s = sender.clone();
        let resolve_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(detail_w - 170.0, 8.0),
                NSSize::new(156.0, 26.0),
            ),
            "Mark Resolved & Stage",
            ButtonStyle::Primary,
            theme,
            move || {
                if let Some((path, content)) = p_res_cb.borrow().clone() {
                    hdr_s.dispatch(DesktopEvent::Git(GitEvent::ResolveConflict {
                        path,
                        content,
                    }));
                }
            },
        );
        detail_card.view().addSubview(resolve_btn.view());

        let detail_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(14.0, 42.0),
                NSSize::new(detail_w - 28.0, (frame.size.height - 54.0).max(200.0)),
            ),
            400.0,
        );
        detail_card.view().addSubview(detail_scroll.scroll_view());
        container.addSubview(detail_card.view());

        Self {
            container,
            list_card,
            list_scroll,
            list_buttons: Vec::new(),
            detail_card,
            detail_title,
            resolve_btn,
            pending_resolve,
            detail_scroll,
            hunk_buttons: Vec::new(),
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
        self.detail_card.apply_theme(theme);
        self.detail_title.setTextColor(Some(&theme.text_primary));

        let key = format!(
            "dark={};cf={};det={:?};ch={}",
            theme.palette.is_dark,
            state.git.conflicts.len(),
            state.git.conflict_details.as_ref().map(|d| &d.path),
            state.git.conflict_choices.len()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.list_buttons.clear();

        if state.git.conflicts.is_empty() {
            let clean = make_label(
                self.mtm,
                "No unresolved merge conflicts.",
                &UiTheme::body_font(12.5),
                &theme.success,
            );
            clean.setFrame(NSRect::new(
                NSPoint::new(6.0, 10.0),
                NSSize::new(220.0, 20.0),
            ));
            self.list_scroll.document_view().addSubview(&clean);
        } else {
            let mut y = 4.0;
            for item in &state.git.conflicts {
                let s = self.sender.clone();
                let p = item.path.clone();
                let btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(2.0, y), NSSize::new(236.0, 26.0)),
                    &format!("⚠ {} ({})", item.path, item.conflict_count),
                    ButtonStyle::Secondary,
                    theme,
                    move || s.dispatch(DesktopEvent::Git(GitEvent::SelectConflict(p.clone()))),
                );
                self.list_scroll.document_view().addSubview(btn.view());
                self.list_buttons.push(btn);
                y += 30.0;
            }
            self.list_scroll.set_document_height(y.max(200.0));
        }

        for sub in self.detail_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.hunk_buttons.clear();

        let Some(details) = &state.git.conflict_details else {
            *self.pending_resolve.borrow_mut() = None;
            self.resolve_btn.set_enabled(false);
            return;
        };
        self.detail_title
            .setStringValue(&NSString::from_str(&format!("Resolving: {}", details.path)));
        self.resolve_btn.set_enabled(true);

        let w = self
            .detail_scroll
            .document_view()
            .frame()
            .size
            .width
            .max(300.0);
        let mut y = 4.0;

        let assembled = assemble_resolved_content(details, &state.git.conflict_choices);
        *self.pending_resolve.borrow_mut() = Some((details.path.clone(), assembled.clone()));
        let r_s = self.sender.clone();
        let r_path = details.path.clone();
        let apply_btn = ActionButton::new(
            self.mtm,
            NSRect::new(NSPoint::new(0.0, y), NSSize::new(240.0, 28.0)),
            "Write Merged File & Stage (`git add`)",
            ButtonStyle::Primary,
            theme,
            move || {
                r_s.dispatch(DesktopEvent::Git(GitEvent::ResolveConflict {
                    path: r_path.clone(),
                    content: assembled.clone(),
                }));
            },
        );
        self.detail_scroll
            .document_view()
            .addSubview(apply_btn.view());
        self.hunk_buttons.push(apply_btn);
        y += 38.0;

        for (idx, hunk) in details.hunks.iter().enumerate() {
            let hdr = make_label(
                self.mtm,
                &format!("Conflict Hunk #{} ({})", idx + 1, hunk.id),
                &UiTheme::heading_font(12.5),
                &theme.warning,
            );
            hdr.setFrame(NSRect::new(
                NSPoint::new(0.0, y),
                NSSize::new(w - 16.0, 18.0),
            ));
            self.detail_scroll.document_view().addSubview(&hdr);
            y += 22.0;

            let mut bx = 0.0;
            for (label, choice) in [
                ("Ours", hunk.current_content.clone()),
                ("Theirs", hunk.incoming_content.clone()),
                (
                    "Both",
                    format!("{}\n{}", hunk.current_content, hunk.incoming_content),
                ),
            ] {
                let cs = self.sender.clone();
                let btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(bx, y), NSSize::new(82.0, 24.0)),
                    label,
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        cs.dispatch(DesktopEvent::Git(GitEvent::ChooseConflictHunk {
                            index: idx,
                            content: choice.clone(),
                        }));
                    },
                );
                self.detail_scroll.document_view().addSubview(btn.view());
                self.hunk_buttons.push(btn);
                bx += 88.0;
            }
            y += 30.0;

            let preview = state.git.conflict_choices.get(&idx).map_or_else(
                || {
                    format!(
                        "<<<<<<< {}\n{}\n=======\n{}\n>>>>>>> {}",
                        hunk.current_name,
                        hunk.current_content,
                        hunk.incoming_content,
                        hunk.incoming_name
                    )
                },
                |c| format!("[Selected]\n{c}"),
            );
            let lines = preview.lines().count().max(2) as f64;
            let ph = (lines * 15.0 + 8.0).clamp(40.0, 200.0);
            let lbl = make_mono_label(self.mtm, &preview, 11.0, &theme.text_secondary);
            lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 16.0, ph)));
            self.detail_scroll.document_view().addSubview(&lbl);
            y += ph + 12.0;
        }
        self.detail_scroll.set_document_height(y.max(260.0));
    }
}

fn assemble_resolved_content(
    details: &worklens_core::ConflictFileDetails,
    choices: &std::collections::BTreeMap<usize, String>,
) -> String {
    let mut output = details.full_content.clone();
    for (idx, hunk) in details.hunks.iter().enumerate() {
        let replacement = choices
            .get(&idx)
            .cloned()
            .unwrap_or_else(|| hunk.current_content.clone());
        let marker = format!(
            "<<<<<<< {}\n{}\n=======\n{}\n>>>>>>> {}",
            hunk.current_name, hunk.current_content, hunk.incoming_content, hunk.incoming_name
        );
        if output.contains(&marker) {
            output = output.replacen(&marker, &replacement, 1);
        }
    }
    output
}

fn all_resize_mask() -> objc2_app_kit::NSAutoresizingMaskOptions {
    objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable
        | objc2_app_kit::NSAutoresizingMaskOptions::ViewHeightSizable
}
