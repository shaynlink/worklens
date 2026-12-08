# Phase 8 — Qualification, tests natifs, parité multi-apps/CLI/MCP & performance macOS

Statut : `DONE` (tests automatisés et packaging ad-hoc validés ; vérifications GUI interactives macOS listées dans `docs/acceptance.md`)

## Objectifs
Valider la qualité, la parité multi-clients sur `service.sock`, la sécurité (`LocalPreviewWebView`, confinement chemins, Keychain) et les performances natives macOS.

## Checklist d'implémentation

- [x] Tests unitaires complets dans `crates/desktop-core` (`ops_tests`, `reducer_tests`), `crates/client-sdk`, `crates/ui-kit`, `crates/runtime` (`plugins`, `transports`).
- [x] Tests d'intégration socket / LiliaDB / parité CLI & MCP (`node --test tests/service.test.mjs`).
- [x] Test d'intégration multi-applications simultanées (`tests/multi-app.test.mjs` : `worklens` CLI, `worklens mcp`, `aurora-term init/run`, isolation `WORKLENS_DATA_DIR`, droits `0700`/`0600`).
- [x] Test sécurité `LocalPreviewWebView` (`ferro-macos-runtime --features preview-webview` : 7 passed — filtrage hôtes `localhost`/`127.0.0.1`/`[::1]` et absence de bridge JS/IPC).
- [x] Mesures release sur `WORKLENS_DATA_DIR` isolé : démarrage `service.sock` en `366.10 ms`, CLI `open` `179.15 ms`, `status` `86.30 ms`, `git` `90.36 ms`, `graph` `669.60 ms`, `aurora-term --help` `409.50 ms` ; bundles signés ad-hoc `Worklens.app` (`18M`), `AuroraTerm.app` (`16M`), `Worklens Widgets.app` (`16M`) validés par `codesign --verify --deep --strict`. *(Les mesures `leaks` GUI, capture ProMotion 120 Hz interactive et prompt système Keychain restent soumises à une session macOS interactive, consignées dans `docs/acceptance.md`.)*
- [x] Mise à jour de `docs/acceptance.md`.

## Vérification
```sh
cargo build -p worklens -p aurora-term && node --test tests/service.test.mjs tests/multi-app.test.mjs
cargo run -p worklens-core --bin export-contracts -- --check
cargo test --manifest-path ../ferro/Cargo.toml -p ferro-macos-runtime --features preview-webview
cargo test -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets
cargo test -p worklens-runtime --test plugins --test transports
ferro package macos --project apps/worklens --arch arm64 --format zip --ad-hoc
ferro package macos --project apps/aurora-term --arch arm64 --format zip --ad-hoc
ferro package macos --project apps/worklens-widgets --arch arm64 --format zip --ad-hoc
codesign --verify --deep --strict apps/worklens/dist/macos/bundle/Worklens.app
```
