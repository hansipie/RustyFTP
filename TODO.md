# RustyFTP - TODO & Feature Roadmap

Ce fichier sert de suivi pour l'implémentation des améliorations UX inspirées de Claude Code.

**Légende :**
- ⭐ = Haute priorité
- 🎯 = Priorité moyenne
- 💡 = Nice to have
- ✅ = Complété
- 🚧 = En cours

---

## 🎨 Visual & Formatting

### ✅ 1. Coloration syntaxique
- [x] Installer et intégrer une crate de coloration (`colored`, `owo-colors`, ou `crossterm`)
- [x] Coloriser le prompt (`ftp>`/`sftp>` en cyan/bleu)
- [x] Messages de succès en vert
- [x] Messages d'erreur en rouge
- [x] Répertoires en bleu dans `ls`
- [x] Fichiers réguliers en blanc dans `ls`
- [x] Tailles de fichiers en jaune/gris

**Crate utilisée :** `owo-colors` 4.0

### ✅ 2. Prompt amélioré avec chemin courant
- [x] Tracker le chemin distant courant
- [x] Afficher dans le prompt : `ftp:/home/user>`
- [x] Implémenter truncation pour chemins longs : `ftp:/.../subdir>`
- [x] Différencier visuel FTP vs SFTP dans le prompt

**Implémenté :** Fonction `format_prompt()` avec truncation à 40 caractères, affichage du chemin courant dans les deux clients

### ✅ 3. Formatage amélioré des listings
- [x] Parser correctement la sortie de `ls` (FTP)
- [x] Créer un tableau aligné (permissions, taille, date, nom)
- [x] Ajouter des icônes/symboles pour dossiers vs fichiers (`📁`, `📄`)
- [x] Implémenter tri par nom/taille/date
- [x] Option `ls -l` pour format détaillé vs simple

**Implémenté :** Module `listing.rs` avec parsing des sorties FTP LIST, formatage en tableau avec colonnes alignées, icônes pour fichiers/dossiers, tri par nom/taille/date. Support des options `-l` (détaillé), `-S` (tri par taille), `-t` (tri par date) pour FTP et SFTP.

---

## ⚡ Productivité

### ✅ 4. Historique de commandes
- [x] Remplacer le REPL actuel par `rustyline`
- [x] Navigation avec flèches `↑`/`↓`
- [x] Sauvegarder l'historique entre sessions
- [x] Fichier : `~/.rustyftp/history`

**Crate utilisée :** `rustyline` 14.0 + `dirs` 5.0

### ✅ 5. Auto-complétion
- [x] Implémenter `Completer` trait de `rustyline`
- [x] Auto-complétion des commandes (help, ls, cd, etc.)
- [x] Auto-complétion des chemins distants (cache du dernier `ls`)
- [x] Auto-complétion des chemins locaux
- [x] Support de la touche Tab

**Crate utilisée :** `rustyline` avec custom `Completer`
**Note :** Auto-complétion complète implémentée pour les commandes, fichiers/répertoires distants ET locaux. Le cache des fichiers distants est mis à jour automatiquement après chaque `ls` ou `cd`. Les chemins locaux sont complétés dynamiquement pour les commandes `lcd`, `lls`, `put`, `upload`, et `mput`. Support des espaces dans les noms de fichiers avec guillemets automatiques.

### ✅ 6. Barres de progression pour transfers
- [x] Intégrer `indicatif` pour les progress bars
- [x] Afficher progression upload/download en pourcentage
- [x] Afficher vitesse de transfert (KB/s, MB/s)
- [x] Afficher ETA (temps restant estimé)
- [x] Implémenter pour `get`/`put` en FTP
- [x] Implémenter pour `get`/`put` en SFTP
- [x] Permettre l'interruption des transferts avec la touche Échap
- [x] Support de Ctrl+B pour mettre un transfert en arrière-plan
- [x] Ajout de la commande `jobs` (historique des transferts - en développement)

**Crate utilisée :** `indicatif` 0.17 + `crossterm` 0.28
**Implémenté :** Barres de progression avec pourcentage, taille des bytes transférés, ETA et vitesse pour tous les transferts FTP et SFTP. Utilise un buffer de 8192 bytes pour des mises à jour fluides. Appuyez sur **Échap** pour annuler un transfert en cours, ou **Ctrl+B** pour le mettre en arrière-plan et continuer à utiliser l'interface pendant le transfert. Le transfert en arrière-plan reprend automatiquement depuis la position actuelle (feature resume #16). La commande `jobs` affiche un message de développement (l'historique complet sera ajouté plus tard).

### ✅ 7. Commandes par lots (mget, mput)
- [x] Implémenter `mget <pattern>` pour télécharger plusieurs fichiers
- [x] Implémenter `mput <pattern>` pour uploader plusieurs fichiers
- [x] Support des wildcards/globs (`*.txt`, `*.jpg`)
- [x] Afficher résumé des fichiers transférés
- [x] Gestion des erreurs individuelles sans bloquer les autres
- [x] Barre de progression pour chaque fichier
- [x] Récursion dans sous-dossiers avec option `-r`

