//! Native `MacosHost` implementation connecting Worklens desktop UI to `WorklensClient` and AppKit.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use ferro_macos_runtime::{
    AppearanceMode, MacosCapabilities, MacosEventSender, MacosHost, OpenPanelMode,
};
use ferro_sdk::{
    AppEventProxy, Lifecycle, MenuSection, WindowDescriptor, WindowId, WindowLifecycle, WindowStyle,
};
use objc2_app_kit::{NSAppearanceNameDarkAqua, NSApplication, NSAutoresizingMaskOptions, NSWindow};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_client_sdk::{FileWatcher, WorklensClient, confine_source_path};
use worklens_desktop_core::dag_layout::compute_dag_layout;
use worklens_desktop_core::theme::{ThemeMode, ThemePalette};
use worklens_desktop_core::{
    DesktopEffect, DesktopEvent, DesktopState, WindowCloseMode, WindowDockMode, WindowManagerEvent,
    WorklensApp,
};
use worklens_ui_kit::aurora_metal::AuroraTerminalWidget;
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label};
use worklens_ui_kit::theme::UiTheme;

use crate::shell::CockpitShell;

struct DetachedTerminalWindow {
    _root: objc2::rc::Retained<FlippedView>,
    _actions: Vec<ActionButton>,
    widget: AuroraTerminalWidget,
}

/// Native macOS host bridging Ferro events, background `service.sock` RPC, and `AppKit` windows.
pub struct WorklensHost {
    client: WorklensClient,
    watcher: Option<FileWatcher>,
    proxy: Option<AppEventProxy<DesktopEvent>>,
    main_mtm: Option<MainThreadMarker>,
    shell: Option<CockpitShell>,
    detached_terminals: HashMap<WindowId, DetachedTerminalWindow>,
}

impl WorklensHost {
    #[must_use]
    pub fn new(client: WorklensClient) -> Self {
        Self {
            client,
            watcher: None,
            proxy: None,
            main_mtm: None,
            shell: None,
            detached_terminals: HashMap::new(),
        }
    }

    pub(crate) fn detect_system_dark(mtm: MainThreadMarker) -> bool {
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: `NSAppearanceNameDarkAqua` is a valid AppKit constant.
        let dark_name = unsafe { NSAppearanceNameDarkAqua };
        let current = app.effectiveAppearance().name().to_string();
        current.contains(&dark_name.to_string()) || current.contains("Dark")
    }

    fn wakeup_fn(&self) -> Arc<dyn Fn() + Send + Sync> {
        if let Some(proxy) = self.proxy.clone() {
            Arc::new(move || {
                let _ = proxy.send(DesktopEvent::TerminalWakeup);
            })
        } else {
            Arc::new(|| {})
        }
    }
}

impl MacosHost<WorklensApp> for WorklensHost {
    fn main_window_descriptor(&self) -> WindowDescriptor {
        WindowDescriptor::new(WindowId::main(), "Worklens")
            .size(1440.0, 960.0)
            .min_size(1000.0, 700.0)
            .style(WindowStyle::Overlay {
                traffic_light_offset: Some((22.0, 28.0)),
            })
    }

    fn build(
        &mut self,
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<DesktopEvent>,
    ) {
        self.main_mtm = Some(mtm);
        let dark = Self::detect_system_dark(mtm);
        sender.dispatch(DesktopEvent::SystemAppearanceDetected(dark));
        self.shell = Some(CockpitShell::build(
            window,
            mtm,
            sender,
            self.wakeup_fn(),
            dark,
        ));
    }

