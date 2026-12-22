# Phase 9 — Cutover final, retrait Tauri/SPA React, nettoyage `rusqlite` & refonte CI/Docs

Statut : `DONE`

## Objectifs
Supprimer définitivement Tauri et l'ancienne SPA React/Playwright tout en conservant `Nx`, `packages/contracts` et l'architecture monorepo multi-apps/extensions, nettoyer `rusqlite` et finaliser la CI GitHub Actions + documentation.

## Checklist d'implémentation

- [x] Supprimer `apps/desktop/`, `tests/ui/`, `tests/archive/`, `playwright.config.ts`.
- [x] Nettoyer `package.json` / `nx.json` / `pnpm-workspace.yaml` / `tsconfig.base.json` / `biome.json` / `.gitignore` (retrait de `@tauri-apps/*`, React, Vite, xyflow, elkjs, Tailwind, Playwright ; conservation de `Nx`, `packages/contracts`, `extensions/`, et ajout des `project.json` pour `worklens-desktop`, `aurora-term`, `worklens-widgets`, `contracts`, `extensions`).
- [x] Retirer `"apps/desktop/src-tauri"` (et `repository` inutilisé) de `Cargo.toml`.
- [x] Supprimer `rusqlite` de `crates/runtime/Cargo.toml` et `Error::Sqlite` de `crates/runtime/src/lib.rs` ; convertir `crates/runtime/tests/{decisions,work,work_context}.rs` vers `lilia-db` via `Store` (`106 passed` sur `worklens-runtime`) ; adapter `crates/runtime/tests/transports.rs` et `tests/multi-app.test.mjs` pour éviter les blocages Keychain `SecurityAgent` en headless.
- [x] Mettre à jour `.github/workflows/ci.yml` pour vérifier `fmt`/`clippy` sur les crates Ferro, `cargo check --workspace`, `export-contracts --check`, `cargo test --workspace`, `node --test tests/service.test.mjs tests/multi-app.test.mjs`, et signer/vérifier `Worklens.app`, `AuroraTerm.app` et `Worklens Widgets.app` via `ferro-cli` + `codesign --verify --deep --strict`.
- [x] Mettre à jour `AGENTS.md`, `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `docs/architecture.md`, `docs/install.md`, `docs/design-v1.md`, `tests/local-recipe.mjs`.
- [x] Marquer toutes les phases `DONE` dans `docs/migration-ferro/STATUS.md` et `PARITY_MATRIX.md`.

## Vérification finale exécutée
```sh
cargo fmt -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets -- --check
cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets --all-targets -- -D warnings
cargo check --workspace
cargo run -p worklens-core --bin export-contracts -- --check
cargo test --workspace                               # 156 passed (51 suites, 14.91s)
cargo build -p worklens -p aurora-term
node --test tests/service.test.mjs tests/multi-app.test.mjs
cargo run --manifest-path ../ferro/Cargo.toml -p ferro -- doctor --project apps/worklens
cargo run --manifest-path ../ferro/Cargo.toml -p ferro -- package macos --project apps/worklens --arch arm64 --format zip --ad-hoc
cargo run --manifest-path ../ferro/Cargo.toml -p ferro -- package macos --project apps/aurora-term --arch arm64 --format zip --ad-hoc
cargo run --manifest-path ../ferro/Cargo.toml -p ferro -- package macos --project apps/worklens-widgets --arch arm64 --format zip --ad-hoc
codesign --verify --deep --strict apps/worklens/dist/macos/bundle/Worklens.app
codesign --verify --deep --strict apps/aurora-term/dist/macos/bundle/AuroraTerm.app
codesign --verify --deep --strict "apps/worklens-widgets/dist/macos/bundle/Worklens Widgets.app"
```
