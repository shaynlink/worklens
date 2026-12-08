# Phase 4 — Overview & Architecture (Moteur DAG Rust + CoreGraphics + Inspector)

Statut : `DONE` (100 %)

## Objectifs
Remplacer `overview.tsx`, `architecture.tsx`, `@xyflow/react`, `elkjs` et `ComponentInspector` par un layout DAG en pur Rust, un canvas vectoriel CoreGraphics dans `ui-kit` et l'inspecteur natif.

## Checklist d'implémentation

- [x] `crates/desktop-core/src/graph_model.rs` : regroupement de composants par répertoire normalisé, déduplication des arêtes & promotion evidence, filtres (`scope`, `ecosystem`, `filter`, `include_vendors`, catégories), plafond `MAX_GRAPH_NODES = 300`, tests unitaires.
- [x] `crates/desktop-core/src/dag_layout.rs` : layout hiérarchique en couches (Sugiyama, bris de cycles DFS, barycentre, direction `RIGHT`, routage d'arêtes, exécution async `spawn_blocking` via `WorklensClient::spawn_blocking`), hit-test nœuds & arêtes.
- [x] `crates/ui-kit/src/graph_canvas.rs` & `graph_draw.rs` : `DagCanvasNsView` CoreGraphics/`NSBezierPath` réutilisable (pan, zoom trackpad/boutons/scroll `0.05..=1.8`, fit-view, hit-test, navigation clavier Tab/Shift+Tab/Échap/+/-/0).
- [x] `pages/overview.rs` : stats diff (`+add / -del`), compteurs staged/unstaged/conflits, table `Apps & Packages`, `Needs Attention` + quick trust, `Recent Activity`, `Storage & Provenance` + bouton `Folder Sizes`.
- [x] `pages/architecture.rs` & `pages/component_inspector.rs` : segment Graph/List, contrôles filtres/vendors/Refresh, `NxTrustNotice`, légende interactive avec compteurs, `Collection sources`, `ComponentInspector` (`component_metadata` cache 30s + Refresh details, SHA/SRI, Nx affected, Dependencies/Used by cliquables, Tasks Nx, `Open Source`).

## Vérification exécutée (2026-11-25)
```sh
cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core \
  -p worklens-ui-kit -p worklens-macos --all-targets -- -D warnings   # 0 errors
cargo test -p worklens-client-sdk -p worklens-desktop-core \
  -p worklens-ui-kit -p worklens-macos                                # 9 passed (8 suites)
ferro build macos --project apps/worklens                             # Built Worklens.app
```
