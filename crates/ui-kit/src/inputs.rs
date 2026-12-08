//! Native AppKit input controls: editable text input, dropdown (`NSPopUpButton`), and dividers.

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSPopUpButton, NSTextField, NSTextFieldBezelStyle, NSView,
};
use objc2_foundation::{MainThreadMarker, NSRect, NSString};

use crate::target_action::{PopUpTarget, TextSubmitTarget};
use crate::theme::UiTheme;

/// Editable `NSTextField` dispatching Enter/commit actions via Rust closures.
pub struct TextInput {
    field: Retained<NSTextField>,
    _target: Retained<TextSubmitTarget>,
}

impl TextInput {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        placeholder: &str,
        on_submit: impl FnMut(String) + 'static,
    ) -> Self {
        let field = NSTextField::textFieldWithString(&NSString::from_str(""), mtm);
        field.setFrame(frame);
        field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
        field.setEditable(true);
        field.setBezeled(true);
        field.setBezelStyle(NSTextFieldBezelStyle::RoundedBezel);
        field.setFont(Some(&UiTheme::body_font(12.5)));

        let target = TextSubmitTarget::new(mtm, on_submit);
        let target_obj: &AnyObject = &target;
        // SAFETY: `target` outlives `field` inside `Self`.
        unsafe {
            field.setTarget(Some(target_obj));
            field.setAction(Some(TextSubmitTarget::selector()));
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

    #[must_use]
    pub fn text_field(&self) -> &Retained<NSTextField> {
        &self.field
    }

    #[must_use]
    pub fn value(&self) -> String {
        self.field.stringValue().to_string()
    }

    pub fn set_value(&self, text: &str) {
        let current = self.field.stringValue().to_string();
        if current != text {
            self.field.setStringValue(&NSString::from_str(text));
        }
    }
}

/// Native macOS `NSPopUpButton` dropdown retaining its Rust selection callback.
pub struct DropdownButton {
    button: Retained<NSPopUpButton>,
    _target: Retained<PopUpTarget>,
}

impl DropdownButton {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        items: &[String],
        selected_index: usize,
        on_select: impl FnMut(usize) + 'static,
    ) -> Self {
        let button =
            NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), frame, false);
        for item in items {
            button.addItemWithTitle(&NSString::from_str(item));
        }
        if selected_index < items.len() {
            button.selectItemAtIndex(selected_index as isize);
        }

        let target = PopUpTarget::new(mtm, on_select);
        let target_obj: &AnyObject = &target;
        // SAFETY: `target` outlives `button` inside `Self`.
        unsafe {
            button.setTarget(Some(target_obj));
            button.setAction(Some(PopUpTarget::selector()));
        }

        Self {
            button,
            _target: target,
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.button
    }

    pub fn set_items(&self, items: &[String], selected_index: usize) {
        self.button.removeAllItems();
        for item in items {
            self.button.addItemWithTitle(&NSString::from_str(item));
        }
        if selected_index < items.len() {
            self.button.selectItemAtIndex(selected_index as isize);
        }
    }
}

/// 1pt hairline border divider themed from `UiTheme`.
pub struct SeparatorLine {
    view: Retained<NSView>,
}

impl SeparatorLine {
    #[must_use]
    pub fn horizontal(mtm: MainThreadMarker, frame: NSRect, theme: &UiTheme) -> Self {
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        view.setWantsLayer(true);
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let sep = Self { view };
        sep.apply_theme(theme);
        sep
    }

    pub fn apply_theme(&self, theme: &UiTheme) {
        if let Some(layer) = self.view.layer() {
            layer.setBackgroundColor(Some(&theme.border_subtle.CGColor()));
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.view
    }
}
