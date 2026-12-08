//! Native AppKit labels, buttons, and pill badges.

use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBezelStyle, NSButton, NSColor, NSFont, NSTextAlignment,
    NSTextField, NSView,
};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};

use crate::target_action::ActionTarget;
use crate::theme::UiTheme;

/// Visual emphasis for an [`ActionButton`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Ghost,
    Destructive,
}

/// Creates a non-editable AppKit label.
#[must_use]
pub fn make_label(
    mtm: MainThreadMarker,
    text: &str,
    font: &NSFont,
    color: &NSColor,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
    label.setFont(Some(font));
    label.setTextColor(Some(color));
    label.setDrawsBackground(false);
    label.setBezeled(false);
    label.setEditable(false);
    label.setSelectable(false);
    label
}

/// Creates a monospace AppKit label for paths, SHAs, versions, and commands.
#[must_use]
pub fn make_mono_label(
    mtm: MainThreadMarker,
    text: &str,
    size: f64,
    color: &NSColor,
) -> Retained<NSTextField> {
    let font = UiTheme::mono_font(size);
    make_label(mtm, text, &font, color)
}

/// Retains a native `NSButton` together with its Objective-C action target.
pub struct ActionButton {
    button: Retained<NSButton>,
    _target: Retained<ActionTarget>,
}

impl ActionButton {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        title: &str,
        style: ButtonStyle,
        theme: &UiTheme,
        on_click: impl FnMut() + 'static,
    ) -> Self {
        let target = ActionTarget::new(mtm, on_click);
        let ns_title = NSString::from_str(title);
        let target_obj: &AnyObject = &target;
        // SAFETY: `target` outlives the button inside `Self` and implements `ActionTarget::selector`.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &ns_title,
                Some(target_obj),
                Some(ActionTarget::selector()),
                mtm,
            )
        };
        button.setFrame(frame);
        match style {
            ButtonStyle::Primary => {
                button.setBezelStyle(NSBezelStyle::Push);
                button.setBezelColor(Some(&theme.accent));
                button.setContentTintColor(Some(&theme.accent));
            }
            ButtonStyle::Secondary => {
                button.setBezelStyle(NSBezelStyle::Push);
                button.setContentTintColor(Some(&theme.text_primary));
            }
            ButtonStyle::Ghost => {
                button.setBezelStyle(NSBezelStyle::Toolbar);
                button.setBordered(false);
                button.setContentTintColor(Some(&theme.text_secondary));
            }
            ButtonStyle::Destructive => {
                button.setBezelStyle(NSBezelStyle::Push);
                button.setBezelColor(Some(&theme.destructive));
                button.setContentTintColor(Some(&theme.destructive));
            }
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

    pub fn set_title(&self, title: &str) {
        self.button.setTitle(&NSString::from_str(title));
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.button.setEnabled(enabled);
    }
}

/// Compact pill badge backed by a rounded `CALayer`.
pub struct BadgePill {
    container: Retained<NSView>,
    label: Retained<NSTextField>,
}

impl BadgePill {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        text: &str,
        bg: &NSColor,
        fg: &NSColor,
        border: &NSColor,
    ) -> Self {
        let container = NSView::initWithFrame(NSView::alloc(mtm), frame);
        container.setWantsLayer(true);
        if let Some(layer) = container.layer() {
            layer.setCornerRadius(frame.size.height / 2.0);
            layer.setBorderWidth(1.0);
            layer.setBackgroundColor(Some(&bg.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
        }

        let font = UiTheme::medium_font(11.0);
        let label = make_label(mtm, text, &font, fg);
        label.setAlignment(NSTextAlignment::Center);
        label.setFrame(NSRect::new(
            NSPoint::new(8.0, 3.0),
            NSSize::new(
                (frame.size.width - 16.0).max(12.0),
                (frame.size.height - 6.0).max(12.0),
            ),
        ));
        label.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        container.addSubview(&label);

        Self { container, label }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.container
    }

    pub fn update(&self, text: &str, bg: &NSColor, fg: &NSColor, border: &NSColor) {
        self.label.setStringValue(&NSString::from_str(text));
        self.label.setTextColor(Some(fg));
        if let Some(layer) = self.container.layer() {
            layer.setBackgroundColor(Some(&bg.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
        }
    }
}