**Crate utilisée :** `glob` 0.3
**Implémenté :** Module `pattern.rs` avec matching de patterns personnalisé (* et ?). Commandes `mget` et `mput` dans FTP et SFTP. Liste les fichiers matchant le pattern, affiche une barre de progression pour chaque fichier, et un résumé final (X succeeded, Y failed). Pour `mget`, utilise le pattern matching custom sur les fichiers distants. Pour `mput`, utilise la crate `glob` pour les fichiers locaux. **Nouveau** : Option `-r` pour `mput` permettant d'uploader récursivement tous les fichiers matchant le pattern dans les sous-répertoires tout en préservant la structure de répertoires sur le serveur distant. Création automatique des répertoires parents sur le serveur.

---

## 🛠️ Fonctionnalités

### ✅ 8. Commandes locales (lcd, lpwd, lls)
- [x] `lcd <path>` - changer le répertoire local courant
- [x] `lpwd` - afficher le répertoire local courant
- [x] `lls [path]` - lister les fichiers locaux
- [x] Maintenir un état du CWD local
- [x] Intégration avec auto-complétion des paths locaux

**Implémenté :** Utilise `std::env::current_dir()` et `std::env::set_current_dir()`. Coloration des répertoires en bleu. Auto-complétion des chemins locaux pour `lcd`, `lls`, `put`, `upload`, et `mput` avec support des répertoires imbriqués et des espaces dans les noms de fichiers.

### 💡 9. Mode synchronisation
- [ ] Concevoir l'API de la commande `sync`
- [ ] `sync <local_dir> <remote_dir>` - sync bidirectionnel
- [ ] `sync --upload <local> <remote>` - upload seulement
- [ ] `sync --download <remote> <local>` - download seulement
- [ ] Option `--dry-run` pour prévisualiser
- [ ] Comparer timestamps/tailles pour détecter changements
- [ ] Récursion dans sous-dossiers

**Note :** Feature complexe, à implémenter en dernier

### ✅ 10. Bookmarks / Connexions sauvegardées
- [x] Créer structure de config : `~/.rustyftp/connections.toml`
- [x] Format TOML pour sauvegarder host, port, user, protocol
- [x] Commande `save-connection <name>` dans le REPL
- [x] `rustyftp connect <name>` pour se connecter rapidement
- [x] Liste des connexions avec `rustyftp list-connections`
- [x] Ne PAS sauvegarder les passwords (prompt toujours)

**Crates utilisées :** `toml` 0.8, `serde` 1.0
**Implémenté :** Module `bookmarks.rs` avec gestion complète des connexions sauvegardées. Commandes CLI: `connect <name>`, `list-connections`, `remove-connection <name>`. Commande REPL: `save-connection <name> [description]`. Support FTP, FTPS et SFTP. Configuration stockée dans `~/.rustyftp/connections.toml`.

### 💡 11. Logging
- [ ] Ajouter flag CLI `--log-file <path>`
- [ ] Intégrer `env_logger` ou `tracing`
- [ ] Logger toutes les commandes envoyées
- [ ] Logger les réponses du serveur
- [ ] Niveaux de log : `--verbose`, `--debug`
- [ ] Commande REPL `log start/stop` pour toggle

**Crate suggérée :** `tracing` + `tracing-subscriber`

---

## 🎯 UX Details (style Claude Code)

### ✅ 12. Messages contextuels et suggestions
- [x] Détection de typos dans les commandes
- [x] "Did you mean 'ls'?" pour `lss`, `lks`, etc.
- [x] Suggestions contextuelles (hints)
- [x] Utiliser algorithme de distance (Jaro-Winkler)

**Crate utilisée :** `strsim` 0.11
**Implémenté :** Fonction `suggest_similar_command()` utilisant l'algorithme Jaro-Winkler avec un seuil de similarité de 0.7. Suggestions automatiques pour les commandes inconnues dans FTP et SFTP.

### ✅ 13. Confirmations pour actions dangereuses
- [x] Prompt de confirmation pour `delete`/`rm`
- [x] Prompt de confirmation pour `rmdir`
- [x] Option `-f` pour bypasser
- [x] Message clair : "Delete 'file.txt'? (y/n)"

**Implémenté :** Fonction `confirm()` dans `common.rs`. Confirmation requise pour `delete` et `rmdir` sauf si l'option `-f` est spécifiée. Support dans FTP et SFTP.

### ✅ 14. Mode verbose
- [x] Flag CLI `--verbose` ou `-v`
- [x] Commande REPL `verbose on/off`
- [x] Afficher les détails des opérations réseau
- [x] Afficher les commandes FTP/SFTP envoyées

