[Mise à jour — 2025-11-16]
- FTP: transferts en arrière-plan via '&' SANS barre de progression; suivre avec 'jobs'; annuler avec 'cancel <id>'.
- FTP: transferts au premier plan gardent les barres et l'annulation ESC/Ctrl+B.
- SFTP: transferts en arrière-plan non pris en charge (parité à venir).

# Background Transfer Management

RustyFTP supporte maintenant la gestion des transferts en arrière-plan, permettant de télécharger/uploader des fichiers sans bloquer l'interface REPL.

## Vue d'ensemble

Le système de gestion des transferts en arrière-plan est inspiré de l'UX de Claude Code et offre:

- **Transferts non-bloquants**: Les transferts s'exécutent en arrière-plan sans bloquer le REPL
- **Suivi des transferts**: Chaque transfert reçoit un ID unique pour un suivi facile
- **Historique**: Les transferts complétés sont conservés dans l'historique
- **Annulation**: Possibilité d'annuler les transferts en cours
- **Informations détaillées**: Visualisation du progrès, vitesse, ETA, etc.

## Architecture

### Composants principaux

#### `TransferManager`
Le gestionnaire central qui:
- Crée et suit les transferts actifs
- Maintient un historique des transferts complétés
- Attribue des IDs uniques à chaque transfert
- Permet l'annulation des transferts

#### `TransferTask`
Représente un transfert individuel avec:
- ID unique
- Nom et chemin du fichier (local et distant)
- Direction (Upload/Download)
- État (Running, Completed, Failed, Cancelled)
- Informations de progrès (bytes transférés, vitesse, ETA)
- Timestamps (début, fin)
- Messages d'erreur éventuels

#### `ProgressInfo`
Suivi de la progression:
- Bytes transférés / total
- Calcul automatique du pourcentage
- Calcul de la vitesse de transfert
- Estimation du temps restant (ETA)

## Commandes disponibles

### `jobs`
Liste tous les transferts (actifs et récents)

```
ftp> jobs
Transfer Jobs:
────────────────────────────────────────────────────────────────────────────────────────────────────
ID   STATUS       TYPE       FILE                           SIZE            PROGRESS   SPEED
────────────────────────────────────────────────────────────────────────────────────────────────────
1    Running      Download   large-file.zip                 500.00 MB       [████░░░░] 45%         5.20 MB/s
2    Completed    Upload     document.pdf                   2.50 MB         [████████] 100%        -
3    Failed       Download   archive.tar.gz                 1.20 GB         [██░░░░░░] 25%         -
     Error: Connection lost
────────────────────────────────────────────────────────────────────────────────────────────────────
  Summary: Active: 1 | Total: 3 | Use 'jobs <id>' for details | 'cancel <id>' to cancel
```

### `jobs <id>`
Affiche des informations détaillées sur un transfert spécifique

```
ftp> jobs 1
Transfer #1
════════════════════════════════════════════════════════════
  File: large-file.zip
  Direction: Download
  Status: Running
  Remote Path: /files/large-file.zip
  Local Path: large-file.zip
────────────────────────────────────────────────────────────
  Progress: 225.00 MB / 500.00 MB (45%)
  [████████████████░░░░░░░░░░░░░░░░░░░░░░░░] 45%
  Speed: 5.20 MB/s
  ETA: 52s
────────────────────────────────────────────────────────────
  Started: 2025-11-16 14:23:45
  Duration: 43s
════════════════════════════════════════════════════════════
```

### `cancel <id>`
Annule un transfert en cours

```
ftp> cancel 1
Cancelled transfer #1
```

### `clear-jobs`
Nettoie l'historique des transferts complétés/échoués

```
ftp> clear-jobs
Cleared 5 completed transfers from history
```

## États des transferts

### Running (Cyan)
Le transfert est en cours d'exécution

### Completed (Green)
Le transfert s'est terminé avec succès

