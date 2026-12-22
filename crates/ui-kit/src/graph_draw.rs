//! Vector CoreGraphics / `NSBezierPath` drawing primitives and zoom/pan math for [`crate::graph_canvas::GraphCanvas`].

use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSBezierPath, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSStringDrawingOptions, NSStringNSExtendedStringDrawing,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::dag_layout::DagLayout;
use worklens_desktop_core::theme::ThemePalette;

use crate::theme::{UiTheme, ns_color};

#[derive(Clone)]
pub(crate) struct CanvasState {
    pub layout: DagLayout,
    pub palette: ThemePalette,
    pub selected_id: Option<String>,
    pub hovered_edge_id: Option<String>,
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
    pub dragging: bool,
    pub moved_during_drag: bool,
    pub drag_last_window: NSPoint,
}

pub(crate) fn paint_dag(bounds: NSRect, st: &CanvasState) {
    let ui = UiTheme::from_palette(st.palette);
    ui.canvas_bg.setFill();
    NSBezierPath::fillRect(bounds);

    ui.border_subtle.setFill();
    let step = (28.0 * st.zoom).clamp(14.0, 56.0);
    let mut gx = st.pan_x.rem_euclid(step);
    while gx < bounds.size.width {
        let mut gy = st.pan_y.rem_euclid(step);
        while gy < bounds.size.height {
            NSBezierPath::fillRect(NSRect::new(NSPoint::new(gx, gy), NSSize::new(1.5, 1.5)));
            gy += step;
        }
        gx += step;
    }

    for edge in &st.layout.edges {
        if edge.points.len() < 2 {
            continue;
        }
        let highlighted = st
            .selected_id
            .as_deref()
            .is_some_and(|sel| sel == edge.source || sel == edge.target)
            || st.hovered_edge_id.as_deref() == Some(edge.id.as_str());

        if highlighted {
            ui.accent.setStroke();
        } else {
            ui.border_default.setStroke();
        }

        let path = NSBezierPath::bezierPath();
        path.setLineWidth(if highlighted { 2.0 } else { 1.35 });
        if edge.is_external {
            let pattern = [5.0_f64, 4.0_f64];
            // SAFETY: `pattern` points to 2 valid stack-allocated `CGFloat`s.
            unsafe {
                path.setLineDash_count_phase(pattern.as_ptr(), 2, 0.0);
            }
        }

        let p0 = to_screen(edge.points[0], st.pan_x, st.pan_y, st.zoom);
        path.moveToPoint(p0);
        if edge.points.len() == 4 {
            let c1 = to_screen(edge.points[1], st.pan_x, st.pan_y, st.zoom);
            let c2 = to_screen(edge.points[2], st.pan_x, st.pan_y, st.zoom);
            let dst = to_screen(edge.points[3], st.pan_x, st.pan_y, st.zoom);
            path.curveToPoint_controlPoint1_controlPoint2(dst, c1, c2);
            path.stroke();
            draw_arrowhead(c2, dst, highlighted, &ui);
        } else {
            for pt in &edge.points[1..] {
                path.lineToPoint(to_screen(*pt, st.pan_x, st.pan_y, st.zoom));
            }
            path.stroke();
        }
    }

    let title_size = (12.5 * st.zoom).clamp(8.0, 15.0);
    let sub_size = (10.5 * st.zoom).clamp(7.0, 12.5);
    let title_font = UiTheme::heading_font(title_size);
    let sub_font = UiTheme::mono_font(sub_size);

    for node in &st.layout.nodes {
        let rect = NSRect::new(
            NSPoint::new(node.x * st.zoom + st.pan_x, node.y * st.zoom + st.pan_y),
            NSSize::new(node.width * st.zoom, node.height * st.zoom),
        );
        let hue = st.palette.component_hue(node.category.key());
        let bg = ns_color(hue.background);
        let fg = ns_color(hue.foreground);
        let selected = st.selected_id.as_deref() == Some(node.id.as_str());
        let border = if selected {
            ui.accent.clone()
        } else {
            ns_color(hue.border)
        };

        let radius = (10.0 * st.zoom).clamp(4.0, 12.0);
        let card = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius);
        bg.setFill();
        card.fill();
        border.setStroke();
        card.setLineWidth(if selected { 2.2 } else { 1.2 });
        card.stroke();

        if rect.size.height >= 26.0 && rect.size.width >= 64.0 {
            let pad = (10.0 * st.zoom).clamp(4.0, 14.0);
            draw_text(
                &node.title,
                NSRect::new(
                    NSPoint::new(rect.origin.x + pad, rect.origin.y + pad * 0.75),
                    NSSize::new(
                        rect.size.width - pad * 2.0,
                        (rect.size.height * 0.45).max(14.0),
                    ),
                ),
                &title_font,
                &fg,
            );
            draw_text(
                &node.subtitle,
                NSRect::new(
                    NSPoint::new(rect.origin.x + pad, rect.origin.y + rect.size.height * 0.52),
                    NSSize::new(
                        rect.size.width - pad * 2.0,
                        (rect.size.height * 0.36).max(12.0),
                    ),
                ),
                &sub_font,
                &ui.text_secondary,
            );
        }
    }
}

