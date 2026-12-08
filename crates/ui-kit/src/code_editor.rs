//! Native AppKit `NSTextView` source editor with `NSRulerView` line-number gutter and UTF-16 syntax highlighting.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSBezierPath, NSFontAttributeName, NSForegroundColorAttributeName,
    NSRulerOrientation, NSRulerView, NSScrollView, NSStringDrawing, NSTextDelegate, NSTextView,
    NSTextViewDelegate, NSView,
};
use objc2_foundation::{
    MainThreadMarker, NSDictionary, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRange,
    NSRect, NSSize, NSString,
};
use worklens_desktop_core::syntax::{SyntaxLanguage, TokenKind, detect_language, tokenize_utf16};
use worklens_desktop_core::theme::ThemePalette;

use crate::theme::UiTheme;

const GUTTER_WIDTH: f64 = 48.0;

#[derive(Clone)]
struct GutterState {
    palette: ThemePalette,
    line_count: usize,
    line_height: f64,
    top_inset: f64,
}

pub struct LineRulerIvars {
    state: RefCell<GutterState>,
}

define_class!(
    #[unsafe(super = NSRulerView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = LineRulerIvars]
    pub struct LineNumberRulerView;

    unsafe impl NSObjectProtocol for LineNumberRulerView {}

    impl LineNumberRulerView {
        #[unsafe(method(drawHashMarksAndLabelsInRect:))]
        fn draw_hash_marks_and_labels(&self, _rect: NSRect) {
            let st = self.ivars().state.borrow();
            let ui = UiTheme::from_palette(st.palette);
            let bounds = self.bounds();

            ui.surface_subtle.setFill();
            NSBezierPath::fillRect(bounds);

            ui.border_subtle.setStroke();
            let sep = NSBezierPath::bezierPath();
            sep.setLineWidth(1.0);
            sep.moveToPoint(NSPoint::new(bounds.size.width - 0.5, 0.0));
            sep.lineToPoint(NSPoint::new(bounds.size.width - 0.5, bounds.size.height));
            sep.stroke();

            let visible = self
                .scrollView()
                .map_or(NSRect::ZERO, |sv| sv.documentVisibleRect());
            let line_h = st.line_height.max(14.0);
            let first_line = ((visible.origin.y - st.top_inset) / line_h).floor().max(0.0) as usize;
            let last_line = (((visible.origin.y + bounds.size.height) / line_h).ceil().max(1.0)
                as usize)
                .min(st.line_count);

            let font = UiTheme::mono_font(11.0);
            // SAFETY: Cocoa font & color dictionary keys match `NSDictionary` value types.
            let attrs = unsafe {
                NSDictionary::from_slices(
                    &[NSFontAttributeName, NSForegroundColorAttributeName],
                    &[&*font as &objc2::runtime::AnyObject, &*ui.text_muted],
                )
            };

            for idx in first_line..last_line {
                let y = st.top_inset + (idx as f64) * line_h - visible.origin.y;
                if y + line_h < 0.0 || y > bounds.size.height {
                    continue;
                }
                let num = NSString::from_str(&format!("{:>4}", idx + 1));
                let draw_rect = NSRect::new(
                    NSPoint::new(4.0, y + 1.0),
                    NSSize::new(bounds.size.width - 10.0, line_h),
                );
                // SAFETY: `attrs` only holds validated AppKit string attributes.
                unsafe { num.drawInRect_withAttributes(draw_rect, Some(&attrs)) };
            }
        }
    }
);

impl LineNumberRulerView {
    fn new(mtm: MainThreadMarker, scroll: &NSScrollView, theme: &UiTheme) -> Retained<Self> {
        let state = GutterState {
            palette: theme.palette,
            line_count: 1,
            line_height: 16.0,
            top_inset: 6.0,
        };
        let this = Self::alloc(mtm).set_ivars(LineRulerIvars {
            state: RefCell::new(state),
        });
        // SAFETY: `initWithScrollView:orientation:` is `NSRulerView`'s designated initializer on main thread.
        let ruler: Retained<Self> = unsafe {
            msg_send![super(this), initWithScrollView: Some(scroll), orientation: NSRulerOrientation::VerticalRuler]
        };
        ruler.setRuleThickness(GUTTER_WIDTH);
        ruler
    }
}

