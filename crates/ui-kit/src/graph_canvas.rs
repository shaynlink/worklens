//! Native vector `NSView` DAG canvas with pan, pinch-zoom, fit, hit-test, and keyboard navigation.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSEvent, NSEventModifierFlags, NSTextField, NSView,
};
use objc2_foundation::{MainThreadMarker, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::dag_layout::DagLayout;
use worklens_desktop_core::theme::ThemePalette;

use crate::containers::FlippedView;
use crate::controls::{ActionButton, ButtonStyle, make_mono_label};
use crate::graph_draw::{CanvasState, apply_zoom_at, fit_to_bounds, paint_dag};
use crate::theme::UiTheme;

pub struct DagCanvasIvars {
    state: RefCell<CanvasState>,
    on_select: RefCell<Box<dyn FnMut(Option<String>)>>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = DagCanvasIvars]
    pub struct DagCanvasNsView;

    unsafe impl NSObjectProtocol for DagCanvasNsView {}

    impl DagCanvasNsView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: NSRect) {
            let st = self.ivars().state.borrow();
            paint_dag(self.bounds(), &st);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if let Some(win) = self.window() {
                win.makeFirstResponder(Some(self));
            }
            let loc = event.locationInWindow();
            let mut st = self.ivars().state.borrow_mut();
            st.dragging = true;
            st.moved_during_drag = false;
            st.drag_last_window = loc;
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let loc = event.locationInWindow();
            {
                let mut st = self.ivars().state.borrow_mut();
                if !st.dragging {
                    return;
                }
                let dx = loc.x - st.drag_last_window.x;
                let dy = loc.y - st.drag_last_window.y;
                if dx.abs() > 1.5 || dy.abs() > 1.5 {
                    st.moved_during_drag = true;
                }
                st.pan_x += dx;
                st.pan_y -= dy;
                st.drag_last_window = loc;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let view_pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let click_target = {
                let mut st = self.ivars().state.borrow_mut();
                let was_drag = st.moved_during_drag;
                st.dragging = false;
                if was_drag {
                    return;
                }
                let lx = (view_pt.x - st.pan_x) / st.zoom;
                let ly = (view_pt.y - st.pan_y) / st.zoom;
                let hit_node = st.layout.hit_test_node(lx, ly).map(ToOwned::to_owned);
                if let Some(nid) = hit_node {
                    st.hovered_edge_id = None;
                    Some(Some(nid))
                } else {
                    let hit_edge = st.layout.hit_test_edge(lx, ly).map(ToOwned::to_owned);
                    st.hovered_edge_id = hit_edge;
                    Some(None)
                }
            };
            if let Some(sel) = click_target {
                self.setNeedsDisplay(true);
                if let Ok(mut cb) = self.ivars().on_select.try_borrow_mut() {
                    (cb)(sel);
                }
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let cmd = event.modifierFlags().contains(NSEventModifierFlags::Command);
            {
                let mut st = self.ivars().state.borrow_mut();
                if cmd {
                    let factor = 1.0 + (event.scrollingDeltaY() * 0.01).clamp(-0.2, 0.2);
                    let pt = self.convertPoint_fromView(event.locationInWindow(), None);
                    let next_zoom = st.zoom * factor;
                    apply_zoom_at(&mut st, next_zoom, pt);
                } else {
                    st.pan_x += event.scrollingDeltaX();
                    st.pan_y += event.scrollingDeltaY();
                }
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(magnifyWithEvent:))]
        fn magnify_with_event(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            {
                let mut st = self.ivars().state.borrow_mut();
                let target_zoom = st.zoom * (1.0 + event.magnification());
                apply_zoom_at(&mut st, target_zoom, pt);
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let code = event.keyCode();
            let shift = event.modifierFlags().contains(NSEventModifierFlags::Shift);
            let ch = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();

            let mut select_event: Option<Option<String>> = None;
            {
                let mut st = self.ivars().state.borrow_mut();
                if code == 53 {
                    select_event = Some(None);
                } else if code == 48 && !st.layout.nodes.is_empty() {
                    let cur = st
                        .selected_id
                        .as_deref()
                        .and_then(|id| st.layout.nodes.iter().position(|n| n.id == id));
                    let next = match (cur, shift) {
                        (None, _) => 0,
                        (Some(i), false) => (i + 1) % st.layout.nodes.len(),
                        (Some(0), true) => st.layout.nodes.len() - 1,
                        (Some(i), true) => i - 1,
                    };
                    select_event = Some(Some(st.layout.nodes[next].id.clone()));
                } else if ch == "+" || ch == "=" {
                    let center =
                        NSPoint::new(self.bounds().size.width * 0.5, self.bounds().size.height * 0.5);
                    let next_zoom = st.zoom * 1.2;
                    apply_zoom_at(&mut st, next_zoom, center);
                } else if ch == "-" {
                    let center =
                        NSPoint::new(self.bounds().size.width * 0.5, self.bounds().size.height * 0.5);
                    let next_zoom = st.zoom / 1.2;
                    apply_zoom_at(&mut st, next_zoom, center);
                } else if ch == "0" {
                    fit_to_bounds(&mut st, self.bounds().size);
                }
            }
            self.setNeedsDisplay(true);
            if let Some(sel) = select_event
                && let Ok(mut cb) = self.ivars().on_select.try_borrow_mut()
            {
                (cb)(sel);
            }
        }
    }
);

/// Host container combining `DagCanvasNsView` with native zoom/fit toolbar controls.
pub struct GraphCanvas {
    container: Retained<FlippedView>,
    canvas: Retained<DagCanvasNsView>,
    zoom_label: Retained<NSTextField>,
    _fit_btn: ActionButton,
    _zoom_in_btn: ActionButton,
    _zoom_out_btn: ActionButton,
}

impl GraphCanvas {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        palette: ThemePalette,
        on_select: impl FnMut(Option<String>) + 'static,
    ) -> Self {
        let theme = UiTheme::from_palette(palette);
        let container = FlippedView::new(mtm, frame);
        container.setWantsLayer(true);
        container.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        if let Some(layer) = container.layer() {
            layer.setCornerRadius(12.0);
            layer.setBorderWidth(1.0);
            layer.setBorderColor(Some(&theme.border_subtle.CGColor()));
        }

        let ivars = DagCanvasIvars {
            state: RefCell::new(CanvasState {
                layout: DagLayout::default(),
                palette,
                selected_id: None,
                hovered_edge_id: None,
                zoom: 1.0,
                pan_x: 16.0,
                pan_y: 16.0,
                dragging: false,
                moved_during_drag: false,
                drag_last_window: NSPoint::new(0.0, 0.0),
            }),
            on_select: RefCell::new(Box::new(on_select)),
        };
        let canvas_alloc = DagCanvasNsView::alloc(mtm).set_ivars(ivars);
        // SAFETY: `initWithFrame:` is `NSView`'s designated initializer on the main thread.
        let canvas: Retained<DagCanvasNsView> = unsafe {
            msg_send![super(canvas_alloc), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), frame.size)]
        };
        canvas.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        container.addSubview(&canvas);

        let zoom_label = make_mono_label(mtm, "100%", 11.0, &theme.text_muted);
        zoom_label.setFrame(NSRect::new(
            NSPoint::new(14.0, 10.0),
            NSSize::new(56.0, 18.0),
        ));
        container.addSubview(&zoom_label);

        let c_fit = canvas.clone();
        let zl_fit = zoom_label.clone();
        let fit_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(72.0, 6.0), NSSize::new(52.0, 24.0)),
            "Fit",
            ButtonStyle::Secondary,
            &theme,
            move || {
                let z = {
                    let mut st = c_fit.ivars().state.borrow_mut();
                    fit_to_bounds(&mut st, c_fit.bounds().size);
                    st.zoom
                };
                zl_fit.setStringValue(&NSString::from_str(&format!("{:.0}%", z * 100.0)));
                c_fit.setNeedsDisplay(true);
            },
        );
        container.addSubview(fit_btn.view());

        let c_in = canvas.clone();
        let zl_in = zoom_label.clone();
        let zoom_in_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(130.0, 6.0), NSSize::new(34.0, 24.0)),
            "+",
            ButtonStyle::Secondary,
            &theme,
            move || {
                let z = {
                    let mut st = c_in.ivars().state.borrow_mut();
                    let center = NSPoint::new(
                        c_in.bounds().size.width * 0.5,
                        c_in.bounds().size.height * 0.5,
                    );
                    let next_zoom = st.zoom * 1.2;
                    apply_zoom_at(&mut st, next_zoom, center);
                    st.zoom
                };
                zl_in.setStringValue(&NSString::from_str(&format!("{:.0}%", z * 100.0)));
                c_in.setNeedsDisplay(true);
            },
        );
        container.addSubview(zoom_in_btn.view());

        let c_out = canvas.clone();
        let zl_out = zoom_label.clone();
        let zoom_out_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(168.0, 6.0), NSSize::new(34.0, 24.0)),
            "-",
            ButtonStyle::Secondary,
            &theme,
            move || {
                let z = {
                    let mut st = c_out.ivars().state.borrow_mut();
                    let center = NSPoint::new(
                        c_out.bounds().size.width * 0.5,
                        c_out.bounds().size.height * 0.5,
                    );
                    let next_zoom = st.zoom / 1.2;
                    apply_zoom_at(&mut st, next_zoom, center);
                    st.zoom
                };
                zl_out.setStringValue(&NSString::from_str(&format!("{:.0}%", z * 100.0)));
                c_out.setNeedsDisplay(true);
            },
        );
        container.addSubview(zoom_out_btn.view());

        Self {
            container,
            canvas,
            zoom_label,
            _fit_btn: fit_btn,
            _zoom_in_btn: zoom_in_btn,
            _zoom_out_btn: zoom_out_btn,
        }
    }

    #[must_use]
    pub fn view(&self) -> &FlippedView {
        &self.container
    }

    pub fn update(
        &self,
        layout: &DagLayout,
        palette: ThemePalette,
        selected_id: Option<&str>,
        fit_on_change: bool,
    ) {
        let zoom = {
            let mut st = self.canvas.ivars().state.borrow_mut();
            let layout_changed =
                st.layout.nodes.len() != layout.nodes.len() || st.layout.width != layout.width;
            st.layout = layout.clone();
            st.palette = palette;
            st.selected_id = selected_id.map(ToOwned::to_owned);
            if fit_on_change && layout_changed && !layout.nodes.is_empty() {
                fit_to_bounds(&mut st, self.canvas.bounds().size);
            }
            st.zoom
        };
        self.zoom_label
            .setStringValue(&NSString::from_str(&format!("{:.0}%", zoom * 100.0)));
        if let Some(layer) = self.container.layer() {
            layer.setBorderColor(Some(
                &UiTheme::from_palette(palette).border_subtle.CGColor(),
            ));
        }
        self.canvas.setNeedsDisplay(true);
    }
}
