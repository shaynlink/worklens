# Tableau de bord de la migration Tauri → Ferro

Dernière mise à jour : 2026-11-25

## Références de départ (Baseline)

| Dépôt | Branche | Commit de référence | Toolchain | Statut baseline |
| --- | --- | --- | --- | --- |
| `worklens` | `feat/worklens-platform` | `2f52475` | `rustc 1.100.0` (`edition = 2024`) | `cargo check --workspace` (`0 errors`), `export-contracts --check` OK |
| `ferro` | `codex/macos-notarized-distribution` | `f82c615` | `rustc 1.100.0` (`edition = 2024`) | `34 passed` (`cargo test --workspace`) |
| `liliadb` | `release/v0.2.1` | `357f86e` (pin Ferro: `bd3020d`) | Rust 2024 | Dépôt local présent à `../liliadb` |

## Avancement par phase

| Phase | Titre | Statut | Progression | Checklist |
| --- | --- | --- | --- | --- |
| **Phase 0** | Gouvernance, documentation & suivi in-repo | `DONE` | 100 % | [README](./README.md) |
| **Phase 1** | Enrichissement du framework Ferro | `DONE` | 100 % | [phase-01.md](./phases/phase-01.md) |
| **Phase 2** | Socle partagé (`client-sdk`, `desktop-core`, `ui-kit`) & structure multi-apps | `DONE` | 100 % | [phase-02.md](./phases/phase-02.md) |
| **Phase 3** | Shell applicatif natif, Welcome, Settings & Dialogs globaux | `DONE` | 100 % | [phase-03.md](./phases/phase-03.md) |
| **Phase 4** | Overview & Architecture (Moteur DAG Rust + Canvas CoreGraphics + Inspector) | `DONE` | 100 % | [phase-04.md](./phases/phase-04.md) |
| **Phase 5** | Git Studio (13 vues), Code Editor, 3-Way Merge & GitHub Governance | `DONE` | 100 % | [phase-05.md](./phases/phase-05.md) |
| **Phase 6** | AuroraTerm Metal 120 Hz (panel + app autonome) & Window Manager OS | `DONE` | 100 % | [phase-06.md](./phases/phase-06.md) |
| **Phase 7** | Cloud, Process (`WKWebView` `localhost`), Engines, Workspaces & Widgets | `DONE` | 100 % | [phase-07.md](./phases/phase-07.md) |
| **Phase 8** | Qualification, tests natifs, parité multi-apps/CLI/MCP & performance | `DONE` | 100 % | [phase-08.md](./phases/phase-08.md) |
| **Phase 9** | Cutover final, retrait Tauri/SPA React, nettoyage `rusqlite` & refonte CI/Docs | `DONE` | 100 % | [phase-09.md](./phases/phase-09.md) |

## Parité par application & surface cible

| Application / Surface | Rôle | Statut |
| --- | --- | --- |
| `apps/worklens` (macOS Ferro) | Cockpit complet (8 pages, éditeur, merge, terminal, multi-fenêtres) | `READY` (Phases 2→7 : 9/9 routes + `Worklens.app`) |
| `apps/aurora-term` (macOS Ferro) | Terminal Metal 120 Hz autonome connecté à `worklens-runtime` | `READY` (Phase 6 : `AuroraTerm.app` + CLI) |
| `apps/worklens-widgets` (macOS Ferro) | Menu Bar `NSStatusItem` & widgets desktop HUD temps réel | `READY` (Phase 7 : `Worklens Widgets.app`) |
| `crates/cli` (`worklens` + MCP `rmcp`) | CLI humaine et serveur MCP stdio | `READY` (parité maintenue à chaque phase) |
| `packages/contracts` + `plugins/` | Contrats TS/JSON (`ts-rs`) et système d'extensions/plugins | `READY` (conservé & exposé) |

## Registre des risques actifs

| ID | Risque | Criticité | Mitigation |
| --- | --- | --- | --- |
| R1 | Divergence `liliadb` (`bd3020d` dans Ferro vs `../liliadb`) | Résolue | `crates/runtime/Cargo.toml` aligné sur le pin Git `bd3020d` partagé avec Ferro ([dependency-setup.md](./dependency-setup.md)). |
| R2 | Réécriture des graphes complexes (`@xyflow/react` + `elkjs`) en Rust/CoreGraphics | Élevée | Isoler le layout Sugiyama dans `crates/desktop-core` avec tests déterministes avant le rendu CoreGraphics (Phase 4). |
| R3 | Déblocage du Keychain macOS dans les bundles non notarisés | Moyenne | Vérifier le comportement `SecKeychainFindGenericPassword` dans `Worklens.app` signé en Phase 8 (`docs/acceptance.md`). |
| R4 | Modules dépassant 300/500 lignes lors du portage AppKit | Moyenne | Découpage strict par vue/sous-panneau dès la création (`shell.rs`, `pages/git/*.rs`, `ui-kit`). |

## Journal chronologique

