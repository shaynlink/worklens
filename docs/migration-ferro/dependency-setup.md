# Configuration des dépendances : `worklens` ↔ `ferro` ↔ `liliadb`

## Problématique actuelle

1. Dans `worklens`, [crates/runtime/Cargo.toml](../../crates/runtime/Cargo.toml) référence `liliadb` via un chemin relatif local :
   `lilia-db = { path = "../../../liliadb/crates/lilia-db" }`
   Cela échoue dans tout environnement où `liliadb` n'est pas cloné dans le répertoire parent (comme GitHub Actions CI `macos-latest`).
2. Dans `ferro`, [crates/ferro-storage/Cargo.toml](https://github.com/shaynlink/ferro/blob/main/crates/ferro-storage/Cargo.toml) référence `lilia-db` via Git :
   `lilia-db = { git = "https://github.com/shaynlink/liliadb.git", rev = "bd3020dea12ea9430078955ece8bc327af6fd7df" }`
   Alors que le dépôt local `../liliadb` est actuellement sur `357f86e` (`release/v0.2.1`).

## Stratégie retenue (CI reproductible + co-développement local)

### 1. Dans les `Cargo.toml` versionnés (`worklens` et `ferro`)
Utiliser des dépendances Git épinglées par `rev` pour garantir des builds 100 % autonomes en CI :
```toml
# Dans worklens/Cargo.toml [workspace.dependencies] (à partir de la Phase 2)
ferro-sdk = { git = "https://github.com/shaynlink/ferro.git", rev = "<FERRO_REV>" }
ferro-state = { git = "https://github.com/shaynlink/ferro.git", rev = "<FERRO_REV>" }
ferro-macos-runtime = { git = "https://github.com/shaynlink/ferro.git", rev = "<FERRO_REV>" }
lilia-core = { git = "https://github.com/shaynlink/liliadb.git", rev = "<LILIA_REV>" }
lilia-db = { git = "https://github.com/shaynlink/liliadb.git", rev = "<LILIA_REV>" }
lilia-graph = { git = "https://github.com/shaynlink/liliadb.git", rev = "<LILIA_REV>" }
```

### 2. En co-développement local (`.cargo/config.toml` non versionné ou template)
Pour développer simultanément sur `../ferro` (et `../liliadb`) sans devoir pousser chaque commit intermédiaire avant de tester dans `worklens` :
```toml
[patch."https://github.com/shaynlink/ferro.git"]
ferro-sdk = { path = "../ferro/crates/ferro-sdk" }
ferro-state = { path = "../ferro/crates/ferro-state" }
ferro-macos-runtime = { path = "../ferro/crates/ferro-macos-runtime" }

[patch."https://github.com/shaynlink/liliadb.git"]
lilia-core = { path = "../liliadb/crates/lilia-core" }
lilia-db = { path = "../liliadb/crates/lilia-db" }
lilia-graph = { path = "../liliadb/crates/lilia-graph" }
```

> **Important avant push CI** : toute modification sur `ferro` doit être poussée sur `github.com/shaynlink/ferro` et le `rev` mis à jour dans `worklens/Cargo.toml` avant d'exécuter les workflows GitHub Actions.
