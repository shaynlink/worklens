//! Native macOS Shell coordinating Sidebar, Toolbar, Stage pages, Bottom Island, and Dialogs.

use std::sync::Arc;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSWindow};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{ActivePage, DesktopEvent, DesktopState};
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::ErrorBanner;

use crate::dialogs::DialogHost;
use crate::pages::architecture::ArchitectureView;
use crate::pages::cloud::CloudPageView;
use crate::pages::engines::EnginesPageView;
use crate::pages::git::GitStudioView;
use crate::pages::overview::OverviewView;
use crate::pages::processes::ProcessesPageView;
use crate::pages::settings::SettingsView;
use crate::pages::welcome::WelcomeView;
use crate::pages::workspaces::WorkspacesPageView;
use crate::sidebar::{BottomDockIsland, SIDEBAR_WIDTH, WorkspaceSidebar};
use crate::toolbar::{TOOLBAR_HEIGHT, WorkspaceToolbar};
use crate::window_manager::{GitTerminalDrawer, WindowDockInspector};

pub(crate) struct CockpitShell {
    mtm: MainThreadMarker,
    root: Retained<FlippedView>,
    sidebar: WorkspaceSidebar,
    toolbar: WorkspaceToolbar,
    error_banner: ErrorBanner,
    stage: Retained<FlippedView>,
    welcome_view: WelcomeView,
    overview_view: OverviewView,
    architecture_view: ArchitectureView,
    cloud_view: CloudPageView,
    git_view: GitStudioView,
    processes_view: ProcessesPageView,
    engines_view: EnginesPageView,
    workspaces_view: WorkspacesPageView,
    settings_view: SettingsView,
    terminal_drawer: GitTerminalDrawer,
    dock_inspector: WindowDockInspector,
    bottom_island: BottomDockIsland,
    dialogs: DialogHost,
}

