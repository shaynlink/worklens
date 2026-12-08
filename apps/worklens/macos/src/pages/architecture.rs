//! Native `Architecture` page: NxTrustNotice, filters, ComponentLegend, CoreGraphics DAG canvas, and Inspector.

use std::cell::RefCell;
use std::rc::Rc;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::graph_model::{ComponentCategory, GraphScope};
use worklens_desktop_core::reducer_graph::{available_ecosystems, category_counts};
use worklens_desktop_core::theme::ThemePalette;
use worklens_desktop_core::{ArchitectureViewMode, DesktopEvent, DesktopState};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::graph_canvas::GraphCanvas;
use worklens_ui_kit::inputs::DropdownButton;
use worklens_ui_kit::theme::{UiTheme, ns_color};
use worklens_ui_kit::widgets::{SearchField, SegmentControl};

use crate::pages::component_inspector::ComponentInspectorView;

const INSPECTOR_WIDTH: f64 = 304.0;

pub(crate) struct ArchitectureView {
    container: Retained<FlippedView>,
    trust_banner: CardView,
    trust_title: Retained<NSTextField>,
    _trust_btn: ActionButton,
    mode_segment: SegmentControl,
    scope_dropdown: DropdownButton,
    eco_dropdown: DropdownButton,
    eco_options: Rc<RefCell<Vec<Option<String>>>>,
    vendors_btn: ActionButton,
    _filter_field: SearchField,
    _refresh_btn: ActionButton,
    truncation_lbl: Retained<NSTextField>,
    legend_buttons: Vec<ActionButton>,
    graph_canvas: GraphCanvas,
    list_scroll: ScrollContainer,
    list_buttons: Vec<ActionButton>,
    inspector: ComponentInspectorView,
    provenance_bar: Retained<NSTextField>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_eco_key: String,
    last_list_key: String,
    last_graph_key: String,
}

