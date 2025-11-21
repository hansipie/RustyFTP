# RustyFTP - TODO & Feature Roadmap

Ce fichier sert de suivi pour l'implémentation des améliorations UX et des nouvelles fonctionnalités.

**Légende :**
- ⭐ = Haute priorité
- 🎯 = Priorité moyenne
- 💡 = Nice to have
- ✅ = Complété

---

## ✅ Features Complétées

<details>
<summary>Cliquez pour voir les 19 features terminées</summary>

### 🎨 Visual & Formatting

#### ✅ 1. Coloration syntaxique
- [x] Coloriser prompt, messages de succès/erreur, listings
- **Crate :** `owo-colors` 4.0

#### ✅ 2. Prompt amélioré avec chemin courant
- [x] Format `ftp:/home/user>` avec truncation à 40 caractères

#### ✅ 3. Formatage amélioré des listings
- [x] Module `listing.rs` avec tableau aligné, icônes, tri par nom/taille/date
- [x] Options `-l`, `-S`, `-t`

### ⚡ Productivité

#### ✅ 4. Historique de commandes
- [x] Navigation ↑/↓, sauvegarde dans `~/.rustyftp/history`
- **Crate :** `rustyline` 14.0

#### ✅ 5. Auto-complétion
- [x] Complétion commandes, chemins distants et locaux
- [x] Support des espaces avec guillemets automatiques

#### ✅ 6. Barres de progression
- [x] Pourcentage, vitesse, ETA pour tous les transferts
- [x] Échap pour annuler, Ctrl+B pour arrière-plan
- **Crates :** `indicatif` 0.17, `crossterm` 0.28

#### ✅ 7. Commandes par lots (mget, mput)
- [x] Support wildcards, option `-r` pour récursion (FTP uniquement)
- **Crate :** `glob` 0.3

### 🛠️ Fonctionnalités

#### ✅ 8. Commandes locales (lcd, lpwd, lls)
- [x] Gestion du répertoire local courant

#### ✅ 10. Bookmarks / Connexions sauvegardées
- [x] `save-connection`, `connect`, `list-connections`
- **Crates :** `toml` 0.8, `serde` 1.0

### 🎯 UX Details

#### ✅ 12. Messages contextuels et suggestions
- [x] "Did you mean 'ls'?" avec Jaro-Winkler
- **Crate :** `strsim` 0.11

#### ✅ 13. Confirmations pour actions dangereuses
- [x] Confirmation pour `delete`/`rmdir`, option `-f`

#### ✅ 14. Mode verbose
- [x] Flag `--verbose` et commande `verbose on/off`

#### ✅ 15. Aide contextuelle améliorée
- [x] `help <command>` avec exemples et aliases

### 🚀 Features Avancées

#### ✅ 16. Transfer resume
- [x] Reprise automatique avec Ctrl+B, commande REST pour FTP

#### ✅ 19. Transferts en arrière-plan pour SFTP
- [x] Parité complète avec FTP pour `get/put file &`

### 🔧 Qualité de Code

#### ✅ 20. Tests unitaires
- [x] 60+ tests pour `common.rs`, `listing.rs`, `transfer_manager.rs`
- **Couverture :** ~40-50%

#### ✅ 21. Éliminer les `.unwrap()` dangereux
- [x] Module `mutex_utils.rs` avec `safe_lock()`

#### ✅ 28. Sécurisation des mots de passe
- [x] `Zeroizing<String>` pour nettoyage automatique
- **Crate :** `zeroize` 1.8

</details>

---

## 🚧 Nouvelles Fonctionnalités

### 36. Ajouter support `-r` récursif à `mput` SFTP 🎯
**Priorité :** MOYENNE
**Note :** Parité avec FTP pour les uploads récursifs

- [ ] Parser option `-r` dans `mput` SFTP
- [ ] Utiliser `collect_local_files_recursive()` de `common.rs`
- [ ] Créer répertoires parents sur serveur SFTP