impl CockpitShell {
    #[must_use]
    pub(crate) fn build(
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<DesktopEvent>,
        on_wakeup: Arc<dyn Fn() + Send + Sync>,
        initial_dark: bool,
    ) -> Self {
        let theme = UiTheme::from_palette(
            worklens_desktop_core::theme::ThemePalette::for_appearance(initial_dark),
        );
        let bounds = window.contentView().map_or_else(
            || NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1440.0, 960.0)),
            |v| v.bounds(),
        );

        let root = FlippedView::new(mtm, bounds);
        root.setWantsLayer(true);
        root.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        if let Some(layer) = root.layer() {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }

        let sidebar = WorkspaceSidebar::new(mtm, bounds.size.height, &theme, &sender);
        root.addSubview(sidebar.view());

        let toolbar_x = SIDEBAR_WIDTH + 20.0;
        let toolbar = WorkspaceToolbar::new(
            mtm,
            NSRect::new(
                NSPoint::new(toolbar_x, 12.0),
                NSSize::new(bounds.size.width - toolbar_x - 16.0, TOOLBAR_HEIGHT),
            ),
            &theme,
            &sender,
        );
        root.addSubview(toolbar.view());

        let stage_frame = NSRect::new(
            NSPoint::new(toolbar_x, 70.0),
            NSSize::new(
                bounds.size.width - toolbar_x - 16.0,
                bounds.size.height - 80.0,
            ),
        );
        let stage = FlippedView::new(mtm, stage_frame);
        stage.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );

        let dismiss_s = sender.clone();
        let error_banner = ErrorBanner::new(
            mtm,
            NSRect::new(
                NSPoint::new(12.0, 4.0),
                NSSize::new(stage_frame.size.width - 24.0, 36.0),
            ),
            &theme,
            move || dismiss_s.dispatch(DesktopEvent::DismissBanner),
        );
        error_banner
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        stage.addSubview(error_banner.view());

        let page_rect = NSRect::new(NSPoint::new(0.0, 0.0), stage_frame.size);
        let welcome_view = WelcomeView::new(mtm, page_rect, &theme, sender.clone());
        let overview_view = OverviewView::new(mtm, page_rect, &theme, sender.clone());
        let architecture_view = ArchitectureView::new(mtm, page_rect, &theme, sender.clone());
        let cloud_view = CloudPageView::new(mtm, page_rect, &theme, sender.clone());
        let git_view = GitStudioView::new(mtm, page_rect, &theme, sender.clone());
        let processes_view = ProcessesPageView::new(mtm, page_rect, &theme, sender.clone());
        let engines_view = EnginesPageView::new(mtm, page_rect, &theme, sender.clone());
        let workspaces_view = WorkspacesPageView::new(mtm, page_rect, &theme, sender.clone());
        let settings_view = SettingsView::new(mtm, page_rect, &theme, sender.clone());
        stage.addSubview(welcome_view.view());
        stage.addSubview(overview_view.view());
        stage.addSubview(architecture_view.view());
        stage.addSubview(cloud_view.view());
        stage.addSubview(git_view.view());
        stage.addSubview(processes_view.view());
        stage.addSubview(engines_view.view());
        stage.addSubview(workspaces_view.view());
        stage.addSubview(settings_view.view());

        let terminal_drawer =
            GitTerminalDrawer::new(mtm, stage_frame.size, &theme, sender.clone(), on_wakeup);
        stage.addSubview(terminal_drawer.view());

        let dock_inspector =
            WindowDockInspector::new(mtm, stage_frame.size, &theme, sender.clone());
        stage.addSubview(dock_inspector.view());
        root.addSubview(&stage);

        let bottom_island = BottomDockIsland::new(mtm, bounds.size, &theme, &sender);
        root.addSubview(bottom_island.view());

        let dialogs = DialogHost::new(mtm, bounds, &theme, sender);
        root.addSubview(dialogs.view());
        window.setContentView(Some(&root));

        Self {
            mtm,
            root,
            sidebar,
            toolbar,
            error_banner,
            stage,
            welcome_view,
            overview_view,
            architecture_view,
            cloud_view,
            git_view,
            processes_view,
            engines_view,
            workspaces_view,
            settings_view,
            terminal_drawer,
            dock_inspector,
            bottom_island,
            dialogs,
        }
    }

    pub(crate) fn render(&mut self, state: &DesktopState) {
        let theme = UiTheme::from_palette(state.palette());
        if let Some(layer) = self.root.layer() {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }

        let is_welcome = matches!(state.active_page, ActivePage::Welcome);
        let show_sidebar = !is_welcome && !state.sidebar_collapsed;

        let total_w = self.root.bounds().size.width;
        let total_h = self.root.bounds().size.height;
        let left_offset = if is_welcome {
            0.0
        } else if show_sidebar {
            SIDEBAR_WIDTH + 20.0
        } else {
            92.0
        };

        self.sidebar.render(state, &theme, show_sidebar);
        self.toolbar.set_frame(
            NSRect::new(
                NSPoint::new(left_offset, 12.0),
                NSSize::new((total_w - left_offset - 16.0).max(520.0), TOOLBAR_HEIGHT),
            ),
            is_welcome,
        );
        self.toolbar.render(state, &theme);
        self.bottom_island
            .render(state, !is_welcome && state.repository.is_some());

        let stage_x = if is_welcome {
            0.0
        } else if show_sidebar {
            SIDEBAR_WIDTH + 20.0
        } else {
            16.0
        };
        let stage_top = if is_welcome { 52.0 } else { 70.0 };
        self.stage.setFrame(NSRect::new(
            NSPoint::new(stage_x, stage_top),
            NSSize::new(
                (total_w - stage_x - if is_welcome { 0.0 } else { 16.0 }).max(520.0),
                (total_h - stage_top - 12.0).max(320.0),
            ),
        ));

        self.error_banner
            .set_message(state.banner_error.as_deref(), &theme);
        self.welcome_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Welcome));
        self.overview_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Overview));
        self.architecture_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Architecture));
        self.cloud_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Cloud));
        self.git_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Git));
        self.processes_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Processes));
        self.engines_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Engines));
        self.workspaces_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Workspaces));
        self.settings_view
            .view()
            .setHidden(!matches!(state.active_page, ActivePage::Settings));

        match state.active_page {
            ActivePage::Welcome => self.welcome_view.render(state, &theme),
            ActivePage::Overview => self.overview_view.render(state, &theme),
            ActivePage::Architecture => self.architecture_view.render(state, &theme),
            ActivePage::Cloud => self.cloud_view.render(state, &theme),
            ActivePage::Git => self.git_view.render(state, &theme),
            ActivePage::Processes => self.processes_view.render(state, &theme),
            ActivePage::Engines => self.engines_view.render(state, &theme),
            ActivePage::Workspaces => self.workspaces_view.render(state, &theme),
            ActivePage::Settings => self.settings_view.render(state, &theme),
        }
        self.terminal_drawer
            .render(state, &theme, self.stage.bounds().size);
        self.dock_inspector.render(state, &theme);
        self.dialogs.render(self.mtm, state, &theme);
    }
}
