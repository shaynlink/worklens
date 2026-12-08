//! Native CoreGraphics / `NSBezierPath` commit rail & branch graph canvas inside `NSScrollView`.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBezierPath, NSColor, NSEvent, NSFont, NSFontAttributeName,
    NSForegroundColorAttributeName, NSScrollView, NSStringDrawingOptions,
    NSStringNSExtendedStringDrawing, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSDictionary, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use worklens_desktop_core::git_graph_layout::{GitGraphLayout, LANE_PALETTE};
use worklens_desktop_core::theme::ThemePalette;

use crate::theme::{UiTheme, ns_color};

const ROW_HEIGHT: f64 = 42.0;
const LANE_STEP: f64 = 18.0;
const LEFT_PAD: f64 = 20.0;

#[derive(Clone)]
struct GitCanvasState {
    layout: GitGraphLayout,
    palette: ThemePalette,
    selected_sha: Option<String>,
}

pub struct GitGraphIvars {
    state: RefCell<GitCanvasState>,
    on_select: RefCell<Box<dyn FnMut(Option<String>)>>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = GitGraphIvars]
    pub struct GitGraphCanvasNsView;

    unsafe impl NSObjectProtocol for GitGraphCanvasNsView {}

    impl GitGraphCanvasNsView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: NSRect) {
            let st = self.ivars().state.borrow();
            let ui = UiTheme::from_palette(st.palette);
            ui.surface_default.setFill();
            NSBezierPath::fillRect(self.bounds());

            let lanes_width = ((st.layout.max_lanes as f64) * LANE_STEP + LEFT_PAD + 14.0).max(64.0);
            let width = self.bounds().size.width;

            // 1. Draw parent routes behind nodes
            for node in &st.layout.nodes {
                for route in &node.routes {
                    let sx = LEFT_PAD + (route.from_lane as f64) * LANE_STEP;
                    let sy = (route.from_row as f64) * ROW_HEIGHT + ROW_HEIGHT * 0.5;
                    let tx = LEFT_PAD + (route.to_lane as f64) * LANE_STEP;
                    let ty = (route.to_row as f64) * ROW_HEIGHT + ROW_HEIGHT * 0.5;

                    let lane_color = ns_color(LANE_PALETTE[route.color_index % LANE_PALETTE.len()]);
                    lane_color.setStroke();
                    let path = NSBezierPath::bezierPath();
                    path.setLineWidth(2.0);
                    path.moveToPoint(NSPoint::new(sx, sy));
                    if route.from_lane == route.to_lane {
                        path.lineToPoint(NSPoint::new(tx, ty));
                    } else {
                        let mid_y = (sy + ty) * 0.5;
                        path.curveToPoint_controlPoint1_controlPoint2(
                            NSPoint::new(tx, ty),
                            NSPoint::new(sx, mid_y),
                            NSPoint::new(tx, mid_y),
                        );
                    }
                    path.stroke();
                }
            }

            // 2. Draw commit nodes + labels
            let sha_font = UiTheme::mono_font(11.0);
            let subj_font = UiTheme::medium_font(12.5);
            let meta_font = UiTheme::body_font(11.0);

            for node in &st.layout.nodes {
                let y_top = (node.row_index as f64) * ROW_HEIGHT;
                let cy = y_top + ROW_HEIGHT * 0.5;
                let cx = LEFT_PAD + (node.lane as f64) * LANE_STEP;
                let is_sel = st.selected_sha.as_deref() == Some(node.commit.sha.as_str());

                if is_sel {
                    ui.accent_bg.setFill();
                    NSBezierPath::fillRect(NSRect::new(
                        NSPoint::new(0.0, y_top),
                        NSSize::new(width, ROW_HEIGHT),
                    ));
                }

                let color = ns_color(LANE_PALETTE[node.color_index % LANE_PALETTE.len()]);
                let r = if node.is_head || node.is_merge { 6.0 } else { 4.5 };
                let circle = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                    NSPoint::new(cx - r, cy - r),
                    NSSize::new(r * 2.0, r * 2.0),
                ));
                if node.is_head {
                    color.setFill();
                    circle.fill();
                    ui.surface_default.setStroke();
                    circle.setLineWidth(2.0);
                    circle.stroke();
                } else {
                    ui.surface_default.setFill();
                    circle.fill();
                    color.setStroke();
                    circle.setLineWidth(if node.is_merge { 2.5 } else { 2.0 });
                    circle.stroke();
                }

                let short_sha = node.commit.sha.get(..7).unwrap_or(&node.commit.sha);
                let mut ref_prefix = String::new();
                for b in node.branches.iter().take(2) {
                    ref_prefix.push('[');
                    ref_prefix.push_str(&b.name);
                    ref_prefix.push_str("] ");
                }
                for t in node.tags.iter().take(1) {
                    ref_prefix.push('#');
                    ref_prefix.push_str(&t.name);
                    ref_prefix.push(' ');
                }

                let headline = format!("{ref_prefix}{}", node.commit.subject);
                draw_txt(
                    short_sha,
                    NSRect::new(NSPoint::new(lanes_width, y_top + 6.0), NSSize::new(66.0, 16.0)),
                    &sha_font,
                    &ui.accent,
                );
                draw_txt(
                    &headline,
                    NSRect::new(
                        NSPoint::new(lanes_width + 68.0, y_top + 5.0),
                        NSSize::new((width - lanes_width - 84.0).max(160.0), 18.0),
                    ),
                    &subj_font,
                    &ui.text_primary,
                );
                draw_txt(
                    &format!("{} · {}", node.commit.author, node.commit.date),
                    NSRect::new(
                        NSPoint::new(lanes_width + 68.0, y_top + 23.0),
                        NSSize::new((width - lanes_width - 84.0).max(160.0), 15.0),
                    ),
                    &meta_font,
                    &ui.text_muted,
                );
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let row = (pt.y / ROW_HEIGHT).floor() as usize;
            let picked = {
                let st = self.ivars().state.borrow();
                st.layout.nodes.get(row).map(|n| n.commit.sha.clone())
            };
            if let Some(sha) = picked
                && let Ok(mut cb) = self.ivars().on_select.try_borrow_mut()
            {
                (cb)(Some(sha));
            }
        }
    }
);

