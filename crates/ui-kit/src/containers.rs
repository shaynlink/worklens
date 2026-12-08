//! Native AppKit layout containers: flipped top-down canvas, rounded cards, scroll, split, tables.

use objc2::rc::Retained;
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSScrollView, NSSplitView, NSSplitViewDividerStyle, NSTableColumn,
    NSTableView, NSTableViewSelectionHighlightStyle, NSView,
};
use objc2_foundation::{MainThreadMarker, NSObjectProtocol, NSRect, NSString};

use crate::theme::UiTheme;

pub struct FlippedIvars;

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = FlippedIvars]
    pub struct FlippedView;

    unsafe impl NSObjectProtocol for FlippedView {}

    impl FlippedView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl FlippedView {
    /// Creates an `NSView` whose Y coordinate increases top-to-bottom (`isFlipped = true`).
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(FlippedIvars);
        // SAFETY: `initWithFrame:` is `NSView`'s designated initializer on the main thread.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

/// Rounded, layer-backed panel card styled dynamically with [`UiTheme`].
pub struct CardView {
    view: Retained<FlippedView>,
}

impl CardView {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect, theme: &UiTheme) -> Self {
        let view = FlippedView::new(mtm, frame);
        view.setWantsLayer(true);
        let card = Self { view };
        card.apply_theme(theme);
        card
    }

    pub fn apply_theme(&self, theme: &UiTheme) {
        if let Some(layer) = self.view.layer() {
            layer.setCornerRadius(12.0);
            layer.setBorderWidth(1.0);
            layer.setBackgroundColor(Some(&theme.surface_default.CGColor()));
            layer.setBorderColor(Some(&theme.border_subtle.CGColor()));
        }
    }

    #[must_use]
    pub fn view(&self) -> &FlippedView {
        &self.view
    }
}

/// Native `NSScrollView` hosting a top-down [`FlippedView`] document container.
pub struct ScrollContainer {
    scroll: Retained<NSScrollView>,
    document: Retained<FlippedView>,
}

impl ScrollContainer {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect, document_height: f64) -> Self {
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(false);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let mut doc_frame = frame;
        doc_frame.origin.x = 0.0;
        doc_frame.origin.y = 0.0;
        doc_frame.size.height = document_height.max(frame.size.height);
        let document = FlippedView::new(mtm, doc_frame);
        document.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&document));

        Self { scroll, document }
    }

    #[must_use]
    pub fn scroll_view(&self) -> &NSScrollView {
        &self.scroll
    }

    #[must_use]
    pub fn document_view(&self) -> &FlippedView {
        &self.document
    }

    pub fn set_document_height(&self, height: f64) {
        let mut frame = self.document.frame();
        frame.size.height = height;
        self.document.setFrame(frame);
    }
}

/// Resizable native `NSSplitView` wrapper with hairline dividers.
pub struct SplitContainer {
    split: Retained<NSSplitView>,
}

impl SplitContainer {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect, vertical: bool) -> Self {
        let split = NSSplitView::initWithFrame(NSSplitView::alloc(mtm), frame);
        split.setVertical(vertical);
        split.setDividerStyle(NSSplitViewDividerStyle::Thin);
        split.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        Self { split }
    }

    pub fn add_pane(&self, pane: &NSView) {
        self.split.addArrangedSubview(pane);
    }

    #[must_use]
    pub fn view(&self) -> &NSSplitView {
        &self.split
    }
}

/// Column definition used by [`TableBuilder`].
#[derive(Clone, Debug)]
pub struct TableColumnSpec<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub width: f64,
}

/// Builder producing a configured `NSTableView` wrapped inside an `NSScrollView`.
pub struct TableBuilder {
    scroll: Retained<NSScrollView>,
    table: Retained<NSTableView>,
}

impl TableBuilder {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, frame: NSRect, columns: &[TableColumnSpec<'_>]) -> Self {
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let table = NSTableView::initWithFrame(
            NSTableView::alloc(mtm),
            NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), frame.size),
        );
        table.setUsesAlternatingRowBackgroundColors(true);
        table.setSelectionHighlightStyle(NSTableViewSelectionHighlightStyle::Regular);

        for spec in columns {
            let col = NSTableColumn::initWithIdentifier(
                NSTableColumn::alloc(mtm),
                &NSString::from_str(spec.id),
            );
            col.setTitle(&NSString::from_str(spec.title));
            col.setWidth(spec.width);
            table.addTableColumn(&col);
        }

        scroll.setDocumentView(Some(&table));
        Self { scroll, table }
    }

    #[must_use]
    pub fn scroll_view(&self) -> &NSScrollView {
        &self.scroll
    }

    #[must_use]
    pub fn table_view(&self) -> &NSTableView {
        &self.table
    }

    pub fn reload(&self) {
        self.table.reloadData();
    }
}
