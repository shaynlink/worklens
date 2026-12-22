//! Reusable 120Hz Metal `AuroraTerminalWidget` unifying `CAMetalLayer`, `BridgeDaemon` PTY, `aurora-mux`, and overlays.

pub mod atlas;
pub mod input;
pub mod metal_view;
pub mod overlays;
pub mod pipeline;
pub mod pty_driver;
pub mod toolbelt;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use aurora_mux::{LayoutCalculator, LayoutType, Pane, Rect, Tab};
use objc2::DefinedClass;
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use serde_json::{Value, json};

use crate::aurora_metal::input::TerminalShortcutAction;
use crate::aurora_metal::metal_view::AuroraMetalNsView;
use crate::aurora_metal::overlays::{
    AuroraChromeViews, AuroraOverlayKind, OverlayCmdSink, OverlayCommand,
};
use crate::aurora_metal::pty_driver::{PtyDriver, SharedPtyDriver};
use crate::aurora_metal::toolbelt::ToolbeltSection;
use crate::containers::FlippedView;
use crate::theme::UiTheme;

/// Complete native AuroraTerm view with Metal 120Hz canvas, multi-tab/multi-pane `aurora-mux`, and overlays.
pub struct AuroraTerminalWidget {
    container: Retained<FlippedView>,
    metal_view: Retained<AuroraMetalNsView>,
    chrome: AuroraChromeViews,
    tabs: Vec<Tab>,
    active_tab: usize,
    panes_pty: Vec<(String, SharedPtyDriver)>,
    on_wakeup: Arc<dyn Fn() + Send + Sync>,
    overlay: AuroraOverlayKind,
    toolbelt_open: bool,
    toolbelt_tab: ToolbeltSection,
    crt_mode: bool,
    search_query: String,
    replay_index: usize,
    cwd: Option<String>,
    branch: Option<String>,
    pending_cmds: Rc<RefCell<Vec<OverlayCommand>>>,
    last_palette_dark: bool,
}

impl AuroraTerminalWidget {
    #[must_use]
    pub fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        cwd: Option<String>,
        branch: Option<String>,
        on_wakeup: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let container = FlippedView::new(mtm, frame);
        container.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        let pending_cmds: Rc<RefCell<Vec<OverlayCommand>>> = Rc::new(RefCell::new(Vec::new()));
        let pq_sc = Rc::clone(&pending_cmds);
        let wakeup_sc = Arc::clone(&on_wakeup);

        let metal_view = AuroraMetalNsView::new(
            mtm,
            NSRect::new(
                NSPoint::new(0.0, 40.0),
                NSSize::new(frame.size.width, (frame.size.height - 40.0).max(120.0)),
            ),
            theme.palette,
            move |action| {
                let cmd = match action {
                    TerminalShortcutAction::TogglePalette => {
                        OverlayCommand::ToggleOverlay(AuroraOverlayKind::Palette)
                    }
                    TerminalShortcutAction::ToggleQuickSelect => {
                        OverlayCommand::ToggleOverlay(AuroraOverlayKind::QuickSelect)
                    }
                    TerminalShortcutAction::ToggleSearch => {
                        OverlayCommand::ToggleOverlay(AuroraOverlayKind::Search)
                    }
                    TerminalShortcutAction::ToggleReplay => {
                        OverlayCommand::ToggleOverlay(AuroraOverlayKind::Replay)
                    }
                    TerminalShortcutAction::ToggleHelp => {
                        OverlayCommand::ToggleOverlay(AuroraOverlayKind::Help)
                    }
                    TerminalShortcutAction::ToggleToolbelt => OverlayCommand::ToggleToolbelt,
                    TerminalShortcutAction::SplitRight => OverlayCommand::SplitRight,
                    TerminalShortcutAction::SplitDown => OverlayCommand::SplitDown,
                    TerminalShortcutAction::ToggleZoom => OverlayCommand::ToggleZoom,
                    TerminalShortcutAction::SetLayoutSplits => {
                        OverlayCommand::SetLayout(LayoutType::Splits)
                    }
                    TerminalShortcutAction::SetLayoutFat => {
                        OverlayCommand::SetLayout(LayoutType::Fat)
                    }
                    TerminalShortcutAction::SetLayoutTall => {
                        OverlayCommand::SetLayout(LayoutType::Tall)
                    }
                    TerminalShortcutAction::SetLayoutGrid => {
                        OverlayCommand::SetLayout(LayoutType::Grid)
                    }
                    TerminalShortcutAction::NewTab => OverlayCommand::NewTab,
                    TerminalShortcutAction::CloseCurrent => OverlayCommand::CloseActive,
                    TerminalShortcutAction::ClearBuffer => OverlayCommand::ClearBuffer,
                    TerminalShortcutAction::CopySelection
                    | TerminalShortcutAction::PasteClipboard => {
                        return;
                    }
                };
                pq_sc.borrow_mut().push(cmd);
                wakeup_sc();
            },
        );
        metal_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        container.addSubview(&metal_view);

