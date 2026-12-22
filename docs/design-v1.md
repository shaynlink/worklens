# Worklens V1 desktop design

The desktop uses the navigation and screen compositions from
[Worklens — V1 — Navigation](https://www.figma.com/design/Bkplw2WTl9xJB3rI6fR5Mm/Worklens-%E2%80%94-V1-%E2%80%94-Navigation).
The reference frames are Overview `2:4`, Architecture `23:234`, Git `26:345`, and Settings `26:1495`.
The local Figma Dev Mode server denied design-context access during implementation; the implementation
uses the previously reviewed screen layouts and measurements, rather than claiming a fresh automated export.

## Layout and motion

- A 224 px project sidebar, a fixed 52 px toolbar, and a 440 × 48 px floating navigation island.
- Overview, Architecture, and Git form the main navigation. The sidebar contains project switching and Settings.
- The icon-only sidebar control is its own component. The adjacent worktree select opens an existing worktree for inspection.
- Normal sidebar collapse slides it left and expands the main screen. Toolbar buttons and the bottom island stay fixed.
- Settings occupies an opaque `#f1f2f5` surface underneath the workspace. Opening it sends the sidebar left and the main screen right, with the toolbar and island exiting to the right.
- Transitions take 300 ms with a restrained ease-out curve. CSS honors system reduced motion and the local Reduce motion preference.
- The previous project page remains mounted during Settings. Escape and Back to project restore it and return keyboard focus to the Settings trigger.
- Inactive layers are inert and excluded from the accessibility tree. Settings content is hidden after closing so it cannot show through the translucent sidebar.

## Components and data

The native Ferro implementation in `crates/ui-kit` and `apps/worklens/macos` maps these measurements to AppKit / CoreGraphics / Metal components (`ThemeTokens`, `SidebarView`, `WorkspaceToolbarView`, `FloatingNavIslandView`, `ComponentInspectorView`, `GitDiffView`, `DagCanvasNsView`, `GitGraphCanvasNsView`, `CodeEditorTabView`, `AuroraTerminalWidget`) backed by the portable reducer in `crates/desktop-core` (`ferro-sdk`). Shared tokens use white, zinc neutrals, and Apple blue (`#007aff`) with automatic macOS dark-mode support.

- Overview shows real changes/conflicts, discovered components, dependency counts, and recent commits.
- Architecture uses deterministic Rust Sugiyama DAG layout (`crates/desktop-core/src/dag_layout.rs`) rendered via CoreGraphics (`DagCanvasNsView`), with search, type/external filters, list view, relation evidence, and trusted task-graph inspection beside the canvas.
- Git shows conflicts, unstaged and staged changes, unified & split diffs, commit graph (`GitGraphCanvasNsView`), 3-way merge, code editor + fuzzy finder (`⌘P`), branches, stashes, worktrees, LFS, submodules, signing, and GitHub governance.
- Settings exposes persistent start-page, sidebar, density and motion preferences, plus repository trust, profiles, transports, permissions, plugins, and tool diagnostics.

For post-V1 Ferro migration screens (AuroraTerm Metal 120 Hz, Cloud, Processes + `LocalPreviewWebView` `localhost`-only `WKWebView`, Engines, Workspaces, and companion apps `AuroraTerm.app` + `Worklens Widgets.app`), see `docs/migration-ferro/`.

## Validation

Unit and integration validation runs natively via Rust tests (`crates/desktop-core`, `crates/ui-kit`, `crates/client-sdk`, `crates/runtime`, `ferro-macos-runtime --features preview-webview`), CLI/MCP parity (`tests/service.test.mjs`), multi-app Unix socket tests (`tests/multi-app.test.mjs`), and release macOS bundle signing (`codesign --verify --deep --strict`). Interactive GUI acceptance and live Keychain flows are tracked separately in [acceptance](acceptance.md).
