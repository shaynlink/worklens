//! Native `NSOutlineView` tree widget with retained Objective-C node handles.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSControlTextEditingDelegate, NSOutlineView,
    NSOutlineViewDataSource, NSOutlineViewDelegate, NSScrollView, NSTableColumn, NSTextField,
    NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSInteger, NSObject, NSObjectProtocol, NSPoint, NSRect, NSString,
};

use crate::theme::UiTheme;

/// Portable tree row model rendered by [`OutlineTreeView`].
#[derive(Clone, Debug)]
pub struct TreeNode {
    pub label: String,
    pub detail: String,
    pub children: Vec<Self>,
}

pub struct TreeHandleIvars {
    label: String,
    detail: String,
    children: RefCell<Vec<Retained<TreeItemHandle>>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TreeHandleIvars]
    pub struct TreeItemHandle;

    unsafe impl NSObjectProtocol for TreeItemHandle {}
);

impl TreeItemHandle {
    fn from_model(mtm: MainThreadMarker, node: &TreeNode) -> Retained<Self> {
        let children = node
            .children
            .iter()
            .map(|child| Self::from_model(mtm, child))
            .collect();
        let this = Self::alloc(mtm).set_ivars(TreeHandleIvars {
            label: node.label.clone(),
            detail: node.detail.clone(),
            children: RefCell::new(children),
        });
        // SAFETY: `NSObject::init` has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }
}

pub struct OutlineSourceIvars {
    roots: RefCell<Vec<Retained<TreeItemHandle>>>,
    mtm: MainThreadMarker,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = OutlineSourceIvars]
    pub struct OutlineSource;

    unsafe impl NSObjectProtocol for OutlineSource {}

    unsafe impl NSControlTextEditingDelegate for OutlineSource {}

    unsafe impl NSOutlineViewDataSource for OutlineSource {
        #[unsafe(method(outlineView:numberOfChildrenOfItem:))]
        unsafe fn outline_view_number_of_children_of_item(
            &self,
            _outline_view: &NSOutlineView,
            item: Option<&AnyObject>,
        ) -> NSInteger {
            let count = match item {
                None => self.ivars().roots.borrow().len(),
                Some(raw) => {
                    // SAFETY: Only `TreeItemHandle` instances are returned from `child:ofItem:`.
                    let node = unsafe { &*(std::ptr::from_ref(raw).cast::<TreeItemHandle>()) };
                    node.ivars().children.borrow().len()
                }
            };
            count as NSInteger
        }

        #[unsafe(method_id(outlineView:child:ofItem:))]
        unsafe fn outline_view_child_of_item(
            &self,
            _outline_view: &NSOutlineView,
            index: NSInteger,
            item: Option<&AnyObject>,
        ) -> Retained<AnyObject> {
            let idx = usize::try_from(index).unwrap_or(0);
            let child = match item {
                None => self.ivars().roots.borrow()[idx].clone(),
                Some(raw) => {
                    // SAFETY: Only `TreeItemHandle` instances are returned from `child:ofItem:`.
                    let node = unsafe { &*(std::ptr::from_ref(raw).cast::<TreeItemHandle>()) };
                    node.ivars().children.borrow()[idx].clone()
                }
            };
            Retained::into_super(child).into()
        }

        #[unsafe(method(outlineView:isItemExpandable:))]
        unsafe fn outline_view_is_item_expandable(
            &self,
            _outline_view: &NSOutlineView,
            item: &AnyObject,
        ) -> bool {
            // SAFETY: Only `TreeItemHandle` instances are stored in this outline view.
            let node = unsafe { &*(std::ptr::from_ref(item).cast::<TreeItemHandle>()) };
            !node.ivars().children.borrow().is_empty()
        }
    }

    unsafe impl NSOutlineViewDelegate for OutlineSource {
        #[unsafe(method_id(outlineView:viewForTableColumn:item:))]
        unsafe fn outline_view_view_for_table_column_item(
            &self,
            _outline_view: &NSOutlineView,
            table_column: Option<&NSTableColumn>,
            item: &AnyObject,
        ) -> Option<Retained<NSView>> {
            // SAFETY: Only `TreeItemHandle` instances are stored in this outline view.
            let node = unsafe { &*(std::ptr::from_ref(item).cast::<TreeItemHandle>()) };
            let col_id = table_column
                .map(|c| c.identifier().to_string())
                .unwrap_or_default();
            let text = if col_id == "detail" {
                &node.ivars().detail
            } else {
                &node.ivars().label
            };
            let label = NSTextField::labelWithString(&NSString::from_str(text), self.ivars().mtm);
            let font = if col_id == "detail" {
                UiTheme::mono_font(11.5)
            } else {
                UiTheme::body_font(12.5)
            };
            label.setFont(Some(&font));
            Some(Retained::into_super(Retained::into_super(label)))
        }
    }
);

impl OutlineSource {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OutlineSourceIvars {
            roots: RefCell::new(Vec::new()),
            mtm,
        });
        // SAFETY: `NSObject::init` has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }
}

/// Native macOS `NSOutlineView` wrapped in an `NSScrollView` for hierarchical reports.
pub struct OutlineTreeView {
    scroll: Retained<NSScrollView>,
    outline: Retained<NSOutlineView>,
    source: Retained<OutlineSource>,
    mtm: MainThreadMarker,
}

impl OutlineTreeView {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        primary_title: &str,
        detail_title: &str,
    ) -> Self {
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setHasVerticalScroller(true);
        scroll.setDrawsBackground(false);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let outline = NSOutlineView::initWithFrame(
            NSOutlineView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), frame.size),
        );

        let primary_col = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(mtm),
            &NSString::from_str("label"),
        );
        primary_col.setTitle(&NSString::from_str(primary_title));
        primary_col.setWidth((frame.size.width * 0.68).max(240.0));
        outline.addTableColumn(&primary_col);

        let detail_col = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(mtm),
            &NSString::from_str("detail"),
        );
        detail_col.setTitle(&NSString::from_str(detail_title));
        detail_col.setWidth((frame.size.width * 0.28).max(140.0));
        outline.addTableColumn(&detail_col);
        outline.setAutoresizesOutlineColumn(true);

        let source = OutlineSource::new(mtm);
        // SAFETY: `primary_col`, `source` data source & delegate are retained inside `Self`.
        unsafe {
            outline.setOutlineTableColumn(Some(&primary_col));
            outline.setDataSource(Some(ProtocolObject::from_ref(&*source)));
            outline.setDelegate(Some(ProtocolObject::from_ref(&*source)));
        }

        scroll.setDocumentView(Some(&outline));
        Self {
            scroll,
            outline,
            source,
            mtm,
        }
    }

    #[must_use]
    pub fn scroll_view(&self) -> &NSScrollView {
        &self.scroll
    }

    pub fn set_nodes(&self, nodes: &[TreeNode]) {
        let handles: Vec<Retained<TreeItemHandle>> = nodes
            .iter()
            .map(|n| TreeItemHandle::from_model(self.mtm, n))
            .collect();
        *self.source.ivars().roots.borrow_mut() = handles;
        self.outline.reloadData();
        let first_root = self.source.ivars().roots.borrow().first().cloned();
        if let Some(root) = first_root {
            let root_obj: Retained<AnyObject> = Retained::into_super(root).into();
            // SAFETY: `root_obj` is a valid top-level `TreeItemHandle` currently stored in `source`.
            unsafe {
                self.outline.expandItem(Some(&root_obj));
            }
        }
    }
}
