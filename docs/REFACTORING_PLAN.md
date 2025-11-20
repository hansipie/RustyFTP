# Plan de Refactoring Final - RustyFTP
## Stratégie Hybride Optimale

**Date:** 2025-11-19
**Statut:** Planification - Prêt pour implémentation
**Basé sur:** Synthèse de 4 rapports d'analyse

> **Note:** Ce plan combine le meilleur de `refactor_code.md`, `refactor_claude.md`, `refactor_gemini.md`, et les résultats de `REFACTORING_2025-11-16_macros.md`.

---

## 📊 Contexte et Objectifs

### État Actuel
- **Duplication de code:** ~10.5% après Phase 0 (macros)
- **Duplication structurelle restante:** ~1,500-2,100 lignes
- **Modules affectés:** `ftp_client.rs` (1,420 lignes), `sftp_client.rs` (1,376 lignes), `ftp_transfer.rs` (640 lignes), `sftp_transfer.rs` (617 lignes)

### Objectifs du Refactoring
- 🎯 **Réduire la duplication de ~50%** dans les modules clients
- 🎯 **Éliminer ~2,000 lignes** de code dupliqué
- 🎯 **Améliorer la maintenabilité** avec une architecture claire
- 🎯 **Faciliter l'ajout de nouveaux protocoles**
- 🎯 **Maintenir 100% de parité fonctionnelle**

### Métriques de Succès
- ✅ Duplication < 5% dans modules clients
- ✅ Aucune régression fonctionnelle
- ✅ Tous les tests passent
- ✅ Temps de compilation acceptable (< +20%)

---

## 🗺️ Vue d'Ensemble du Plan

| Phase | Nom | Durée | Impact | Risque | Priorité |
|-------|-----|-------|--------|--------|----------|
| **0** | Macros de validation | ✅ **Fait** | -40 lignes | FAIBLE | - |
| **1** | Command handlers | 2-3h | ~200 lignes | FAIBLE | ⭐⭐⭐⭐⭐ |
| **2** | Protocol trait | 1-2j | Fondation | MOYEN | ⭐⭐⭐⭐ |
| **3** | Transfer protocol | 2-3j | ~700 lignes | MOYEN | ⭐⭐⭐ |
| **4** | REPL unifié | 3-5j | ~1,000 lignes | ÉLEVÉ | ⭐⭐ |
| **TOTAL** | | **2-3 sem** | **~2,000 lignes** | Variable | - |

### Philosophie du Plan

1. **Gains rapides d'abord** - Phase 1 apporte des résultats immédiats
2. **Fondation solide** - Phase 2 pose les bases architecturales
3. **Isolation d'abord** - Phase 3 avant Phase 4 (transferts moins couplés que REPL)
4. **Incrémental** - Chaque phase est testable et déployable indépendamment
5. **Réversible** - Possibilité de s'arrêter à tout moment

---

## ✅ Phase 0: Macros de Validation (COMPLÉTÉ)

**Statut:** ✅ Implémenté le 2025-11-16
**Rapport:** `REFACTORING_2025-11-16_macros.md`

### Résultats
- **Fichier créé:** `src/command_helpers.rs` (28 lignes)
- **Macros:** `validate_args!`, `check_background!`
- **Réduction:** 19.1% → 10.5% duplication (-40 lignes)
- **Compilation:** ✅ Sans erreurs ni warnings

### Bénéfices
- ✅ Code de validation cohérent
- ✅ Réduction du "bruit" avant refactoring structurel
- ✅ Aucune régression

---

## ⭐ Phase 1: Extraction Command Handlers

**Durée:** 2-3 heures
**Impact:** ~200 lignes éliminées
**Risque:** FAIBLE
**Priorité:** ⭐⭐⭐⭐⭐ (HAUTE - Gains rapides)

### Objectif

Extraire les gestionnaires de commandes identiques dans un module partagé pour éliminer la duplication 100% identique entre FTP et SFTP.

### Commandes à Extraire

#### Commandes 100% Identiques
- `jobs` - Affichage et détails des tâches de transfert
- `cancel` - Annulation d'un transfert
- `clear-jobs` - Nettoyage de l'historique
- `save-connection` - Sauvegarde de connexion (avec paramètre protocole)
- `quit` / `exit` / `bye` - Sortie du REPL

### Implémentation

#### 1.1 Créer le Module

**Fichier:** `src/command_handlers.rs`

```rust
use std::sync::Arc;
use colored::Colorize;
use crate::transfer_manager::TransferManager;
use crate::bookmarks::{Protocol, save_bookmark};
use crate::common::{print_jobs, print_job_details};

/// Gère la commande 'jobs [transfer_id]'
/// Affiche la liste des transferts ou les détails d'un transfert spécifique
pub fn handle_jobs(parts: &[String], transfer_manager: &Arc<TransferManager>) {
    if parts.len() == 1 {
        print_jobs(transfer_manager);
    } else if parts.len() == 2 {
        if let Ok(id) = parts[1].parse::<usize>() {
            print_job_details(transfer_manager, id);
        } else {
            eprintln!("{}", "Usage: jobs [transfer_id]".red());
        }
    } else {
        eprintln!("{}", "Usage: jobs [transfer_id]".red());
    }
}

/// Gère la commande 'cancel <transfer_id>'
/// Annule un transfert en arrière-plan
pub fn handle_cancel(parts: &[String], transfer_manager: &Arc<TransferManager>) {
    if parts.len() != 2 {
        eprintln!("{}", "Usage: cancel <transfer_id>".red());
        return;
    }

    if let Ok(id) = parts[1].parse::<usize>() {
        transfer_manager.cancel_transfer(id);
        println!("{}", format!("Transfer {} cancelled", id).yellow());
    } else {
        eprintln!("{}", "Invalid transfer ID".red());
    }
}

/// Gère la commande 'clear-jobs'
/// Nettoie l'historique des transferts terminés
pub fn handle_clear_jobs(transfer_manager: &Arc<TransferManager>) {
    transfer_manager.clear_completed();
    println!("{}", "Completed jobs cleared".green());
}

/// Gère la commande 'save-connection <alias>'
/// Sauvegarde une connexion dans les bookmarks
pub fn handle_save_connection(
    parts: &[String],
    host: &str,
    port: u16,
    user: &str,
    protocol: Protocol,
) -> Result<(), Box<dyn std::error::Error>> {
    if parts.len() != 2 {
        eprintln!("{}", "Usage: save-connection <alias>".red());
        return Ok(());
    }

    let alias = &parts[1];
    save_bookmark(alias, host, port, user, protocol)?;
    println!(
        "{}",
        format!("Connection saved as '{}'", alias).green()
    );

    Ok(())
}

/// Gère les commandes de sortie (quit, exit, bye)
/// Retourne true pour indiquer qu'il faut quitter le REPL
pub fn handle_quit() -> bool {
    println!("{}", "Goodbye!".cyan());
    true // Signal pour sortir de la boucle REPL
}
```