**Implémenté :** Module `verbose.rs` avec macros colorées (verbose_cmd!, verbose_resp!, verbose_info!, verbose_err!). Flag CLI `--verbose` ou `-v` disponible pour FTP et SFTP. Commande REPL `verbose on/off` pour activer/désactiver pendant une session. Utilise AtomicBool pour thread-safety. Documentation complète dans le help système.

### ✅ 15. Aide contextuelle améliorée
- [x] `help <command>` pour aide spécifique
- [x] Exemples d'utilisation pour chaque commande
- [x] Aliases documentés
- [x] Format coloré et lisible

**Implémenté :** Module `help.rs` avec documentation détaillée pour chaque commande incluant synopsis, description, options, exemples et aliases. Fonctions `print_ftp_command_help()` et `print_sftp_command_help()`. Support de `help <command>` dans les deux clients.

---

## 🚀 Features Avancées

### ✅ 16. Transfer resume (reprise de transferts)
- [x] Détection de fichier partiellement téléchargé
- [x] Support de FTP REST command
- [x] Reprise automatique lors du passage en arrière-plan avec Ctrl+B
- [x] Gestion de la position de reprise pour downloads et uploads
- [x] Support pour FTP et SFTP
- [x] Mode binaire activé par défaut pour tous les transferts FTP

**Implémenté :** Lorsqu'un transfert est mis en arrière-plan avec Ctrl+B, il reprend automatiquement à partir de la position actuelle au lieu de recommencer depuis le début. Utilise la commande REST pour FTP et seek() pour SFTP. Les fichiers partiels sont conservés et le transfert continue depuis le dernier byte transféré. Tous les transferts FTP utilisent le mode binaire pour assurer la compatibilité avec la reprise et les fichiers binaires (vidéos, images, archives, etc.).

### 💡 17. Parallel transfers
- [ ] Télécharger plusieurs fichiers en parallèle
- [ ] Pool de connexions ou threading
- [ ] Limite configurable de connexions simultanées
- [ ] Progress bars multiples avec `indicatif`

**Note :** Très complexe, à faire en dernier

### 💡 18. Clipboard integration
- [ ] Copier chemins distants dans le clipboard
- [ ] Commande `copy-path <file>`
- [ ] Support multi-plateforme (Windows/Linux/macOS)

**Crate suggérée :** `cli-clipboard` ou `arboard`

---

## 🔄 Parité FTP/SFTP

### ✅ 19. Transferts en arrière-plan pour SFTP
**Problème :** SFTP n'avait pas de transferts en arrière-plan contrairement à FTP
- [x] Créer module `sftp_transfer.rs` (similaire à `ftp_transfer.rs`)
- [x] Implémenter `background_sftp_download()`
- [x] Implémenter `background_sftp_upload()`
- [x] Détecter la syntaxe `&` dans les commandes `get` et `put`
- [x] Passer `remote_dir` aux fonctions de transfert
- [x] Créer nouvelle connexion SSH/SFTP pour chaque transfert en arrière-plan
- [x] Activer l'utilisation du `TransferManager` (actuellement instancié mais inutilisé)
- [x] Rendre fonctionnelles les commandes `jobs`, `cancel`, `clear-jobs` pour SFTP

**Status actuel :**
- ✅ FTP : Transferts en arrière-plan avec `get file &` et `put file &`
- ✅ SFTP : Support `&`, TransferManager utilisé, commandes jobs fonctionnelles
- ✅ FTP : Bug du répertoire courant corrigé (2025-11-16)

**Note :** ✅ COMPLÉTÉ - Parité fonctionnelle totale entre FTP et SFTP

---

## 📋 Plan d'implémentation suggéré