- **2026-11-25** : **Phase 0 terminée** (`docs/migration-ferro/` complet, baseline `worklens` `cargo check --workspace` + `export-contracts --check` OK, `ferro` `34 passed`). Démarrage de la **Phase 1** (enrichissement de Ferro).
- **2026-11-25** : **Phase 1 terminée** (`ferro-sdk`, `ferro-macos-runtime`, `ferro-project`, `ferro-cli` étendus ; `cargo clippy --workspace --all-targets --all-features -- -D warnings` 0 erreur, `cargo test --workspace --all-features` 44 passed). Démarrage de la **Phase 2** (création `client-sdk`, `desktop-core`, `ui-kit`, `apps/worklens`).
- **2026-11-25** : **Phase 2 terminée** (`worklens-client-sdk`, `worklens-desktop-core`, `worklens-ui-kit`, `apps/worklens` buildés et testés : 7 passed, `ferro doctor` OK, bundle `Worklens.app` compilé ; pin `liliadb` aligné sur `bd3020d`). Démarrage de la **Phase 3** (Shell natif AppKit, Welcome, Settings & Dialogs).
- **2026-11-25** : **Phase 3 terminée** (Shell natif Overlay/Sidebar/Toolbar/Island, Welcome, Settings 10 catégories reliées à LiliaDB/Transports/Permissions/Plugins, Dialogs `⌘O`/`⌘K`/`FolderSizes` avec `NSOutlineView` natif ; `clippy --no-deps -D warnings` OK, `cargo test` 6 passed, `Worklens.app` compilé). Démarrage de la **Phase 4** (DAG Rust, Canvas CoreGraphics, Overview, Architecture & ComponentInspector).
- **2026-11-25** : **Phase 4 terminée** (`graph_model.rs`, `dag_layout.rs` avec `spawn_blocking`, `DagCanvasNsView` CoreGraphics/`NSBezierPath`, `Overview`, `Architecture`, `ComponentInspector` cache 30s/Nx/Tasks ; `clippy --no-deps -D warnings` 0 erreur, `cargo test` 9 passed, `Worklens.app` compilé). Démarrage de la **Phase 5** (Git Studio 13 vues, Code Editor, 3-Way Merge, GitHub Governance).
- **2026-11-25** : **Phase 5 terminée** (Git Studio 13 vues, Control Bar + `Live tracking`, Changes/Diff unifié & Split word-diff, `GitGraphCanvas` CoreGraphics + pagination +50, 3-Way Merge Ours/Theirs/Both, `CodeEditorView` `NSTextView` + `NSRulerView` + `⌘P` Finder, Reflog/Rebase/Stash/Worktrees/LFS/Submodules/Signing/Branches & GitHub Governance ; `clippy --no-deps -D warnings` 0 erreur, `cargo test` 11 passed, `Worklens.app` compilé). Démarrage de la **Phase 6** (AuroraTerm Metal 120 Hz, `apps/aurora-term` GUI & Window Manager OS).
- **2026-11-25** : **Phase 6 terminée** (`crates/ui-kit/src/aurora_metal/` Metal 120 Hz `CAMetalLayer` + CoreText GlyphAtlas + `BridgeDaemon` `poll(2)` sans timer 25ms + `KittyKeyboardProtocol` + Overlays/Toolbelt/Replay/QuickSelect, app autonome `AuroraTerm.app` reliée à `worklens-runtime`, `WindowManager` `Docked`/`Floating`/`NativeDetached`/`Hidden`/`Frozen` LiliaDB ; `clippy -D warnings` 0 erreur, `cargo test` 36 passed, `Worklens.app` & `AuroraTerm.app` compilés). Démarrage de la **Phase 7** (Cloud, Processes + `LocalPreviewWebView`, Engines, Workspaces, Extensions & `apps/worklens-widgets`).
- **2026-11-25** : **Phase 7 terminée** (`CloudPageView` Topologie/Resources/CICD/IaC/Scaleway Keychain, `ProcessesPageView` + `DebugToolsDrawerView` avec `LocalPreviewWebView` `WKWebView` `localhost`-only sans bridge IPC, `EnginesPageView`, `WorkspacesPageView`, exemple d'extension `extensions/hello-worklens-plugin/`, et `apps/worklens-widgets/` `NSStatusItem` + HUD ; `clippy -D warnings` 0 erreur, 12 tests, `Worklens.app`, `AuroraTerm.app` & `Worklens Widgets.app` compilés). Démarrage de la **Phase 8** (Qualification, tests multi-apps/CLI/MCP, sécurité & benchmarks release).
- **2026-11-26** : **Phases 8 & 9 terminées** (Qualification multi-apps/CLI/MCP, mesures release, mise à jour de `docs/acceptance.md`, retrait complet de `apps/desktop/` / `tests/ui/` / `tests/archive/` / `playwright.config.ts` / `rusqlite`, migration de `decisions`/`work`/`work_context` vers `lilia-db`, conservation de `Nx` + `packages/contracts` + `extensions/`, refonte CI/Docs ; `cargo test --workspace` `156 passed`, `service.test.mjs` + `multi-app.test.mjs` OK, `Worklens.app`, `AuroraTerm.app` & `Worklens Widgets.app` signés et validés par `codesign --verify --deep --strict`).