#### 1.2 Déclarer le Module

**Dans:** `src/main.rs` ou `src/lib.rs`

```rust
mod command_handlers;
```

#### 1.3 Utiliser dans les Clients

**Dans:** `src/ftp_client.rs` et `src/sftp_client.rs`

```rust
use crate::command_handlers::{
    handle_jobs, handle_cancel, handle_clear_jobs,
    handle_save_connection, handle_quit
};

// Dans la boucle REPL, remplacer:

"jobs" => {
    handle_jobs(&parts, &transfer_manager);
}

"cancel" => {
    handle_cancel(&parts, &transfer_manager);
}

"clear-jobs" => {
    handle_clear_jobs(&transfer_manager);
}

"save-connection" => {
    if let Err(e) = handle_save_connection(
        &parts, &host, port, &user, Protocol::Ftp  // ou Protocol::Sftp
    ) {
        eprintln!("{}", format!("Error: {}", e).red());
    }
}

"quit" | "exit" | "bye" => {
    if handle_quit() {
        break;
    }
}
```

### Tests de Validation

```bash
# Compiler et vérifier
cargo build

# Tests unitaires (à ajouter)
cargo test command_handlers

# Tests manuels
cargo run -- ftp --host test.rebex.net --user demo
# Tester: jobs, cancel, save-connection, quit
```

### Checklist Phase 1

- [ ] Créer `src/command_handlers.rs`
- [ ] Implémenter les 5 fonctions handler
- [ ] Déclarer le module dans `main.rs`
- [ ] Importer dans `ftp_client.rs`
- [ ] Importer dans `sftp_client.rs`
- [ ] Supprimer code dupliqué dans les deux clients
- [ ] Compiler sans erreurs
- [ ] Tester chaque commande (FTP et SFTP)
- [ ] Commit: "refactor: extract shared command handlers"

### Résultats Attendus

- ✅ ~100 lignes éliminées dans `ftp_client.rs`
- ✅ ~100 lignes éliminées dans `sftp_client.rs`
- ✅ +~80 lignes dans `command_handlers.rs`
- ✅ **Net: -120 lignes**
- ✅ Meilleure testabilité (fonctions isolées)

---

## ⭐⭐ Phase 2: Protocol Trait (Fondation)

**Durée:** 1-2 jours
**Impact:** Fondation pour Phases 3 & 4
**Risque:** MOYEN
**Priorité:** ⭐⭐⭐⭐ (HAUTE - Architecture)

### Objectif

Créer une abstraction de protocole pour unifier les opérations FTP et SFTP, permettant l'écriture de code générique.

### Architecture

Inspirée de `refactor_claude.md` avec types associés pour flexibilité et gestion d'erreurs robuste.

#### 2.1 Créer le Trait Principal

**Fichier:** `src/protocol.rs`

```rust
use std::error::Error;
use crate::listing::FileEntry;

/// Trait principal pour abstraire les opérations de protocole (FTP, SFTP, etc.)
///
/// Ce trait permet d'écrire du code générique qui fonctionne avec n'importe quel
/// protocole de transfert de fichiers.
pub trait ProtocolClient: Send + Sync {
    /// Type d'erreur spécifique au protocole
    type Error: Error + Send + Sync + 'static;

    /// Type de connexion/session
    type Connection: Send;

    // === Gestion de connexion ===

    /// Établit une nouvelle connexion
    fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error>;

    /// Tente de reconnecter après une erreur de connexion
    fn reconnect(
        &mut self,
        conn: &mut Self::Connection,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<(), Self::Error>;

    /// Détermine si une erreur est liée à la connexion
    fn is_connection_error(error: &Self::Error) -> bool;

    // === Navigation de répertoires ===

    /// Liste le contenu d'un répertoire
    fn list_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: Option<&str>,
    ) -> Result<Vec<FileEntry>, Self::Error>;

    /// Retourne le répertoire de travail actuel
    fn get_current_directory(
        &mut self,
        conn: &mut Self::Connection,
    ) -> Result<String, Self::Error>;

    /// Change le répertoire de travail
    fn change_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    // === Opérations sur répertoires ===

    /// Crée un nouveau répertoire
    fn create_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    /// Supprime un répertoire
    fn remove_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    // === Opérations sur fichiers ===

    /// Supprime un fichier
    fn delete_file(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    /// Renomme un fichier ou répertoire
    fn rename(
        &mut self,
        conn: &mut Self::Connection,
        from: &str,
        to: &str,
    ) -> Result<(), Self::Error>;

    /// Retourne la taille d'un fichier distant
    fn get_file_size(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<Option<u64>, Self::Error>;
}
```

#### 2.2 Implémenter pour FTP

**Fichier:** `src/protocol/ftp.rs`

```rust
use suppaftp::{FtpStream, FtpError};
use crate::protocol::ProtocolClient;
use crate::listing::{FileEntry, parse_ftp_line};

/// Client FTP/FTPS
pub struct FtpClient {
    secure: bool,
}

impl FtpClient {
    pub fn new(secure: bool) -> Self {
        Self { secure }
    }
}

impl ProtocolClient for FtpClient {
    type Error = FtpError;
    type Connection = FtpStream;

    fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error> {
        let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;

        // Si secure, activer TLS (simplifié ici)
        // if self.secure {
        //     ftp = ftp.into_secure(TlsConnector::new()?, host)?;
        // }

        ftp.login(user, password)?;
        Ok(ftp)
    }

    fn reconnect(
        &mut self,
        conn: &mut Self::Connection,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<(), Self::Error> {
        eprintln!("Connection lost. Reconnecting...");
        *conn = Self::connect(host, port, user, password)?;
        eprintln!("Reconnected successfully");
        Ok(())
    }

    fn is_connection_error(error: &Self::Error) -> bool {
        matches!(
            error,
            FtpError::ConnectionError(_) | FtpError::SecureError(_)
        )
    }

    fn list_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: Option<&str>,
    ) -> Result<Vec<FileEntry>, Self::Error> {
        let lines = conn.list(path)?;
        let entries = lines
            .iter()
            .filter_map(|line| parse_ftp_line(line))
            .collect();
        Ok(entries)
    }

    fn get_current_directory(
        &mut self,
        conn: &mut Self::Connection,
    ) -> Result<String, Self::Error> {
        conn.pwd()
    }

    fn change_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.cwd(path)
    }

    fn create_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.mkdir(path)
    }

    fn remove_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.rmdir(path)
    }

    fn delete_file(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.rm(path)
    }

    fn rename(
        &mut self,
        conn: &mut Self::Connection,
        from: &str,
        to: &str,
    ) -> Result<(), Self::Error> {
        conn.rename(from, to)
    }

    fn get_file_size(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<Option<u64>, Self::Error> {
        match conn.size(path) {
            Ok(size) => Ok(Some(size)),
            Err(_) => Ok(None),
        }
    }
}
```

#### 2.3 Implémenter pour SFTP

**Fichier:** `src/protocol/sftp.rs`

