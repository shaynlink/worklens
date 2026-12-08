//! Composite AppKit widgets: segmented controls, search fields, and error banners.

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSSearchField, NSSegmentStyle, NSSegmentSwitchTracking,
    NSSegmentedControl, NSTextField, NSView,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSPoint, NSRect, NSSize, NSString};

use crate::controls::{ActionButton, ButtonStyle, make_label};
use crate::target_action::{SearchTarget, SegmentTarget};
use crate::theme::UiTheme;

/// Native `NSSegmentedControl` retaining its Rust callback handler.
pub struct SegmentControl {
    control: Retained<NSSegmentedControl>,
    _target: Retained<SegmentTarget>,
}

impl SegmentControl {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        labels: &[&str],
        selected_index: usize,
        on_change: impl FnMut(usize) + 'static,
    ) -> Self {
        let target = SegmentTarget::new(mtm, on_change);
        let ns_labels: Vec<Retained<NSString>> = labels
            .iter()
            .map(|label| NSString::from_str(label))
            .collect();
        let refs: Vec<&NSString> = ns_labels.iter().map(|s| &**s).collect();
        let array = NSArray::from_slice(&refs);
        let target_obj: &AnyObject = &target;
        // SAFETY: `target` outlives `control` inside `Self`.
        let control = unsafe {
            NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                &array,
                NSSegmentSwitchTracking::SelectOne,
                Some(target_obj),
                Some(SegmentTarget::selector()),
                mtm,
            )
        };
        control.setFrame(frame);
        control.setSegmentStyle(NSSegmentStyle::Rounded);
        if selected_index < labels.len() {
            control.setSelectedSegment(selected_index as isize);
        }
        Self {
            control,
            _target: target,
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.control
    }

    pub fn set_selected(&self, index: usize) {
        self.control.setSelectedSegment(index as isize);
    }
}

/// Native `NSSearchField` forwarding edits cleanly to Rust closures.
pub struct SearchField {
    field: Retained<NSSearchField>,
    _target: Retained<SearchTarget>,
}

impl SearchField {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        placeholder: &str,
        on_change: impl FnMut(String) + 'static,
    ) -> Self {
        let field = NSSearchField::initWithFrame(NSSearchField::alloc(mtm), frame);
        field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
        let target = SearchTarget::new(mtm, on_change);
        let target_obj: &AnyObject = &target;
        // SAFETY: `target` outlives `field` inside `Self`.
        unsafe {
            field.setTarget(Some(target_obj));
            field.setAction(Some(SearchTarget::selector()));
        }
        Self {
            field,
            _target: target,
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.field
    }

    pub fn set_text(&self, text: &str) {
        self.field.setStringValue(&NSString::from_str(text));
    }
}

/// Dismissible semantic error or notification banner.
pub struct ErrorBanner {
    container: Retained<NSView>,
    label: Retained<NSTextField>,
    dismiss: ActionButton,
}

impl ErrorBanner {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        on_dismiss: impl FnMut() + 'static,
    ) -> Self {
        let container = NSView::initWithFrame(NSView::alloc(mtm), frame);
        container.setWantsLayer(true);
        if let Some(layer) = container.layer() {
            layer.setCornerRadius(10.0);
            layer.setBorderWidth(1.0);
            layer.setBackgroundColor(Some(&theme.destructive_bg.CGColor()));
            layer.setBorderColor(Some(&theme.destructive.CGColor()));
        }
        let label_font = UiTheme::medium_font(12.5);
        let label = make_label(mtm, "", &label_font, &theme.destructive);
        label.setFrame(NSRect::new(
            NSPoint::new(12.0, 9.0),
            NSSize::new((frame.size.width - 96.0).max(80.0), 20.0),
        ));
        label.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        container.addSubview(&label);

        let dismiss = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new((frame.size.width - 76.0).max(80.0), 5.0),
                NSSize::new(66.0, 26.0),
            ),
            "Dismiss",
            ButtonStyle::Ghost,
            theme,
            on_dismiss,
        );
        dismiss
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        container.addSubview(dismiss.view());
        container.setHidden(true);

        Self {
            container,
            label,
            dismiss,
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.container
    }

    pub fn set_message(&self, message: Option<&str>, theme: &UiTheme) {
        match message {
            Some(text) if !text.trim().is_empty() => {
                self.label.setStringValue(&NSString::from_str(text));
                self.label.setTextColor(Some(&theme.destructive));
                if let Some(layer) = self.container.layer() {
                    layer.setBackgroundColor(Some(&theme.destructive_bg.CGColor()));
                    layer.setBorderColor(Some(&theme.destructive.CGColor()));
                }
                self.dismiss.set_enabled(true);
                self.container.setHidden(false);
            }
            _ => self.container.setHidden(true),
        }
    }
}