        let pq_chr = Rc::clone(&pending_cmds);
        let wakeup_chr = Arc::clone(&on_wakeup);
        let chrome_cb: OverlayCmdSink = Rc::new(RefCell::new(Box::new(move |cmd| {
            pq_chr.borrow_mut().push(cmd);
            wakeup_chr();
        })));
        let chrome = AuroraChromeViews::new(mtm, frame.size, theme, chrome_cb);
        container.addSubview(chrome.header_card.view());
        container.addSubview(chrome.overlay_card.view());
        container.addSubview(chrome.toolbelt.card.view());

        let mut widget = Self {
            container,
            metal_view,
            chrome,
            tabs: Vec::new(),
            active_tab: 0,
            panes_pty: Vec::new(),
            on_wakeup,
            overlay: AuroraOverlayKind::None,
            toolbelt_open: false,
            toolbelt_tab: ToolbeltSection::History,
            crt_mode: false,
            search_query: String::new(),
            replay_index: 0,
            cwd,
            branch,
            pending_cmds,
            last_palette_dark: theme.palette.is_dark,
        };
        widget.add_tab("Shell".to_owned());
        widget
    }

    #[must_use]
    pub fn view(&self) -> &FlippedView {
        &self.container
    }

    pub fn focus(&self) {
        if let Some(win) = self.metal_view.window() {
            win.makeFirstResponder(Some(&self.metal_view));
        }
    }

    pub fn copy_visible_to_clipboard(&self) {
        if let Some(drv) = self.active_driver()
            && let Ok(guard) = drv.lock()
            && let Some(lines) = guard.visit_grid(|g, _| g.visible_text_lines())
        {
            let (safe, _) = PtyDriver::sanitize_copy(&lines.join("\n"));
            write_clipboard(&safe);
        }
    }

    pub fn redraw_and_render(&mut self, theme: &UiTheme, branch: Option<&str>, cwd: Option<&str>) {
        if let Some(b) = branch {
            self.branch = Some(b.to_owned());
        }
        if let Some(c) = cwd {
            self.cwd = Some(c.to_owned());
        }
        let queued: Vec<OverlayCommand> = self.pending_cmds.borrow_mut().drain(..).collect();
        for cmd in queued {
            self.apply_command(cmd);
        }
        if self.last_palette_dark != theme.palette.is_dark {
            self.last_palette_dark = theme.palette.is_dark;
            *self.metal_view.ivars().palette.borrow_mut() = theme.palette;
        }
        if let Some(drv) = self.active_driver()
            && let Ok(mut guard) = drv.lock()
        {
            guard.capture_replay_and_triggers();
        }
        self.chrome.render(
            &self.tabs,
            self.active_tab,
            self.overlay,
            self.toolbelt_open,
            self.toolbelt_tab,
            self.crt_mode,
            &self.search_query,
            self.replay_index,
            self.branch.as_deref(),
            self.active_driver().as_ref(),
            theme,
        );
        self.metal_view.paint_metal();
    }

    #[must_use]
    pub fn snapshot_json(&self) -> Value {
        json!({
            "cwd": self.cwd,
            "branch": self.branch,
            "tabs": self.tabs.iter().map(|t| t.title.clone()).collect::<Vec<_>>(),
            "crt_mode": self.crt_mode,
        })
    }

    pub fn restore_snapshot_json(&mut self, val: &Value) {
        if let Some(c) = val.get("cwd").and_then(Value::as_str) {
            self.cwd = Some(c.to_owned());
        }
        if let Some(crt) = val.get("crt_mode").and_then(Value::as_bool) {
            self.crt_mode = crt;
            *self.metal_view.ivars().crt_mode.borrow_mut() = crt;
        }
    }

    fn active_driver(&self) -> Option<SharedPtyDriver> {
        let tab = self.tabs.get(self.active_tab)?;
        let active_id = &tab.panes.get(tab.active_pane_index)?.id;
        self.panes_pty
            .iter()
            .find(|(id, _)| id == active_id)
            .map(|(_, d)| Arc::clone(d))
    }

    fn add_tab(&mut self, title: String) {
        let bounds = Rect::new(0.0, 0.0, 900.0, 500.0);
        let mut tab = Tab::new(title);
        let pane_title = format!("Pane {}", self.tabs.len() + 1);
        let cwd_str = self.cwd.clone().unwrap_or_else(|| ".".to_owned());
        let pane = Pane::new(pane_title, cwd_str);
        let pane_id = pane.id.clone();
        tab.add_pane(pane, &bounds);
        if let Ok(drv) = PtyDriver::spawn(
            None,
            self.cwd.clone(),
            self.branch.clone(),
            24,
            80,
            Arc::clone(&self.on_wakeup),
        ) {
            self.panes_pty.push((pane_id, Arc::new(Mutex::new(drv))));
        }
        self.tabs.push(tab);
        self.active_tab = self.tabs.len().saturating_sub(1);
        self.metal_view.set_driver(self.active_driver());
    }

    fn apply_command(&mut self, cmd: OverlayCommand) {
        match cmd {
            OverlayCommand::SelectTab(idx) => {
                if idx < self.tabs.len() {
                    self.active_tab = idx;
                    self.metal_view.set_driver(self.active_driver());
                }
            }
            OverlayCommand::NewTab => self.add_tab(format!("Tab {}", self.tabs.len() + 1)),
            OverlayCommand::CloseActive => {
                if self.tabs.len() > 1 {
                    let removed = self.tabs.remove(self.active_tab);
                    for p in removed.panes {
                        self.panes_pty.retain(|(id, _)| id != &p.id);
                    }
                    self.active_tab = self.active_tab.min(self.tabs.len().saturating_sub(1));
                    self.metal_view.set_driver(self.active_driver());
                }
            }
            OverlayCommand::SplitRight | OverlayCommand::SplitDown => {
                let Some(tab) = self.tabs.get_mut(self.active_tab) else {
                    return;
                };
                let bounds = Rect::new(0.0, 0.0, 900.0, 500.0);
                tab.layout = if matches!(cmd, OverlayCommand::SplitRight) {
                    LayoutType::Tall
                } else {
                    LayoutType::Fat
                };
                let pane = Pane::new(
                    "Split".to_owned(),
                    self.cwd.clone().unwrap_or_else(|| ".".to_owned()),
                );
                let pid = pane.id.clone();
                tab.add_pane(pane, &bounds);
                if let Ok(drv) = PtyDriver::spawn(
                    None,
                    self.cwd.clone(),
                    self.branch.clone(),
                    24,
                    80,
                    Arc::clone(&self.on_wakeup),
                ) {
                    self.panes_pty.push((pid, Arc::new(Mutex::new(drv))));
                }
                self.metal_view.set_driver(self.active_driver());
            }
            OverlayCommand::ToggleZoom => {
                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                    tab.toggle_zoom(&Rect::new(0.0, 0.0, 900.0, 500.0));
                }
            }
            OverlayCommand::SetLayout(lt) => {
                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                    tab.layout = lt;
                    let rects = LayoutCalculator::calculate(
                        lt,
                        &Rect::new(0.0, 0.0, 900.0, 500.0),
                        tab.panes.len(),
                        tab.active_pane_index,
                    );
                    for (p, r) in tab.panes.iter_mut().zip(rects) {
                        p.bounds = r;
                    }
                }
            }
            OverlayCommand::ToggleOverlay(kind) => {
                self.overlay = if self.overlay == kind {
                    AuroraOverlayKind::None
                } else {
                    kind
                };
            }
            OverlayCommand::ToggleToolbelt => self.toolbelt_open = !self.toolbelt_open,
            OverlayCommand::SelectToolbelt(sec) => self.toolbelt_tab = sec,
            OverlayCommand::ToggleCrt => {
                self.crt_mode = !self.crt_mode;
                *self.metal_view.ivars().crt_mode.borrow_mut() = self.crt_mode;
            }
            OverlayCommand::ClearBuffer => {
                if let Some(drv) = self.active_driver()
                    && let Ok(guard) = drv.lock()
                {
                    guard.clear();
                }
            }
            OverlayCommand::ExportMarkdown => {
                if let Some(drv) = self.active_driver()
                    && let Ok(guard) = drv.lock()
                {
                    write_clipboard(&guard.export_blocks_markdown());
                }
            }
            OverlayCommand::SetSearchQuery(q) => {
                self.search_query = q.clone();
                *self.metal_view.ivars().search_query.borrow_mut() = q;
            }
            OverlayCommand::ScrubReplay(idx) => {
                self.replay_index = idx;
                *self.metal_view.ivars().replay_index.borrow_mut() = (idx > 0).then_some(idx);
            }
            OverlayCommand::CopyQuickSelect(text) => {
                write_clipboard(&text);
                self.overlay = AuroraOverlayKind::None;
            }
            OverlayCommand::RunCommand(cmd_str) => {
                if let Some(drv) = self.active_driver()
                    && let Ok(guard) = drv.lock()
                {
                    guard.write_bytes(cmd_str.as_bytes());
                }
            }
        }
    }
}

fn write_clipboard(text: &str) {
    let pb = NSPasteboard::generalPasteboard();
    pb.clearContents();
    // SAFETY: `NSPasteboardTypeString` is an AppKit pasteboard type constant.
    pb.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
}