```rust
use ssh2::{Session, Sftp, Error as SshError};
use std::net::TcpStream;
use std::path::Path;
use crate::protocol::ProtocolClient;
use crate::listing::FileEntry;

/// Client SFTP
pub struct SftpClient;

/// Connexion SFTP (Session + Sftp subsystem)
pub struct SftpConnection {
    pub session: Session,
    pub sftp: Sftp,
}

impl ProtocolClient for SftpClient {
    type Error = SshError;
    type Connection = SftpConnection;

    fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error> {
        let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
        let mut sess = Session::new()?;
        sess.set_tcp_stream(tcp);
        sess.handshake()?;
        sess.userauth_password(user, password)?;

        let sftp = sess.sftp()?;

        Ok(SftpConnection {
            session: sess,
            sftp,
        })
    }

    fn reconnect(
        &mut self,
        conn: &mut Self::Connection,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<(), Self::Error> {
        eprintln!("Connection lost. Reconnecting...");
        *conn = Self::connect(host, port, user, password)?;
        eprintln!("Reconnected successfully");
        Ok(())
    }

    fn is_connection_error(error: &Self::Error) -> bool {
        // SSH errors sont souvent des erreurs de connexion
        true // Simplifié - pourrait être plus granulaire
    }

    fn list_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: Option<&str>,
    ) -> Result<Vec<FileEntry>, Self::Error> {
        let path = Path::new(path.unwrap_or("."));
        let entries = conn.sftp.readdir(path)?
            .into_iter()
            .filter_map(|(path, stat)| {
                let name = path.file_name()?.to_str()?.to_string();
                let size = stat.size.unwrap_or(0);
                let is_dir = stat.is_dir();

                Some(FileEntry {
                    name,
                    size,
                    is_dir,
                    modified: None,
                    permissions: None,
                })
            })
            .collect();

        Ok(entries)
    }

    fn get_current_directory(
        &mut self,
        conn: &mut Self::Connection,
    ) -> Result<String, Self::Error> {
        conn.sftp.realpath(Path::new("."))?
            .to_str()
            .ok_or_else(|| {
                SshError::from_errno(ssh2::ErrorCode::Session(-1))
            })
            .map(|s| s.to_string())
    }

    fn change_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        // SFTP n'a pas de "cwd", on valide juste que le path existe
        conn.sftp.stat(Path::new(path))?;
        Ok(())
    }

    fn create_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.sftp.mkdir(Path::new(path), 0o755)
    }

    fn remove_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.sftp.rmdir(Path::new(path))
    }

    fn delete_file(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error> {
        conn.sftp.unlink(Path::new(path))
    }

    fn rename(
        &mut self,
        conn: &mut Self::Connection,
        from: &str,
        to: &str,
    ) -> Result<(), Self::Error> {
        conn.sftp.rename(
            Path::new(from),
            Path::new(to),
            None,
        )
    }

    fn get_file_size(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<Option<u64>, Self::Error> {
        match conn.sftp.stat(Path::new(path)) {
            Ok(stat) => Ok(stat.size),
            Err(_) => Ok(None),
        }
    }
}
```

#### 2.4 Structure des Modules

```
src/
├── protocol/
│   ├── mod.rs          # Trait ProtocolClient + exports
│   ├── ftp.rs          # Implémentation FtpClient
│   └── sftp.rs         # Implémentation SftpClient
```

**Fichier:** `src/protocol/mod.rs`

```rust
mod ftp;
mod sftp;

pub use ftp::FtpClient;
pub use sftp::{SftpClient, SftpConnection};

// Le trait et sa documentation
pub trait ProtocolClient: Send + Sync {
    // ... (voir 2.1)
}
```

### Macro de Retry Unifiée

**Dans:** `src/protocol/mod.rs`

```rust
/// Macro pour réessayer une opération en cas d'erreur de connexion
///
/// Utilise le trait ProtocolClient pour détecter et gérer les erreurs de connexion
#[macro_export]
macro_rules! protocol_retry {
    ($client:expr, $conn:expr, $host:expr, $port:expr, $user:expr, $pass:expr, $operation:expr) => {{
        let result = $operation;

        if let Err(ref e) = result {
            if <_ as $crate::protocol::ProtocolClient>::is_connection_error(e) {
                match $client.reconnect(&mut $conn, $host, $port, $user, $pass) {
                    Ok(()) => $operation,
                    Err(e) => Err(e),
                }
            } else {
                result
            }
        } else {
            result
        }
    }};
}
```

### Tests de Validation

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ftp_trait_object() {
        // Vérifier que le trait est object-safe
        let _client: Box<dyn ProtocolClient<Error = FtpError, Connection = FtpStream>>
            = Box::new(FtpClient::new(false));
    }

    // Tests d'intégration avec serveur de test
    #[test]
    #[ignore] // Nécessite serveur FTP
    fn test_ftp_connect() {
        // Test avec test.rebex.net
    }
}
```

### Checklist Phase 2

- [ ] Créer `src/protocol/mod.rs` avec trait
- [ ] Créer `src/protocol/ftp.rs` avec implémentation
- [ ] Créer `src/protocol/sftp.rs` avec implémentation
- [ ] Ajouter macro `protocol_retry!`
- [ ] Compiler et vérifier les types
- [ ] Tests unitaires du trait
- [ ] Tests d'intégration (optionnel)
- [ ] Documentation du trait
- [ ] Commit: "feat: add ProtocolClient trait abstraction"

### Résultats Attendus

- ✅ Trait `ProtocolClient` fonctionnel
- ✅ Implémentations FTP et SFTP complètes
- ✅ Fondation pour Phases 3 & 4
- ✅ ~200 lignes de nouveau code (investissement)
- ✅ Pas encore de réduction (payoff dans phases suivantes)

---

## ⭐⭐⭐ Phase 3: Transfer Protocol (Isolation)

**Durée:** 2-3 jours
**Impact:** ~700 lignes éliminées
**Risque:** MOYEN
**Priorité:** ⭐⭐⭐ (MOYENNE - Avant REPL)

### Objectif

Unifier la logique de transfert de fichiers (download/upload, foreground/background, batch) en utilisant une abstraction de protocole de transfert.

### Philosophie

Inspirée de `refactor_gemini.md` (transferts d'abord car moins couplés) avec les détails techniques de `refactor_claude.md`.

### Architecture

#### 3.1 Trait de Transfert

**Fichier:** `src/transfer/protocol.rs`

```rust
use std::io::{Read, Write};
use std::error::Error;

