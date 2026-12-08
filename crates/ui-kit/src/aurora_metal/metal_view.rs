//! Layer-hosting `NSView` wrapping `CAMetalLayer`, Retina resize sync, keyboard, scroll, and drag-drop.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSDragOperation, NSDraggingDestination, NSDraggingInfo, NSEvent, NSPasteboardTypeFileURL,
    NSView,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSObjectProtocol, NSRect, NSSize};
use objc2_quartz_core::CAMetalLayer;
use worklens_desktop_core::theme::ThemePalette;

use crate::aurora_metal::input::{TerminalShortcutAction, classify_shortcut, encode_nsevent};
use crate::aurora_metal::pipeline::MetalTerminalPipeline;
use crate::aurora_metal::pty_driver::SharedPtyDriver;

pub struct MetalViewIvars {
    pub(crate) layer: Retained<CAMetalLayer>,
    pub(crate) pipeline: RefCell<Option<MetalTerminalPipeline>>,
    pub(crate) driver: RefCell<Option<SharedPtyDriver>>,
    pub(crate) palette: RefCell<ThemePalette>,
    pub(crate) crt_mode: RefCell<bool>,
    pub(crate) search_query: RefCell<String>,
    pub(crate) replay_index: RefCell<Option<usize>>,
    on_shortcut: RefCell<Box<dyn FnMut(TerminalShortcutAction)>>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = MetalViewIvars]
    pub struct AuroraMetalNsView;

    unsafe impl NSObjectProtocol for AuroraMetalNsView {}

    unsafe impl NSDraggingDestination for AuroraMetalNsView {
        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, _sender: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            NSDragOperation::Copy
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag_operation(&self, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            handle_drag_drop(self, sender)
        }
    }

    impl AuroraMetalNsView {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {
            if let Some(win) = self.window() {
                win.makeFirstResponder(Some(self));
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if let Some(action) = classify_shortcut(event) {
                if let Ok(mut cb) = self.ivars().on_shortcut.try_borrow_mut() {
                    cb(action);
                }
                return;
            }
            if let Some(drv) = self.ivars().driver.borrow().as_ref()
                && let Ok(guard) = drv.lock()
                && let Some(bytes) = encode_nsevent(&guard.protocol, event)
            {
                guard.write_bytes(&bytes);
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let dy = event.scrollingDeltaY();
            if dy.abs() < 0.5 {
                return;
            }
            let step = (dy.abs() / 6.0).ceil().max(1.0) as usize;
            let cur = *self.ivars().replay_index.borrow();
            if let Some(drv) = self.ivars().driver.borrow().as_ref()
                && let Ok(guard) = drv.lock()
                && let Some(max_sb) = guard.visit_grid(|g, _| g.scrollback_len())
            {
                let base = cur.unwrap_or(0);
                let next = if dy > 0.0 {
                    (base + step).min(max_sb)
                } else {
                    base.saturating_sub(step)
                };
                drop(guard);
                *self.ivars().replay_index.borrow_mut() = (next > 0).then_some(next);
                self.paint_metal();
            }
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, new_size: NSSize) {
            // SAFETY: Forwarding `setFrameSize:` to `NSView` superclass.
            let _: () = unsafe { msg_send![super(self), setFrameSize: new_size] };
            self.sync_pty_size();
            self.paint_metal();
        }
    }
);

fn handle_drag_drop(view: &AuroraMetalNsView, sender: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
    let pb = sender.draggingPasteboard();
    // SAFETY: `NSPasteboardTypeFileURL` is an AppKit pasteboard type constant.
    let url_type = unsafe { NSPasteboardTypeFileURL };
    let Some(raw) = pb.stringForType(url_type) else {
        return false;
    };
    let s = raw.to_string();
    let decoded = s
        .strip_prefix("file://")
        .unwrap_or(&s)
        .replace("%20", "\\ ");
    if let Some(drv) = view.ivars().driver.borrow().as_ref()
        && let Ok(guard) = drv.lock()
    {
        guard.write_bytes(format!("{decoded} ").as_bytes());
        return true;
    }
    false
}

impl AuroraMetalNsView {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        palette: ThemePalette,
        on_shortcut: impl FnMut(TerminalShortcutAction) + 'static,
    ) -> Retained<Self> {
        let metal_layer = CAMetalLayer::layer();
        let scale = 2.0;
        let pipeline = MetalTerminalPipeline::new(13.0, scale);
        if let Some(p) = &pipeline {
            p.configure_layer(&metal_layer, scale);
        }
        let this = Self::alloc(mtm).set_ivars(MetalViewIvars {
            layer: metal_layer,
            pipeline: RefCell::new(pipeline),
            driver: RefCell::new(None),
            palette: RefCell::new(palette),
            crt_mode: RefCell::new(false),
            search_query: RefCell::new(String::new()),
            replay_index: RefCell::new(None),
            on_shortcut: RefCell::new(Box::new(on_shortcut)),
        });
        // SAFETY: Designated initializer `initWithFrame:` on `NSView`.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        let layer_ref: &CAMetalLayer = &view.ivars().layer;
        view.setLayer(Some(layer_ref));
        view.setWantsLayer(true);
        // SAFETY: Valid AppKit pasteboard type constant.
        let pb_arr = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        view.registerForDraggedTypes(&pb_arr);
        view
    }

    pub(crate) fn set_driver(&self, driver: Option<SharedPtyDriver>) {
        *self.ivars().driver.borrow_mut() = driver;
        self.sync_pty_size();
        self.paint_metal();
    }

    pub(crate) fn sync_pty_size(&self) {
        let bounds = self.bounds();
        let scale = self
            .window()
            .map_or(2.0, |w| w.backingScaleFactor())
            .clamp(1.0, 3.0);
        self.ivars().layer.setContentsScale(scale);
        let drawable_w = (bounds.size.width * scale).max(2.0);
        let drawable_h = (bounds.size.height * scale).max(2.0);
        self.ivars()
            .layer
            .setDrawableSize(NSSize::new(drawable_w, drawable_h));

        let (cw, ch) = self
            .ivars()
            .pipeline
            .borrow()
            .as_ref()
            .map_or((8.0_f32, 18.0_f32), MetalTerminalPipeline::cell_points);
        let cols = (((bounds.size.width as f32 - 16.0) / cw.max(6.0))
            .floor()
            .max(20.0)) as u16;
        let rows = (((bounds.size.height as f32 - 12.0) / ch.max(12.0))
            .floor()
            .max(6.0)) as u16;
        if let Some(drv) = self.ivars().driver.borrow().as_ref()
            && let Ok(guard) = drv.lock()
        {
            guard.resize(rows, cols);
        }
    }

    pub(crate) fn paint_metal(&self) {
        let mut pip_opt = self.ivars().pipeline.borrow_mut();
        let Some(pip) = pip_opt.as_mut() else {
            return;
        };
        let drv_opt = self.ivars().driver.borrow().clone();
        let Some(drv) = drv_opt else {
            return;
        };
        let Ok(guard) = drv.lock() else {
            return;
        };
        let palette = *self.ivars().palette.borrow();
        let crt_mode = *self.ivars().crt_mode.borrow();
        let search_query = self.ivars().search_query.borrow().clone();
        let scroll_offset_lines = self.ivars().replay_index.borrow().unwrap_or(0);
        let dsize = self.ivars().layer.drawableSize();
        guard.visit_grid(|grid, _| {
            pip.render_grid(
                &self.ivars().layer,
                grid,
                crate::aurora_metal::pipeline::RenderFrameParams {
                    palette: &palette,
                    crt_mode,
                    search_query: &search_query,
                    scroll_offset_lines,
                    width_px: dsize.width as f32,
                    height_px: dsize.height as f32,
                },
            );
        });
    }
}
