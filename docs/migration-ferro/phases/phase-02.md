# Phase 2 — Socle partagé Worklens & structure multi-apps

Statut : `DONE` (100 %)

## Objectifs
Construire les bibliothèques partagées (`client-sdk`, `desktop-core`, `ui-kit`) et initialiser les cibles Ferro (`apps/worklens`) dans le workspace Cargo sans casser Tauri ni CLI/MCP.

## Checklist d'implémentation

- [x] `crates/client-sdk/` (`worklens-client-sdk`) : client Rust typé (`WorklensClient`, `ClientError`, `maybe_run_service_from_args`, `operations.rs`) autour de `worklens_runtime::transport::{ensure, send, serve}`, wrapper `FileWatcher`, helper `confine_source_path` (`paths::confined`).
- [x] `crates/desktop-core/` (`worklens-desktop-core`) : implémentation `ferro_sdk::Application` (`WorklensApp`, `DesktopState`, `DesktopEvent`, `DesktopEffect`, `reduce`, `theme`, `commands`), zéro dépendance AppKit/OS, modules < 300 lignes.
- [x] `crates/ui-kit/` (`worklens-ui-kit`) : thème sémantique Light/Dark/System (`UiTheme`), primitives AppKit réutilisables (`FlippedView`, `CardView`, `ActionButton`, `BadgePill`, `SegmentControl`, `SearchField`, `ScrollContainer`, `SplitContainer`, `TableBuilder`, `ErrorBanner`, `target_action`).
- [x] `apps/worklens/assets/macos/AppIcon.icns` & `apps/worklens/assets/macos/resources/{LICENSE,NOTICE}` (placé sous `apps/worklens/` conformément à la politique de confinement `ferro-project`).
- [x] `apps/worklens/` : `ferro.toml` (schema 2, `version = "0.1.0"`, `targets = ["macos", "windows", "linux"]`), `macos/` (`worklens-macos` gérant `serve` + `ensure_service` + `ferro_macos_runtime::run` avec `host.rs` & `view.rs` < 300 lignes), placeholders `windows/` et `linux/`.
- [x] Mise à jour `Cargo.toml` racine + alignement `crates/runtime/Cargo.toml` sur le pin Git `liliadb` (`bd3020d`) partagé avec Ferro ([dependency-setup.md](../dependency-setup.md)).

## Vérification exécutée (2026-11-25)
```sh
cargo check --workspace                                                    # 0 errors
cargo test -p worklens-client-sdk -p worklens-desktop-core \
  -p worklens-ui-kit -p worklens-macos                                     # 7 passed (7 suites)
ferro doctor --project apps/worklens                                       # Exit 0
ferro build macos --project apps/worklens                                  # Built target/ferro/macos/debug/Worklens.app
```
