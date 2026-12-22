//! Fixed 52px `WorkspaceToolbar` with worktree selector, Search `⌘K`, Dock badge, Terminal `⌘\``, Process, Folder Sizes, Refresh, Settings.

use std::cell::RefCell;
use std::rc::Rc;

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSAutoresizingMaskOptions;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use worklens_desktop_core::{ActivePage, DesktopEvent, DesktopState, DialogKind};
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::controls::{ActionButton, BadgePill, ButtonStyle};
use worklens_ui_kit::inputs::DropdownButton;
use worklens_ui_kit::theme::UiTheme;

pub(crate) const TOOLBAR_HEIGHT: f64 = 52.0;

pub(crate) struct WorkspaceToolbar {
    view: Retained<FlippedView>,
    _toggle_btn: ActionButton,
    branch_badge: BadgePill,
    worktree_dropdown: DropdownButton,
    _search_btn: ActionButton,
    dock_btn: ActionButton,
    _terminal_btn: ActionButton,
    _processes_btn: ActionButton,
    _sizes_btn: ActionButton,
    _refresh_btn: ActionButton,
    _settings_btn: ActionButton,
    last_worktree_key: String,
    worktree_paths: Rc<RefCell<Vec<String>>>,
}

impl WorkspaceToolbar {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: &MacosEventSender<DesktopEvent>,
    ) -> Self {
        let view = FlippedView::new(mtm, frame);
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);

        let worktree_paths = Rc::new(RefCell::new(Vec::<String>::new()));

        let tg_s = sender.clone();
        let toggle_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(0.0, 10.0), NSSize::new(80.0, 30.0)),
            "Sidebar",
            ButtonStyle::Secondary,
            theme,
            move || tg_s.dispatch(DesktopEvent::ToggleSidebar),
        );
        view.addSubview(toggle_btn.view());

        let branch_badge = BadgePill::new(
            mtm,
            NSRect::new(NSPoint::new(90.0, 14.0), NSSize::new(112.0, 22.0)),
            "main",
            &theme.accent_bg,
            &theme.accent,
            &theme.accent,
        );
        view.addSubview(branch_badge.view());

        let wt_s = sender.clone();
        let wt_paths_ref = Rc::clone(&worktree_paths);
        let worktree_dropdown = DropdownButton::new(
            mtm,
            NSRect::new(NSPoint::new(210.0, 11.0), NSSize::new(160.0, 28.0)),
            &["Primary Worktree".to_owned()],
            0,
            move |idx| {
                let selected = wt_paths_ref.borrow().get(idx).cloned();
                wt_s.dispatch(DesktopEvent::SelectWorktree(selected));
            },
        );
        view.addSubview(worktree_dropdown.view());

        let sr_s = sender.clone();
        let search_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(380.0, 10.0), NSSize::new(112.0, 30.0)),
            "Search ⌘K",
            ButtonStyle::Secondary,
            theme,
            move || sr_s.dispatch(DesktopEvent::SetDialog(DialogKind::Search)),
        );
        view.addSubview(search_btn.view());

        let dock_s = sender.clone();
        let dock_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(500.0, 10.0), NSSize::new(84.0, 30.0)),
            "Dock (1)",
            ButtonStyle::Ghost,
            theme,
            move || dock_s.dispatch(DesktopEvent::ToggleDockDrawer),
        );
        view.addSubview(dock_btn.view());

        let tm_s = sender.clone();
        let terminal_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(592.0, 10.0), NSSize::new(104.0, 30.0)),
            "Terminal ⌘`",
            ButtonStyle::Secondary,
            theme,
            move || tm_s.dispatch(DesktopEvent::ToggleTerminalDrawer),
        );
        view.addSubview(terminal_btn.view());

        let pr_s = sender.clone();
        let processes_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(704.0, 10.0), NSSize::new(92.0, 30.0)),
            "Processes",
            ButtonStyle::Ghost,
            theme,
            move || pr_s.dispatch(DesktopEvent::Navigate(ActivePage::Processes)),
        );
        view.addSubview(processes_btn.view());

        let fs_s = sender.clone();
        let sizes_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(804.0, 10.0), NSSize::new(106.0, 30.0)),
            "Folder Sizes",
            ButtonStyle::Ghost,
            theme,
            move || fs_s.dispatch(DesktopEvent::SetDialog(DialogKind::FolderSizes)),
        );
        view.addSubview(sizes_btn.view());

        let rf_s = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(918.0, 10.0), NSSize::new(84.0, 30.0)),
            "Refresh",
            ButtonStyle::Secondary,
            theme,
            move || rf_s.dispatch(DesktopEvent::RefreshWorkspace),
        );
        view.addSubview(refresh_btn.view());

        let st_s = sender.clone();
        let settings_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(1010.0, 10.0), NSSize::new(90.0, 30.0)),
            "Settings",
            ButtonStyle::Secondary,
            theme,
            move || st_s.dispatch(DesktopEvent::Navigate(ActivePage::Settings)),
        );
        view.addSubview(settings_btn.view());

        Self {
            view,
            _toggle_btn: toggle_btn,
            branch_badge,
            worktree_dropdown,
            _search_btn: search_btn,
            dock_btn,
            _terminal_btn: terminal_btn,
            _processes_btn: processes_btn,
            _sizes_btn: sizes_btn,
            _refresh_btn: refresh_btn,
            _settings_btn: settings_btn,
            last_worktree_key: String::new(),
            worktree_paths,
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        &self.view
    }

    pub(crate) fn set_frame(&self, frame: NSRect, hidden: bool) {
        self.view.setHidden(hidden);
        self.view.setFrame(frame);
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        let branch = state.current_branch.as_deref().unwrap_or("main");
        self.branch_badge
            .update(branch, &theme.accent_bg, &theme.accent, &theme.accent);
        let managed_cnt = state.window_manager.entries.len().max(state.windows.len());
        self.dock_btn.set_title(&format!("Dock ({managed_cnt})"));

        let wt_key = format!(
            "{:?};sel={:?}",
            state
                .worktrees
                .iter()
                .map(|w| &w.branch)
                .collect::<Vec<_>>(),
            state.selected_worktree
        );
        if wt_key != self.last_worktree_key {
            self.last_worktree_key = wt_key;
            *self.worktree_paths.borrow_mut() =
                state.worktrees.iter().map(|w| w.path.clone()).collect();
            let selected_idx = state
                .selected_worktree
                .as_ref()
                .and_then(|sel| state.worktrees.iter().position(|w| &w.path == sel))
                .unwrap_or(0);
            let labels: Vec<String> = if state.worktrees.is_empty() {
                vec![format!("Branch: {branch}")]
            } else {
                state
                    .worktrees
                    .iter()
                    .map(|w| {
                        if w.is_main {
                            format!("{} (main)", w.branch)
                        } else {
                            w.branch.clone()
                        }
                    })
                    .collect()
            };
            self.worktree_dropdown.set_items(&labels, selected_idx);
        }
    }
}
