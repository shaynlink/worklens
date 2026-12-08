# Phase 3 — Shell applicatif natif, Welcome, Settings & Dialogs globaux

Statut : `DONE` (100 %)

## Objectifs
Livrer le shell V1 natif macOS fidèle à `docs/design-v1.md`, l'écran `Welcome`, l'écran `Settings` (10 catégories) et les dialogs globaux.

## Checklist d'implémentation

- [x] `shell.rs`, `sidebar.rs`, `toolbar.rs` : Titlebar `Overlay` (spacer traffic lights), Sidebar projet rétractable (`224px`, `NSVisualEffectView::Sidebar`, `⌘B`), `WorkspaceToolbar` (`52px`, worktree dropdown, Search `⌘K`, Dock badge, Terminal `⌘\``, Processes, Folder Sizes, Refresh `⌘R`, Settings `⌘,`), îlot navigation bas (`NSVisualEffectView::Popover`, 7 vues).
- [x] `pages/welcome.rs` : saisie chemin dépôt (`TextInput` + `Open`), `Browse folders…` (`NSOpenPanel` via `MacosCapabilities::open`, annulation silencieuse), cartes Multi-Repo Workspaces rapides, Recent Workspaces avec troncature médiane + tooltip natif (`setToolTip`).
- [x] `pages/settings/{mod,sections,admin}.rs` : 10 catégories (`General`, `Appearance` avec persistance LiliaDB `PreferencesGet`/`PreferencesSet`, `Profiles & Security`, `Transports & Endpoints`, `Permissions & Audit`, `Plugins & Engines`, `Projects` avec Trust/Revoke, `Git`, `Keyboard shortcuts`, `About` avec `Doctor`).
- [x] `dialogs/project_switcher.rs` (`⌘O`), `dialogs/search_dialog.rs` (`⌘K`), `dialogs/folder_sizes.rs` (`NSOutlineView` réel via `OutlineTreeView` + onglets `Tree` / `Top Files` / `Top Folders` + toggle dotfiles).

## Vérification exécutée (2026-11-25)
```sh
cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core \
  -p worklens-ui-kit -p worklens-macos --all-targets -- -D warnings   # 0 errors
cargo test -p worklens-client-sdk -p worklens-desktop-core \
  -p worklens-ui-kit -p worklens-macos                                # 6 passed
ferro build macos --project apps/worklens                             # Built Worklens.app
```
