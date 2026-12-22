//! Portable macOS menu bar construction for Worklens (`App`, `File`, `Edit`, `View`, `Window`).

use ferro_sdk::{
    KeyModifiers, MenuItem, MenuSection, MenuShortcut, ShortcutKey, StandardEditAction, WindowId,
};

use crate::events::DesktopEvent;
use crate::state::{ActivePage, DesktopState, DialogKind};
use crate::theme::ThemeMode;

/// Builds the full macOS menu bar reflected by the active [`DesktopState`].
#[must_use]
pub fn menu_sections(state: &DesktopState) -> Vec<MenuSection<DesktopEvent>> {
    let has_repo = state.repository.is_some();

    let file = MenuSection::new(
        "File",
        vec![
            MenuItem::command(
                "file.open_folder",
                "Open Repository…",
                DesktopEvent::RequestOpenFolderPicker,
            )
            .shortcut(MenuShortcut::new(
                ShortcutKey::Char('o'),
                KeyModifiers::COMMAND.with_shift(),
            )),
            MenuItem::command(
                "file.project_switcher",
                "Project Switcher…",
                DesktopEvent::SetDialog(DialogKind::ProjectSwitcher),
            )
            .shortcut(MenuShortcut::cmd('o')),
            MenuItem::command(
                "file.refresh",
                "Refresh Workspace",
                DesktopEvent::RefreshWorkspace,
            )
            .shortcut(MenuShortcut::cmd('r'))
            .enabled(has_repo),
            MenuItem::separator(),
            MenuItem::command(
                "file.close_workspace",
                "Close Repository",
                DesktopEvent::CloseWorkspace,
            )
            .enabled(has_repo),
        ],
    );

    let edit = MenuSection::new(
        "Edit",
        vec![
            MenuItem::standard_edit(
                "Undo",
                StandardEditAction::Undo,
                Some(MenuShortcut::cmd('z')),
            ),
            MenuItem::standard_edit(
                "Redo",
                StandardEditAction::Redo,
                Some(MenuShortcut::new(
                    ShortcutKey::Char('z'),
                    KeyModifiers::COMMAND.with_shift(),
                )),
            ),
            MenuItem::separator(),
            MenuItem::standard_edit("Cut", StandardEditAction::Cut, Some(MenuShortcut::cmd('x'))),
            MenuItem::standard_edit(
                "Copy",
                StandardEditAction::Copy,
                Some(MenuShortcut::cmd('c')),
            ),
            MenuItem::standard_edit(
                "Paste",
                StandardEditAction::Paste,
                Some(MenuShortcut::cmd('v')),
            ),
            MenuItem::standard_edit(
                "Select All",
                StandardEditAction::SelectAll,
                Some(MenuShortcut::cmd('a')),
            ),
            MenuItem::separator(),
            MenuItem::command(
                "edit.search",
                "Search Workspace…",
                DesktopEvent::SetDialog(DialogKind::Search),
            )
            .shortcut(MenuShortcut::cmd('k'))
            .enabled(has_repo),
        ],
    );

    let mut view_items = vec![
        MenuItem::command(
            "view.toggle_sidebar",
            if state.sidebar_collapsed {
                "Show Sidebar"
            } else {
                "Hide Sidebar"
            },
            DesktopEvent::ToggleSidebar,
        )
        .shortcut(MenuShortcut::cmd('b')),
        MenuItem::command(
            "view.folder_sizes",
            "Folder Sizes…",
            DesktopEvent::SetDialog(DialogKind::FolderSizes),
        )
        .enabled(has_repo),
        MenuItem::separator(),
    ];
    for page in ActivePage::WORKSPACE_PAGES {
        if matches!(page, ActivePage::Settings) {
            continue;
        }
        let mut item = MenuItem::command(
            format!("view.{}", page.title().to_ascii_lowercase()),
            page.title(),
            DesktopEvent::Navigate(page),
        )
        .enabled(has_repo);
        if let Some(digit) = page.shortcut_digit() {
            item = item.shortcut(MenuShortcut::cmd(digit));
        }
        view_items.push(item);
    }
    view_items.extend([
        MenuItem::separator(),
        MenuItem::command(
            "view.theme_light",
            "Theme: Light",
            DesktopEvent::SetThemeMode(ThemeMode::Light),
        ),
        MenuItem::command(
            "view.theme_dark",
            "Theme: Dark",
            DesktopEvent::SetThemeMode(ThemeMode::Dark),
        ),
        MenuItem::command(
            "view.theme_system",
            "Theme: System",
            DesktopEvent::SetThemeMode(ThemeMode::System),
        ),
        MenuItem::separator(),
        MenuItem::command(
            "view.settings",
            "Settings…",
            DesktopEvent::Navigate(ActivePage::Settings),
        )
        .shortcut(MenuShortcut::cmd_special(ferro_sdk::SpecialKey::Comma)),
    ]);
    let view = MenuSection::new("View", view_items);

    let window = MenuSection::new(
        "Window",
        vec![
            MenuItem::command(
                "window.focus_main",
                "Main Cockpit",
                DesktopEvent::FocusWindow(WindowId::main()),
            ),
            MenuItem::command(
                "window.toggle_terminal_drawer",
                if state.terminal_drawer_open {
                    "Hide Docked Terminal"
                } else {
                    "Toggle Docked Terminal"
                },
                DesktopEvent::ToggleTerminalDrawer,
            )
            .shortcut(MenuShortcut::cmd_special(ferro_sdk::SpecialKey::Backtick)),
            MenuItem::command(
                "window.toggle_dock",
                "Window Dock Inspector",
                DesktopEvent::ToggleDockDrawer,
            ),
            MenuItem::command(
                "window.open_terminal",
                "New Detached AuroraTerm Window",
                DesktopEvent::WindowManager(crate::window_manager::WindowManagerEvent::Spawn {
                    title: "AuroraTerm".to_owned(),
                    kind: crate::window_manager::ManagedWindowKind::AuroraTerminal,
                    dock_mode: crate::window_manager::WindowDockMode::NativeDetached,
                    width: 920.0,
                    height: 580.0,
                }),
            ),
        ],
    );

    vec![file, edit, view, window]
}