---

### 37. Ajouter commande `stat` à FTP 🎯
**Priorité :** MOYENNE
**Problème :** SFTP a `stat`, FTP non

- [ ] Utiliser `ftp.size()` et parser LIST pour permissions/dates
- [ ] Afficher : Type, Taille, Date de modification

---

## 🔒 Sécurité

### 29. Validation des certificats et host keys ⭐
**Priorité :** HAUTE

- [ ] Options CLI : `--insecure`, `--cert <path>`, `--tls-version`
- [ ] SFTP : Vérification host key avec `~/.rustyftp/known_hosts`
- [ ] FTPS : Validation stricte avec suppaftp

---

### 30. Sanitization des chemins utilisateur 🎯
**Priorité :** MOYENNE

- [ ] Créer `sanitize_path()` pour bloquer `../../../`
- [ ] Tester avec chemins malicieux

---

## 🔧 Qualité de Code

### ✅ 22. Exécuter clippy et corriger warnings
**Statut :** COMPLÉTÉ (2025-11-20)

- [x] `cargo clippy -- -W clippy::all`
- [x] Corrigé ~35 warnings (90 → 58)
- [x] Warnings restants : `unwrap_used` sur mutex locaux, `too_many_arguments`, `needless_borrow`
- [x] Lints strictes déjà présentes dans `main.rs` (`#![warn(clippy::unwrap_used)]`)

---

### 23. Documentation inline (doc comments) ⭐
**Priorité :** HAUTE

- [ ] Doc comments pour structs publiques (`TransferManager`, `FileEntry`, etc.)
- [ ] Doc comments pour fonctions publiques
- [ ] Documentation module-level (`//!`)
- [ ] `cargo doc --open`

---

### 33. Améliorer les messages d'erreur 🎯
**Priorité :** MOYENNE

- [ ] Suggestions contextuelles dans les erreurs
- [ ] `.context()` d'anyhow

---

### 34. CI/CD et automatisation 💡
**Priorité :** BASSE

- [ ] `.github/workflows/ci.yml`
- [ ] Pre-commit hooks

---

### 35. Audit final et nettoyage 🎯
**Priorité :** MOYENNE

- [ ] `cargo audit`, `cargo update`
- [ ] `cargo-udeps` pour code mort

---

## 💡 Features Futures (Nice to Have)

### 9. Mode synchronisation
**Complexité :** Élevée

- [ ] `sync <local_dir> <remote_dir>` bidirectionnel
- [ ] Options `--upload`, `--download`, `--dry-run`
- [ ] Comparaison timestamps/tailles

---

### 11. Logging
- [ ] Flag `--log-file <path>`
- [ ] Commande `log start/stop`
- **Crates :** `tracing`, `tracing-subscriber`

---

### 17. Parallel transfers
**Complexité :** Très élevée

- [ ] Pool de connexions
- [ ] Progress bars multiples

---

### 18. Clipboard integration
- [ ] Commande `copy-path <file>`
- **Crate :** `arboard`

---

## 📦 Dépendances

### Actuelles
```toml
[dependencies]
clap = { version = "4.5", features = ["derive"] }
suppaftp = { version = "6.0", features = ["secure"] }
ssh2 = "0.9"
anyhow = "1.0"
rpassword = "7.3"
owo-colors = "4.0"
rustyline = "14.0"
dirs = "5.0"
indicatif = "0.17"
crossterm = "0.28"
chrono = "0.4"
strsim = "0.11"
serde = { version = "1.0", features = ["derive"] }
toml = "0.8"
glob = "0.3"
zeroize = "1.8"

[dev-dependencies]
tempfile = "3.0"
assert_cmd = "2.0"
predicates = "3.0"
```

---

**Dernière mise à jour :** 2025-11-20
**Status global :** ✅ 19 features complétées
**État compilation :** ✅ Build propre | 62 tests passants