/// Scrollable CoreGraphics commit rail graph.
pub struct GitGraphCanvas {
    scroll: Retained<NSScrollView>,
    canvas: Retained<GitGraphCanvasNsView>,
}

impl GitGraphCanvas {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        palette: ThemePalette,
        on_select: impl FnMut(Option<String>) + 'static,
    ) -> Self {
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let ivars = GitGraphIvars {
            state: RefCell::new(GitCanvasState {
                layout: GitGraphLayout::default(),
                palette,
                selected_sha: None,
            }),
            on_select: RefCell::new(Box::new(on_select)),
        };
        let doc_alloc = GitGraphCanvasNsView::alloc(mtm).set_ivars(ivars);
        // SAFETY: `initWithFrame:` is `NSView`'s designated initializer on main thread.
        let canvas: Retained<GitGraphCanvasNsView> = unsafe {
            msg_send![super(doc_alloc), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), frame.size)]
        };
        canvas.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&canvas));

        Self { scroll, canvas }
    }

    #[must_use]
    pub fn view(&self) -> &NSScrollView {
        &self.scroll
    }

    pub fn update(
        &self,
        layout: &GitGraphLayout,
        palette: ThemePalette,
        selected_sha: Option<&str>,
    ) {
        let doc_h = ((layout.nodes.len() as f64) * ROW_HEIGHT).max(self.scroll.frame().size.height);
        {
            let mut st = self.canvas.ivars().state.borrow_mut();
            st.layout = layout.clone();
            st.palette = palette;
            st.selected_sha = selected_sha.map(ToOwned::to_owned);
        }
        let mut cf = self.canvas.frame();
        cf.size.height = doc_h;
        cf.size.width = self.scroll.frame().size.width.max(360.0);
        self.canvas.setFrame(cf);
        self.canvas.setNeedsDisplay(true);
    }
}

fn draw_txt(text: &str, rect: NSRect, font: &NSFont, color: &NSColor) {
    let ns_str = NSString::from_str(text);
    // SAFETY: `NSFont` and `NSColor` are Cocoa objects borrowed cleanly as `AnyObject`.
    let (attrs, opts) = unsafe {
        let f_obj = &*std::ptr::from_ref(font).cast::<AnyObject>();
        let c_obj = &*std::ptr::from_ref(color).cast::<AnyObject>();
        let attrs = NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[f_obj, c_obj],
        );
        let opts = NSStringDrawingOptions::UsesLineFragmentOrigin
            | NSStringDrawingOptions::TruncatesLastVisibleLine;
        (attrs, opts)
    };
    // SAFETY: Valid dictionary attributes matching `NSStringDrawing`.
    unsafe {
        ns_str.drawWithRect_options_attributes_context(rect, opts, Some(&attrs), None);
    }
}