pub struct EditorDelegateIvars {
    on_change: RefCell<Box<dyn FnMut()>>,
    suppress: Rc<Cell<bool>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = EditorDelegateIvars]
    pub struct EditorTextDelegate;

    unsafe impl NSObjectProtocol for EditorTextDelegate {}

    unsafe impl NSTextDelegate for EditorTextDelegate {
        #[unsafe(method(textDidChange:))]
        fn text_did_change(&self, _notification: &NSNotification) {
            if !self.ivars().suppress.get() {
                (self.ivars().on_change.borrow_mut())();
            }
        }
    }

    unsafe impl NSTextViewDelegate for EditorTextDelegate {}
);

impl EditorTextDelegate {
    fn new(
        mtm: MainThreadMarker,
        suppress: Rc<Cell<bool>>,
        on_change: impl FnMut() + 'static,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(EditorDelegateIvars {
            on_change: RefCell::new(Box::new(on_change)),
            suppress,
        });
        // SAFETY: `NSObject::init` on allocated delegate instance.
        unsafe { msg_send![super(this), init] }
    }
}

/// Native `NSScrollView` + `NSTextView` + line-number `NSRulerView` source code editor.
pub struct CodeEditorView {
    scroll: Retained<NSScrollView>,
    text_view: Retained<NSTextView>,
    ruler: Retained<LineNumberRulerView>,
    _delegate: Retained<EditorTextDelegate>,
    suppress: Rc<Cell<bool>>,
    last_path: Rc<RefCell<String>>,
    last_palette: Rc<RefCell<ThemePalette>>,
    last_dark: Cell<bool>,
}

