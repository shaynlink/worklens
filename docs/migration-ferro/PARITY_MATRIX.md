# Matrice de parité complète : Tauri / React → Ferro / AppKit / Metal

Légende des statuts : `TODO` · `IN_PROGRESS` · `DONE` · `BLOCKED`

## 1. Pont Tauri (`apps/desktop/src-tauri/src/main.rs` — supprimé en Phase 9)

| Fonctionnalité / Commande Tauri | Implémentation historique | Cible Ferro / Worklens | Phase | Statut |
| --- | --- | --- | --- | --- |
| Sous-commande `serve` | `args().nth(1) == Some("serve")` -> `transport::serve()` | `apps/worklens/macos/src/main.rs` | Phase 2 | `DONE` |
| Démarrage auto du démon | `.setup()` -> `transport::ensure(&current_exe)` | Avant `ferro_macos_runtime::run` | Phase 2 | `DONE` |
| `query(request)` | `transport::send(&request)` | `worklens_client_sdk::WorklensClient` + `MacosEventProxy` | Phase 2 | `DONE` |
| `open_source(repo, path, editor)` | `paths::confined` + `Command::new("open")` | `paths::confined` + `MacosCapabilities::open_path` (`NSWorkspace`) | Phase 2 | `DONE` |
| `watch_repository` / `unwatch_repository` | `watcher::watch` + `app.emit("worklens:file-change")` | `watcher::watch` + `MacosEventProxy` -> `DesktopEvent::FilesChanged` | Phase 2 | `DONE` |
| `terminal_spawn` / `write` / `read` / `resize` / `get_blocks` / `kill` | 6 commandes Tauri polling 25ms sur `BridgeDaemon` | Appel direct `BridgeDaemon` + `poll(2)` -> `AuroraMetalNsView` | Phase 6 | `DONE` |
| `create_native_window` / `close` / `always_on_top` / `focus` | `tauri::WebviewWindowBuilder` (`/?detachedWindowId=...`) | `ferro_macos_runtime::WindowManager` (`NSWindow` + `NSWindowLevel::Floating`) | Phase 1 / 6 | `DONE` |
| `tauri-plugin-dialog` (`open` dossier) | `welcome.tsx` & `multi-repo-modal.tsx` | `MacosCapabilities::open(OpenPanelMode::Folder)` (`NSOpenPanel`) | Phase 3 | `DONE` |
| `tauri-plugin-opener` (`https://github.com/**`) | `api.ts` -> `openUrl` | `MacosCapabilities::open_url` (`NSWorkspace`, validation stricte URL) | Phase 1 / 3 | `DONE` |
| `data-tauri-drag-region` & `Overlay` titlebar | `tauri.conf.json` + `window.ts` + traffic lights `(22, 28)` | `WindowStyle::Overlay` dans `ferro-macos-runtime` | Phase 1 / 3 | `DONE` |

## 2. Shell, Modales & Système de fenêtres

| Composant React historique | Lignes ref. | Cible native Rust / AppKit | Phase | Statut |
| --- | --- | --- | --- | --- |
| `Shell` (Sidebar 224px, Toolbar 52px, Island bas, raccourcis `⌘B`/`⌘K`/`⌘O`/`⌘,`/`⌘\``) | `shell.tsx` (182) | `apps/worklens/macos/src/{shell,sidebar,toolbar,host}.rs` (`NSVisualEffectView`, `NSWindow`, menus) | Phase 3 | `DONE` |
| `Welcome` (chemin, `Browse folders`, multi-repo, recent + tooltips) | `welcome.tsx` (194) | `apps/worklens/macos/src/pages/welcome.rs` | Phase 3 | `DONE` |
| `SettingsPage` (10 catégories + `SettingsProfiles`/`Transports`/`Permissions`/`Plugins`) | `settings.tsx` (291) + 6 sous-fichiers | `apps/worklens/macos/src/pages/settings/*.rs` | Phase 3 | `DONE` |
| `ProjectSwitcher` (`⌘O`), `SearchResults` (`⌘K`), `FolderSizesDialog` | `workspace-toolbar.tsx`, `folder-sizes.tsx` (382) | `apps/worklens/macos/src/dialogs/{project_switcher,search_dialog,folder_sizes}.rs` | Phase 3 | `DONE` |
| `PreferencesProvider` (thème, compact, reduceMotion, startView) | `preferences.tsx` (121) | `crates/desktop-core/` + `preferences_get/set` (LiliaDB) | Phase 3 | `DONE` |
| `WindowManagerProvider` (`docked`, `floating`, `native_detached`, `hidden`, `frozen`) | `window-context.tsx` (495) + 12 fichiers | `crates/desktop-core/src/window_manager.rs` + `apps/worklens/macos/src/window_manager/` + LiliaDB | Phase 6 | `DONE` |

