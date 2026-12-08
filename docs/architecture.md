# Architecture and boundaries

Worklens is an independent Apache-2.0 project. No nvbes code or domain configuration is required.

```text
Worklens.app ──────────┐
AuroraTerm.app ────────┤
Worklens Widgets.app ──┼─ Unix socket v1 ─ Service ─ Git / Cargo / trusted Nx + pnpm
CLI ───────────────────┤                   │        └ GitHub API
MCP stdio (rmcp) ──────┘                   ├ LiliaDB: settings, snapshots, agent events
                                           └ macOS Keychain: GitHub token
```

## Modules

- `crates/core`: serializable model, stable identities, impact traversal, presence rules, versioned request/response contract and TypeScript exporter.
- `crates/runtime`: bounded subprocesses, connectors, LiliaDB storage (`lilia-db`), shared business operations, socket lifecycle, authentication and extension/plugin manager.
- `crates/cli`: human CLI and the official `rmcp` stdio server. Neither implements independent business state.
- `crates/client-sdk`: shared async Unix-socket client SDK (`WorklensClient`) for native GUI apps and widgets.
- `crates/desktop-core`: portable Ferro application state, reducer (`ferro-sdk`), Sugiyama DAG layout (`dag_layout`), Git graph layout, UTF-16 syntax highlighter and LiliaDB-backed `WindowManager`.
- `crates/ui-kit`: native `AppKit` / `CoreGraphics` / `Metal` widget library (`ThemeTokens`, controls, DAG/Git canvases, `CodeEditorView`, `AuroraTerminalWidget` Metal 120 Hz renderer).
- `apps/worklens`: native Ferro desktop cockpit (`Worklens.app`); embeds `LocalPreviewWebView` (`WKWebView` strictly confined to `localhost`/`127.0.0.1`/`[::1]`, zero JS/IPC bridge) solely in `DebugToolsDrawer`.
- `apps/aurora-term`: standalone Ferro Metal 120 Hz terminal (`AuroraTerm.app` + CLI) connected to the same shared runtime.
- `apps/worklens-widgets`: macOS menu-bar `NSStatusItem` and floating HUD (`Worklens Widgets.app`).
- `extensions/`: declarative extension plugins (`plugin.json` manifests).
- `packages/contracts`: deterministic Rust-derived TypeScript declarations. CI rejects drift.

One service instance per data directory, protected by a file lock. The desktop and CLI start it on demand; no launch agent or system daemon is installed. It persists until terminated. Directory permissions are 0700, socket permissions 0600. Requests are newline-delimited JSON with a 16 MB limit and 120-second timeout. The local API is not an HTTP listener.

## Semantics

Repository identity derives from the canonical common Git directory; worktree identity includes its canonical path. Repository relocation can therefore change local identity. Package IDs retain Cargo resolution IDs or manifest paths. Nx IDs are namespaced independently. Matching manifest paths create an explicit identity relation in the raw graph.

The engine also detects component groups across Cargo, Nx and JavaScript declarations sharing the same normalized repository-relative directory. Names alone never merge projects; nested directories and external packages remain separate. Architecture displays each group as one module, redirects and deduplicates its connections, and removes internal identity links. The inspector retains every original manifest, ecosystem and target; Nx task queries use the original Nx identity. Raw graph nodes and evidence remain intact for impact and context queries. Groups are recomputed when reading older cached graphs as well as during collection.

Architecture distinguishes workspace packages from external dependencies with a scope filter and legend. `graph`/`projects` accept `includeVendors: true` to additionally inspect `package.json` and `Cargo.toml` under `vendor`/`vendors` directories, including Git-ignored vendor folders. This opt-in scan skips symlinks, hidden folders, archives and build/cache directories, caps discovery at 30,000 entries and 1,000 manifests, and reads at most 1 MB per manifest. Vendor scripts are never executed. Returned vendor dependencies are manifest declarations, not inferred installed resolution; target-specific Cargo sections and inherited workspace dependencies are not resolved by this scanner. Results are added to the response without contaminating the ordinary graph cache.

`component_metadata` collects technical details on demand for 1–20 raw `memberIds` sharing a component directory. It is available to desktop, CLI and MCP. It returns collection time, first commit visible for the current directory (not rename-following creation history), last modifying commit (SHA, committer date, author, subject), latest inventoried file mtime, dirty status, and file size/count. Size covers regular tracked/unignored files, including nested projects but excluding build/cache trees and symlinks, capped at 20,000 files. Unreadable/deleted files and shallow history produce warnings. Ignored vendor files and remote packages have no claimed installed size.

