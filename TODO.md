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

### 🎯 3. Formatage amélioré des listings
- [ ] Parser correctement la sortie de `ls` (FTP)
- [ ] Créer un tableau aligné (permissions, taille, date, nom)
- [ ] Ajouter des icônes/symboles pour dossiers vs fichiers (`📁`, `📄`)
- [ ] Implémenter tri par nom/taille/date
- [ ] Option `ls -l` pour format détaillé vs simple

**Crate suggérée :** `prettytable-rs` ou formatage manuel avec `format!`

---

## ⚡ Productivité

### ⭐ 4. Historique de commandes
- [ ] Remplacer le REPL actuel par `rustyline`
- [ ] Navigation avec flèches `↑`/`↓`
- [ ] Sauvegarder l'historique entre sessions
- [ ] Fichier : `~/.rustyftp/history`

**Crate suggérée :** `rustyline` (éditeur readline pour Rust)

### ⭐ 5. Auto-complétion
- [ ] Implémenter `Completer` trait de `rustyline`
- [ ] Auto-complétion des commandes (help, ls, cd, etc.)
- [ ] Auto-complétion des chemins locaux
- [ ] Auto-complétion des chemins distants (cache du dernier `ls`)
- [ ] Support de la touche Tab

**Crate suggérée :** `rustyline` avec custom `Completer`

### ⭐ 6. Barres de progression pour transfers
- [ ] Intégrer `indicatif` pour les progress bars
- [ ] Afficher progression upload/download en pourcentage
- [ ] Afficher vitesse de transfert (KB/s, MB/s)
- [ ] Afficher ETA (temps restant estimé)
- [ ] Implémenter pour `get`/`put` en FTP
- [ ] Implémenter pour `get`/`put` en SFTP

**Crate suggérée :** `indicatif`

### 🎯 7. Commandes par lots (mget, mput)
- [ ] Implémenter `mget <pattern>` pour télécharger plusieurs fichiers
- [ ] Implémenter `mput <pattern>` pour uploader plusieurs fichiers
- [ ] Support des wildcards/globs (`*.txt`, `*.jpg`)
- [ ] Afficher résumé des fichiers transférés
- [ ] Gestion des erreurs individuelles sans bloquer les autres

**Note :** Utiliser `glob` ou regex pour pattern matching

---

## 🛠️ Fonctionnalités

### ⭐ 8. Commandes locales (lcd, lpwd, lls)
- [ ] `lcd <path>` - changer le répertoire local courant
- [ ] `lpwd` - afficher le répertoire local courant
- [ ] `lls [path]` - lister les fichiers locaux
- [ ] Maintenir un état du CWD local
- [ ] Intégration avec auto-complétion des paths locaux

**Note :** Utiliser `std::env::current_dir()` et `std::env::set_current_dir()`

### 💡 9. Mode synchronisation
- [ ] Concevoir l'API de la commande `sync`
- [ ] `sync <local_dir> <remote_dir>` - sync bidirectionnel
- [ ] `sync --upload <local> <remote>` - upload seulement
- [ ] `sync --download <remote> <local>` - download seulement
- [ ] Option `--dry-run` pour prévisualiser
- [ ] Comparer timestamps/tailles pour détecter changements
- [ ] Récursion dans sous-dossiers

**Note :** Feature complexe, à implémenter en dernier

### 🎯 10. Bookmarks / Connexions sauvegardées
- [ ] Créer structure de config : `~/.rustyftp/connections.toml`
- [ ] Format TOML pour sauvegarder host, port, user, protocol
- [ ] Commande `save-connection <name>` dans le REPL
- [ ] `rustyftp connect <name>` pour se connecter rapidement
- [ ] Liste des connexions avec `rustyftp list-connections`
- [ ] Ne PAS sauvegarder les passwords (prompt toujours)

**Crate suggérée :** `toml` ou `serde`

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

### 🎯 12. Messages contextuels et suggestions
- [ ] Détection de typos dans les commandes
- [ ] "Did you mean 'ls'?" pour `lss`, `lks`, etc.
- [ ] Suggestions contextuelles (hints)
- [ ] Utiliser algorithme de distance (Levenshtein)

**Crate suggérée :** `strsim` pour fuzzy matching

### 🎯 13. Confirmations pour actions dangereuses
- [ ] Prompt de confirmation pour `delete`/`rm`
- [ ] Prompt de confirmation pour `rmdir` (si non-vide)
- [ ] Option `--force` ou `-f` pour bypasser
- [ ] Message clair : "Delete 'file.txt'? (y/n)"

### 💡 14. Mode verbose
- [ ] Flag CLI `--verbose` ou `-v`
- [ ] Commande REPL `verbose on/off` ou `set verbose`
- [ ] Afficher les détails des opérations réseau
- [ ] Afficher les commandes FTP/SFTP envoyées

### 🎯 15. Aide contextuelle améliorée
- [ ] `help <command>` pour aide spécifique
- [ ] Exemples d'utilisation pour chaque commande
- [ ] Aliases documentés
- [ ] Format coloré et lisible

---

## 🚀 Features Avancées

### 💡 16. Transfer resume (reprise de transferts)
- [ ] Détection de fichier partiellement téléchargé
- [ ] Support de FTP REST command
- [ ] Option `get --resume <file>`
- [ ] Sauvegarder métadonnées de transfert en cours

**Note :** Complexe, nécessite support serveur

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

## 📋 Plan d'implémentation suggéré

### Phase 1 : Fondations (Haute priorité)
1. ⭐ Coloration syntaxique (#1)
2. ⭐ Rustyline (historique + auto-complétion) (#4, #5)
3. ⭐ Commandes locales lcd/lpwd/lls (#8)
4. ⭐ Prompt amélioré (#2)

### Phase 2 : Amélioration UX (Priorité moyenne)
5. ⭐ Barres de progression (#6)
6. 🎯 Formatage listings (#3)
7. 🎯 Aide contextuelle (#15)
8. 🎯 Confirmations (#13)
9. 🎯 Messages contextuels (#12)

### Phase 3 : Features productivité (Priorité moyenne)
10. 🎯 Bookmarks (#10)
11. 🎯 Commandes par lots mget/mput (#7)
12. 💡 Logging (#11)
13. 💡 Mode verbose (#14)

### Phase 4 : Features avancées (Nice to have)
14. 💡 Mode synchronisation (#9)
15. 💡 Transfer resume (#16)
16. 💡 Parallel transfers (#17)
17. 💡 Clipboard integration (#18)

---

## 📦 Crates à ajouter au Cargo.toml

```toml
[dependencies]
# Existantes
clap = { version = "4.5", features = ["derive"] }
suppaftp = { version = "6.0", features = ["secure"] }
ssh2 = "0.9"
anyhow = "1.0"
rpassword = "7.3"

# À ajouter
owo-colors = "4.0"           # Coloration (#1)
rustyline = "14.0"           # Historique + complétion (#4, #5)
indicatif = "0.17"           # Progress bars (#6)
prettytable-rs = "0.10"      # Tables formatées (#3) [optionnel]
strsim = "0.11"              # Fuzzy matching (#12)
toml = "0.8"                 # Config bookmarks (#10)
serde = { version = "1.0", features = ["derive"] } # Serialization (#10)
tracing = "0.1"              # Logging (#11) [optionnel]
tracing-subscriber = "0.3"   # Logging (#11) [optionnel]
```

---

**Dernière mise à jour :** 2025-11-14
**Status global :** 🚧 Planning phase
