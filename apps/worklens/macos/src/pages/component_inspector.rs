//! Native `ComponentInspector` panel: provenance, clickable Dependencies/Used-by, cached metadata, SHA/SRI, Nx affected & Tasks.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::Value;
use worklens_desktop_core::{DesktopEvent, DesktopState};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;

/// Right-hand inspector sidebar docked inside the Architecture workspace when a component is selected.
pub(crate) struct ComponentInspectorView {
    card: CardView,
    title_lbl: Retained<NSTextField>,
    subtitle_lbl: Retained<NSTextField>,
    category_badge: BadgePill,
    _close_btn: ActionButton,
    _source_btn: ActionButton,
    _refresh_btn: ActionButton,
    _nx_toggle_btn: ActionButton,
    _tasks_btn: ActionButton,
    base_input: TextInput,
    head_input: TextInput,
    scroll: ScrollContainer,
    relation_buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl ComponentInspectorView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let card = CardView::new(mtm, frame, theme);
        card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let title_lbl = make_label(
            mtm,
            "Inspector",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        title_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(frame.size.width - 64.0, 20.0),
        ));
        card.view().addSubview(&title_lbl);

        let close_s = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 44.0, 8.0),
                NSSize::new(32.0, 24.0),
            ),
            "✕",
            ButtonStyle::Ghost,
            theme,
            move || close_s.dispatch(DesktopEvent::SelectComponent(None)),
        );
        card.view().addSubview(close_btn.view());

        let category_badge = BadgePill::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 36.0), NSSize::new(92.0, 20.0)),
            "Module",
            &theme.accent_bg,
            &theme.accent,
            &theme.accent,
        );
        card.view().addSubview(category_badge.view());

        let subtitle_lbl = make_mono_label(mtm, "", 11.0, &theme.text_muted);
        subtitle_lbl.setFrame(NSRect::new(
            NSPoint::new(112.0, 37.0),
            NSSize::new(frame.size.width - 126.0, 18.0),
        ));
        card.view().addSubview(&subtitle_lbl);

        let src_s = sender.clone();
        let source_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 64.0), NSSize::new(124.0, 26.0)),
            "Reveal Source",
            ButtonStyle::Secondary,
            theme,
            move || {
                // Handled dynamically per component inside body or manifest trigger below.
                src_s.dispatch(DesktopEvent::RefreshComponentMetadata);
            },
        );
        card.view().addSubview(source_btn.view());

        let ref_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(144.0, 64.0), NSSize::new(126.0, 26.0)),
            "Refresh Details",
            ButtonStyle::Secondary,
            theme,
            move || ref_s.dispatch(DesktopEvent::RefreshComponentMetadata),
        );
        card.view().addSubview(refresh_btn.view());

        let nx_s = sender.clone();
        let nx_toggle_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 96.0), NSSize::new(136.0, 26.0)),
            "Nx Affected",
            ButtonStyle::Ghost,
            theme,
            move || nx_s.dispatch(DesktopEvent::ToggleNxAffected(true)),
        );
        card.view().addSubview(nx_toggle_btn.view());

        let tsk_s = sender.clone();
        let tasks_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(156.0, 96.0), NSSize::new(114.0, 26.0)),
            "Load Tasks",
            ButtonStyle::Secondary,
            theme,
            move || tsk_s.dispatch(DesktopEvent::LoadComponentTasks),
        );
        card.view().addSubview(tasks_btn.view());

        let b_s = sender.clone();
        let base_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 128.0), NSSize::new(122.0, 24.0)),
            "main",
            move |val| {
                b_s.dispatch(DesktopEvent::SetNxRange {
                    base: val,
                    head: "HEAD".to_owned(),
                });
            },
        );
        base_input.set_value("main");
        card.view().addSubview(base_input.view());

        let h_s = sender.clone();
        let base_ref = base_input.text_field().clone();
        let head_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(144.0, 128.0), NSSize::new(126.0, 24.0)),
            "HEAD",
            move |val| {
                h_s.dispatch(DesktopEvent::SetNxRange {
                    base: base_ref.stringValue().to_string(),
                    head: val,
                });
            },
        );
        head_input.set_value("HEAD");
        card.view().addSubview(head_input.view());

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(12.0, 160.0),
                NSSize::new(
                    frame.size.width - 24.0,
                    (frame.size.height - 172.0).max(160.0),
                ),
            ),
            480.0,
        );
        card.view().addSubview(scroll.scroll_view());

        Self {
            card,
            title_lbl,
            subtitle_lbl,
            category_badge,
            _close_btn: close_btn,
            _source_btn: source_btn,
            _refresh_btn: refresh_btn,
            _nx_toggle_btn: nx_toggle_btn,
            _tasks_btn: tasks_btn,
            base_input,
            head_input,
            scroll,
            relation_buttons: Vec::new(),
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
        self.title_lbl.setTextColor(Some(&theme.text_primary));
        self.subtitle_lbl.setTextColor(Some(&theme.text_muted));
        self.base_input.set_value(&state.nx_base);
        self.head_input.set_value(&state.nx_head);

        let Some(comp_id) = state.selected_component_id.as_deref() else {
            return;
        };
        let Some(comp) = state
            .component_graph
            .as_ref()
            .and_then(|cg| cg.nodes.iter().find(|n| n.id == comp_id))
        else {
            return;
        };

        let key = format!(
            "dark={};id={};meta={};tasks={}",
            theme.palette.is_dark,
            comp.id,
            state
                .selected_metadata
                .as_ref()
                .map_or("", |m| m.collected_at.as_str()),
            state.component_tasks_payload.is_some()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        self.title_lbl
            .setStringValue(&NSString::from_str(&comp.name));
        self.subtitle_lbl
            .setStringValue(&NSString::from_str(&comp.ecosystems().join(", ")));
        let hue = theme.palette.component_hue(comp.category.key());
        let bg = worklens_ui_kit::theme::ns_color(hue.background);
        let fg = worklens_ui_kit::theme::ns_color(hue.foreground);
        let br = worklens_ui_kit::theme::ns_color(hue.border);
        self.category_badge
            .update(comp.category.label(), &bg, &fg, &br);

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.relation_buttons.clear();

        let doc = self.scroll.document_view();
        let w = doc.frame().size.width.max(220.0);
        let mut y = 4.0;

        let manifest_path = comp.manifest.clone();
        if !manifest_path.is_empty() {
            let ms = self.sender.clone();
            let mp = manifest_path.clone();
            let open_src = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 8.0, 26.0)),
                &format!("Open Source: {manifest_path}"),
                ButtonStyle::Secondary,
                theme,
                move || {
                    ms.dispatch(DesktopEvent::OpenSourcePath {
                        path: mp.clone(),
                        in_editor: false,
                    });
                },
            );
            doc.addSubview(open_src.view());
            self.relation_buttons.push(open_src);
            y += 32.0;
        }

        let summary_text = format!(
            "Root: {}\nKind: {}  |  Targets: {}",
            comp.root,
            comp.kind,
            if comp.targets.is_empty() {
                "-".to_owned()
            } else {
                comp.targets.join(", ")
            }
        );
        y = add_block(self.mtm, doc, theme, y, w, &summary_text);

        if let Some(meta) = &state.selected_metadata {
            let size_line = meta.size_bytes.map_or_else(
                || "Size: Unavailable".to_owned(),
                |b| format!("Size: {} B · {} files", b, meta.file_count.unwrap_or(0)),
            );
            let dirty_line = match meta.dirty {
                None => "Working tree: Unavailable",
                Some(true) => "Working tree: Modified",
                Some(false) => "Working tree: Clean",
            };
            let affected_line = match meta.nx.affected {
                None => "Nx affected: Unavailable",
                Some(true) => "Nx affected: YES",
                Some(false) => "Nx affected: No",
            };
            let sri = meta
                .integrity
                .iter()
                .take(3)
                .map(|r| {
                    format!(
                        "{} ({}) {}",
                        r.algorithm,
                        r.source,
                        &r.value[..r.value.len().min(20)]
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let meta_block = format!(
                "{size_line}\n{dirty_line}\n{affected_line}\n{}",
                if sri.is_empty() {
                    "Integrity: none".to_owned()
                } else {
                    sri
                }
            );
            y = add_block(self.mtm, doc, theme, y, w, &meta_block);
        }

        if let Some(cg) = &state.component_graph {
            let deps: Vec<_> = cg
                .edges
                .iter()
                .filter(|e| e.source == comp.id)
                .take(10)
                .collect();
            let used_by: Vec<_> = cg
                .edges
                .iter()
                .filter(|e| e.target == comp.id)
                .take(10)
                .collect();

            if !deps.is_empty() {
                y = add_section_label(
                    self.mtm,
                    doc,
                    theme,
                    y,
                    &format!("Dependencies ({})", deps.len()),
                );
                for edge in deps {
                    let target_name = cg
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.target)
                        .map_or(edge.target.as_str(), |n| n.name.as_str());
                    y = add_relation_btn(
                        self.mtm,
                        doc,
                        &mut self.relation_buttons,
                        theme,
                        &self.sender,
                        y,
                        w,
                        format!("→ {target_name}"),
                        edge.target.clone(),
                    );
                }
            }
            if !used_by.is_empty() {
                y = add_section_label(
                    self.mtm,
                    doc,
                    theme,
                    y,
                    &format!("Used by ({})", used_by.len()),
                );
                for edge in used_by {
                    let src_name = cg
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.source)
                        .map_or(edge.source.as_str(), |n| n.name.as_str());
                    y = add_relation_btn(
                        self.mtm,
                        doc,
                        &mut self.relation_buttons,
                        theme,
                        &self.sender,
                        y,
                        w,
                        format!("← {src_name}"),
                        edge.source.clone(),
                    );
                }
            }
        }

        if let Some(tasks_val) = &state.component_tasks_payload {
            y = add_section_label(self.mtm, doc, theme, y + 4.0, "Nx Tasks");
            let summary = format_tasks_summary(tasks_val);
            y = add_block(self.mtm, doc, theme, y, w, &summary);
        }

        self.scroll.set_document_height(y.max(400.0));
    }
}

