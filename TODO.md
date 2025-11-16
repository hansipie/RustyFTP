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
- [ ] Auto-complétion des chemins locaux
- [x] Support de la touche Tab

**Crate utilisée :** `rustyline` avec custom `Completer`
**Note :** Auto-complétion des commandes et fichiers/répertoires distants implémentée. Le cache est mis à jour automatiquement après chaque `ls` ou `cd`. Les chemins locaux pourront être ajoutés plus tard.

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
- [ ] Récursion dans sous-dossiers (future enhancement)

**Crate utilisée :** `glob` 0.3
**Implémenté :** Module `pattern.rs` avec matching de patterns personnalisé (* et ?). Commandes `mget` et `mput` dans FTP et SFTP. Liste les fichiers matchant le pattern, affiche une barre de progression pour chaque fichier, et un résumé final (X succeeded, Y failed). Pour `mget`, utilise le pattern matching custom sur les fichiers distants. Pour `mput`, utilise la crate `glob` pour les fichiers locaux.

---

## 🛠️ Fonctionnalités

### ✅ 8. Commandes locales (lcd, lpwd, lls)
- [x] `lcd <path>` - changer le répertoire local courant
- [x] `lpwd` - afficher le répertoire local courant
- [x] `lls [path]` - lister les fichiers locaux
- [x] Maintenir un état du CWD local
- [ ] Intégration avec auto-complétion des paths locaux

**Implémenté :** Utilise `std::env::current_dir()` et `std::env::set_current_dir()`. Coloration des répertoires en bleu.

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

### 💡 14. Mode verbose
- [ ] Flag CLI `--verbose` ou `-v`
- [ ] Commande REPL `verbose on/off` ou `set verbose`
- [ ] Afficher les détails des opérations réseau
- [ ] Afficher les commandes FTP/SFTP envoyées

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
13. 💡 Mode verbose (#14) - optionnel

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

**Dernière mise à jour :** 2025-11-16
**Status global :** ✅ Phase 1 complétée - ✅ Phase 2 complétée (Amélioration UX) - ✅ Phase 3 complétée (Features productivité) - ✅ Phase 4 complétée (Parité FTP/SFTP) - ✅ Transfer resume (#16 complété)
