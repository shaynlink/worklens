# ADR-002 : Monorepo multi-plateforme, multi-applications, bibliothèques, widgets et extensions

- **Statut** : Accepté (2026-11-25)
- **Contexte** : Worklens ne se résume pas à une seule application desktop. Le dépôt contient déjà un moteur partagé (`core`, `runtime`), une CLI + serveur MCP (`cli`), une suite de crates terminal (`aurora-*`), un binaire terminal séparé (`apps/aurora-term`), un système de plugins/engines (`crates/runtime/src/plugins`), et des contrats TypeScript (`packages/contracts`).

## Décision

Le dépôt `worklens` est structuré comme un **monorepo unique polyglotte** capable de construire et livrer plusieurs applications et bibliothèques distinctes autour du même backend `worklens-runtime` :

1. **Couche Backend & Contrats (partagée par tous)** :
   - `crates/core` (`worklens-core`) & `crates/runtime` (`worklens-runtime`) : protocole v1, LiliaDB, Keychain, connecteurs, plugins.
   - `packages/contracts` (`@worklens/contracts`) : maintenu et vérifié (`export-contracts --check`) pour les extensions externes, scripts et futurs widgets/outils JS/TS.
   - `Nx` & `pnpm` : conservés pour orchestrer les tâches polyglottes (Rust/Cargo, Ferro CLI, contrats TS, extensions).

2. **Bibliothèques client réutilisables (`crates/`)** :
   - `crates/client-sdk` (`worklens-client-sdk`) : client Rust léger et typé vers `service.sock` (`transport::{ensure, send}`), utilisable par n'importe quelle app ou extension Rust du workspace.
   - `crates/desktop-core` (`worklens-desktop-core`) : état portable, réducteurs, layout DAG et utilitaires UI sans dépendance OS.
   - `crates/ui-kit` (`worklens-ui-kit`) : composants AppKit réutilisables, canvas graphiques CoreGraphics, thème Light/Dark et moteur `AuroraMetalView` partagé.

3. **Applications distinctes pointant sur le même backend** :
   - `apps/worklens/` : cockpit principal Worklens (`ferro.toml` + `macos/` + placeholders `windows/`, `linux/`).
   - `apps/aurora-term/` : application terminal Metal 120 Hz autonome (`ferro.toml` + `macos/` + mode `--headless` CLI), connectée au backend Worklens via `worklens-client-sdk` (contexte Git, commandes découvertes, secrets).
   - `apps/worklens-widgets/` : application légère **Menu Bar (`NSStatusItem`) & Widgets Desktop HUD** (`ferro.toml` + `macos/`), connectée à `service.sock` pour surveiller Git, agents, processus, ports et CI sans ouvrir le cockpit complet.
   - `crates/cli/` : CLI `worklens` et serveur MCP stdio `rmcp`.

4. **Support multi-plateforme progressif** :
   - macOS est livré en premier (seul runtime actif de Ferro).
   - `ferro.toml` déclare `targets = ["macos", "windows", "linux"]` (avec support dans `ferro-cli` Phase 1), et les dossiers `windows/` et `linux/` sont préparés sans bloquer les builds macOS.

## Conséquences

- `ferro-cli` et `ferro-project` doivent supporter le mode **monorepo multi-apps** (`--project apps/<name>` résolvant le `target/` et `Cargo.toml` du workspace Cargo parent).
- Aucune logique métier dupliquée entre `Worklens`, `AuroraTerm`, `Worklens Widgets` et `CLI/MCP`.
