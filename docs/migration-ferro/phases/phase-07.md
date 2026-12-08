# Phase 7 — Cloud, Process Manager (`WKWebView` `localhost`), Engines, Workspaces & Widgets

Statut : `DONE` (2026-11-25)

## Objectifs
Compléter les 4 dernières pages de `Worklens`, intégrer `LocalPreviewWebView` dans `DebugToolsDrawer`, finaliser le support extensions/plugins et livrer l'app **Desktop Widgets & Menu Bar** (`apps/worklens-widgets`).

## Checklist d'implémentation

- [x] `crates/desktop-core/src/{ops_state,reducer_ops}.rs` : état portable et décodeurs backend complets pour Cloud, Scaleway, Process Manager, Debug Drawer, Engines, Plugins et Multi-Repo Workspaces.
- [x] `apps/worklens/macos/src/pages/cloud/{mod,topology_view,views}.rs` : Header live, modal Scaleway Keychain, KPI bar + filtres provider, 5 onglets (`Topology` via `GraphCanvas`, `Resources`, `CI/CD`, `IaC HCL`, `Scaleway Live`).
- [x] `apps/worklens/macos/src/pages/processes/{mod,debug_drawer}.rs` : télémétrie CPU/RAM/Disk, processus actifs, commandes découvertes, journal + stdin, AutoKill & Env Profiles, `DebugToolsDrawer` (Node V8 `ws://`, Rust diagnostics, **`LocalPreviewWebView` `WKWebView` isolé `localhost`/`127.0.0.1`/`[::1]` sans bridge IPC** avec Desktop/Tablet/Mobile).
- [x] `apps/worklens/macos/src/pages/engines.rs` : KPI engines, filtres catégories (`All`/`Docker`/`OCI`/`Apple`/`K8s`/`Devcontainer`), installateur de plugins, actions `engine_execute` et inspecteur de logs.
- [x] `apps/worklens/macos/src/pages/workspaces.rs` : sélecteur multi-repo, import depuis récents, dashboard cross-repo & batch Git (`fetch`/`pull`).
- [x] Extensions & Plugins : manifeste de référence `extensions/hello-worklens-plugin/{plugin.json,README.md}` validé par `PluginManager` + contrats `packages/contracts`.
- [x] `apps/worklens-widgets/` : `ferro.toml` + `src/main.rs` (`NSStatusItem` barre de menus + `NSPopover` + HUD flottant `AlwaysOnTop` connectés à `worklens-client-sdk`).

## Vérification (exécutée le 2026-11-25)
- `rtk cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets --all-targets -- -D warnings` → **0 erreur**
- `rtk cargo test -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets` → **12 passed (10 suites)**
- `ferro build macos --project apps/worklens` → **Built `Worklens.app`**
- `ferro build macos --project apps/aurora-term` → **Built `AuroraTerm.app`**
- `ferro build macos --project apps/worklens-widgets` → **Built `Worklens Widgets.app`**
