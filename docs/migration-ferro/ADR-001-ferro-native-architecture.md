# ADR-001 : Architecture 100 % native Ferro (AppKit / Metal) avec exception `WKWebView` isolée

- **Statut** : Accepté (2026-11-25)
- **Contexte** : Worklens repose aujourd'hui sur une coquille Tauri v2 (`apps/desktop/src-tauri`, 285 lignes) servant une interface React/TypeScript (~26 344 lignes) via `WKWebView`. Parallèlement, le framework [Ferro](https://github.com/shaynlink/ferro) définit une approche Rust-first native (*« not a webview shell »*) fondée sur un réducteur portable (`ferro-sdk::Application`) et un hôte natif (`ferro-macos-runtime` / `objc2-app-kit`).

## Décision

1. **Abandonner Tauri et l'UI Web React/TypeScript** pour le client desktop principal au profit d'une implémentation 100 % native en Rust utilisant **Ferro**, **AppKit** (`objc2-app-kit`), **CoreGraphics** (graphes architecture, topologies cloud, Git graph) et **Metal** (`CAMetalLayer` + `crates/aurora-render` pour AuroraTerm à 120 Hz).
2. **Séparer strictement la logique UI portable du rendu OS** :
   - `crates/desktop-core` implémente `ferro_sdk::Application` (`State`, `Event`, `Effect`, `reduce`, layout DAG, coloration syntaxique) sans aucune dépendance Apple/AppKit.
   - `apps/worklens/macos` (et `crates/ui-kit`) implémentent la couche AppKit/Metal sur le thread principal macOS.
3. **Conserver intact le moteur partagé** (`worklens-core` + `worklens-runtime` + `service.sock` + `worklens.lilia`). Le binaire desktop gère l'argument `serve` exactement comme l'ancien `worklens-desktop` afin que `transport::ensure` continue de fonctionner de façon autonome.
4. **Exception unique `LocalPreviewWebView`** : la fonctionnalité *Web Server Preview* de `DebugToolsDrawer` (Page Processes) embarque un `WKWebView` minimal via `objc2-web-kit` dans `ferro-macos-runtime` (feature `preview-webview`). Ce `WKWebView` :
   - n'autorise **que** `http://localhost:*` et `http://127.0.0.1:*` via `WKNavigationDelegate` ;
   - ne dispose d'**aucun** `WKScriptMessageHandler` ni accès au protocole Worklens (`service.sock` / IPC).

## Conséquences

- **Positives** : suppression de la latence bridge WebView, exploitation directe de `crates/aurora-*` en Metal 120 Hz, gestion multi-fenêtres native `NSWindow` sans `BroadcastChannel`/`localStorage`, alignement total avec Ferro.
- **Coûts** : portage natif des 8 pages, d'un moteur de layout DAG en Rust (remplaçant `elkjs`) et enrichissement préalable de `ferro` (pont Tokio/async, multi-fenêtres, menus, `NSStatusItem`, `LocalPreviewWebView`).
- **Tests UI** : la suite Playwright (`tests/ui`) est remplacée progressivement par des tests unitaires `desktop-core`, des tests `ferro-testkit` et des tests d'intégration Rust/service avant suppression en Phase 9.
