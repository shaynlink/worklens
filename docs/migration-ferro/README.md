# Migration Worklens : Tauri → Ferro (100 % natif AppKit / Metal)

Ce dossier centralise la gouvernance, les décisions d'architecture, la matrice de parité et le suivi phase par phase de la migration de **Worklens** depuis sa coquille **Tauri v2 + React/WebView** vers une architecture **100 % native Rust + AppKit / Metal** basée sur **[Ferro](https://github.com/shaynlink/ferro)**.

## Principes directeurs

1. **Monorepo polyglotte unifié** : un seul dépôt héberge le moteur backend partagé (`crates/core`, `crates/runtime`, `crates/cli`), les bibliothèques partagées (`crates/client-sdk`, `crates/desktop-core`, `crates/ui-kit`, `crates/aurora-*`, `packages/contracts`), les extensions/plugins et plusieurs applications distinctes pointant vers la même logique backend (`Worklens`, `AuroraTerm`, `Worklens Widgets`, `CLI/MCP`).
2. **Backend partagé inchangé** : `worklens-core` et `worklens-runtime` (`service.sock`, `worklens.lilia`, Keychain macOS, connecteurs Git/GitHub/Cargo/Nx/pnpm/Cloud/Process/Engines) restent l'unique source de vérité.
3. **100 % natif AppKit / Metal** : suppression progressive de la SPA React et de Tauri au profit de vues natives `AppKit` et d'un rendu terminal `Metal` 120 Hz (`aurora-render`). Une **seule exception WebKit isolée** (`LocalPreviewWebView` via `WKWebView`) est conservée dans `DebugToolsDrawer` exclusivement pour prévisualiser `http://localhost:*` / `http://127.0.0.1:*` sans aucun bridge JS/IPC Worklens.
4. **Cible macOS prioritaire, cœur multi-plateforme** : seule la cible macOS est exécutable aujourd'hui dans Ferro ; toutes les crates partagées (`core`, `runtime`, `cli`, `client-sdk`, `desktop-core`, `aurora-*`) restent sans dépendance OS non gardée et les hôtes `windows`/`linux` sont préparés.
5. **Coexistence non destructive jusqu'au cutover** : `apps/desktop/src-tauri` et `apps/desktop/src` restent opérationnels jusqu'à la Phase 9.
6. **Règles de contribution (`AGENTS.md`)** : modules focalisés (< 300 lignes, extraction avant 500 lignes), erreurs typées en Rust, aucune écriture non sollicitée sur les dépôts observés, tokens exclusivement en Keychain, commits signés (`git commit -S`).

## Navigation documentaire

- [STATUS.md](./STATUS.md) — Tableau de bord des phases (0 à 9), métriques, risques et journal chronologique.
- [ADR-001-ferro-native-architecture.md](./ADR-001-ferro-native-architecture.md) — Décision d'architecture AppKit/Metal + exception `WKWebView` `localhost`.
- [ADR-002-monorepo-multi-app-widgets-extensions.md](./ADR-002-monorepo-multi-app-widgets-extensions.md) — Architecture monorepo multi-apps, bibliothèques partagées, extensions et widgets desktop.
- [PARITY_MATRIX.md](./PARITY_MATRIX.md) — Matrice complète de parité Tauri/React → Ferro/AppKit/Metal.
- [FERRO_GAPS.md](./FERRO_GAPS.md) — Extensions requises dans le framework `../ferro`.
- [dependency-setup.md](./dependency-setup.md) — Stratégie de dépendances `worklens` ↔ `ferro` ↔ `liliadb` (CI vs co-développement local).
- `phases/phase-01.md` … `phases/phase-09.md` — Checklists détaillées et critères d'acceptation par phase.