## 3. Les 8 Pages & Sous-systèmes métier

| Page / Module | Fonctionnalités clés | Cible native Rust | Phase | Statut |
| --- | --- | --- | --- | --- |
| **Overview** | Diff stats, table Apps & packages, Needs attention, Recent activity, Storage card | `apps/worklens/macos/src/pages/overview.rs` | Phase 4 | `DONE` |
| **Architecture** | Graphe DAG Rust (`dag_layout`) + CoreGraphics (`DagCanvasNsView`), filtres, vendors, mode liste, `ComponentInspector` (metadata 30s, SHA/SRI, Nx affected, `TaskGraph`, `Source:`) | `crates/desktop-core/{graph_model,dag_layout}.rs` + `crates/ui-kit/src/graph_canvas.rs` + `apps/worklens/macos/src/pages/{architecture,component_inspector}.rs` | Phase 4 | `DONE` |
| **Git Studio (13 vues)** | Changes, Split/Word Diff, Commit composer, Git Graph + filtres + pagination, 3-Way Merge, Code Editor + Fuzzy Finder (`⌘P`) + syntax UTF-16, History, Rebase, Stash, Worktrees, LFS, Submodules, Signing/SSH, Branches, GitHub Governance & Device Flow | `crates/desktop-core/{syntax,git_graph_layout}.rs` + `crates/ui-kit/src/code_editor.rs` + `apps/worklens/macos/src/pages/git/*.rs` | Phase 5 | `DONE` |
| **AuroraTerm** | Panneau terminal docké/détaché + App autonome `AuroraTerm`, PTY direct `poll(2)`, Metal 120Hz (`aurora-render`), Kitty/Sixel, Tabs/Splits (`aurora-mux`), Toolbelt, QuickSelect, Replay, Search, Triggers | `crates/ui-kit/src/aurora_metal/` + `apps/aurora-term/` | Phase 6 | `DONE` |
| **Cloud** | Header live 12s, Scaleway modal (Keychain), Stats bar, Topologie graph, Resources table, CI/CD, IaC, Scaleway Live | `apps/worklens/macos/src/pages/cloud/*.rs` | Phase 7 | `DONE` |
| **Processes & Debug** | Télémétrie CPU/RAM/Disk, Active Processes, Runnable Scripts, Journal + stdin, Auto-Killer, Env Profiles, `DebugToolsDrawer` (`ws://`, Rust backtrace, **`LocalPreviewWebView` `WKWebView` `localhost`**) | `apps/worklens/macos/src/pages/processes/*.rs` + `ferro_macos_runtime::preview_webview::LocalPreviewWebView` | Phase 7 | `DONE` |
| **Engines** | KPI cards, polling 1s/2s/5s/Pause, Docker/OCI/Apple Container/K8s/Devcontainer, actions, Logs modal | `apps/worklens/macos/src/pages/engines.rs` | Phase 7 | `DONE` |
| **Workspaces** | Multi-repo workspaces selector, création depuis récents, modal `NSOpenPanel`, batch actions | `apps/worklens/macos/src/pages/workspaces.rs` | Phase 7 | `DONE` |

## 4. Autres applications, Widgets & Extensions du monorepo

| Surface | Cible | Backend / Contrats | Phase | Statut |
| --- | --- | --- | --- | --- |
| **AuroraTerm autonome** | `apps/aurora-term` (Metal 120 Hz + `--headless`) | `worklens-client-sdk` + `aurora-*` | Phase 6 | `DONE` |
| **Worklens Widgets** | `apps/worklens-widgets` (`NSStatusItem` + HUD flottants) | `worklens-client-sdk` + `ferro-macos-runtime` | Phase 7 | `DONE` |
| **Extensions & Plugins** | `crates/runtime/src/plugins` + `packages/contracts` + `extensions/` + `Nx` | `PluginManager`, `ts-rs`, `Nx` | Phase 7 / 9 | `DONE` |
| **Worklens CLI & MCP** | `crates/cli` (`worklens`, `worklens mcp`) | `worklens-runtime` | Toutes phases | `DONE` |