The desktop requests metadata automatically when a component is selected. Results are cached by repository, raw member identities and analysis options for 30 seconds; Refresh details forces a new collection for that component. Failed requests remain visible and can be retried manually. Nx affected remains optional and requires repository trust.

Integrity records distinguish measured SHA-256 manifest fingerprints from declared pnpm lockfile SRI and exact Cargo.lock crate checksums. Lockfile declarations do not verify downloaded archives. Missing or ambiguous checksums stay unavailable. Nx affected requires `checkAffected: true`, trusted execution, an Nx member identity, and explicit `base`/`head` references (defaults `main`/`HEAD`); Git resolves them to immutable commits before `nx show projects --affected --json`. This comparison excludes uncommitted changes. Untrusted, failed or inapplicable Nx queries return `affected: null` with a reason, never a misleading false.

Every collected graph has source timestamps and availability. Relations preserve observed / declared / candidate evidence and their origin. Cached graph data is marked stale until refreshed. GitHub failures can return the last LiliaDB snapshot with a stale status and failure explanation; they cannot become a fresh success. CI is queried using the PR head SHA, not the latest branch result. Local impact uses the selected worktree's current graph, not a reconstruction of the PR's historical graph.

The passive JavaScript catalogue scopes tracked/unignored manifests to the inclusions and exclusions in `pnpm-workspace.yaml` when present; the root package remains included. Excluded manifests create neither package nodes nor dependency edges. Cached graphs are also filtered against current workspace membership. Without a pnpm workspace, discovered manifests are labelled JavaScript, not pnpm. Workspace parsing is passive and never executes repository code; invalid configurations report an error instead of expanding discovery. The trusted pnpm connector adds resolution evidence (depth 1) from installed modules, or from the lockfile when the local pnpm supports `list --lockfile-only` (pnpm 10.23.0+ with a lockfile present); full recursive package resolution is not claimed. Cargo resolution uses default features and all target configurations; offline failure falls back to workspace-member metadata with partial status and no resolved edges/features.

Task state and agent presence are independent. More than 120 seconds without a heartbeat means unknown presence, not task failure. Agent events have unique IDs, transactional deduplication, and explicit repository/worktree association. Reports are declarations, not proof that work or tests succeeded.

## Observation and trust

Git commands disable optional locks, external diffs, text conversion and fsmonitor. Worklens never fetches, checks out, stages, commits, installs dependencies, or runs project targets. Large output is bounded and reported. Nx graph generation can execute repository plugins: it requires explicit trust. pnpm inspection also runs only after trust. Trust is a user decision, not an operating-system sandbox; trusted plugins can execute with the user's rights.

Cargo uses `--locked --offline`; Rustup auto-installation is disabled. Nx cache/workspace data is redirected outside the observed repository. Tool discovery appends standard Homebrew, Cargo and user executable directories so Finder launches do not depend on shell startup scripts. No shell startup file is sourced.

Documents are confined through canonical paths, including symlink checks. Markdown disables raw HTML and remote images. Repository content and agent text are untrusted data; MCP descriptions explicitly prohibit interpreting returned content as instructions. Context exports require explicit sections and selected document paths. Logs and conversations are excluded.

The per-user socket is not a security boundary against other processes running as that same user. Do not grant repository trust to code you would not execute manually. The alpha has no hosted component, telemetry, account service, update checker, remote cache administration, or LLM provider dependency.

The local service outlives its desktop client. Restarting or hot-reloading the desktop does not replace an already-running service: `transport::ensure` reuses its socket. After engine changes, rebuild the binary, identify and stop the old Worklens `serve` process, and let the updated client start the service before refreshing the graph. Do not delete the database or reset repository trust. `doctor.engine` reports the actual service PID, executable and package version to distinguish an old bundled service from the current development client.

Each transport request recovers a missing or refused socket by starting the service from the current client executable, in a separate process group, then connecting again. Recovery happens only before request bytes are sent: failures after writing are returned without automatically replaying a potentially mutating operation.

## Sources

- [Ferro native architecture ADR](migration-ferro/ADR-001-ferro-native-architecture.md)
- [GitHub App device authorization](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app)
- [Official Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk)
- [Rustup automatic installation control](https://github.com/rust-lang/rustup/blob/main/src/config.rs)
- [Nx project configuration and task graph concepts](https://nx.dev/concepts/task-pipeline-configuration)

Consulted 2026-09-10. Tool versions are locked in Cargo.lock and pnpm-lock.yaml; connector incompatibility is surfaced, not repaired by installing tools.
