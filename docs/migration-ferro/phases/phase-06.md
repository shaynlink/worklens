# Phase 6 — AuroraTerm Metal 120Hz (Panel & App autonome) & Window Manager OS

Statut : `DONE` (2026-11-25)

## Objectifs
Remplacer `@xterm/xterm` et le polling Tauri par le moteur Metal `aurora-render` dans `ui-kit`, livrer l'app autonome `AuroraTerm` (`apps/aurora-term`) connectée au backend Worklens, et implémenter le gestionnaire multi-fenêtres natif.

## Checklist d'implémentation

- [x] `crates/ui-kit/src/aurora_metal/` : `AuroraTerminalWidget` + `AuroraMetalNsView` (`CAMetalLayer` + `MetalGlyphAtlas` CoreText/CG Retina + `METAL_TERMINAL_SHADER` / mode CRT + `UnderlineRenderer`), `PtyDriver` sur `BridgeDaemon` avec attente noyau `poll(2)` sans timer 25ms, `KittyKeyboardProtocol` + drag-and-drop fichiers + `SmartClipboard`, overlays (`Palette`, `QuickSelect`, `Search`, `Replay`, `Toolbelt`, `Help`, multi-tabs/splits `aurora-mux`, `WatermarkBadge`).
- [x] `apps/aurora-term/` : refactorisation avec `ferro.toml` + `src/gui.rs` + `assets/macos/`, conservant `--headless`, `init`, `run` CLI et se connectant à `worklens-client-sdk` (`Recent`, `Status`, `DiscoveredCommandsList`).
- [x] `crates/desktop-core/src/window_manager.rs` & `apps/worklens/macos/src/window_manager/mod.rs` : `GitTerminalDrawer` (`Docked`/`Floating`), `WindowDockInspector`, `NativeDetached` (`NSWindow` live avec `Reattach`/`Pin`/`Freeze`), `Hidden` (RAM), `Frozen` (persisté LiliaDB `frozen_windows.index`), `Terminate`.

## Vérification (exécutée le 2026-11-25)
- `rtk cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term --all-targets -- -D warnings` → **0 erreur**
- `rtk cargo test -p aurora-core -p aurora-render -p aurora-mux -p aurora-tools -p aurora-bridge -p aurora-canvas -p aurora-term -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos` → **36 passed (19 suites)**
- `ferro build macos --project apps/worklens` → **Built `target/ferro/macos/debug/Worklens.app`**
- `ferro build macos --project apps/aurora-term` → **Built `target/ferro/macos/debug/AuroraTerm.app`**