fn add_section_label(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    theme: &UiTheme,
    y: f64,
    text: &str,
) -> f64 {
    let lbl = make_label(mtm, text, &UiTheme::heading_font(12.0), &theme.text_primary);
    lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(240.0, 18.0)));
    doc.addSubview(&lbl);
    y + 22.0
}

fn add_block(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    theme: &UiTheme,
    y: f64,
    w: f64,
    text: &str,
) -> f64 {
    let lines = text.lines().count().max(1) as f64;
    let h = (lines * 16.0 + 8.0).clamp(24.0, 180.0);
    let lbl = make_mono_label(mtm, text, 11.0, &theme.text_secondary);
    lbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 8.0, h)));
    doc.addSubview(&lbl);
    y + h + 6.0
}

#[allow(clippy::too_many_arguments)]
fn add_relation_btn(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    buttons: &mut Vec<ActionButton>,
    theme: &UiTheme,
    sender: &MacosEventSender<DesktopEvent>,
    y: f64,
    w: f64,
    title: String,
    target_id: String,
) -> f64 {
    let s = sender.clone();
    let btn = ActionButton::new(
        mtm,
        NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 8.0, 24.0)),
        &title,
        ButtonStyle::Ghost,
        theme,
        move || s.dispatch(DesktopEvent::SelectComponent(Some(target_id.clone()))),
    );
    doc.addSubview(btn.view());
    buttons.push(btn);
    y + 26.0
}

fn format_tasks_summary(value: &Value) -> String {
    let tg = value.get("taskGraph").unwrap_or(value);
    let Some(tasks) = tg.get("tasks").and_then(Value::as_object) else {
        return "No structured Nx task graph returned.".to_owned();
    };
    if tasks.is_empty() {
        return "No Nx tasks defined.".to_owned();
    }
    tasks
        .keys()
        .take(25)
        .map(|k| format!("• {k}"))
        .collect::<Vec<_>>()
        .join("\n")
}
