# Worklens

[![ci](https://github.com/nvbes-org/worklens/actions/workflows/ci.yml/badge.svg)](https://github.com/nvbes-org/worklens/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

A local, native macOS developer cockpit that connects repository architecture, Git worktrees,
GitHub delivery and explicitly reported agent activity, all on your machine.

Worklens is written in Rust and renders natively through [Ferro](https://github.com/shaynlink/ferro)
(`AppKit`, `CoreGraphics`, `Metal`), with local state in [LiliaDB](https://github.com/shaynlink/liliadb).
It is an independent project: no hosted service, account or LLM provider is required.
The current alpha targets macOS on Apple Silicon.

## Applications

One shared engine (`worklens-runtime`, reached over a private Unix socket) powers every surface:

| Surface | Path | Output |
| --- | --- | --- |
| Desktop cockpit | `apps/worklens` | `Worklens.app` |
| Metal 120 Hz terminal | `apps/aurora-term` | `AuroraTerm.app` + `aurora-term` CLI |
| Menu-bar widgets and HUD | `apps/worklens-widgets` | `Worklens Widgets.app` |
| CLI and MCP stdio server | `crates/cli` | `worklens` |
| TypeScript contracts | `packages/contracts` | Generated from Rust, checked in CI |
| Extensions | `extensions/` | Declarative `plugin.json` plugins |

## Features

- **Overview and architecture**: catalog and source-backed graphs from manifests, installed Cargo data and trusted Nx/pnpm, laid out by a deterministic Rust DAG engine.
- **Git Studio**: changes, unified and split diffs, commit graph, branches, worktrees, stashes, rebase, reflog, LFS, submodules, signing, a 3-way merge editor and a code editor with fuzzy finder. Observation never fetches or mutates; Git actions run only when you trigger them.
- **GitHub delivery**: GitHub App connection, issues, pull requests, exact-SHA checks, workflow jobs, bounded logs and [full PR impact](docs/pr-impact.md).
- **[Validation center](docs/validations.md)**: declared expectations versus observed checks, with missing, ambiguous and unavailable results kept explicit.
- **[Local work items](docs/work-items.md)**, [selected work context](docs/work-context.md) and [PR evidence dossiers](docs/work-evidence.md) with revision-protected history.
- **[Human–agent decisions](docs/decisions.md)** and explicit agent declarations and presence, shared by desktop, CLI and MCP. No automatic execution.
- **AuroraTerm**: a Metal terminal, docked in the cockpit or standalone, connected to the same runtime.
- **Cloud, processes, engines and workspaces**: IaC, CI/CD and topology views, local process inspection with a `localhost`-only preview, [Oasys](docs/oasys.md), OCI and package-manager engines.

## Quick start

Requirements: macOS on Apple Silicon, stable Rust with Clippy and rustfmt, Xcode Command Line Tools
and a sibling [Ferro](https://github.com/shaynlink/ferro) checkout at `../ferro`.
Node 22+ and pnpm 10.17.1 are only needed for contracts, extensions and Nx orchestration.

```sh
git clone https://github.com/shaynlink/ferro ../ferro
cargo run -p worklens-macos
```

Or through the Ferro CLI:

```sh
ferro dev macos --project apps/worklens
ferro dev macos --project apps/aurora-term
ferro dev macos --project apps/worklens-widgets
```

`ferro package macos` builds ad-hoc signed `.app` bundles and `.zip` archives.
See [installation](docs/install.md) for artifact paths, first use, troubleshooting and removal.

## Documentation

- [Installation](docs/install.md) · [CLI and MCP](docs/cli.md) · [GitHub App setup](docs/github.md)
- [Architecture](docs/architecture.md) · [Acceptance results](docs/acceptance.md) · [Design](docs/design-v1.md)
- [Oasys integration](docs/oasys.md): local platform diagnostics, safe controls and limits
- [Ferro migration](docs/migration-ferro/README.md): ADRs, parity matrix and phase status
- [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md)

## Status

Alpha, local-only. Live GitHub acceptance requires a registered GitHub App; interactive GUI and live
Keychain gates are tracked in [acceptance](docs/acceptance.md). Developer ID signing, notarization,
public auto-updates and agent orchestration are not provided yet.

Licensed under [Apache-2.0](LICENSE).