pub(crate) fn apply_zoom_at(st: &mut CanvasState, target_zoom: f64, anchor: NSPoint) {
    let clamped = target_zoom.clamp(0.05, 1.8);
    let world_x = (anchor.x - st.pan_x) / st.zoom;
    let world_y = (anchor.y - st.pan_y) / st.zoom;
    st.zoom = clamped;
    st.pan_x = anchor.x - world_x * clamped;
    st.pan_y = anchor.y - world_y * clamped;
}

pub(crate) fn fit_to_bounds(st: &mut CanvasState, size: NSSize) {
    let cw = st.layout.width.max(1.0);
    let ch = st.layout.height.max(1.0);
    let vw = (size.width - 24.0).max(120.0);
    let vh = (size.height - 44.0).max(120.0);
    let scale = (vw / cw).min(vh / ch).clamp(0.05, 1.25);
    st.zoom = scale;
    st.pan_x = (size.width - cw * scale) * 0.5;
    st.pan_y = ((size.height - ch * scale) * 0.5).max(32.0);
}

fn to_screen(pt: (f64, f64), pan_x: f64, pan_y: f64, zoom: f64) -> NSPoint {
    NSPoint::new(pt.0 * zoom + pan_x, pt.1 * zoom + pan_y)
}

fn draw_arrowhead(from: NSPoint, to: NSPoint, highlighted: bool, ui: &UiTheme) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let left = NSPoint::new(to.x - ux * 7.0 - uy * 3.5, to.y - uy * 7.0 + ux * 3.5);
    let right = NSPoint::new(to.x - ux * 7.0 + uy * 3.5, to.y - uy * 7.0 - ux * 3.5);
    let arrow = NSBezierPath::bezierPath();
    arrow.moveToPoint(left);
    arrow.lineToPoint(to);
    arrow.lineToPoint(right);
    if highlighted {
        ui.accent.setStroke();
    } else {
        ui.border_default.setStroke();
    }
    arrow.setLineWidth(1.5);
    arrow.stroke();
}

fn draw_text(text: &str, rect: NSRect, font: &NSFont, color: &NSColor) {
    let ns_str = NSString::from_str(text);
    // SAFETY: `NSFont` and `NSColor` are Objective-C objects borrowing as `AnyObject` for this call.
    let (attrs, opts) = unsafe {
        let font_obj = &*std::ptr::from_ref(font).cast::<AnyObject>();
        let color_obj = &*std::ptr::from_ref(color).cast::<AnyObject>();
        let attrs = NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[font_obj, color_obj],
        );
        let opts = NSStringDrawingOptions::UsesLineFragmentOrigin
            | NSStringDrawingOptions::TruncatesLastVisibleLine;
        (attrs, opts)
    };
    // SAFETY: `attrs` matches Cocoa drawing attribute expectations.
    unsafe {
        ns_str.drawWithRect_options_attributes_context(rect, opts, Some(&attrs), None);
    }
}