### Failed (Red)
Le transfert a échoué (avec message d'erreur)

### Cancelled (Yellow)
Le transfert a été annulé par l'utilisateur

## Détails techniques

### Thread Safety
- Utilisation d'`Arc<Mutex<>>` pour le partage sécurisé entre threads
- `AtomicBool` pour les drapeaux d'annulation
- `AtomicUsize` pour la génération d'IDs uniques

### Gestion de la mémoire
- Historique limité aux 50 derniers transferts par défaut
- Auto-nettoyage des anciens transferts
- Possibilité de nettoyer manuellement avec `clear-jobs`

### Calculs de performance

#### Vitesse de transfert
```rust
speed = bytes_transferred / elapsed_time_seconds
```

#### ETA (Estimated Time of Arrival)
```rust
remaining_bytes = total_bytes - bytes_transferred
eta_seconds = remaining_bytes / speed
```

#### Pourcentage
```rust
percent = (bytes_transferred / total_bytes) * 100
```

## Formatage des données

### Tailles de fichiers
Affichage automatique en unités appropriées:
- < 1024 bytes: "500 B"
- < 1 MB: "750.50 KB"
- < 1 GB: "500.25 MB"
- >= 1 GB: "1.50 GB"

### Vitesse de transfert
Format: `{size}/s`
Exemple: "5.20 MB/s"

### Durée
Format adaptatif:
- < 60s: "45s"
- < 1h: "5m 23s"
- >= 1h: "1h 23m 45s"

### Barres de progression

#### Liste des transferts (20 caractères)
```
[████████████░░░░░░░░] 60%
```

#### Détails d'un transfert (40 caractères)
```
[████████████████████████░░░░░░░░░░░░░░░░] 60%
```

## Fonctionnalités à venir

### Phase suivante (TODO)
1. **Exécution réelle en arrière-plan**:
   - Syntaxe `get <file> &` pour lancer un transfert en arrière-plan
   - Thread séparé pour chaque transfert
   - Non-blocage du REPL pendant les transferts

2. **Transferts multiples simultanés**:
   - Support de plusieurs téléchargements en parallèle
   - Limitation configurable du nombre de transferts simultanés

3. **Reprise de transferts**:
   - Sauvegarde de l'état des transferts interrompus
   - Commande `resume <id>` pour reprendre un transfert

4. **Persistance**:
   - Sauvegarde de l'historique sur disque
   - Conservation entre les sessions

5. **Améliorations UI**:
   - Menu interactif pour naviguer dans les transferts (style `/bashes` de Claude Code)
   - Touches fléchées pour navigation
   - Touches rapides (K pour kill, R pour retry, etc.)

## Exemples d'utilisation

### Scénario 1: Téléchargement simple avec suivi
```bash
ftp> get large-file.zip
Downloading large-file.zip [████████░░] 80% | 400MB/500MB | 5.2MB/s | ETA: 19s
# Appuyer sur ESC pour annuler

ftp> jobs
# Voir le statut du transfert
```

### Scénario 2: Transferts multiples (futur)
```bash
ftp> get file1.zip &
Started background transfer #1 (file1.zip)

ftp> get file2.zip &
Started background transfer #2 (file2.zip)

ftp> jobs
# Voir les deux transferts en cours

ftp> cancel 1
# Annuler le premier transfert
```

### Scénario 3: Suivi détaillé
```bash
ftp> jobs 1
# Voir toutes les infos du transfert #1

ftp> jobs
# Liste générale

ftp> clear-jobs
# Nettoyer l'historique
```

## Notes de développement

### Intégration avec les clients FTP/SFTP
Le `TransferManager` est créé lors de l'initialisation de chaque client et est accessible tout au long de la session REPL.

### Code commun
Les fonctions d'affichage (`print_jobs`, `print_job_details`) sont dans le module `common` pour être partagées entre FTP et SFTP.

### Extensibilité
L'architecture permet d'ajouter facilement:
- De nouveaux états de transfert
- Des métriques supplémentaires
- Des options de configuration
- Des notifications d'événements

## Références

- [Claude Code Background Tasks Documentation](https://code.claude.com/docs)
- [CLI Progress Indicators Best Practices](https://clig.dev/)
- [indicatif crate](https://docs.rs/indicatif/) - utilisé pour les barres de progression
- [crossterm crate](https://docs.rs/crossterm/) - utilisé pour la détection des touches
