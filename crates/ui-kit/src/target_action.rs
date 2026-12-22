//! Objective-C target/action trampolines bridging AppKit controls to Rust closures.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSPopUpButton, NSSearchField, NSSegmentedControl, NSTextField};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol};

pub struct ActionIvars {
    callback: RefCell<Box<dyn FnMut()>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ActionIvars]
    pub struct ActionTarget;

    unsafe impl NSObjectProtocol for ActionTarget {}

    impl ActionTarget {
        #[unsafe(method(onAction:))]
        fn on_action(&self, _sender: Option<&AnyObject>) {
            if let Ok(mut cb) = self.ivars().callback.try_borrow_mut() {
                (cb)();
            }
        }
    }
);

impl ActionTarget {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, callback: impl FnMut() + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ActionIvars {
            callback: RefCell::new(Box::new(callback)),
        });
        // SAFETY: NSObject's init has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }

    #[must_use]
    pub fn selector() -> Sel {
        sel!(onAction:)
    }
}

pub struct IndexActionIvars {
    callback: RefCell<Box<dyn FnMut(usize)>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = IndexActionIvars]
    pub struct SegmentTarget;

    unsafe impl NSObjectProtocol for SegmentTarget {}

    impl SegmentTarget {
        #[unsafe(method(onSegmentChanged:))]
        fn on_segment_changed(&self, sender: &NSSegmentedControl) {
            if let Ok(index) = usize::try_from(sender.selectedSegment())
                && let Ok(mut cb) = self.ivars().callback.try_borrow_mut()
            {
                (cb)(index);
            }
        }
    }
);

impl SegmentTarget {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, callback: impl FnMut(usize) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(IndexActionIvars {
            callback: RefCell::new(Box::new(callback)),
        });
        // SAFETY: NSObject's init has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }

    #[must_use]
    pub fn selector() -> Sel {
        sel!(onSegmentChanged:)
    }
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = IndexActionIvars]
    pub struct PopUpTarget;

    unsafe impl NSObjectProtocol for PopUpTarget {}

    impl PopUpTarget {
        #[unsafe(method(onPopUpChanged:))]
        fn on_pop_up_changed(&self, sender: &NSPopUpButton) {
            if let Ok(index) = usize::try_from(sender.indexOfSelectedItem())
                && let Ok(mut cb) = self.ivars().callback.try_borrow_mut()
            {
                (cb)(index);
            }
        }
    }
);

impl PopUpTarget {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, callback: impl FnMut(usize) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(IndexActionIvars {
            callback: RefCell::new(Box::new(callback)),
        });
        // SAFETY: NSObject's init has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }

    #[must_use]
    pub fn selector() -> Sel {
        sel!(onPopUpChanged:)
    }
}

pub struct TextActionIvars {
    callback: RefCell<Box<dyn FnMut(String)>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TextActionIvars]
    pub struct SearchTarget;

    unsafe impl NSObjectProtocol for SearchTarget {}

    impl SearchTarget {
        #[unsafe(method(onSearchChanged:))]
        fn on_search_changed(&self, sender: &NSSearchField) {
            let value = sender.stringValue().to_string();
            if let Ok(mut cb) = self.ivars().callback.try_borrow_mut() {
                (cb)(value);
            }
        }
    }
);

impl SearchTarget {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, callback: impl FnMut(String) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextActionIvars {
            callback: RefCell::new(Box::new(callback)),
        });
        // SAFETY: NSObject's init has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }

    #[must_use]
    pub fn selector() -> Sel {
        sel!(onSearchChanged:)
    }
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = TextActionIvars]
    pub struct TextSubmitTarget;

    unsafe impl NSObjectProtocol for TextSubmitTarget {}

    impl TextSubmitTarget {
        #[unsafe(method(onTextSubmitted:))]
        fn on_text_submitted(&self, sender: &NSTextField) {
            let value = sender.stringValue().to_string();
            if let Ok(mut cb) = self.ivars().callback.try_borrow_mut() {
                (cb)(value);
            }
        }
    }
);

impl TextSubmitTarget {
    #[must_use]
    pub fn new(mtm: MainThreadMarker, callback: impl FnMut(String) + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TextActionIvars {
            callback: RefCell::new(Box::new(callback)),
        });
        // SAFETY: NSObject's init has its declared Objective-C signature.
        unsafe { msg_send![super(this), init] }
    }

    #[must_use]
    pub fn selector() -> Sel {
        sel!(onTextSubmitted:)
    }
}
