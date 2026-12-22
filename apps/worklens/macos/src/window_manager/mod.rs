//! Native Window Manager UI: Docked/Floating AuroraTerm drawer & Dock Inspector for Hidden/Frozen/Detached windows.

use std::sync::Arc;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{
    DesktopEvent, DesktopState, ManagedWindowKind, WindowCloseMode, WindowDockMode,
    WindowLifecycleState, WindowManagerEvent,
};
use worklens_ui_kit::aurora_metal::AuroraTerminalWidget;
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{
    ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label,
};
use worklens_ui_kit::theme::UiTheme;

/// Docked / floating bottom `AuroraTerminalWidget` drawer inside the main cockpit stage.
pub(crate) struct GitTerminalDrawer {
    container: CardView,
    title_lbl: Retained<NSTextField>,
    _buttons: Vec<ActionButton>,
    terminal: Option<AuroraTerminalWidget>,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    on_wakeup: Arc<dyn Fn() + Send + Sync>,
    last_key: String,
}

impl GitTerminalDrawer {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        stage_size: NSSize,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
        on_wakeup: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let h = 300.0;
        let container = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(12.0, (stage_size.height - h - 10.0).max(80.0)),
                NSSize::new((stage_size.width - 24.0).max(520.0), h),
            ),
            theme,
        );
        container.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        container.view().setHidden(true);

        let title_lbl = make_label(
            mtm,
            "AuroraTerm Drawer (120Hz Metal)",
            &UiTheme::heading_font(12.5),
            &theme.text_primary,
        );
        title_lbl.setFrame(NSRect::new(
            NSPoint::new(12.0, 8.0),
            NSSize::new(260.0, 18.0),
        ));
        container.view().addSubview(&title_lbl);

        type DrawerActionFn = fn(&MacosEventSender<DesktopEvent>);
        let w = (stage_size.width - 24.0).max(520.0);
        let specs: [(&str, DrawerActionFn); 4] = [
            ("Detach OS", |s| {
                s.dispatch(DesktopEvent::WindowManager(WindowManagerEvent::Spawn {
                    title: "AuroraTerm Detached".to_owned(),
                    kind: ManagedWindowKind::AuroraTerminal,
                    dock_mode: WindowDockMode::NativeDetached,
                    width: 920.0,
                    height: 580.0,
                }));
            }),
            ("Spawn Dock", |s| {
                s.dispatch(DesktopEvent::WindowManager(WindowManagerEvent::Spawn {
                    title: "Aurora Shell".to_owned(),
                    kind: ManagedWindowKind::AuroraTerminal,
                    dock_mode: WindowDockMode::Docked,
                    width: 820.0,
                    height: 360.0,
                }));
            }),
            ("DockMgr", |s| s.dispatch(DesktopEvent::ToggleDockDrawer)),
            ("Hide ⌘`", |s| {
                s.dispatch(DesktopEvent::ToggleTerminalDrawer)
            }),
        ];
        let mut bx = w - 380.0;
        let mut buttons = Vec::new();
        for (label, cb) in specs {
            let s = sender.clone();
            let btn = ActionButton::new(
                mtm,
                NSRect::new(NSPoint::new(bx.max(280.0), 4.0), NSSize::new(88.0, 24.0)),
                label,
                ButtonStyle::Secondary,
                theme,
                move || cb(&s),
            );
            btn.view()
                .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            container.view().addSubview(btn.view());
            buttons.push(btn);
            bx += 92.0;
        }

        Self {
            container,
            title_lbl,
            _buttons: buttons,
            terminal: None,
            mtm,
            sender,
            on_wakeup,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.container.view()
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme, stage_size: NSSize) {
        self.container.apply_theme(theme);
        self.title_lbl.setTextColor(Some(&theme.text_primary));
        let open = state.terminal_drawer_open;
        self.container.view().setHidden(!open);
        if !open {
            return;
        }

        let floating = state.window_manager.entries.values().any(|e| {
            matches!(e.state, WindowLifecycleState::Visible)
                && matches!(e.dock_mode, WindowDockMode::Floating)
        });

        let drawer_frame = if floating {
            NSRect::new(
                NSPoint::new(40.0, (stage_size.height - 340.0).max(56.0)),
                NSSize::new((stage_size.width - 80.0).max(500.0), 300.0),
            )
        } else {
            NSRect::new(
                NSPoint::new(12.0, (stage_size.height - 310.0).max(80.0)),
                NSSize::new((stage_size.width - 24.0).max(520.0), 300.0),
            )
        };
        self.container.view().setFrame(drawer_frame);

        if self.terminal.is_none() {
            let term_frame = NSRect::new(
                NSPoint::new(6.0, 32.0),
                NSSize::new(
                    drawer_frame.size.width - 12.0,
                    drawer_frame.size.height - 38.0,
                ),
            );
            let cwd = state
                .selected_worktree
                .clone()
                .or_else(|| state.repository.clone());
            let widget = AuroraTerminalWidget::new(
                self.mtm,
                term_frame,
                theme,
                cwd,
                state.current_branch.clone(),
                Arc::clone(&self.on_wakeup),
            );
            self.container.view().addSubview(widget.view());
            self.terminal = Some(widget);
        }

        let _ = &self.sender;
        if let Some(term) = &mut self.terminal {
            let cwd = state
                .selected_worktree
                .as_deref()
                .or(state.repository.as_deref());
            term.redraw_and_render(theme, state.current_branch.as_deref(), cwd);
        }
        self.last_key = format!("dark={};flt={floating}", theme.palette.is_dark);
    }
}