/// Trait pour abstraire les opérations de transfert de fichiers
///
/// Ce trait se concentre uniquement sur la lecture/écriture de fichiers distants,
/// permettant d'unifier la logique de transfert indépendamment du protocole.
pub trait TransferProtocol: Send + Sync + 'static {
    /// Type de connexion
    type Connection: Send;

    /// Type de lecteur pour fichiers distants
    type Reader: Read + Send;

    /// Type d'écrivain pour fichiers distants
    type Writer: Write + Send;

    /// Type d'erreur
    type Error: Error + Send + Sync + 'static;

    /// Établit une connexion pour transfert
    fn connect(
        &self,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error>;

    /// Ouvre un fichier distant en lecture
    fn open_remote_for_read(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Self::Reader, Self::Error>;

    /// Ouvre un fichier distant en écriture
    ///
    /// Si `resume` est true et le fichier existe, reprend à partir de la position actuelle
    fn open_remote_for_write(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
        resume: bool,
    ) -> Result<Self::Writer, Self::Error>;

    /// Retourne la taille d'un fichier distant (pour progression)
    fn get_file_size(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Option<u64>, Self::Error>;

    /// Ferme la connexion proprement
    fn disconnect(&self, conn: Self::Connection) -> Result<(), Self::Error>;
}
```

#### 3.2 Implémentation FTP

**Fichier:** `src/transfer/ftp.rs`

```rust
use suppaftp::{FtpStream, FtpError};
use std::io::{Read, Write};
use crate::transfer::protocol::TransferProtocol;

/// Protocole de transfert FTP
#[derive(Clone)]
pub struct FtpTransferProtocol {
    secure: bool,
}

impl FtpTransferProtocol {
    pub fn new(secure: bool) -> Self {
        Self { secure }
    }
}

/// Wrapper pour lecture FTP avec gestion de la closure
pub struct FtpReader {
    // L'implémentation exacte dépend de l'API suppaftp
    // Peut nécessiter un buffer ou un wrapper
    inner: Box<dyn Read + Send>,
}

impl Read for FtpReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

/// Wrapper pour écriture FTP
pub struct FtpWriter {
    inner: Box<dyn Write + Send>,
}

impl Write for FtpWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

impl TransferProtocol for FtpTransferProtocol {
    type Connection = FtpStream;
    type Reader = FtpReader;
    type Writer = FtpWriter;
    type Error = FtpError;

    fn connect(
        &self,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error> {
        let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;
        ftp.login(user, password)?;
        Ok(ftp)
    }

    fn open_remote_for_read(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Self::Reader, Self::Error> {
        // Note: L'API FTP utilise une closure, donc cette implémentation
        // devra être adaptée selon la version de suppaftp
        // Ceci est un pseudocode
        todo!("Adapter selon l'API FTP - voir ftp_transfer.rs actuel")
    }

    fn open_remote_for_write(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
        resume: bool,
    ) -> Result<Self::Writer, Self::Error> {
        todo!("Adapter selon l'API FTP - voir ftp_transfer.rs actuel")
    }

    fn get_file_size(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Option<u64>, Self::Error> {
        match conn.size(remote_path) {
            Ok(size) => Ok(Some(size)),
            Err(_) => Ok(None),
        }
    }

    fn disconnect(&self, mut conn: Self::Connection) -> Result<(), Self::Error> {
        conn.quit()
    }
}
```

#### 3.3 Implémentation SFTP

**Fichier:** `src/transfer/sftp.rs`

```rust
use ssh2::{Session, Sftp, Error as SshError, File};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use crate::transfer::protocol::TransferProtocol;

/// Protocole de transfert SFTP
#[derive(Clone)]
pub struct SftpTransferProtocol;

/// Connexion SFTP pour transfert
pub struct SftpTransferConnection {
    session: Session,
    sftp: Sftp,
}

impl TransferProtocol for SftpTransferProtocol {
    type Connection = SftpTransferConnection;
    type Reader = File;
    type Writer = File;
    type Error = SshError;

    fn connect(
        &self,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error> {
        let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
        let mut sess = Session::new()?;
        sess.set_tcp_stream(tcp);
        sess.handshake()?;
        sess.userauth_password(user, password)?;

        let sftp = sess.sftp()?;

        Ok(SftpTransferConnection { session: sess, sftp })
    }

    fn open_remote_for_read(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Self::Reader, Self::Error> {
        use std::fs::OpenOptions;
        conn.sftp.open(Path::new(remote_path))
    }

    fn open_remote_for_write(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
        resume: bool,
    ) -> Result<Self::Writer, Self::Error> {
        use std::fs::OpenOptions;

        if resume {
            conn.sftp.open_mode(
                Path::new(remote_path),
                ssh2::OpenFlags::WRITE | ssh2::OpenFlags::APPEND,
                0o644,
                ssh2::OpenType::File,
            )
        } else {
            conn.sftp.create(Path::new(remote_path))
        }
    }

    fn get_file_size(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Option<u64>, Self::Error> {
        match conn.sftp.stat(Path::new(remote_path)) {
            Ok(stat) => Ok(stat.size),
            Err(_) => Ok(None),
        }
    }

    fn disconnect(&self, conn: Self::Connection) -> Result<(), Self::Error> {
        conn.session.disconnect(None, "Closing", None)
    }
}
```

#### 3.4 Fonctions de Transfert Génériques

**Fichier:** `src/transfer/common.rs`

```rust
use std::io::{Read, Write};
use std::fs::{File, OpenOptions};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use crate::transfer::protocol::TransferProtocol;
use crate::transfer_manager::{TransferManager, TransferTask, TransferStatus};

/// Télécharge un fichier en arrière-plan (générique pour tous protocoles)
pub fn background_download<P: TransferProtocol>(
    protocol: P,
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_file: String,
    local_file: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_download(
            &protocol,
            &host,
            port,
            &user,
            &password,
            &remote_file,
            &local_file,
            &task,
        );

        let mut task = task.lock().unwrap();
        match result {
            Ok(_) => {
                task.status = TransferStatus::Completed;
                println!("Download completed: {}", local_file);
            }
            Err(e) => {
                task.status = TransferStatus::Failed(e.to_string());
                eprintln!("Download failed: {}", e);
            }
        }

        manager.notify_completion(task.id);
    });
}

/// Effectue un téléchargement avec gestion de progression
fn perform_download<P: TransferProtocol>(
    protocol: &P,
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_file: &str,
    local_file: &str,
    task: &Arc<Mutex<TransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = protocol.connect(host, port, user, password)?;
    let mut remote = protocol.open_remote_for_read(&conn, remote_file)?;

    let mut local = File::create(local_file)?;

    let mut buffer = vec![0u8; 8192];
    let mut total_bytes = 0u64;

    loop {
        // Vérifier annulation
        {
            let task_lock = task.lock().unwrap();
            if task_lock.cancel_flag.load(Ordering::Relaxed) {
                return Err("Transfer cancelled".into());
            }
        }

        // Lire et écrire
        let bytes_read = remote.read(&mut buffer)?;
        if bytes_read == 0 {
            break; // EOF
        }

        local.write_all(&buffer[..bytes_read])?;
        total_bytes += bytes_read as u64;

        // Mettre à jour progression
        {
            let mut task_lock = task.lock().unwrap();
            task_lock.bytes_transferred = total_bytes;
        }
    }

    protocol.disconnect(conn)?;
    Ok(())
}

/// Upload un fichier en arrière-plan (générique pour tous protocoles)
pub fn background_upload<P: TransferProtocol>(
    protocol: P,
    host: String,
    port: u16,
    user: String,
    password: String,
    local_file: String,
    remote_file: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_upload(
            &protocol,
            &host,
            port,
            &user,
            &password,
            &local_file,
            &remote_file,
            &task,
        );

        let mut task = task.lock().unwrap();
        match result {
            Ok(_) => {
                task.status = TransferStatus::Completed;
                println!("Upload completed: {}", remote_file);
            }
            Err(e) => {
                task.status = TransferStatus::Failed(e.to_string());
                eprintln!("Upload failed: {}", e);
            }
        }

        manager.notify_completion(task.id);
    });
}

/// Effectue un upload avec gestion de progression
fn perform_upload<P: TransferProtocol>(
    protocol: &P,
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    local_file: &str,
    remote_file: &str,
    task: &Arc<Mutex<TransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = protocol.connect(host, port, user, password)?;
    let mut local = File::open(local_file)?;
    let mut remote = protocol.open_remote_for_write(&conn, remote_file, false)?;

    let mut buffer = vec![0u8; 8192];
    let mut total_bytes = 0u64;

    loop {
        // Vérifier annulation
        {
            let task_lock = task.lock().unwrap();
            if task_lock.cancel_flag.load(Ordering::Relaxed) {
                return Err("Transfer cancelled".into());
            }
        }

        let bytes_read = local.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }

        remote.write_all(&buffer[..bytes_read])?;
        total_bytes += bytes_read as u64;

        {
            let mut task_lock = task.lock().unwrap();
            task_lock.bytes_transferred = total_bytes;
        }
    }

    remote.flush()?;
    protocol.disconnect(conn)?;
    Ok(())
}
```

#### 3.5 Refactoriser les Modules Existants

Au lieu de dupliquer la logique dans `ftp_transfer.rs` et `sftp_transfer.rs`, utiliser les fonctions génériques:

**Dans:** `src/ftp_transfer.rs` (simplifié)

```rust
use crate::transfer::ftp::FtpTransferProtocol;
use crate::transfer::common::{background_download, background_upload};

pub fn background_ftp_download(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_file: String,
    local_file: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    let protocol = FtpTransferProtocol::new(false);
    background_download(
        protocol, host, port, user, password,
        remote_file, local_file, task, manager
    );
}

pub fn background_ftp_upload(
    host: String,
    port: u16,
    user: String,
    password: String,
    local_file: String,
    remote_file: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    let protocol = FtpTransferProtocol::new(false);
    background_upload(
        protocol, host, port, user, password,
        local_file, remote_file, task, manager
    );
}

// Idem pour batch transfers
```

**Dans:** `src/sftp_transfer.rs` (simplifié)

```rust
use crate::transfer::sftp::SftpTransferProtocol;
use crate::transfer::common::{background_download, background_upload};

pub fn background_sftp_download(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_file: String,
    local_file: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    let protocol = SftpTransferProtocol;
    background_download(
        protocol, host, port, user, password,
        remote_file, local_file, task, manager
    );
}

// Idem pour upload et batch
```

### Structure Finale Phase 3

```
src/
├── transfer/
│   ├── mod.rs          # Exports
│   ├── protocol.rs     # Trait TransferProtocol
│   ├── ftp.rs          # FtpTransferProtocol
│   ├── sftp.rs         # SftpTransferProtocol
│   └── common.rs       # Fonctions génériques
├── ftp_transfer.rs     # Wrappers simplifiés (API publique)
├── sftp_transfer.rs    # Wrappers simplifiés (API publique)
```

### Checklist Phase 3

- [ ] Créer `src/transfer/protocol.rs` avec trait
- [ ] Créer `src/transfer/ftp.rs` (implémentation)
- [ ] Créer `src/transfer/sftp.rs` (implémentation)
- [ ] Créer `src/transfer/common.rs` (fonctions génériques)
- [ ] Refactoriser `ftp_transfer.rs` pour utiliser `common.rs`
- [ ] Refactoriser `sftp_transfer.rs` pour utiliser `common.rs`
- [ ] Tests unitaires du trait
- [ ] Tests d'intégration (transferts réels)
- [ ] Vérifier compatibilité avec transferts foreground
- [ ] Commit: "feat: unify transfer logic with TransferProtocol trait"

### Résultats Attendus

- ✅ ~400 lignes éliminées dans `ftp_transfer.rs`
- ✅ ~400 lignes éliminées dans `sftp_transfer.rs`
- ✅ +~300 lignes dans `transfer/` (nouveau code générique)
- ✅ **Net: -500 lignes**
- ✅ Logique de transfert unifiée
- ✅ Ajout de nouveaux protocoles facilité

---

## ⭐⭐⭐⭐ Phase 4: REPL Unifié (Consolidation)

**Durée:** 3-5 jours
**Impact:** ~1,000 lignes éliminées
**Risque:** ÉLEVÉ
**Priorité:** ⭐⭐ (MOYENNE - Dernière étape majeure)

### Objectif

Créer une boucle REPL unique qui fonctionne avec n'importe quel protocole via le trait `ProtocolClient` créé en Phase 2.

### Architecture

Inspirée de `refactor_code.md` avec utilisation du trait de Phase 2.

#### 4.1 Moteur REPL Générique

**Fichier:** `src/repl.rs`

```rust
use std::sync::Arc;
use rustyline::{Editor, Result as RustyResult};
use rustyline::error::ReadlineError;
use colored::Colorize;

use crate::protocol::ProtocolClient;
use crate::transfer_manager::TransferManager;
use crate::common::{CommandCompleter, format_prompt, parse_command_line};
use crate::command_handlers;
use crate::listing::{print_simple, print_detailed, sort_entries, SortBy};
use crate::bookmarks::Protocol;

/// Moteur REPL générique fonctionnant avec n'importe quel protocole
pub struct ReplEngine<P: ProtocolClient> {
    /// Client de protocole (FTP, SFTP, etc.)
    protocol: P,

    /// Connexion active
    connection: P::Connection,

    /// Informations de connexion (pour reconnexion)
    host: String,
    port: u16,
    user: String,
    password: String,

    /// Type de protocole (pour bookmarks, etc.)
    protocol_type: Protocol,

    /// Gestionnaire de transferts en arrière-plan
    transfer_manager: Arc<TransferManager>,

    /// Répertoire de travail courant
    current_dir: String,

    /// Éditeur rustyline avec historique
    editor: Editor<CommandCompleter>,

    /// Mode verbose
    verbose: bool,
}

impl<P: ProtocolClient> ReplEngine<P> {
    /// Crée un nouveau moteur REPL
    pub fn new(
        mut protocol: P,
        connection: P::Connection,
        host: String,
        port: u16,
        user: String,
        password: String,
        protocol_type: Protocol,
        verbose: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let transfer_manager = Arc::new(TransferManager::new());

        // Récupérer le répertoire initial
        let current_dir = protocol
            .get_current_directory(&mut connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        // Configurer rustyline
        let mut editor = Editor::<CommandCompleter>::new()?;
        editor.set_helper(Some(CommandCompleter::new(protocol_type)));

        // Charger historique
        let history_file = format!(".rustyftp_{}_history", protocol_type.as_str());
        let _ = editor.load_history(&history_file);

        Ok(Self {
            protocol,
            connection,
            host,
            port,
            user,
            password,
            protocol_type,
            transfer_manager,
            current_dir,
            editor,
            verbose,
        })
    }

    /// Lance la boucle REPL principale
    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        println!("{}", format!("Connected to {} ({})", self.host, self.protocol_type.as_str()).green());
        println!("{}", format!("Current directory: {}", self.current_dir).cyan());
        println!("Type 'help' for available commands\n");

        loop {
            let prompt = format_prompt(self.protocol_type.as_str(), &self.current_dir);

            match self.editor.readline(&prompt) {
                Ok(input) => {
                    let input = input.trim();
                    if input.is_empty() {
                        continue;
                    }

                    self.editor.add_history_entry(input);

                    let parts = parse_command_line(input);
                    if parts.is_empty() {
                        continue;
                    }

                    // Dispatcher les commandes
                    if self.handle_command(&parts)? {
                        break; // Commande quit
                    }
                }
                Err(ReadlineError::Interrupted) => {
                    println!("Use 'quit' to exit");
                    continue;
                }
                Err(ReadlineError::Eof) => {
                    break;
                }
                Err(err) => {
                    eprintln!("Error: {}", err);
                    break;
                }
            }
        }

        // Sauvegarder historique
        let history_file = format!(".rustyftp_{}_history", self.protocol_type.as_str());
        let _ = self.editor.save_history(&history_file);

        Ok(())
    }

    /// Gère une commande et retourne true si on doit quitter
    fn handle_command(&mut self, parts: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
        let cmd = parts[0].as_str();

        match cmd {
            // === Commandes locales (déjà extraites en Phase 1) ===
            "jobs" => {
                command_handlers::handle_jobs(parts, &self.transfer_manager);
            }

            "cancel" => {
                command_handlers::handle_cancel(parts, &self.transfer_manager);
            }

            "clear-jobs" => {
                command_handlers::handle_clear_jobs(&self.transfer_manager);
            }

            "save-connection" => {
                command_handlers::handle_save_connection(
                    parts,
                    &self.host,
                    self.port,
                    &self.user,
                    self.protocol_type,
                )?;
            }

            "quit" | "exit" | "bye" => {
                return Ok(command_handlers::handle_quit());
            }

            "lcd" => {
                crate::common::execute_lcd(parts)?;
            }

            "lpwd" => {
                crate::common::execute_lpwd();
            }

            "lls" => {
                crate::common::execute_lls(parts)?;
            }

            "help" => {
                self.handle_help(parts);
            }

            // === Commandes distantes (utilisent le trait) ===
            "ls" | "list" => {
                self.handle_ls(parts)?;
            }

            "pwd" => {
                self.handle_pwd()?;
            }

            "cd" => {
                self.handle_cd(parts)?;
            }

            "mkdir" => {
                self.handle_mkdir(parts)?;
            }

            "rmdir" => {
                self.handle_rmdir(parts)?;
            }

            "delete" | "rm" => {
                self.handle_delete(parts)?;
            }

            "rename" | "mv" => {
                self.handle_rename(parts)?;
            }

            // === Commandes de transfert ===
            "get" | "download" => {
                self.handle_get(parts)?;
            }

            "put" | "upload" => {
                self.handle_put(parts)?;
            }

            "mget" => {
                self.handle_mget(parts)?;
            }

            "mput" => {
                self.handle_mput(parts)?;
            }

            _ => {
                eprintln!("{}", format!("Unknown command: {}", cmd).red());
                println!("Type 'help' for available commands");
            }
        }

        Ok(false)
    }

    /// Gère la commande 'ls'
    fn handle_ls(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        let mut detailed = false;
        let mut sort_by = SortBy::Name;
        let mut path_arg = None;

        // Parser les options
        for i in 1..parts.len() {
            match parts[i].as_str() {
                "-l" => detailed = true,
                "-S" => sort_by = SortBy::Size,
                "-t" => sort_by = SortBy::Modified,
                arg if !arg.starts_with('-') => path_arg = Some(arg),
                _ => {
                    eprintln!("{}", format!("Unknown option: {}", parts[i]).red());
                    return Ok(());
                }
            }
        }

        let mut entries = self.protocol
            .list_directory(&mut self.connection, path_arg)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        sort_entries(&mut entries, sort_by);

        if detailed {
            print_detailed(&entries);
        } else {
            print_simple(&entries);
        }

        Ok(())
    }

    /// Gère la commande 'pwd'
    fn handle_pwd(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let dir = self.protocol
            .get_current_directory(&mut self.connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", dir);
        self.current_dir = dir;

        Ok(())
    }

    /// Gère la commande 'cd'
    fn handle_cd(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: cd <directory>");

        let path = &parts[1];

        self.protocol
            .change_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        // Mettre à jour current_dir
        self.current_dir = self.protocol
            .get_current_directory(&mut self.connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Changed to: {}", self.current_dir).green());

        Ok(())
    }

    /// Gère la commande 'mkdir'
    fn handle_mkdir(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: mkdir <directory>");

        let path = &parts[1];

        self.protocol
            .create_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Directory created: {}", path).green());

        Ok(())
    }

    /// Gère la commande 'rmdir'
    fn handle_rmdir(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: rmdir <directory>");

        let path = &parts[1];

        self.protocol
            .remove_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Directory removed: {}", path).green());

        Ok(())
    }

    /// Gère la commande 'delete'
    fn handle_delete(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: delete <file>");

        let path = &parts[1];

        self.protocol
            .delete_file(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("File deleted: {}", path).green());

        Ok(())
    }

    /// Gère la commande 'rename'
    fn handle_rename(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 3, "Usage: rename <source> <destination>");

        let from = &parts[1];
        let to = &parts[2];

        self.protocol
            .rename(&mut self.connection, from, to)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Renamed: {} -> {}", from, to).green());

        Ok(())
    }

    /// Gère la commande 'help'
    fn handle_help(&self, parts: &[String]) {
        if parts.len() == 1 {
            crate::help::print_help(self.protocol_type);
        } else {
            crate::help::print_command_help(&parts[1], self.protocol_type);
        }
    }

    /// Gère la commande 'get' (téléchargement)
    fn handle_get(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implémenter avec TransferProtocol de Phase 3
        // Pour l'instant, déléguer aux fonctions existantes
        eprintln!("get: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Gère la commande 'put' (upload)
    fn handle_put(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implémenter avec TransferProtocol de Phase 3
        eprintln!("put: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Gère la commande 'mget' (téléchargement multiple)
    fn handle_mget(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implémenter
        eprintln!("mget: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Gère la commande 'mput' (upload multiple)
    fn handle_mput(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implémenter
        eprintln!("mput: Not yet refactored - use existing implementation");
        Ok(())
    }
}
```

#### 4.2 Utiliser le REPL dans main.rs

**Dans:** `src/main.rs`

```rust
mod repl;
mod protocol;

use protocol::{ProtocolClient, FtpClient, SftpClient};
use repl::ReplEngine;
use bookmarks::Protocol;

fn run_ftp_client(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    secure: bool,
    verbose: bool,
) -> Result<()> {
    let mut protocol = FtpClient::new(secure);
    let connection = FtpClient::connect(host, port, user, password)?;

    let protocol_type = if secure {
        Protocol::Ftps
    } else {
        Protocol::Ftp
    };

    let mut repl = ReplEngine::new(
        protocol,
        connection,
        host.to_string(),
        port,
        user.to_string(),
        password.to_string(),
        protocol_type,
        verbose,
    )?;

    repl.run()?;

    Ok(())
}

fn run_sftp_client(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    verbose: bool,
) -> Result<()> {
    let protocol = SftpClient;
    let connection = SftpClient::connect(host, port, user, password)?;

    let mut repl = ReplEngine::new(
        protocol,
        connection,
        host.to_string(),
        port,
        user.to_string(),
        password.to_string(),
        Protocol::Sftp,
        verbose,
    )?;

    repl.run()?;

    Ok(())
}
```

#### 4.3 Intégration avec Phase 3 (Transferts)

Les commandes `get`, `put`, `mget`, `mput` doivent utiliser le `TransferProtocol` de Phase 3:

```rust
impl<P: ProtocolClient> ReplEngine<P> {
    fn handle_get(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        let (background, _) = check_background!(parts);

        // Créer le TransferProtocol correspondant
        // Note: Nécessite un mapping ProtocolClient -> TransferProtocol
        // Peut être fait via un trait supplémentaire ou match sur type

        if background {
            // Utiliser background_download de Phase 3
        } else {
            // Transfert foreground avec barre de progression
        }

        Ok(())
    }
}
```

### Défis et Solutions

#### Défi 1: Mapping ProtocolClient ↔ TransferProtocol

**Solution:** Ajouter une méthode au trait `ProtocolClient`:

```rust
pub trait ProtocolClient: Send + Sync {
    // ... méthodes existantes ...

    /// Retourne le TransferProtocol correspondant
    fn as_transfer_protocol(&self) -> Box<dyn TransferProtocol</* ... */>>;
}
```

Ou utiliser un enum wrapper:

```rust
pub enum AnyProtocol {
    Ftp(FtpClient),
    Sftp(SftpClient),
}

impl AnyProtocol {
    fn get_transfer_protocol(&self) -> Box<dyn TransferProtocol> {
        match self {
            AnyProtocol::Ftp(client) => Box::new(FtpTransferProtocol::new(client.secure)),
            AnyProtocol::Sftp(_) => Box::new(SftpTransferProtocol),
        }
    }
}
```

#### Défi 2: Gestion d'erreurs hétérogènes

**Solution:** Utiliser `Box<dyn Error>` ou créer un type d'erreur unifié:

```rust
#[derive(Debug)]
pub enum ProtocolError {
    Ftp(FtpError),
    Sftp(SshError),
    Io(std::io::Error),
    Other(String),
}

impl std::error::Error for ProtocolError {}
impl std::fmt::Display for ProtocolError { /* ... */ }
```

### Checklist Phase 4

- [ ] Créer `src/repl.rs` avec `ReplEngine<P>`
- [ ] Implémenter toutes les méthodes `handle_*`
- [ ] Intégrer avec command handlers de Phase 1
- [ ] Intégrer avec TransferProtocol de Phase 3
- [ ] Adapter `main.rs` pour utiliser `ReplEngine`
- [ ] Supprimer boucles REPL dupliquées dans `ftp_client.rs` et `sftp_client.rs`
- [ ] Tests fonctionnels complets (FTP et SFTP)
- [ ] Vérifier parité fonctionnelle à 100%
- [ ] Tests de régression
- [ ] Documentation du REPL générique
- [ ] Commit: "feat: unified REPL engine with ProtocolClient"

### Résultats Attendus

- ✅ ~700 lignes éliminées dans `ftp_client.rs`
- ✅ ~700 lignes éliminées dans `sftp_client.rs`
- ✅ +~400 lignes dans `repl.rs`
- ✅ **Net: -1,000 lignes**
- ✅ Boucle REPL unique
- ✅ Ajout de protocoles trivial (implémenter le trait)
- ✅ Code hautement testable

---

## 📊 Bilan Global du Plan

### Récapitulatif des Phases

| Phase | Durée | Lignes Créées | Lignes Éliminées | Net | Cumul Net |
|-------|-------|---------------|------------------|-----|-----------|
| **0** (Macros) | ✅ Fait | +28 | -40 | **-12** | **-12** |
| **1** (Handlers) | 2-3h | +80 | -200 | **-120** | **-132** |
| **2** (Protocol) | 1-2j | +200 | -0 | **+200** | **+68** |
| **3** (Transfer) | 2-3j | +300 | -800 | **-500** | **-432** |
| **4** (REPL) | 3-5j | +400 | -1400 | **-1000** | **-1432** |
| **TOTAL** | **2-3 sem** | **+1008** | **-2440** | **-1432** | **-1432** |

### Évolution de la Duplication

```
État Initial:        ~60-70% duplication (avant Phase 0)
Après Phase 0:       ~10.5% duplication (macros)
Après Phase 1:       ~9% duplication (command handlers)
Après Phase 2:       ~9% duplication (fondation, pas de réduction)
Après Phase 3:       ~5% duplication (transferts unifiés)
Après Phase 4:       ~2-3% duplication (REPL unifié)
```

### Architecture Finale

```
src/
├── main.rs                 # Point d'entrée, utilise ReplEngine
├── repl.rs                 # ⭐ NOUVEAU - Moteur REPL générique
├── protocol/               # ⭐ NOUVEAU - Abstraction protocoles
│   ├── mod.rs              # Trait ProtocolClient
│   ├── ftp.rs              # Implémentation FTP
│   └── sftp.rs             # Implémentation SFTP
├── transfer/               # ⭐ NOUVEAU - Abstraction transferts
│   ├── mod.rs              # Exports
│   ├── protocol.rs         # Trait TransferProtocol
│   ├── ftp.rs              # Implémentation transfert FTP
│   ├── sftp.rs             # Implémentation transfert SFTP
│   └── common.rs           # Fonctions génériques download/upload
├── command_handlers.rs     # ⭐ NOUVEAU - Handlers communs
├── command_helpers.rs      # ✅ EXISTANT (Phase 0) - Macros validation
├── common.rs               # Utilitaires partagés
├── listing.rs              # Affichage de fichiers
├── transfer_manager.rs     # Gestion transferts arrière-plan
├── bookmarks.rs            # Sauvegarde connexions
├── help.rs                 # Documentation commandes
├── ftp_client.rs           # 🗑️ DÉPRÉCIÉ (logique migrée vers repl.rs)
├── sftp_client.rs          # 🗑️ DÉPRÉCIÉ (logique migrée vers repl.rs)
├── ftp_transfer.rs         # Wrappers publics (API backwards-compatible)
└── sftp_transfer.rs        # Wrappers publics (API backwards-compatible)
```

---

## 🎯 Stratégie d'Exécution

### Option A: Tout en Une Fois (2-3 semaines)

**Avantages:**
- ✅ Architecture finale cohérente
- ✅ Pas de code à moitié refactorisé
- ✅ Momentum maintenu

**Inconvénients:**
- ❌ Branche longue durée
- ❌ Risque de conflits
- ❌ Pas de ROI intermédiaire

**Recommandé pour:** Projet personnel ou petite équipe

### Option B: Phase par Phase (1 phase/semaine)

**Avantages:**
- ✅ Gains rapides visibles (Phase 1 dès semaine 1)
- ✅ Possibilité de s'arrêter à tout moment
- ✅ Feedback utilisateurs entre phases
- ✅ Branches courtes, faciles à review

**Inconvénients:**
- ❌ Plus long au total (~1 mois)
- ❌ Peut perdre le contexte entre phases

**Recommandé pour:** Projet avec utilisateurs actifs

### Option C: Hybride (Phases 1+2, puis 3+4)

**Sprint 1 (1 semaine):**
- Phase 1 (command handlers) - 2-3h
- Phase 2 (protocol trait) - 1-2j
- **Résultat:** Fondation posée, -120 lignes

**Sprint 2 (2 semaines):**
- Phase 3 (transfer protocol) - 2-3j
- Phase 4 (REPL unifié) - 3-5j
- **Résultat:** Architecture complète, -1,500 lignes

**Recommandé pour:** Meilleur équilibre

---

## ⚠️ Risques et Mitigation

### Risques Techniques

| Risque | Probabilité | Impact | Mitigation |
|--------|-------------|--------|------------|
| Régression fonctionnelle | MOYEN | ÉLEVÉ | Tests exhaustifs avant/après chaque phase |
| Augmentation temps compilation | FAIBLE | MOYEN | Profiler avec `cargo build --timings` |
| Complexité trait objects | MOYEN | MOYEN | Utiliser types concrets plutôt que `dyn` si possible |
| Erreurs de type avec génériques | ÉLEVÉ | FAIBLE | Commencer par cas simples, compiler souvent |

### Risques Projet

| Risque | Probabilité | Impact | Mitigation |
|--------|-------------|--------|------------|
| Durée sous-estimée | ÉLEVÉ | MOYEN | Buffer 20% sur estimations |
| Interruptions | MOYEN | ÉLEVÉ | Phases courtes, checkpoints clairs |
| Perte de motivation | FAIBLE | ÉLEVÉ | Gains rapides en Phase 1 |
| Abandonnement mi-parcours | FAIBLE | MOYEN | Chaque phase apporte de la valeur |

### Plan de Rollback

Si une phase échoue ou est trop complexe:

**Phase 1:** Rollback trivial (supprimer `command_handlers.rs`)
**Phase 2:** Garder le trait, ne pas l'utiliser encore
**Phase 3:** Revenir aux fonctions de transfert actuelles
**Phase 4:** Le plus risqué - garder boucles REPL séparées

---

## ✅ Checklist Générale

### Avant de Commencer
- [ ] Lire entièrement ce plan
- [ ] Créer branche `refactor/code-deduplication`
- [ ] Sauvegarder état actuel (tag git)
- [ ] Préparer tests de régression
- [ ] Définir critères de succès

### Pendant le Refactoring
- [ ] Compiler après chaque modification significative
- [ ] Tester manuellement après chaque commande refactorisée
- [ ] Commit atomiques avec messages clairs
- [ ] Ne pas mélanger phases (une à la fois)
- [ ] Documenter décisions architecturales

### Après Chaque Phase
- [ ] Tous les tests passent
- [ ] Compilation sans warnings
- [ ] Tests manuels (FTP et SFTP)
- [ ] Code review (si équipe)
- [ ] Merge dans main (si phase stable)

### À la Fin
- [ ] Documentation mise à jour (README, CLAUDE.md)
- [ ] Benchmarks de performance
- [ ] Annonce des changements (si utilisateurs)
- [ ] Célébrer ! 🎉

---

## 📚 Ressources et Références

### Documentation Rust
- [Trait Objects](https://doc.rust-lang.org/book/ch17-02-trait-objects.html)
- [Associated Types](https://doc.rust-lang.org/book/ch19-03-advanced-traits.html#specifying-placeholder-types-in-trait-definitions-with-associated-types)
- [Generic Types](https://doc.rust-lang.org/book/ch10-00-generics.html)

### Patterns de Design
- Strategy Pattern (via traits)
- Template Method (REPL générique)
- Adapter Pattern (wrappers FTP/SFTP)

### Rapports Source
- `REFACTORING_2025-11-16_macros.md` - Phase 0 implémentée
- `refactor_gemini.md` - Inspiration transferts d'abord
- `refactor_claude.md` - Détails techniques traits
- `refactor_code.md` - Analyse exhaustive
- `refactor_comparison.md` - Comparaison des approches

---

## 🎯 Conclusion

Ce plan de refactoring représente la **synthèse optimale** des 4 stratégies analysées, combinant:

1. ✅ **Pragmatisme** - Gains rapides en Phase 1 (2-3h)
2. ✅ **Fondation solide** - Traits bien conçus en Phase 2
3. ✅ **Isolation d'abord** - Transferts avant REPL (Phase 3 avant 4)
4. ✅ **Progressivité** - Chaque phase apporte de la valeur
5. ✅ **Réversibilité** - Possibilité de s'arrêter à tout moment

### Résultats Attendus

**Quantitatifs:**
- 📉 -1,432 lignes nettes (-50% dans modules clients)
- 📉 Duplication: 60-70% → 2-3%
- ⏱️ Effort: 2-3 semaines

**Qualitatifs:**
- 🎯 Architecture claire et maintenable
- 🔌 Extensibilité (nouveaux protocoles triviaux)
- 🧪 Testabilité (traits mockables)
- 📚 Code plus lisible
- 🚀 Onboarding facilité

### Prochaines Étapes

1. **Immédiat:** Lire ce plan et préparer environnement
2. **Semaine 1:** Phase 1 (gains rapides)
3. **Semaine 1-2:** Phase 2 (fondation)
4. **Semaine 2-3:** Phase 3 (transferts)
5. **Semaine 3-4:** Phase 4 (REPL)

**Prêt à commencer ?** 🚀

---

**Document créé le:** 2025-11-19
**Auteur:** Claude Code (Sonnet 4.5)
**Version:** 1.0 - Plan Final
**Statut:** ✅ Prêt pour implémentation