impl ArchitectureView {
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
        let trust_banner = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 6.0), NSSize::new(w - 32.0, 52.0)),
            theme,
        );
        trust_banner
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let trust_title = make_label(
            mtm,
            "Trust repository to run local Nx plugins for full workspace graph.",
            &UiTheme::medium_font(12.5),
            &theme.text_primary,
        );
        trust_title.setFrame(NSRect::new(
            NSPoint::new(16.0, 15.0),
            NSSize::new(w - 280.0, 20.0),
        ));
        let tr_s = sender.clone();
        let trust_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 246.0, 11.0), NSSize::new(210.0, 28.0)),
            "Trust & Refresh Nx Graph",
            ButtonStyle::Primary,
            theme,
            move || tr_s.dispatch(DesktopEvent::SetWorkspaceTrust(true)),
        );
        trust_btn
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        trust_banner.view().addSubview(&trust_title);
        trust_banner.view().addSubview(trust_btn.view());
        container.addSubview(trust_banner.view());

        let m_s = sender.clone();
        let mode_segment = SegmentControl::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 66.0), NSSize::new(132.0, 28.0)),
            &["Graph", "List"],
            0,
            move |idx| {
                m_s.dispatch(DesktopEvent::SetArchitectureViewMode(if idx == 1 {
                    ArchitectureViewMode::List
                } else {
                    ArchitectureViewMode::Graph
                }));
            },
        );
        container.addSubview(mode_segment.view());

        let sc_s = sender.clone();
        let scope_dropdown = DropdownButton::new(
            mtm,
            NSRect::new(NSPoint::new(156.0, 66.0), NSSize::new(124.0, 28.0)),
            &[
                "All Scopes".to_owned(),
                "Local Only".to_owned(),
                "External Only".to_owned(),
            ],
            0,
            move |idx| {
                let scope = match idx {
                    1 => GraphScope::LocalOnly,
                    2 => GraphScope::ExternalOnly,
                    _ => GraphScope::All,
                };
                sc_s.dispatch(DesktopEvent::SetGraphScope(scope));
            },
        );
        container.addSubview(scope_dropdown.view());

        let eco_options = Rc::new(RefCell::new(vec![None]));
        let ec_s = sender.clone();
        let eco_ref = Rc::clone(&eco_options);
        let eco_dropdown = DropdownButton::new(
            mtm,
            NSRect::new(NSPoint::new(288.0, 66.0), NSSize::new(140.0, 28.0)),
            &["All Ecosystems".to_owned()],
            0,
            move |idx| {
                let chosen = eco_ref.borrow().get(idx).cloned().flatten();
                ec_s.dispatch(DesktopEvent::SetGraphEcosystem(chosen));
            },
        );
        container.addSubview(eco_dropdown.view());

        let v_s = sender.clone();
        let vendors_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(436.0, 66.0), NSSize::new(112.0, 28.0)),
            "Vendors: Off",
            ButtonStyle::Secondary,
            theme,
            move || v_s.dispatch(DesktopEvent::ToggleGraphVendors),
        );
        container.addSubview(vendors_btn.view());

        let f_s = sender.clone();
        let filter_field = SearchField::new(
            mtm,
            NSRect::new(NSPoint::new(556.0, 66.0), NSSize::new(200.0, 28.0)),
            "Filter components…",
            move |q| f_s.dispatch(DesktopEvent::SetGraphFilterQuery(q)),
        );
        container.addSubview(filter_field.view());

        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(764.0, 66.0), NSSize::new(92.0, 28.0)),
            "Refresh",
            ButtonStyle::Secondary,
            theme,
            move || rf_s.dispatch(DesktopEvent::RefreshGraph),
        );
        container.addSubview(refresh_btn.view());

        let truncation_lbl = make_mono_label(mtm, "", 11.0, &theme.warning);
        truncation_lbl.setFrame(NSRect::new(
            NSPoint::new(864.0, 71.0),
            NSSize::new(240.0, 18.0),
        ));
        container.addSubview(&truncation_lbl);

        // Category legend buttons
        let mut legend_buttons = Vec::with_capacity(ComponentCategory::ALL.len());
        let mut lx = 16.0;
        for cat in ComponentCategory::ALL {
            let cs = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(lx, 102.0), NSSize::new(124.0, 24.0)),
                cat.label(),
                ButtonStyle::Ghost,
                theme,
                move || cs.dispatch(DesktopEvent::ToggleGraphCategory(cat)),
            );
            container.addSubview(btn.view());
            legend_buttons.push(btn);
            lx += 128.0;
        }

        let canvas_frame = NSRect::new(
            NSPoint::new(16.0, 134.0),
            NSSize::new(w - 32.0, (frame.size.height - 208.0).max(240.0)),
        );
        let sel_s = sender.clone();
        let graph_canvas = GraphCanvas::new(mtm, canvas_frame, theme.palette, move |id| {
            sel_s.dispatch(DesktopEvent::SelectComponent(id));
        });
        container.addSubview(graph_canvas.view());

        let list_scroll = ScrollContainer::new(mtm, canvas_frame, 480.0);
        list_scroll.scroll_view().setHidden(true);
        container.addSubview(list_scroll.scroll_view());

        let inspector = ComponentInspectorView::new(
            mtm,
            NSRect::new(
                NSPoint::new(w - INSPECTOR_WIDTH - 16.0, 134.0),
                NSSize::new(INSPECTOR_WIDTH, canvas_frame.size.height),
            ),
            theme,
            sender.clone(),
        );
        inspector.view().setHidden(true);
        container.addSubview(inspector.view());

        let provenance_bar = make_mono_label(mtm, "Sources: —", 11.0, &theme.text_muted);
        provenance_bar.setFrame(NSRect::new(
            NSPoint::new(16.0, (frame.size.height - 66.0).max(380.0)),
            NSSize::new(w - 32.0, 18.0),
        ));
        provenance_bar.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        container.addSubview(&provenance_bar);

        let _ = (BadgePill::new, ns_color, ThemePalette::dark);
        Self {
            container,
            trust_banner,
            trust_title,
            _trust_btn: trust_btn,
            mode_segment,
            scope_dropdown,
            eco_dropdown,
            eco_options,
            vendors_btn,
            _filter_field: filter_field,
            _refresh_btn: refresh_btn,
            truncation_lbl,
            legend_buttons,
            graph_canvas,
            list_scroll,
            list_buttons: Vec::new(),
            inspector,
            provenance_bar,
            sender,
            mtm,
            last_eco_key: String::new(),
            last_list_key: String::new(),
            last_graph_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.container
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        let has_nx = state.component_graph.as_ref().is_some_and(|cg| {
            cg.sources
                .iter()
                .any(|s| s.source == "nx" || s.source.starts_with("local Nx"))
        });
        let show_trust = has_nx && !state.trusted;
        self.trust_banner.view().setHidden(!show_trust);
        self.trust_banner.apply_theme(theme);
        self.trust_title.setTextColor(Some(&theme.text_primary));

        self.mode_segment.set_selected(match state.graph_view_mode {
            ArchitectureViewMode::Graph => 0,
            ArchitectureViewMode::List => 1,
        });
        self.scope_dropdown.view().setHidden(false);
        self.vendors_btn
            .set_title(if state.graph_filter.include_vendors {
                "Vendors: On"
            } else {
                "Vendors: Off"
            });

        self.truncation_lbl.setStringValue(&NSString::from_str(
            &if state.filtered_graph.truncated {
                format!(
                    "Showing 300 of {} nodes",
                    state.filtered_graph.total_matching
                )
            } else {
                format!(
                    "{} components · {} edges",
                    state.filtered_graph.nodes.len(),
                    state.filtered_graph.edges.len()
                )
            },
        ));

        let counts = category_counts(state);
        for (idx, (cat, count)) in counts.iter().enumerate() {
            if let Some(btn) = self.legend_buttons.get(idx) {
                let hidden = state.graph_filter.hidden_categories.contains(cat);
                btn.set_title(&if hidden {
                    format!("({} · {count})", cat.label())
                } else {
                    format!("{} · {count}", cat.label())
                });
            }
        }

        let ecos = available_ecosystems(state);
        let eco_key = format!("{ecos:?};{:?}", state.graph_filter.ecosystem);
        if eco_key != self.last_eco_key {
            self.last_eco_key = eco_key;
            let mut opts = vec![None];
            let mut labels = vec!["All Ecosystems".to_owned()];
            for e in ecos {
                labels.push(e.clone());
                opts.push(Some(e));
            }
            let sel = state
                .graph_filter
                .ecosystem
                .as_ref()
                .and_then(|cur| opts.iter().position(|o| o.as_ref() == Some(cur)))
                .unwrap_or(0);
            *self.eco_options.borrow_mut() = opts;
            self.eco_dropdown.set_items(&labels, sel);
        }

        let inspecting = state.selected_component_id.is_some();
        let top_y = if show_trust { 134.0 } else { 98.0 };
        let total_w = self.container.bounds().size.width.max(700.0);
        let total_h = self.container.bounds().size.height.max(380.0);
        let left_w = (total_w
            - 32.0
            - if inspecting {
                INSPECTOR_WIDTH + 12.0
            } else {
                0.0
            })
        .max(320.0);
        let body_h = (total_h - top_y - 72.0).max(200.0);
        let body_rect = NSRect::new(NSPoint::new(16.0, top_y), NSSize::new(left_w, body_h));

        self.graph_canvas.view().setFrame(body_rect);
        self.list_scroll.scroll_view().setFrame(body_rect);
        self.inspector.view().setHidden(!inspecting);
        if inspecting {
            self.inspector.view().setFrame(NSRect::new(
                NSPoint::new(total_w - INSPECTOR_WIDTH - 16.0, top_y),
                NSSize::new(INSPECTOR_WIDTH, body_h),
            ));
            self.inspector.render(state, theme);
        }

        let show_graph = matches!(state.graph_view_mode, ArchitectureViewMode::Graph);
        self.graph_canvas.view().setHidden(!show_graph);
        self.list_scroll.scroll_view().setHidden(show_graph);

        let gk = format!(
            "{}:{}:{:?}",
            state.dag_revision,
            state.dag_layout.nodes.len(),
            state.selected_component_id
        );
        if gk != self.last_graph_key || theme.palette.is_dark != state.palette().is_dark {
            self.last_graph_key = gk;
            self.graph_canvas.update(
                &state.dag_layout,
                theme.palette,
                state.selected_component_id.as_deref(),
                true,
            );
        }

        if !show_graph {
            self.render_list(state, theme);
        }

        let src_text = state.component_graph.as_ref().map_or_else(
            || "Sources: —".to_owned(),
            |cg| {
                let items: Vec<String> = cg
                    .sources
                    .iter()
                    .map(|s| format!("{} ({:?})", s.source, s.status))
                    .collect();
                format!("Collection sources: {}", items.join("  ·  "))
            },
        );
        self.provenance_bar
            .setStringValue(&NSString::from_str(&src_text));
    }

    fn render_list(&mut self, state: &DesktopState, theme: &UiTheme) {
        let key = format!(
            "dark={};n={};sel={:?}",
            theme.palette.is_dark,
            state.filtered_graph.nodes.len(),
            state.selected_component_id
        );
        if key == self.last_list_key {
            return;
        }
        self.last_list_key = key;

        for sub in self.list_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.list_buttons.clear();
        let w = self.list_scroll.document_view().frame().size.width;
        let mut y = 6.0;
        for comp in &state.filtered_graph.nodes {
            let lbl = make_label(
                self.mtm,
                &comp.name,
                &UiTheme::medium_font(13.0),
                &theme.text_primary,
            );
            lbl.setFrame(NSRect::new(
                NSPoint::new(8.0, y + 4.0),
                NSSize::new(190.0, 20.0),
            ));
            let meta = make_mono_label(
                self.mtm,
                &format!("{}  ·  {}", comp.category.label(), comp.root),
                11.5,
                &theme.text_muted,
            );
            meta.setFrame(NSRect::new(
                NSPoint::new(204.0, y + 5.0),
                NSSize::new((w - 310.0).max(120.0), 18.0),
            ));
            let s = self.sender.clone();
            let cid = comp.id.clone();
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(w - 96.0, y + 1.0), NSSize::new(84.0, 24.0)),
                "Inspect",
                ButtonStyle::Secondary,
                theme,
                move || s.dispatch(DesktopEvent::SelectComponent(Some(cid.clone()))),
            );
            self.list_scroll.document_view().addSubview(&lbl);
            self.list_scroll.document_view().addSubview(&meta);
            self.list_scroll.document_view().addSubview(btn.view());
            self.list_buttons.push(btn);
            y += 32.0;
        }
        self.list_scroll.set_document_height(y.max(240.0));
    }
}
