# Phase 1 — Enrichissement du framework Ferro (`../ferro`)

Statut : `DONE` (100 %)

## Objectifs
Doter Ferro des primitives système génériques nécessaires au cockpit `Worklens`, à `AuroraTerm` Metal, à `Worklens Widgets` (`NSStatusItem` / HUD), à l'aperçu Web isolé `localhost` et au build monorepo multi-apps.

## Checklist d'implémentation

- [x] `crates/ferro-sdk` : `WindowId`, `WindowStyle` (`Standard`, `Overlay`, `HudPanel`), `WindowDescriptor`, `WindowLifecycle`, `MenuSection`, `MenuItem<E>`, `MenuShortcut`, `KeyModifiers`, `SpecialKey`, `StandardEditAction`, `EventSink<E>: Send + Sync`, `AppEventProxy<E>`, `Lifecycle::AppearanceChanged`.
- [x] `crates/ferro-macos-runtime` (`async_bridge.rs`) : `MacosEventQueue<E>` et `AppEventProxy<E>: Clone + Send + Sync` avec réveil de la main queue (`DispatchQueue::main().exec_async`) et drainage synchrone/réentrant.
- [x] `crates/ferro-macos-runtime` (`windows.rs`) : `WindowRegistry` multi-fenêtres, `ManagedWindowDelegate` (`NSWindowDelegate`), `Overlay` titlebar (`FullSizeContentView`, `titlebarAppearsTransparent`, `titleVisibility`), `always_on_top` (`NSWindowLevel::Floating`), panneaux `HudPanel` (`NSWindowStyleMask::NonactivatingPanel`).
- [x] `crates/ferro-macos-runtime` (`status_bar.rs`) : `StatusBarConfig` & `StatusBarController` (`NSStatusBar` / `NSStatusItem` et `NSPopover`).
- [x] `crates/ferro-macos-runtime` (`menus.rs`) : `build_menu_bar` multi-sections (`App`, `File`, `Edit`, `View`, `Window`, `Help`) + raccourcis clavier complets et fallback legacy `commands()`.
- [x] `crates/ferro-macos-runtime` (`capabilities.rs`) : `open_url` (`NSWorkspace` + validation scheme), `open_path` / `reveal_in_finder`, `clipboard_read` / `clipboard_write`, `open_window` / `close_window` / `focus_window` / `set_window_always_on_top` / `set_window_title` / `set_appearance` (`AppearanceMode`), panels & alertes AppKit.
- [x] `crates/ferro-macos-runtime` (`view_host.rs`) : helpers `attach_metal_layer` (`CAMetalLayer`), `create_vibrancy_view` (`NSVisualEffectView`), `configure_traffic_lights`.
- [x] `crates/ferro-macos-runtime` (`preview_webview.rs`, feature `preview-webview`) : `LocalPreviewWebView` (`WKWebView` confiné `http(s)://localhost:*`, `127.0.0.1:*`, `[::1]:*`, `about:blank` via `WKNavigationDelegate`, zéro script handler ni bridge JS/IPC).
- [x] `crates/ferro-project` & `tools/ferro-cli` : champ optionnel `[macos].package`, résolution multi-layouts (`apps/<slug>-macos`, `macos/`, `.`), `cargo_target_directory` via `cargo metadata`, `--ad-hoc` sur `ferro package`, `NSHighResolutionCapable = true` et `NSPrincipalClass = NSApplication` dans `Info.plist`, exclusion `node_modules`/`.nx`/`dist` dans `watch`, `targets = ["macos", "windows", "linux"]` tolérés en dev macOS.
- [x] Stratégie de dépendance `lilia-db` documentée dans [dependency-setup.md](../dependency-setup.md) (`worklens` n'embarque pas `ferro-storage` dans `apps/worklens/macos` pour éviter toute duplication `lilia-db`).

## Vérification exécutée (2026-11-25)
```sh
cd ../ferro
cargo fmt --all
rtk cargo clippy --workspace --all-targets --all-features -- -D warnings  # No issues found
rtk cargo test --workspace --all-features                                # 44 passed (25 suites)
rtk cargo test --workspace                                               # 43 passed (25 suites)
rtk cargo run -p ferro -- doctor                                         # Exit 0
rtk cargo run -p ferro -- package --help                                 # --ad-hoc vérifié
```