impl CodeEditorView {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        on_edit: impl FnMut(String) + 'static,
    ) -> Self {
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(true);
        scroll.setDrawsBackground(true);
        scroll.setBackgroundColor(&theme.surface_default);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let content = scroll.contentSize();
        let text_view =
            NSTextView::initWithFrame(NSTextView::alloc(mtm), NSRect::new(NSPoint::ZERO, content));
        text_view.setEditable(true);
        text_view.setSelectable(true);
        text_view.setRichText(false);
        text_view.setUsesFontPanel(false);
        text_view.setAllowsUndo(true);
        text_view.setAutomaticQuoteSubstitutionEnabled(false);
        text_view.setAutomaticDashSubstitutionEnabled(false);
        text_view.setDrawsBackground(true);
        text_view.setBackgroundColor(&theme.surface_default);
        text_view.setTextColor(Some(&theme.text_primary));
        let mono = UiTheme::mono_font(12.0);
        text_view.setFont(Some(&mono));
        text_view.setTextContainerInset(NSSize::new(6.0, 6.0));
        text_view.setMinSize(NSSize::new(0.0, content.height));
        text_view.setMaxSize(NSSize::new(f64::MAX, f64::MAX));
        text_view.setVerticallyResizable(true);
        text_view.setHorizontallyResizable(true);
        text_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        // SAFETY: Main thread UI setup configuring infinite-width non-wrapping container.
        unsafe {
            if let Some(tc) = text_view.textContainer() {
                tc.setWidthTracksTextView(false);
                tc.setContainerSize(NSSize::new(f64::MAX, f64::MAX));
            }
        }

        scroll.setDocumentView(Some(&text_view));

        let ruler = LineNumberRulerView::new(mtm, &scroll, theme);
        ruler.setClientView(Some(&text_view));
        if let Some(lm) = unsafe { text_view.layoutManager() } {
            ruler.ivars().state.borrow_mut().line_height = lm.defaultLineHeightForFont(&mono);
        }
        scroll.setVerticalRulerView(Some(&ruler));
        scroll.setHasVerticalRuler(true);
        scroll.setRulersVisible(true);

        let suppress = Rc::new(Cell::new(false));
        let tv_ref = text_view.clone();
        let ruler_ref = ruler.clone();
        let last_path = Rc::new(RefCell::new(String::new()));
        let last_palette = Rc::new(RefCell::new(theme.palette));
        let mut edit_cb = on_edit;

        let p_for_cb = Rc::clone(&last_path);
        let pal_for_cb = Rc::clone(&last_palette);
        let delegate = EditorTextDelegate::new(mtm, Rc::clone(&suppress), move || {
            let content_str = tv_ref.string().to_string();
            let lines = content_str.bytes().filter(|&b| b == b'\n').count() + 1;
            {
                let mut st = ruler_ref.ivars().state.borrow_mut();
                st.line_count = lines;
                st.palette = *pal_for_cb.borrow();
            }
            ruler_ref.setNeedsDisplay(true);
            let ui = UiTheme::from_palette(*pal_for_cb.borrow());
            apply_highlighting(&tv_ref, &content_str, &p_for_cb.borrow(), &ui);
            edit_cb(content_str);
        });
        let proto: &ProtocolObject<dyn NSTextViewDelegate> = ProtocolObject::from_ref(&*delegate);
        text_view.setDelegate(Some(proto));

        Self {
            scroll,
            text_view,
            ruler,
            _delegate: delegate,
            suppress,
            last_path,
            last_palette,
            last_dark: Cell::new(theme.palette.is_dark),
        }
    }

    #[must_use]
    pub fn view(&self) -> &NSView {
        &self.scroll
    }

    pub fn set_document(&self, path: &str, text: &str, theme: &UiTheme) {
        self.scroll.setBackgroundColor(&theme.surface_default);
        self.text_view.setBackgroundColor(&theme.surface_default);

        let same_path = *self.last_path.borrow() == path;
        let same_dark = self.last_dark.get() == theme.palette.is_dark;
        let current = self.text_view.string().to_string();

        if current != text || !same_path {
            self.suppress.set(true);
            self.text_view.setString(&NSString::from_str(text));
            self.suppress.set(false);
        }

        if !same_path || !same_dark || current != text {
            *self.last_path.borrow_mut() = path.to_owned();
            *self.last_palette.borrow_mut() = theme.palette;
            self.last_dark.set(theme.palette.is_dark);
            let lines = text.bytes().filter(|&b| b == b'\n').count() + 1;
            {
                let mut st = self.ruler.ivars().state.borrow_mut();
                st.palette = theme.palette;
                st.line_count = lines;
                st.top_inset = self.text_view.textContainerInset().height;
            }
            self.ruler.setNeedsDisplay(true);
            apply_highlighting(&self.text_view, text, path, theme);
        }
    }

    #[must_use]
    pub fn current_text(&self) -> String {
        self.text_view.string().to_string()
    }
}

fn apply_highlighting(text_view: &NSTextView, text: &str, path: &str, theme: &UiTheme) {
    let utf16_len = text.encode_utf16().count();
    text_view.setTextColor_range(Some(&theme.text_primary), NSRange::new(0, utf16_len));
    let lang = detect_language(path);
    if matches!(lang, SyntaxLanguage::Plain) {
        return;
    }
    for span in tokenize_utf16(text, lang) {
        if span.utf16_start + span.utf16_len > utf16_len {
            continue;
        }
        let color = match span.kind {
            TokenKind::Keyword => &theme.accent,
            TokenKind::String => &theme.success,
            TokenKind::Comment => &theme.text_muted,
            TokenKind::Number => &theme.warning,
            TokenKind::Type | TokenKind::Function => &theme.accent,
            TokenKind::Plain => &theme.text_primary,
        };
        text_view.setTextColor_range(Some(color), NSRange::new(span.utf16_start, span.utf16_len));
    }
}
