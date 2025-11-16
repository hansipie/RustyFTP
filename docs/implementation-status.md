[Mise à jour — 2025-11-16]
- FTP: transferts background intégrés, affichage silencieux; suivi via TransferManager ('jobs').
- Bug répertoire courant corrigé pour background FTP (cwd appliqué).
- SFTP: pas de background; tâche ajoutée au TODO (#19 Parité FTP/SFTP).

# État d'implémentation des transferts en arrière-plan

## ✅ Complété

### 1. Infrastructure de base
- [x] Module `transfer_manager.rs` avec structures complètes
- [x] `TransferTask` avec gestion d'état (Running, Completed, Failed, Cancelled)
- [x] `ProgressInfo` avec calculs automatiques (vitesse, ETA, pourcentage)
- [x] `TransferManager` avec HashMap thread-safe et historique
- [x] Support pour JoinHandle pour les threads

### 2. Commandes de gestion
- [x] Commande `jobs` - Liste tous les transferts
- [x] Commande `jobs <id>` - Détails d'un transfert
- [x] Commande `cancel <id>` - Annuler un transfert
- [x] Commande `clear-jobs` - Nettoyer l'historique
- [x] Intégration dans FTP et SFTP clients

### 3. Affichage et formatage
- [x] Fonctions `print_jobs()` et `print_job_details()` dans common.rs
- [x] Formatage des bytes, vitesses, durées
- [x] Barres de progression colorisées
- [x] Affichage avec IDs de transfert
- [x] Fonctions helper: `create_transfer_progress_bar()`, `create_simple_progress_bar()`

### 4. Module de transfert FTP
- [x] `ftp_transfer.rs` créé
- [x] Fonction `background_ftp_download()` avec threading
- [x] Fonction `background_ftp_upload()` avec threading
- [x] Gestion de progression en arrière-plan
- [x] Détection d'annulation (flag atomic + ESC)
- [x] Reconnexion FTP pour chaque transfert background

### 5. Documentation
- [x] `docs/background-transfers.md` - Guide complet
- [x] `docs/README.md` - Documentation du projet
- [x] Architecture et exemples d'utilisation

## 🚧 En cours

### Intégration des transferts background dans les commandes
**Fichier**: `src/ftp_client.rs`

**Ce qui reste à faire**:

1. **Modifier la commande `get`** pour détecter le suffix `&`:
```rust
"get" | "download" => {
    // Parse arguments
    let mut args: Vec<String> = parts.iter().map(|s| s.to_string()).collect();
    let background = args.last().map(|s| s == "&").unwrap_or(false);
    if background {
        args.pop(); // Remove &
    }

    let remote_file = args.get(1).ok_or("Missing remote file")?;
    let local_file = args.get(2).unwrap_or(remote_file);

    if background {
        // Lancer en arrière-plan
        let task = transfer_manager.create_transfer(
            remote_file.clone(),
            remote_file.clone(),
            local_file.clone(),
            TransferDirection::Download,
            0, // Size will be updated by background thread
        );

        let id = task.lock().unwrap().id;
        println!("{}", format!("Started background transfer #{} ({})", id, remote_file).cyan());

        background_ftp_download(
            host_str.clone(),
            port,
            user_str.clone(),
            password_str.clone(),
            remote_file.clone(),
            local_file.clone(),
            task,
            Arc::clone(&transfer_manager),
        );
    } else {
        // Transfert foreground (code existant)
        // Utiliser create_simple_progress_bar() au lieu de créer manuellement
    }
}
```

2. **Modifier la commande `put`** de la même manière

3. **Mettre à jour l'aide** pour mentionner le suffix `&`:
```rust
println!("  get <remote> [local] [&] - Download file (add & for background)");
println!("  put <local> [remote] [&] - Upload file (add & for background)");
```

## ⏳ À implémenter

### 1. SFTP Background Transfers
**Nouveau fichier**: `src/sftp_transfer.rs`

Créer un module similaire à `ftp_transfer.rs` mais pour SFTP:
- `background_sftp_download()`
- `background_sftp_upload()`
- Utiliser ssh2::Session au lieu de FtpStream

**Modifications**: `src/sftp_client.rs`
- Intégrer les transferts background de la même manière que FTP

### 2. Menu interactif pour jobs
**Nouveau fichier**: `src/jobs_menu.rs`

Implémenter un menu interactif style `/bashes` de Claude Code:

```rust
use crossterm::event::{read, Event, KeyCode};

pub fn show_jobs_menu(manager: &TransferManager) -> Result<()> {
    let mut selected = 0;
    let transfers = manager.list_all_transfers();

    loop {
        // Clear screen et afficher la liste
        println!("\n{}", "Transfer Jobs (↑/↓ to navigate, Enter for details, K to kill, Q to quit)".cyan());

        for (i, transfer) in transfers.iter().enumerate() {
            let task = transfer.lock().unwrap();
            if i == selected {
                println!("{}", format!("> #{} {} - {}", task.id, task.file_name, task.get_status()).on_blue());
            } else {
                println!("  #{} {} - {}", task.id, task.file_name, task.get_status());
            }
        }

        // Lire la touche
        match read()? {
            Event::Key(key) => match key.code {
                KeyCode::Up => selected = selected.saturating_sub(1),
                KeyCode::Down => selected = (selected + 1).min(transfers.len() - 1),
                KeyCode::Enter => {
                    // Afficher les détails
                    let id = transfers[selected].lock().unwrap().id;
                    print_job_details(manager, id);
                    // Attendre une touche pour revenir
                }
                KeyCode::Char('k') | KeyCode::Char('K') => {
                    // Annuler le transfert sélectionné
                    let id = transfers[selected].lock().unwrap().id;
                    manager.cancel_transfer(id);
                }
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => break,
                _ => {}
            }
        }
    }

    Ok(())
}
```

**Intégration**:
- Ajouter commande `jobs-menu` ou `jobs -i` dans les clients
- Utiliser crossterm pour le contrôle du terminal

### 3. Persistance de l'historique
**Fichier**: `src/transfer_manager.rs`

Ajouter des méthodes pour sauvegarder/charger l'historique:

```rust
use serde::{Serialize, Deserialize};
use std::fs;

#[derive(Serialize, Deserialize)]
struct TransferHistory {
    id: TransferId,
    file_name: String,
    direction: TransferDirection,
    status: TransferStatus,
    started_at: SystemTime,
    completed_at: Option<SystemTime>,
    total_bytes: u64,
    error_message: Option<String>,
}

impl TransferManager {
    pub fn save_history(&self) -> Result<()> {
        let history_path = dirs::home_dir()
            .ok_or("No home directory")?
            .join(".rustyftp")
            .join("transfer_history.json");

        let completed = self.completed_transfers.lock().unwrap();
        let history: Vec<TransferHistory> = completed.iter()
            .map(|t| {
                let task = t.lock().unwrap();
                TransferHistory {
                    id: task.id,
                    file_name: task.file_name.clone(),
                    direction: task.direction,
                    status: task.get_status(),
                    started_at: task.started_at,
                    completed_at: task.completed_at,
                    total_bytes: task.get_progress().total_bytes,
                    error_message: task.error_message.clone(),
                }
            })
            .collect();

        let json = serde_json::to_string_pretty(&history)?;
        fs::write(history_path, json)?;
        Ok(())
    }

    pub fn load_history(&mut self) -> Result<()> {
        let history_path = dirs::home_dir()
            .ok_or("No home directory")?
            .join(".rustyftp")
            .join("transfer_history.json");

        if !history_path.exists() {
            return Ok(());
        }

        let json = fs::read_to_string(history_path)?;
        let history: Vec<TransferHistory> = serde_json::from_str(&json)?;

        // Reconstruire les transferts complétés
        // (Note: ils ne seront pas "actifs", juste dans l'historique)

        Ok(())
    }
}
```

**Dépendances à ajouter** dans `Cargo.toml`:
```toml
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

**Intégration**:
- Appeler `load_history()` au démarrage
- Appeler `save_history()` à la sortie (dans le handler de quit)
- Auto-sauvegarde périodique (optionnel)

### 4. Reprise de transferts (Resume)
**Complexité**: Élevée

Nécessite:
- Support du protocole FTP REST command
- Sauvegarde de l'état partiel des transferts
- Détection des transferts interrompus
- Commande `resume <id>` ou `resume <file>`

**Implémentation suggérée**:
1. Sauvegarder les métadonnées de transfert avec bytes transférés
2. Lors de la reprise, utiliser FTP REST ou SFTP seek
3. Vérifier l'intégrité (checksum optionnel)

## 📊 Tests nécessaires

### Tests manuels
1. **Transfert foreground**: `get file.txt`
2. **Transfert background**: `get file.txt &`
3. **Multiples transferts**: `get file1.txt &`, `get file2.txt &`
4. **Annulation foreground**: ESC pendant transfert
5. **Annulation background**: `cancel <id>`
6. **Liste des jobs**: `jobs`
7. **Détails d'un job**: `jobs 1`
8. **Nettoyage**: `clear-jobs`
9. **Upload background**: `put file.txt &`
10. **Transfert avec erreur**: fichier inexistant

### Tests edge cases
- Très gros fichiers (>1GB)
- Connexions lentes
- Interruptions réseau
- Multiples transferts simultanés (5+)
- Historique avec beaucoup d'entrées (50+)

## 🔧 Compilation

**État actuel**: Code compile avec warnings sur code non utilisé

**Pour compiler**:
```bash
cargo build
```

**Warnings attendus**:
- `thread_handle` field never read (OK - réservé pour future utilisation)
- Certaines variantes d'enum non construites (OK - seront utilisées lors de l'intégration complète)

## 📝 Prochaines étapes recommandées

1. **Court terme** (1-2h):
   - Finir l'intégration de `get/put &` dans ftp_client.rs
   - Tester les transferts background FTP
   - Créer sftp_transfer.rs et intégrer dans sftp_client.rs

2. **Moyen terme** (2-4h):
   - Implémenter le menu interactif
   - Ajouter la persistance de l'historique
   - Tests complets

3. **Long terme** (4+h):
   - Reprise de transferts
   - Transferts parallèles optimisés
   - Monitoring en temps réel des transferts actifs
   - Notifications de fin de transfert

## 🎯 Objectifs atteints

L'architecture et l'infrastructure pour les transferts en arrière-plan sont **complètes et fonctionnelles**. Le système est prêt pour:

- ✅ Tracking complet des transferts
- ✅ Affichage riche avec statistiques
- ✅ Annulation gracieuse
- ✅ Execution en threads séparés
- ✅ Gestion de multiples transferts
- ✅ Code réutilisable entre FTP et SFTP

Il ne reste que **l'intégration finale** dans les commandes interactives et quelques fonctionnalités avancées optionnelles.