### ✅ Phase 1 : Fondations (Haute priorité) - COMPLÉTÉE
1. ✅ Coloration syntaxique (#1)
2. ✅ Rustyline (historique + auto-complétion) (#4, #5)
3. ✅ Commandes locales lcd/lpwd/lls (#8)
4. ✅ Prompt amélioré (#2)

### Phase 2 : Amélioration UX (Priorité moyenne) - ✅ COMPLÉTÉE
5. ✅ Barres de progression (#6)
6. ✅ Formatage listings (#3)
7. ✅ Aide contextuelle (#15)
8. ✅ Confirmations (#13)
9. ✅ Messages contextuels (#12)

### Phase 3 : Features productivité (Priorité moyenne) - ✅ COMPLÉTÉE
10. ✅ Bookmarks (#10)
11. ✅ Commandes par lots mget/mput (#7)
12. 💡 Logging (#11) - optionnel
13. ✅ Mode verbose (#14)

### Phase 4 : Parité FTP/SFTP (Haute priorité) - ✅ COMPLÉTÉE
14. ✅ Transferts en arrière-plan SFTP (#19)

### Phase 5 : Features avancées (Nice to have)
15. 💡 Mode synchronisation (#9)
16. 💡 Transfer resume (#16)
17. 💡 Parallel transfers (#17)
18. 💡 Clipboard integration (#18)

---

## 📦 Crates à ajouter au Cargo.toml

```toml
[dependencies]
# Actuelles (Phase 1 & 2 partiellement complétées)
clap = { version = "4.5", features = ["derive"] }
suppaftp = { version = "6.0", features = ["secure"] }
ssh2 = "0.9"
anyhow = "1.0"
rpassword = "7.3"
owo-colors = "4.0"           # Coloration (#1) ✅
rustyline = "14.0"           # Historique + complétion (#4, #5) ✅
dirs = "5.0"                 # Home directory pour historique ✅
indicatif = "0.17"           # Progress bars (#6) ✅
crossterm = "0.28"           # Détection touches clavier (#6) ✅
chrono = "0.4"               # Dates pour listings (#3) ✅
strsim = "0.11"              # Fuzzy matching (#12) ✅

# Ajoutées
serde = { version = "1.0", features = ["derive"] } # Serialization (#10) ✅
toml = "0.8"                 # Config bookmarks (#10) ✅
glob = "0.3"                 # Pattern matching (#7) ✅

# Optionnelles (futures)
tracing = "0.1"              # Logging (#11) [optionnel]
tracing-subscriber = "0.3"   # Logging (#11) [optionnel]
```

---

## 🔧 Qualité de Code & Refactoring

**Source :** Revue de qualité de code (2025-11-17)
**Évaluation globale :** 7/10 (Architecture solide, mais dette technique importante)

### ⭐ Phase 1 : Fondations Critiques (1-2 semaines)

#### ✅ 20. Tests unitaires et couverture
**Priorité :** CRITIQUE ✅
**Statut :** COMPLÉTÉ (2025-11-17)

- [x] Ajouter tests pour `common.rs`
  - [x] `parse_command_line()` avec guillemets et échappements
  - [x] `format_prompt()` avec truncation
  - [x] `suggest_similar_command()` avec fuzzy matching
  - [x] `KeyAction` equality
- [x] Ajouter tests pour `listing.rs`
  - [x] `FileEntry::parse_ftp_line()` avec différents formats serveurs
  - [x] `sort_entries()` par nom/taille/date
  - [x] Parsing des permissions UNIX
  - [x] Parsing des dates (différents formats)
  - [x] `format_size()` avec différentes unités (B, KB, MB, GB, TB)
  - [x] `format_date()` avec Some/None
  - [x] Icônes pour fichiers/dossiers
- [x] Ajouter tests pour `transfer_manager.rs`
  - [x] Création et gestion des IDs uniques
  - [x] Transitions d'états (running → completed/failed/cancelled)
  - [x] Annulation de transferts
  - [x] Nettoyage des transferts terminés
  - [x] Thread safety des opérations concurrentes
  - [x] ProgressInfo (percentage, speed, ETA)
  - [x] Helper functions (format_bytes, format_speed, format_duration)
- [ ] Ajouter tests pour `help.rs` (optionnel - fonctions d'affichage)
- [ ] Ajouter tests pour `banner.rs` (optionnel - affichage)
- [ ] Tests d'intégration (avec mock servers) (future)
  - [ ] Commandes FTP de base (ls, cd, get, put)
  - [ ] Commandes SFTP de base
  - [ ] Transferts en arrière-plan
  - [ ] Gestion d'erreurs réseau

**Couverture actuelle :** ~40-50% (60 tests passants)
**Objectif :** 60-80% de couverture de code ✅

**Résultats :**
- 60 tests unitaires passants sans warnings
- Modules testés : `pattern.rs`, `bookmarks.rs`, `common.rs`, `listing.rs`, `transfer_manager.rs`
- Tests couvrent : parsing, formatage, tri, gestion d'états, concurrence

**Crates ajoutées :**
```toml
[dev-dependencies]
tempfile = "3.0"        # Fichiers temporaires pour tests ✅
assert_cmd = "2.0"      # Tests CLI ✅
predicates = "3.0"      # Assertions avancées ✅
```

#### ✅ 21. Éliminer les `.unwrap()` dangereux
**Priorité :** CRITIQUE ✅
**Statut :** COMPLÉTÉ (2025-11-17)

- [x] Créer module `mutex_utils.rs` avec fonction `safe_lock()`
  - [x] Gestion des mutex empoisonnés avec récupération des données
  - [x] Logging des erreurs avec contexte
  - [x] Lifetimes correctement gérés
  - [x] Tests unitaires incluant simulation de poison
- [x] Remplacer `.lock().unwrap()` dans `transfer_manager.rs` (114 → 16 restants dans tests)
- [x] Remplacer `.lock().unwrap()` dans `common.rs` (4 → 0)
- [x] Remplacer `.lock().unwrap()` dans `ftp_transfer.rs` (24 → 0)
- [x] Remplacer `.lock().unwrap()` dans `sftp_transfer.rs` (22 → 0)
- [x] Ajouter clippy lints dans `main.rs`:
  - [x] `#![warn(clippy::unwrap_used)]`
  - [x] `#![warn(clippy::expect_used)]`

**Résultats :**
- Fonction helper `safe_lock()` créée qui :
  - Récupère les données même si le mutex est empoisonné
  - Affiche un warning informatif avec le contexte de l'appel
  - Évite les panics inattendus dans le code de production
- 164 occurrences de `.lock().unwrap()` remplacées par `safe_lock()`
- ~35 occurrences restantes principalement dans les tests (acceptable)
- Tous les tests passent (64/64) sans régression
- Pattern implémenté :
```rust
// Au lieu de:
*self.status.lock().unwrap()

// Maintenant:
*safe_lock(&self.status, "TransferTask::get_status")
```

**Sécurité améliorée :**
- Plus de panic si un thread meurt en tenant un mutex
- Récupération gracieuse des données même en cas de corruption
- Meilleure observabilité avec contexte d'erreur

#### 22. Exécuter clippy et corriger warnings
**Priorité :** HAUTE ⭐

- [ ] Exécuter `cargo clippy -- -W clippy::all`
- [ ] Corriger tous les warnings de niveau "warn"
- [ ] Activer clippy dans CI (si configuré)
- [ ] Ajouter lints strictes dans `main.rs` :
```rust
#![warn(clippy::unwrap_used)]
#![warn(clippy::expect_used)]
#![warn(clippy::panic)]
#![warn(clippy::todo)]
```

#### 23. Documentation inline (doc comments)
**Priorité :** HAUTE ⭐
**Problème :** Aucune documentation inline, difficile à maintenir

- [ ] Ajouter doc comments aux structs publiques
  - [ ] `TransferManager`
  - [ ] `TransferTask`
  - [ ] `FileEntry`
  - [ ] `ProgressInfo`
  - [ ] `Bookmark`
- [ ] Ajouter doc comments aux fonctions publiques
  - [ ] `run_ftp_client()`
  - [ ] `run_sftp_client()`
  - [ ] Toutes les fonctions de `common.rs`
  - [ ] Toutes les fonctions de `listing.rs`
- [ ] Ajouter documentation module-level (`//!`)
  - [ ] Chaque fichier .rs doit avoir un résumé de son rôle
- [ ] Générer la doc et vérifier : `cargo doc --open`
- [ ] Ajouter exemples d'utilisation dans les doc comments importants

**Format attendu :**
```rust
/// Télécharge un fichier depuis le serveur distant
///
/// # Arguments
/// * `remote_file` - Chemin du fichier sur le serveur
/// * `local_file` - Chemin de destination local
///
/// # Returns
/// `Ok(())` en cas de succès, erreur sinon
///
/// # Examples
/// ```no_run
/// download_file("remote.txt", "local.txt")?;
/// ```
pub fn download_file(&mut self, remote_file: &str, local_file: &str) -> Result<()>
```

---

### ⭐ Phase 2 : Refactoring Structurel (2-3 semaines)

#### 24. Créer un trait `FileTransferClient` commun
**Priorité :** CRITIQUE ❌
**Problème :** 70-80% de duplication entre `ftp_client.rs` (1299 lignes) et `sftp_client.rs` (1344 lignes)

- [ ] Concevoir le trait `FileTransferClient`
```rust
pub trait FileTransferClient {
    fn list_files(&mut self, path: Option<&str>) -> Result<Vec<FileEntry>>;
    fn change_directory(&mut self, path: &str) -> Result<String>;
    fn print_working_directory(&self) -> Result<String>;
    fn download_file(&mut self, remote: &str, local: &str, resume: bool) -> Result<()>;
    fn upload_file(&mut self, local: &str, remote: &str, resume: bool) -> Result<()>;
    fn delete_file(&mut self, path: &str) -> Result<()>;
    fn make_directory(&mut self, path: &str) -> Result<()>;
    fn remove_directory(&mut self, path: &str) -> Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> Result<()>;
    fn file_info(&mut self, path: &str) -> Result<FileEntry>;
    fn reconnect(&mut self) -> Result<()>;
}
```

- [ ] Implémenter `FileTransferClient` pour `FtpClient` (wrapper autour de `FtpStream`)
- [ ] Implémenter `FileTransferClient` pour `SftpClient` (wrapper autour de `Session` + `Sftp`)
- [ ] Extraire la logique REPL commune dans `repl.rs`
```rust
pub fn run_repl<C: FileTransferClient>(
    client: &mut C,
    transfer_manager: Arc<TransferManager>,
    // ...
) -> Result<()>
```
- [ ] Migrer les commandes vers le REPL générique
- [ ] Supprimer le code dupliqué des anciens clients
- [ ] Vérifier que tous les tests passent

**Impact estimé :** Réduction de ~1000 lignes de code dupliqué

#### 25. Découper les fonctions monstrueuses
**Priorité :** HAUTE ⭐
**Problème :** `run_ftp_client()` = 1299 lignes, `run_sftp_client()` = 1344 lignes en UNE fonction

- [ ] Extraire le parsing de commandes dans une fonction séparée
```rust
fn parse_command(input: &str) -> Command {
    // Parsing logique
}
```
- [ ] Extraire chaque commande dans une fonction
  - [ ] `handle_ls_command()`
  - [ ] `handle_cd_command()`
  - [ ] `handle_get_command()`
  - [ ] `handle_put_command()`
  - [ ] etc.
- [ ] Créer une structure `ClientSession` pour encapsuler l'état
```rust
struct ClientSession<C: FileTransferClient> {
    client: C,
    current_dir: String,
    editor: Editor<CommandCompleter>,
    transfer_manager: Arc<TransferManager>,
}
```
- [ ] Appliquer le pattern Command ou Strategy pour les commandes

**Objectif :** Fonctions de max 50 lignes (idéal 10-30 lignes)

#### 26. Type d'erreur custom avec `thiserror`
**Priorité :** MOYENNE 🎯
**Problème :** Gestion d'erreurs incohérente, mix de patterns

- [ ] Ajouter `thiserror = "1.0"` dans Cargo.toml
- [ ] Créer `src/error.rs` :
```rust
#[derive(Debug, thiserror::Error)]
pub enum RustyFtpError {
    #[error("FTP error: {0}")]
    Ftp(#[from] FtpError),

    #[error("SFTP error: {0}")]
    Sftp(#[from] ssh2::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Connection error: {0}")]
    Connection(String),

    #[error("Authentication failed")]
    AuthenticationFailed,

    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Transfer cancelled by user")]
    TransferCancelled,

    #[error("Transfer failed: {0}")]
    TransferFailed(String),
}

pub type Result<T> = std::result::Result<T, RustyFtpError>;
```
- [ ] Remplacer `anyhow::Result` par `Result<T>` custom
- [ ] Migrer tous les `.map_err()` vers le nouveau type
- [ ] Améliorer les messages d'erreur utilisateur

#### 27. Restructurer l'arborescence du projet
**Priorité :** BASSE 💡
**Problème :** Tous les fichiers dans `src/` en flat, difficile à naviguer

- [ ] Créer la nouvelle structure :
```
src/
├── clients/
│   ├── mod.rs
│   ├── trait.rs         # FileTransferClient trait
│   ├── ftp.rs
│   └── sftp.rs
├── transfers/
│   ├── mod.rs
│   ├── manager.rs
│   ├── ftp.rs
│   └── sftp.rs
├── ui/
│   ├── mod.rs
│   ├── repl.rs
│   ├── common.rs
│   ├── banner.rs
│   ├── help.rs
│   └── listing.rs
├── config/
│   ├── mod.rs
│   └── bookmarks.rs
├── utils/
│   ├── mod.rs
│   └── pattern.rs
├── error.rs
└── main.rs
```
- [ ] Migrer les fichiers progressivement
- [ ] Mettre à jour les imports
- [ ] Vérifier la compilation

---

### 🎯 Phase 3 : Sécurité & Performance (1-2 semaines)

#### ✅ 28. Sécurisation des mots de passe
**Priorité :** HAUTE ⭐ (Sécurité)
**Statut :** ✅ COMPLÉTÉ

- [x] Ajouter `zeroize = "1.8"` dans Cargo.toml
- [x] Utiliser `Zeroizing<String>` pour les passwords dans main.rs
- [x] Tous les mots de passe utilisent maintenant Zeroizing
- [x] Nettoyage automatique à la fin du scope
- [x] Aucun clonage inutile de passwords
- [x] Audit confirmé : Aucun logging de passwords

**Implémenté :** Tous les mots de passe dans `main.rs` utilisent maintenant `Zeroizing::new()` qui nettoie automatiquement la mémoire lorsque la variable sort du scope. Grâce au trait `Deref`, `Zeroizing<String>` peut être utilisé transparently comme `&str` sans modification des signatures de fonctions existantes. Les mots de passe sont automatiquement effacés de la mémoire après utilisation, réduisant les risques de fuite en cas de dump mémoire ou d'exploitation.

#### 29. Validation des certificats et host keys
**Priorité :** HAUTE ⭐ (Sécurité)
**Problème :** Pas de vérification visible des certificats FTPS/SFTP

- [ ] Ajouter options CLI pour contrôle TLS :
  - [ ] `--insecure` : Skip certificate validation (avec warning)
  - [ ] `--cert <path>` : Custom CA certificate
  - [ ] `--tls-version <version>` : Min TLS version (1.2, 1.3)
- [ ] Pour SFTP : Implémenter vérification host key
  - [ ] Stocker dans `~/.rustyftp/known_hosts`
  - [ ] Prompt utilisateur lors de première connexion
  - [ ] Warning si host key change
- [ ] Pour FTPS : Configurer suppaftp avec validation stricte
- [ ] Documenter les implications de sécurité

#### 30. Sanitization des chemins utilisateur
**Priorité :** MOYENNE 🎯 (Sécurité)
**Problème :** Risque d'injection avec `../../../` dans les chemins

- [ ] Créer fonction `sanitize_path()`
```rust
fn sanitize_path(path: &str) -> Result<String> {
    // Bloquer ".." excessifs
    // Valider caractères dangereux
    // Normaliser le chemin
}
```
- [ ] Appliquer à tous les inputs de chemins avant envoi au serveur
- [ ] Tester avec chemins malicieux
- [ ] Documenter les limitations

#### 31. Optimisation des performances
**Priorité :** MOYENNE 🎯
**Problème :** Lock mutex à chaque buffer read, allocations inutiles

- [ ] Réduire fréquence de lock dans les transferts
```rust
// Au lieu de lock à chaque buffer:
if buffer_count % 10 == 0 {  // Lock tous les 10 buffers
    task.lock().unwrap().update_progress(total_bytes);
}
```
- [ ] Utiliser `Arc<str>` au lieu de `String` pour données immutables partagées
- [ ] Profiler avec `cargo flamegraph` pour identifier bottlenecks
- [ ] Optimiser `FileEntry::parse_ftp_line()` :
  - [ ] Éviter `.collect()` quand possible
  - [ ] Utiliser des iterators
- [ ] Implémenter connection pooling pour transferts batch
  - [ ] Pool de connexions réutilisables
  - [ ] Limite configurable (ex: 5 connexions max)

#### 32. Benchmarks de performance
**Priorité :** BASSE 💡

- [ ] Ajouter `criterion = "0.5"` dans dev-dependencies
- [ ] Créer `benches/transfer_bench.rs`
  - [ ] Benchmark vitesse de transfert vs clients natifs
  - [ ] Benchmark parsing de listings
  - [ ] Benchmark pattern matching
- [ ] Créer `benches/command_bench.rs`
  - [ ] Benchmark temps de complétion
  - [ ] Benchmark parsing de commandes
- [ ] Exécuter : `cargo bench`

---

### 💡 Phase 4 : Polish & Finitions (1 semaine)

#### 33. Améliorer les messages d'erreur
**Priorité :** MOYENNE 🎯

- [ ] Réviser tous les `eprintln!` pour cohérence
- [ ] Ajouter des suggestions dans les erreurs :
```rust
eprintln!("Failed to connect to {}:{}", host, port);
eprintln!("Tip: Check if the server is running and the port is correct");
```
- [ ] Éviter de leak des informations système sensibles
- [ ] Utiliser `.context()` d'anyhow pour enrichir les erreurs

#### 34. CI/CD et automatisation
**Priorité :** BASSE 💡

- [ ] Créer `.github/workflows/ci.yml` (si GitHub)
  - [ ] `cargo test` sur chaque commit
  - [ ] `cargo clippy` avec warnings as errors
  - [ ] `cargo fmt --check`
  - [ ] `cargo audit` pour vulnérabilités
- [ ] Pre-commit hooks locaux
  - [ ] Auto-format avec `rustfmt`
  - [ ] Run clippy
- [ ] Badge de build status dans README

#### 35. Audit final et nettoyage
**Priorité :** MOYENNE 🎯

- [ ] Exécuter `cargo audit` pour vulnérabilités
- [ ] Mettre à jour toutes les dépendances : `cargo update`
- [ ] Vérifier licences des dépendances : `cargo license`
- [ ] Supprimer code mort avec `cargo-udeps`
- [ ] Vérifier `cargo deny` pour politique de dépendances
- [ ] Documenter l'architecture finale dans `docs/ARCHITECTURE.md`

---

## 🔄 Harmonisation FTP/SFTP

**Source :** Comparaison détaillée de `match command.as_str()` (2025-11-20)

### 36. Ajouter support `-r` récursif à `mput` SFTP
**Priorité :** HAUTE ⭐
**Problème :** FTP supporte `mput -r <pattern>` pour uploads récursifs, SFTP non

- [ ] Ajouter parsing de l'option `-r` dans `mput` SFTP (`sftp_client.rs:944-1167`)
- [ ] Importer et utiliser `collect_local_files_recursive()` depuis `common.rs`
- [ ] Implémenter création des répertoires parents sur le serveur SFTP
- [ ] Préserver la structure de répertoires comme dans FTP
- [ ] Tester avec patterns comme `mput -r *.jpg &`

**Impact :** Parité fonctionnelle complète pour les uploads batch

### 37. Ajouter commande `stat` à FTP
**Priorité :** MOYENNE 🎯
**Problème :** SFTP a une commande `stat` pour afficher les métadonnées, FTP non

- [ ] Ajouter `stat` dans la liste des commandes FTP
- [ ] Utiliser `ftp.size()` pour obtenir la taille
- [ ] Parser la sortie de `LIST` pour obtenir permissions/dates
- [ ] Alternativement, utiliser commande FTP `STAT` si supportée
- [ ] Afficher : Type, Taille, Date de modification

**Format attendu :**
```
File: document.pdf
Size: 1234567 bytes
Type: File
Modified: 2025-01-15 10:30
```

### 38. Refactoriser le code commun des commandes
**Priorité :** HAUTE ⭐
**Problème :** Code identique dupliqué entre FTP et SFTP pour plusieurs commandes

**Commandes à extraire dans `common.rs` :**
- [ ] `lcd` - déjà partiellement fait via `execute_lcd()`
- [ ] `lpwd` - déjà partiellement fait via `execute_lpwd()`
- [ ] `lls` - déjà partiellement fait via `execute_lls()`
- [ ] `jobs` - logique identique via `print_jobs()`
- [ ] `cancel` - logique identique
- [ ] `clear-jobs` - logique identique
- [ ] `verbose` - logique identique
- [ ] `help` (sans argument) - différent mais similaire

**Actions :**
- [ ] Créer `execute_jobs()` dans `common.rs`
- [ ] Créer `execute_cancel()` dans `common.rs`
- [ ] Créer `execute_clear_jobs()` dans `common.rs`
- [ ] Créer `execute_verbose()` dans `common.rs`
- [ ] Remplacer le code dupliqué par appels aux fonctions communes

**Impact estimé :** Réduction de ~200-300 lignes de code dupliqué

### 39. Harmoniser la résolution de chemins FTP
**Priorité :** MOYENNE 🎯
**Problème :** SFTP utilise `resolve_path()` pour gérer chemins relatifs/absolus, FTP non

- [ ] Créer fonction `resolve_path()` générique dans `common.rs`
- [ ] Adapter pour FTP (gestion du `/` comme séparateur)
- [ ] Appliquer à toutes les commandes FTP qui prennent un chemin
  - [ ] `ls`
  - [ ] `cd`
  - [ ] `get`/`put`
  - [ ] `delete`/`rm`
  - [ ] `mkdir`/`rmdir`
  - [ ] `rename`/`mv`

**Signature proposée :**
```rust
pub fn resolve_path(current_dir: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{}/{}", current_dir.trim_end_matches('/'), path)
    }
}
```

### 40. Harmoniser la reconnexion après annulation
**Priorité :** BASSE 💡
**Problème :** FTP reconnecte systématiquement après cancel/background, SFTP non

- [ ] Analyser si reconnexion nécessaire pour SFTP après annulation
- [ ] Si oui, implémenter `reconnect_sftp()` après chaque annulation
- [ ] Documenter la différence de comportement si intentionnelle

---

## 📊 Métriques de Qualité

### État Actuel (2025-11-17)
- **Score global :** 7/10
- **Tests :** < 10% de couverture ❌
- **Documentation :** Pas de doc comments ❌
- **Duplication :** ~70-80% entre FTP/SFTP ❌
- **Sécurité :** Basique, amélioration nécessaire ⚠️
- **Performance :** Acceptable, optimisations possibles ⚠️

### Objectifs Post-Refactoring
- **Score global :** 9/10 ✅
- **Tests :** 60-80% de couverture ✅
- **Documentation :** Complète avec exemples ✅
- **Duplication :** < 10% (trait commun) ✅
- **Sécurité :** Password zeroization, cert validation ✅
- **Performance :** Profiled et optimisé ✅

---

## 🔗 Nouvelles Dépendances Suggérées

```toml
[dependencies]
# Sécurité
zeroize = "1.7"              # Nettoyage sécurisé passwords (#28)

# Gestion d'erreurs
thiserror = "1.0"            # Custom error types (#26)

[dev-dependencies]
# Testing
tempfile = "3.0"             # Tests avec fichiers temporaires (#20)
assert_cmd = "2.0"           # Tests CLI end-to-end (#20)
predicates = "3.0"           # Assertions avancées (#20)
mockito = "1.0"              # Mock servers (optionnel) (#20)

# Performance
criterion = "0.5"            # Benchmarks (#32)

# CI/CD tools
cargo-audit = "*"            # Vulnérabilités (#35)
cargo-udeps = "*"            # Dépendances inutilisées (#35)
cargo-deny = "*"             # Politique de dépendances (#35)
```

---

**Dernière mise à jour :** 2025-11-20
**Status global :** ✅ Phase 1-4 Features complétées | ✅ Mode verbose complété | 🚧 Qualité de Code en cours
**État compilation :** ✅ Build propre sans warnings | 62 tests passants