    fn build_window(
        &mut self,
        id: &WindowId,
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<DesktopEvent>,
        proxy: AppEventProxy<DesktopEvent>,
    ) {
        self.proxy = Some(proxy);
        self.main_mtm = Some(mtm);
        let dark = Self::detect_system_dark(mtm);
        if id.is_main() {
            sender.dispatch(DesktopEvent::SystemAppearanceDetected(dark));
            self.shell = Some(CockpitShell::build(
                window,
                mtm,
                sender,
                self.wakeup_fn(),
                dark,
            ));
            return;
        }

        let theme = UiTheme::from_palette(ThemePalette::for_appearance(dark));
        let bounds = window.contentView().map_or_else(
            || NSRect::new(NSPoint::ZERO, NSSize::new(900.0, 560.0)),
            |v| v.bounds(),
        );
        let root = FlippedView::new(mtm, bounds);
        root.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        root.setWantsLayer(true);
        if let Some(layer) = root.layer() {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }

        let title = make_label(
            mtm,
            &format!("AuroraTerm · {}", id.as_str()),
            &UiTheme::heading_font(12.5),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(84.0, 10.0),
            NSSize::new(260.0, 18.0),
        ));
        root.addSubview(&title);

        let win_id_str = id.as_str().to_owned();
        let mut actions = Vec::new();
        let mut bx = (bounds.size.width - 280.0).max(360.0);
        for (lbl, make_ev) in [
            ("Reattach", {
                let wid = win_id_str.clone();
                Box::new(move || {
                    DesktopEvent::WindowManager(WindowManagerEvent::SetDockMode {
                        id: wid.clone(),
                        mode: WindowDockMode::Docked,
                    })
                }) as Box<dyn Fn() -> DesktopEvent>
            }),
            ("Pin", {
                let wid = win_id_str.clone();
                Box::new(move || {
                    DesktopEvent::WindowManager(WindowManagerEvent::ToggleAlwaysOnTop(wid.clone()))
                })
            }),
            ("Freeze", {
                let wid = win_id_str;
                Box::new(move || {
                    DesktopEvent::WindowManager(WindowManagerEvent::Close {
                        id: wid.clone(),
                        mode: WindowCloseMode::FreezeToDisk,
                        snapshot: None,
                    })
                })
            }),
        ] {
            let s = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(bx, 6.0), NSSize::new(82.0, 24.0)),
                lbl,
                ButtonStyle::Secondary,
                &theme,
                move || s.dispatch(make_ev()),
            );
            btn.view()
                .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            root.addSubview(btn.view());
            actions.push(btn);
            bx += 86.0;
        }

        let term_rect = NSRect::new(
            NSPoint::new(8.0, 36.0),
            NSSize::new(
                (bounds.size.width - 16.0).max(400.0),
                (bounds.size.height - 44.0).max(200.0),
            ),
        );
        let widget =
            AuroraTerminalWidget::new(mtm, term_rect, &theme, None, None, self.wakeup_fn());
        root.addSubview(widget.view());
        window.setContentView(Some(&root));
        widget.focus();

        self.detached_terminals.insert(
            id.clone(),
            DetachedTerminalWindow {
                _root: root,
                _actions: actions,
                widget,
            },
        );
    }

    fn render(&mut self, state: &DesktopState) {
        self.render_window(&WindowId::main(), state);
    }

    fn render_window(&mut self, id: &WindowId, state: &DesktopState) {
        if id.is_main() {
            if let Some(shell) = &mut self.shell {
                shell.render(state);
            }
            return;
        }
        if let Some(det) = self.detached_terminals.get_mut(id) {
            let theme = UiTheme::from_palette(state.palette());
            let cwd = state
                .selected_worktree
                .as_deref()
                .or(state.repository.as_deref());
            det.widget
                .redraw_and_render(&theme, state.current_branch.as_deref(), cwd);
        }
    }

    fn menu_sections(&self, state: &DesktopState) -> Vec<MenuSection<DesktopEvent>> {
        worklens_desktop_core::commands::menu_sections(state)
    }

    fn lifecycle_event(&mut self, lifecycle: Lifecycle) -> Option<DesktopEvent> {
        if matches!(lifecycle, Lifecycle::AppearanceChanged)
            && let Some(mtm) = self.main_mtm
        {
            return Some(DesktopEvent::SystemAppearanceDetected(
                Self::detect_system_dark(mtm),
            ));
        }
        Some(DesktopEvent::Lifecycle(lifecycle))
    }

    fn window_lifecycle_event(&mut self, event: WindowLifecycle) -> Option<DesktopEvent> {
        if let WindowLifecycle::Closed(ref id) = event
            && !id.is_main()
        {
            self.detached_terminals.remove(id);
        }
        Some(DesktopEvent::WindowLifecycle(event))
    }

    fn handle_effect(
        &mut self,
        effect: DesktopEffect,
        capabilities: MacosCapabilities<DesktopEvent>,
    ) {
        match effect {
            DesktopEffect::QueryBackend {
                request_id,
                operation,
                repository,
                params,
            } => {
                let Some(proxy) = self.proxy.clone() else {
                    return;
                };
                let client = self.client.clone();
                self.client.spawn(async move {
                    let result = client
                        .request(operation.clone(), repository.as_deref(), params)
                        .await
                        .map_err(|error| error.to_string());
                    let _ = proxy.send(DesktopEvent::BackendCompleted {
                        request_id,
                        operation,
                        result,
                    });
                });
            }
            DesktopEffect::ComputeDagLayout {
                revision,
                nodes,
                edges,
            } => {
                let Some(proxy) = self.proxy.clone() else {
                    return;
                };
                let handle = self
                    .client
                    .spawn_blocking(move || compute_dag_layout(&nodes, &edges));
                self.client.spawn(async move {
                    let layout = handle.await.unwrap_or_default();
                    let _ = proxy.send(DesktopEvent::DagLayoutReady { revision, layout });
                });
            }
            DesktopEffect::PickWorkspaceFolder => {
                capabilities.open(OpenPanelMode::Folder, |result| match result {
                    ferro_macos_runtime::FileDialogResult::Cancelled => {
                        DesktopEvent::FolderPicked(None)
                    }
                    ferro_macos_runtime::FileDialogResult::Selected(paths) => {
                        let first = paths
                            .into_iter()
                            .next()
                            .map(|path| path.to_string_lossy().into_owned());
                        DesktopEvent::FolderPicked(first)
                    }
                });
            }
            DesktopEffect::WatchRepository(root_path) => {
                let Some(proxy) = self.proxy.clone() else {
                    return;
                };
                match self
                    .client
                    .watch_repository(Path::new(&root_path), move |events| {
                        let _ = proxy.send(DesktopEvent::FilesChanged(events));
                    }) {
                    Ok(watcher) => self.watcher = Some(watcher),
                    Err(error) => eprintln!("file watcher unavailable: {error}"),
                }
            }
            DesktopEffect::UnwatchRepository => self.watcher = None,
            DesktopEffect::OpenExternalUrl(url) => {
                if let Err(error) = capabilities.open_url(&url) {
                    eprintln!("failed to open url {url}: {error}");
                }
            }
            DesktopEffect::OpenSource {
                repository,
                path,
                in_editor,
            } => match confine_source_path(Path::new(&repository), &path) {
                Ok(target) => {
                    if let Err(error) = capabilities.open_path(&target, in_editor) {
                        eprintln!("failed to open {}: {error}", target.display());
                    }
                }
                Err(error) => eprintln!("blocked path {path}: {error}"),
            },
            DesktopEffect::CopyClipboard(text) => {
                if let Err(error) = capabilities.clipboard_write(&text) {
                    eprintln!("clipboard write failed: {error}");
                }
            }
            DesktopEffect::SetAppearance(mode) => {
                capabilities.set_appearance(match mode {
                    ThemeMode::System => AppearanceMode::System,
                    ThemeMode::Light => AppearanceMode::Light,
                    ThemeMode::Dark => AppearanceMode::Dark,
                });
            }
            DesktopEffect::OpenWindow(descriptor) => {
                if let Err(error) = capabilities.open_window(&descriptor) {
                    eprintln!("failed to open window {}: {error}", descriptor.id);
                }
            }
            DesktopEffect::CloseWindow(id) => {
                self.detached_terminals.remove(&id);
                capabilities.close_window(&id);
            }
            DesktopEffect::FocusWindow(id) => capabilities.focus_window(&id),
            DesktopEffect::SetWindowAlwaysOnTop { id, always_on_top } => {
                capabilities.set_window_always_on_top(&id, always_on_top);
            }
        }
    }
}
