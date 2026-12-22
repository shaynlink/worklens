# Contributing

Target: macOS Apple Silicon, current stable Rust with Clippy/rustfmt, Xcode Command Line Tools, sibling `../ferro` checkout, Node 22 or newer, and pnpm 10.17.1. No GitHub credentials are required for tests.

```sh
cargo check --workspace
cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos -p aurora-term -p worklens-widgets --all-targets -- -D warnings
cargo test --workspace
cargo build -p worklens -p aurora-term && node --test tests/service.test.mjs tests/multi-app.test.mjs
ferro build macos --release --project apps/worklens
# Optional Nx orchestration (after pnpm install):
pnpm check
pnpm lint
pnpm test
```

Nx orchestrates `engine`, `contracts`, `extensions`, `worklens-desktop`, `aurora-term`, and `worklens-widgets`. Use `pnpm nx show project <name>` for targets. Rust edits require `cargo check --workspace`; change Rust contracts first, then regenerate with `cargo run -p worklens-core --bin export-contracts` (or `pnpm contracts`) and commit updated `packages/contracts/src/index.ts`. Keep modules focused, preferably below 300 lines and always below 500.

Tests use disposable repositories and isolated `WORKLENS_DATA_DIR` paths. Service and multi-app tests speak actual MCP stdio and Unix domain sockets (`service.sock`). Do not use live user repositories as mutation fixtures. The opt-in `node tests/local-recipe.mjs <repo> ...` performs read-only observations; it trusts only the Worklens implementation directory for connector validation.

Sign commits with `git commit -S`. Pull requests must report checks run and outstanding acceptance prerequisites. Do not commit personal repository screenshots, credentials, native build outputs, logs or LiliaDB data directories. The GitHub Actions workflow uses read-only permissions, no secrets and no `pull_request_target`. App registration, Developer ID signing and notarization must never be made prerequisites for untrusted contribution tests.

UI primitives live in `crates/ui-kit` on top of Ferro (`ferro-sdk`, `ferro-state`, `ferro-macos-runtime`), `AppKit`, `CoreGraphics`, and `Metal` (for AuroraTerm). Shared state, DAG layout, syntax highlighting, and window lifecycle live in `crates/desktop-core`; no WebView or React SPA is used for desktop UI (except the strictly `localhost`-confined `LocalPreviewWebView` in `DebugToolsDrawer` with zero Worklens IPC bridge).

Keep provider integrations replaceable and provenance explicit. Do not add Git/GitHub writes, agent orchestration, hosted dependencies, telemetry or automatic installations without a new product decision.
