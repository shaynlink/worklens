//! Modal overlay backdrop and active utility dialog coordinator (`⌘O`, `⌘K`, Folder Sizes).

pub mod folder_sizes;
pub mod project_switcher;
pub mod search_dialog;

use ferro_macos_runtime::MacosEventSender;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSColor, NSView};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::theme::UiTheme;

use folder_sizes::FolderSizesDialog;
use project_switcher::ProjectSwitcherDialog;
use search_dialog::SearchDialog;

/// Overlay layer hosting centered modal sheets inside the cockpit window.
pub(crate) struct DialogHost {
    backdrop: Retained<FlippedView>,
    switcher: ProjectSwitcherDialog,
    search: SearchDialog,
    folder_sizes: FolderSizesDialog,
}

impl DialogHost {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        bounds: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let backdrop = FlippedView::new(mtm, bounds);
        backdrop.setWantsLayer(true);
        backdrop.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        if let Some(layer) = backdrop.layer() {
            let dim = NSColor::colorWithSRGBRed_green_blue_alpha(0.0, 0.0, 0.0, 0.42);
            layer.setBackgroundColor(Some(&dim.CGColor()));
        }
        backdrop.setHidden(true);

        let sheet_w = 720.0_f64.min((bounds.size.width - 80.0).max(520.0));
        let sheet_h = 520.0_f64.min((bounds.size.height - 96.0).max(380.0));
        let sheet_rect = NSRect::new(
            NSPoint::new(
                (bounds.size.width - sheet_w) / 2.0,
                (bounds.size.height - sheet_h) / 2.0,
            ),
            NSSize::new(sheet_w, sheet_h),
        );

        let switcher = ProjectSwitcherDialog::new(mtm, sheet_rect, theme, sender.clone());
        let search = SearchDialog::new(mtm, sheet_rect, theme, sender.clone());
        let folder_sizes = FolderSizesDialog::new(mtm, sheet_rect, theme, sender);

        for sheet in [switcher.view(), search.view(), folder_sizes.view()] {
            sheet.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewMinXMargin
                    | NSAutoresizingMaskOptions::ViewMaxXMargin
                    | NSAutoresizingMaskOptions::ViewMinYMargin
                    | NSAutoresizingMaskOptions::ViewMaxYMargin,
            );
            sheet.setHidden(true);
            backdrop.addSubview(sheet);
        }

        let _touch = NSView::initWithFrame(NSView::alloc(mtm), NSRect::default());
        Self {
            backdrop,
            switcher,
            search,
            folder_sizes,
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.backdrop
    }

    pub(crate) fn render(&mut self, mtm: MainThreadMarker, state: &DesktopState, theme: &UiTheme) {
        let visible = !matches!(state.active_dialog, DialogKind::None);
        self.backdrop.setHidden(!visible);
        if !visible {
            return;
        }
        self.switcher
            .view()
            .setHidden(!matches!(state.active_dialog, DialogKind::ProjectSwitcher));
        self.search
            .view()
            .setHidden(!matches!(state.active_dialog, DialogKind::Search));
        self.folder_sizes
            .view()
            .setHidden(!matches!(state.active_dialog, DialogKind::FolderSizes));

        match state.active_dialog {
            DialogKind::ProjectSwitcher => self.switcher.render(state, theme),
            DialogKind::Search => self.search.render(state, theme),
            DialogKind::FolderSizes => self.folder_sizes.render(mtm, state, theme),
            DialogKind::MultiRepo | DialogKind::None => {}
        }
    }
}