/// Overlay Inspector listing all Managed Windows (`Visible`, `Hidden` RAM, `Frozen` LiliaDB, `NativeDetached`).
pub(crate) struct WindowDockInspector {
    card: CardView,
    title: Retained<NSTextField>,
    _spawn_btn: ActionButton,
    _close_btn: ActionButton,
    scroll: ScrollContainer,
    row_buttons: Vec<ActionButton>,
    row_badges: Vec<BadgePill>,
    mtm: MainThreadMarker,
    sender: MacosEventSender<DesktopEvent>,
    last_key: String,
}

impl WindowDockInspector {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        stage_size: NSSize,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let w = 440.0;
        let h = (stage_size.height - 80.0).clamp(260.0, 520.0);
        let card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((stage_size.width - w - 16.0).max(16.0), 12.0),
                NSSize::new(w, h),
            ),
            theme,
        );
        card.view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        card.view().setHidden(true);

        let title = make_label(
            mtm,
            "Window Dock Manager",
            &UiTheme::heading_font(14.0),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(14.0, 12.0),
            NSSize::new(200.0, 20.0),
        ));
        card.view().addSubview(&title);

        let sp_s = sender.clone();
        let spawn_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(224.0, 8.0), NSSize::new(124.0, 26.0)),
            "+ Native Window",
            ButtonStyle::Primary,
            theme,
            move || {
                sp_s.dispatch(DesktopEvent::WindowManager(WindowManagerEvent::Spawn {
                    title: "AuroraTerm".to_owned(),
                    kind: ManagedWindowKind::AuroraTerminal,
                    dock_mode: WindowDockMode::NativeDetached,
                    width: 900.0,
                    height: 560.0,
                }));
            },
        );
        card.view().addSubview(spawn_btn.view());

        let cl_s = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(358.0, 8.0), NSSize::new(68.0, 26.0)),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || cl_s.dispatch(DesktopEvent::ToggleDockDrawer),
        );
        card.view().addSubview(close_btn.view());

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 44.0), NSSize::new(w - 24.0, h - 56.0)),
            300.0,
        );
        card.view().addSubview(scroll.scroll_view());

        Self {
            card,
            title,
            _spawn_btn: spawn_btn,
            _close_btn: close_btn,
            scroll,
            row_buttons: Vec::new(),
            row_badges: Vec::new(),
            mtm,
            sender,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.card.view()
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.card.apply_theme(theme);
        self.title.setTextColor(Some(&theme.text_primary));
        self.card.view().setHidden(!state.dock_drawer_open);
        if !state.dock_drawer_open {
            return;
        }

        let key = format!(
            "dark={};entries={:?}",
            theme.palette.is_dark,
            state
                .window_manager
                .entries
                .values()
                .map(|e| format!(
                    "{}:{:?}:{:?}:{}",
                    e.id, e.state, e.dock_mode, e.always_on_top
                ))
                .collect::<Vec<_>>()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.row_buttons.clear();
        self.row_badges.clear();

        let doc = self.scroll.document_view();
        let mut y = 4.0;
        if state.window_manager.entries.is_empty() {
            let empty = make_mono_label(
                self.mtm,
                "No managed windows yet. Click + Native Window or Terminal ⌘`.",
                11.0,
                &theme.text_muted,
            );
            empty.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(400.0, 18.0)));
            doc.addSubview(&empty);
            y += 28.0;
        }

        for entry in state.window_manager.entries.values() {
            let hdr = make_label(
                self.mtm,
                &format!("{} ({:?})", entry.title, entry.dock_mode),
                &UiTheme::medium_font(12.0),
                &theme.text_primary,
            );
            hdr.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(260.0, 18.0)));
            doc.addSubview(&hdr);

            let badge = BadgePill::new(
                self.mtm,
                NSRect::new(NSPoint::new(290.0, y), NSSize::new(112.0, 18.0)),
                &format!("{:?}", entry.state),
                &theme.accent_bg,
                &theme.accent,
                &theme.accent,
            );
            doc.addSubview(badge.view());
            self.row_badges.push(badge);
            y += 24.0;

            let actions: Vec<(&str, WindowManagerEvent)> = vec![
                ("Restore", WindowManagerEvent::Restore(entry.id.clone())),
                (
                    "Hide",
                    WindowManagerEvent::Close {
                        id: entry.id.clone(),
                        mode: WindowCloseMode::KeepActive,
                        snapshot: None,
                    },
                ),
                (
                    "Freeze",
                    WindowManagerEvent::Close {
                        id: entry.id.clone(),
                        mode: WindowCloseMode::FreezeToDisk,
                        snapshot: None,
                    },
                ),
                ("Dup", WindowManagerEvent::Duplicate(entry.id.clone())),
                (
                    if matches!(entry.dock_mode, WindowDockMode::NativeDetached) {
                        "Reattach"
                    } else {
                        "Detach"
                    },
                    WindowManagerEvent::SetDockMode {
                        id: entry.id.clone(),
                        mode: if matches!(entry.dock_mode, WindowDockMode::NativeDetached) {
                            WindowDockMode::Docked
                        } else {
                            WindowDockMode::NativeDetached
                        },
                    },
                ),
                (
                    if entry.always_on_top { "Pin✓" } else { "Pin" },
                    WindowManagerEvent::ToggleAlwaysOnTop(entry.id.clone()),
                ),
                (
                    "Kill",
                    WindowManagerEvent::Close {
                        id: entry.id.clone(),
                        mode: WindowCloseMode::Terminate,
                        snapshot: None,
                    },
                ),
            ];
            let mut bx = 4.0;
            for (title, ev) in actions {
                let s = self.sender.clone();
                let btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(bx, y), NSSize::new(56.0, 22.0)),
                    title,
                    ButtonStyle::Secondary,
                    theme,
                    move || s.dispatch(DesktopEvent::WindowManager(ev.clone())),
                );
                doc.addSubview(btn.view());
                self.row_buttons.push(btn);
                bx += 58.0;
            }
            y += 32.0;
        }
        self.scroll.set_document_height(y.max(240.0));
    }
}
