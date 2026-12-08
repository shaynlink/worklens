# Registre des écarts et extensions à implémenter dans Ferro (`../ferro`)

État inspecté sur `ferro` commit `f82c615` (`codex/macos-notarized-distribution`).

## 1. `ferro-sdk` & `ferro-state`

| Écart identifié | Extension planifiée (Phase 1) |
| --- | --- |
| Pas de notion d'identifiant ou descripteur multi-fenêtres | Ajout de `WindowId` et `WindowDescriptor` (taille, min/max, style standard / `Overlay` / panneau HUD, `always_on_top`) |
| Pas de modèle de menu multi-sections ni raccourcis complets | Ajout de `MenuSection`, `MenuItem<E>`, `KeyboardShortcut` avec modificateurs (`Cmd`, `Shift`, `Alt`, `Ctrl`) |
| Pas de canal d'injection d'événements thread-safe (`Send + Sync`) | Ajout du trait `EventSink<E>` / type `AppEventProxy<E>` pour les tâches background |
| `Lifecycle` limité à 4 variantes app-level | Ajout des variantes fenêtre/apparence (`WindowFocused`, `WindowClosed`, `AppearanceChanged`) |

## 2. `ferro-macos-runtime`

| Écart identifié | Extension planifiée (Phase 1) |
| --- | --- |
| Boucle synchrone `Rc<RefCell>` sans réveil externe | `async_bridge.rs` : `MacosEventProxy<E>: Send + Sync` réveillant `CFRunLoopGetMain` / main dispatch queue |
| 1 seule `NSWindow` hardcodée 800×520 | `windows.rs` : registre `HashMap<WindowId, ManagedMacosWindow>`, `NSWindowDelegate`, `NSPanel` flottants, `always_on_top` (`NSWindowLevel::Floating`) |
| Pas de titlebar `Overlay` ni traffic lights positionnés | Support `FullSizeContentView`, `titlebarAppearsTransparent`, `titleVisibility = Hidden`, zones drag & offset traffic lights |
| 1 seul menu `File` recréé à chaque dispatch | `menus.rs` : barre de menus complète (`App`, `File`, `Edit`, `View`, `Window`) avec raccourcis macOS natifs |
| Pas de barre de menus système (`NSStatusBar`) | `status_bar.rs` : `NSStatusItem` + popover pour `apps/worklens-widgets` |
| Capacités OS limitées à `alert`, `confirm`, `open`, `save` | `capabilities.rs` : `open_url` (`NSWorkspace`), `open_path`/`reveal_in_finder`, `clipboard`, `notify`, panels en sheets non bloquants |
| Pas d'hébergement de vues custom CoreGraphics ou Metal | `view_host.rs` : montage de sous-vues `NSView` (`drawRect:`, gestures trackpad, clavier, DnD) + `CAMetalLayer` |
| Aucun aperçu Web local isolé pour debug serveur | `preview_webview.rs` (feature `preview-webview`) : `LocalPreviewWebView` (`WKWebView` confiné `localhost`/`127.0.0.1` via `WKNavigationDelegate`, zéro JS/IPC bridge) |

## 3. `ferro-project` & `ferro-cli`

| Écart identifié | Extension planifiée (Phase 1) |
| --- | --- |
| `ferro.toml` suppose un projet racine mono-app `apps/{slug}-macos` | Support du champ optionnel `package` / résolution `cargo metadata` du `workspace_root` pour projets dans un monorepo Cargo (`--project apps/worklens`) |
| `ferro package macos` refuse tout sauf `Developer ID Application:` | Ajout de `--ad-hoc` pour packager un `.dmg`/`.zip` signé `-` en CI alpha |
| `Info.plist` sans `NSHighResolutionCapable` | Ajout de `NSHighResolutionCapable = true` et `NSPrincipalClass = NSApplication` |
