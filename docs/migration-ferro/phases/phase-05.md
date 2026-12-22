# Phase 5 — Git Studio complet, Code Editor, 3-Way Merge & GitHub Governance

Statut : `DONE` (2026-11-25)

## Objectifs
Porter les 13 vues de `GitPage`, l'éditeur de code natif, la résolution de conflits 3-way, le graphe Git interactif et la gouvernance GitHub.

## Checklist d'implémentation

- [x] `crates/desktop-core/src/syntax.rs` & `git_graph_layout.rs` : coloration syntaxique multi-langages (`tokenize_utf16`), word-diff LCS (`compute_intra_line_diff`) et calcul des rails/branches du graphe Git.
- [x] `apps/worklens/macos/src/pages/git/mod.rs` : Control Bar (`Fetch`/`Pull`/`Push`/`Refresh`), Sidebar 13 vues & badge `Live tracking` relié au `FileWatcher`.
- [x] `apps/worklens/macos/src/pages/git/changes_diff.rs` : Unstaged/Staged/Conflicts, staging granulaire (`stage_file`/`unstage_file`/`stage_all`/`unstage_all`), Commit composer (`amend`, `commit`), Diff unifié & Split intra-line word-diff.
- [x] `apps/worklens/macos/src/pages/git/graph_view.rs` & `crates/ui-kit/src/git_graph_canvas.rs` : `GitGraphCanvas` CoreGraphics (`NSBezierPath`) + filtre + pagination +50 + inspecteur commit & fichiers.
- [x] `apps/worklens/macos/src/pages/git/merge_view.rs` : `conflict_list`, `conflict_details`, résolution 3-way Ours/Theirs/Both (`resolve_conflict`).
- [x] `crates/ui-kit/src/code_editor.rs` & `apps/worklens/macos/src/pages/git/editor_view.rs` : `NSTextView` monospace + gouttière `NSRulerView` numéros de ligne + coloration syntaxique UTF-16 + Fuzzy File Finder (`⌘P`) + `file_read`/`file_write`.
- [x] `apps/worklens/macos/src/pages/git/{tools_repo,tools_infra}.rs` : Reflog History, Rebase, Stash, Branches, Worktrees, LFS, Submodules & Signing/SSH.
- [x] `apps/worklens/macos/src/pages/git/github_governance.rs` : `validate_boundaries`, `github_publish_checks`, `github_post_impact_comment`, `github_dispatch_workflow`, Device Flow OAuth + Keychain.

## Vérification (exécutée le 2026-11-25)
- `rtk cargo clippy --no-deps -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos --all-targets -- -D warnings` → **0 erreur**
- `rtk cargo test -p worklens-client-sdk -p worklens-desktop-core -p worklens-ui-kit -p worklens-macos` → **11 passed (8 suites)**
- `ferro build macos --project apps/worklens` → **Built `target/ferro/macos/debug/Worklens.app`**
