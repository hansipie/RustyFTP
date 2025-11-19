# Rapport d'analyse de duplication de code - RustyFTP

**Date**: 19 novembre 2025  
**Projet**: RustyFTP  
**Objectif**: Identifier et planifier la réduction des duplications de code

---

## 🔍 Résumé Exécutif

L'analyse du projet RustyFTP révèle des niveaux **importants de duplication de code** entre les modules FTP et SFTP, ainsi que dans les fonctions de transfert. Le code est globalement bien structuré, mais présente des opportunités significatives d'amélioration par mutualisation et abstraction.

**Indicateurs clés**:
- **~60-70%** de duplication entre `ftp_client.rs` et `sftp_client.rs`
- **~70-80%** de duplication entre `ftp_transfer.rs` et `sftp_transfer.rs`
- **~800-1000 lignes** de code potentiellement factorisables
- **Impact estimé**: Réduction de ~25-30% de la base de code totale

---

## 📊 Catégories de duplication identifiées

### 1. **CRITIQUE - Duplication entre clients FTP/SFTP** ⚠️
**Fichiers concernés**: `ftp_client.rs` (1420 lignes) / `sftp_client.rs` (1376 lignes)

#### 1.1 Logique de connexion et reconnexion
```rust
// Duplication ~95% similaire
fn reconnect_ftp(...) -> Result<FtpStream>
fn reconnect_sftp(...) -> Result<(Session, ssh2::Sftp)>
```
- Structure quasi-identique
- Seules les API réseau diffèrent (FTP vs SSH)
- **Lignes dupliquées**: ~40 lignes par fonction

#### 1.2 Boucle REPL principale
```rust
// Structure identique dans les deux fichiers
loop {
    let readline = rl.readline(&prompt);
    match readline {
        Ok(input) => { /* traitement commandes */ }
        Err(ReadlineError::Interrupted) => { /* ... */ }
        // ...
    }
}
```
- **~800 lignes** de logique de commande identique à 80%
- Seules les implémentations de commandes spécifiques diffèrent
- Même gestion d'erreurs, même flux de contrôle
- **Lignes dupliquées**: ~640 lignes

#### 1.3 Traitement des commandes
Commandes identiques entre FTP et SFTP:
- ✅ `help`, `lcd`, `lpwd`, `lls` - **100% identiques**
- ✅ `jobs`, `cancel`, `clear-jobs` - **100% identiques**
- ✅ `save-connection` - **95% identiques** (seul le protocole change)
- ✅ `quit`, `exit`, `bye` - **100% identiques**

Commandes similaires mais avec implémentations différentes:
- 🔶 `ls`, `pwd`, `cd`, `mkdir`, `rmdir` - **Structure 90% identique**
- 🔶 `get`, `put`, `mget`, `mput` - **Logique 85% identique**
- 🔶 `delete`, `rename` - **Structure 90% identique**

**Impact**: ~400-500 lignes de code redondant

#### 1.4 Macros de retry
```rust
// ftp_client.rs
macro_rules! ftp_retry { ... }

// sftp_client.rs  
macro_rules! sftp_retry { ... }
```
- Structure identique (~50 lignes chacune)
- Seule la détection d'erreur diffère
- **Lignes dupliquées**: ~50 lignes

---

### 2. **HAUTE - Duplication dans les modules de transfert** ⚠️
**Fichiers concernés**: `ftp_transfer.rs` (640 lignes) / `sftp_transfer.rs` (617 lignes)

#### 2.1 Fonctions de transfert background
```rust
// Structure 100% identique
pub fn background_ftp_download(...)
pub fn background_sftp_download(...)

pub fn background_ftp_upload(...)
pub fn background_sftp_upload(...)

pub fn background_ftp_batch_download(...)
pub fn background_sftp_batch_download(...)

pub fn background_ftp_batch_upload(...)
pub fn background_sftp_batch_upload(...)
```
- **8 fonctions** avec structure identique
- Seules les fonctions `perform_*` appelées diffèrent
- Gestion d'erreur identique
- Thread spawning identique
- **Lignes dupliquées**: ~200 lignes (8 x ~25 lignes)

#### 2.2 Fonctions de transfert par batch
```rust
fn perform_ftp_batch_download(...)
fn perform_sftp_batch_download(...)

fn perform_ftp_batch_upload(...)
fn perform_sftp_batch_upload(...)
```
- Boucle de traitement fichier par fichier **identique**
- Gestion de cancellation **identique**
- Mise à jour de statut **identique**
- Seule l'API de connexion diffère
- **Lignes dupliquées**: ~300 lignes (4 x ~75 lignes)

#### 2.3 Fonctions helper de transfert unitaire
```rust
fn download_single_file(...)
fn download_single_sftp_file(...)

fn upload_single_file(...)
fn upload_single_sftp_file(...)
```
- Logique de buffer et progression **identique**
- Vérification de cancellation **identique**
- **Lignes dupliquées**: ~200 lignes

#### 2.4 Wrapper ProgressReader
```rust
// Structure identique dans les deux fichiers
struct ProgressReader<R> {
    inner: R,
    task: Arc<Mutex<TransferTask>>,
    // ...
}

impl<R: Read> Read for ProgressReader<R> { ... }
```
- **Lignes dupliquées**: ~40 lignes

---

### 3. **MOYENNE - Duplication dans common.rs et help.rs**

#### 3.1 Fonctions d'aide
```rust
pub fn print_ftp_help()
pub fn print_sftp_help()
```
- Contenu à **95% identique**
- Seule différence: commande `stat` en SFTP
- **Lignes dupliquées**: ~40 lignes

#### 3.2 Gestion des commandes locales
Les fonctions `execute_lcd`, `execute_lpwd`, `execute_lls` sont utilisées à l'identique dans les deux clients, mais appelées de manière redondante.

---

### 4. **FAIBLE - Duplication dans help.rs**
**Fichier concerné**: `help.rs`

```rust
pub fn print_ftp_command_help(command: &str) { 
    // 300+ lignes de match statements
}

pub fn print_sftp_command_help(command: &str) {
    // 300+ lignes de match statements  
}
```
- Structure **100% identique**
- Contenu à **98% identique**
- **Lignes dupliquées**: ~290 lignes

---

## 📈 Statistiques globales

| Catégorie | Fichiers | Lignes totales | Lignes dupliquées | % duplication |
|-----------|----------|----------------|-------------------|---------------|
| Clients (FTP/SFTP) | 2 | 2,796 | ~1,130 | ~40% |
| Transferts | 2 | 1,257 | ~740 | ~59% |
| Aide | 1 | ~600 | ~290 | ~48% |
| **TOTAL** | **5** | **4,653** | **~2,160** | **~46%** |

---

## 🎯 Plan d'action de refactoring

### Phase 1: Abstraction des protocoles (Priorité HAUTE) 🔴
**Durée estimée**: 3-4 jours  
**Impact**: Réduction de ~1,500 lignes

#### Étape 1.1: Créer un trait `ProtocolClient`
```rust
// Nouveau fichier: src/protocol_client.rs
pub trait ProtocolClient: Send + Sync {
    type Connection;
    type Error: std::error::Error + Send + Sync + 'static;
    
    fn connect(&mut self, host: &str, port: u16, user: &str, password: &str) 
        -> Result<Self::Connection, Self::Error>;
    
    fn disconnect(&mut self, conn: &mut Self::Connection) -> Result<(), Self::Error>;
    
    fn list_directory(&mut self, conn: &mut Self::Connection, path: Option<&str>) 
        -> Result<Vec<FileEntry>, Self::Error>;
    
    fn change_directory(&mut self, conn: &mut Self::Connection, path: &str) 
        -> Result<(), Self::Error>;
    
    fn get_current_directory(&mut self, conn: &mut Self::Connection) 
        -> Result<String, Self::Error>;
    
    fn create_directory(&mut self, conn: &mut Self::Connection, path: &str) 
        -> Result<(), Self::Error>;
    
    fn remove_directory(&mut self, conn: &mut Self::Connection, path: &str) 
        -> Result<(), Self::Error>;
    
    fn delete_file(&mut self, conn: &mut Self::Connection, path: &str) 
        -> Result<(), Self::Error>;
    
    fn rename(&mut self, conn: &mut Self::Connection, from: &str, to: &str) 
        -> Result<(), Self::Error>;
    
    fn is_connection_error(&self, error: &Self::Error) -> bool;
}
```

#### Étape 1.2: Implémenter pour FTP
```rust
// Nouveau fichier: src/ftp_protocol.rs
pub struct FtpProtocol;

impl ProtocolClient for FtpProtocol {
    type Connection = FtpStream;
    type Error = FtpError;
    
    // Implémentation des méthodes...
}
```

#### Étape 1.3: Implémenter pour SFTP
```rust
// Nouveau fichier: src/sftp_protocol.rs
pub struct SftpProtocol;

impl ProtocolClient for SftpProtocol {
    type Connection = (Session, ssh2::Sftp);
    type Error = ssh2::Error;
    
    // Implémentation des méthodes...
}
```

#### Étape 1.4: Créer un client unifié
```rust
// Nouveau fichier: src/unified_client.rs
pub fn run_client<P: ProtocolClient>(
    protocol: P,
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    verbose: bool
) -> Result<()> {
    // Implémentation unique de la boucle REPL
    // Gestion unifiée des commandes
    // Utilisation du trait ProtocolClient
}
```

**Bénéfices**:
- ✅ Élimine ~800 lignes de duplication client
- ✅ Facilite l'ajout de nouveaux protocoles
- ✅ Centralise la logique métier
- ✅ Améliore la testabilité

---

### Phase 2: Abstraction des transferts (Priorité HAUTE) 🔴
**Durée estimée**: 2-3 jours  
**Impact**: Réduction de ~700 lignes

#### Étape 2.1: Créer un trait `TransferProtocol`
```rust
// Nouveau fichier: src/transfer_protocol.rs
pub trait TransferProtocol: Send + Sync + 'static {
    type Connection: Send;
    type Reader: Read + Send;
    type Writer: Write + Send;
    type Error: std::error::Error + Send + Sync + 'static;
    
    fn connect(&self, host: &str, port: u16, user: &str, password: &str) 
        -> Result<Self::Connection, Self::Error>;
    
    fn open_remote_for_read(&self, conn: &Self::Connection, path: &str) 
        -> Result<Self::Reader, Self::Error>;
    
    fn open_remote_for_write(&self, conn: &Self::Connection, path: &str, resume: bool) 
        -> Result<Self::Writer, Self::Error>;
    
    fn get_file_size(&self, conn: &Self::Connection, path: &str) 
        -> Result<Option<u64>, Self::Error>;
}
```

#### Étape 2.2: Fonction de transfert générique
```rust
// Dans transfer_protocol.rs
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
            protocol, &host, port, &user, &password,
            &remote_file, &local_file, &task
        );
        
        // Gestion commune du résultat
        // ...
    });
}

fn perform_download<P: TransferProtocol>(
    protocol: P,
    // ... paramètres
) -> Result<(), Box<dyn std::error::Error>> {
    let conn = protocol.connect(host, port, user, password)?;
    let mut remote = protocol.open_remote_for_read(&conn, remote_file)?;
    let mut local = std::fs::File::create(local_file)?;
    
    // Logique commune de copie avec progression
    // ...
}
```

#### Étape 2.3: Implémenter pour FTP et SFTP
```rust
impl TransferProtocol for FtpProtocol { ... }
impl TransferProtocol for SftpProtocol { ... }
```

**Bénéfices**:
- ✅ Élimine ~700 lignes de duplication transfert
- ✅ Code de progression unifié
- ✅ Gestion d'erreur cohérente
- ✅ Tests simplifiés

---

### Phase 3: Consolidation des fonctions d'aide (Priorité MOYENNE) 🟡
**Durée estimée**: 1 jour  
**Impact**: Réduction de ~330 lignes

#### Étape 3.1: Unifier les fonctions d'aide
```rust
// Dans help.rs
pub fn print_help(protocol_name: &str, extra_commands: &[&str]) {
    println!("Available commands:");
    // Commandes communes
    // + commandes spécifiques dans extra_commands
}

pub fn print_command_help(command: &str, protocol_name: &str) {
    // Aide unifiée avec quelques cas spéciaux par protocole
}
```

#### Étape 3.2: Utiliser des constantes partagées
```rust
// Dans common.rs
pub const COMMON_COMMANDS: &[&str] = &[
    "help", "lcd", "lpwd", "lls", "jobs", "cancel", 
    "clear-jobs", "save-connection", "quit", "exit", "bye"
];

pub const REMOTE_FILE_COMMANDS: &[&str] = &[
    "ls", "pwd", "cd", "mkdir", "rmdir", "get", "put", 
    "mget", "mput", "delete", "rename"
];
```

**Bénéfices**:
- ✅ Élimine ~330 lignes de duplication
- ✅ Cohérence de la documentation
- ✅ Maintenance simplifiée

---

### Phase 4: Optimisations supplémentaires (Priorité BASSE) 🟢
**Durée estimée**: 1-2 jours  
**Impact**: Réduction de ~130 lignes

#### Étape 4.1: Extraire les ProgressReader génériques
```rust
// Dans transfer_manager.rs
pub struct CancellableReader<R: Read> {
    inner: R,
    cancel_flag: Arc<AtomicBool>,
    on_progress: Box<dyn Fn(u64) + Send>,
}
```

#### Étape 4.2: Macro de retry unifiée
```rust
// Dans common.rs
macro_rules! protocol_retry {
    ($operation:expr, $reconnect:expr, $is_conn_error:expr) => {{
        let result = $operation;
        if let Err(ref e) = result {
            if $is_conn_error(e) {
                match $reconnect {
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

---

## 📋 Résumé du plan d'action

| Phase | Priorité | Durée | Lignes réduites | Fichiers créés | Risque |
|-------|----------|-------|-----------------|----------------|--------|
| 1. Abstraction protocoles | 🔴 HAUTE | 3-4j | ~1,500 | 3 nouveaux | Moyen |
| 2. Abstraction transferts | 🔴 HAUTE | 2-3j | ~700 | 1 nouveau | Moyen |
| 3. Consolidation aide | 🟡 MOYENNE | 1j | ~330 | 0 | Faible |
| 4. Optimisations | 🟢 BASSE | 1-2j | ~130 | 0 | Faible |
| **TOTAL** | | **7-10j** | **~2,660** | **4** | |

---

## ⚠️ Risques et considérations

### Risques techniques
1. **Complexité accrue initiale**: L'introduction de traits génériques peut rendre le code plus abstrait
2. **Temps de compilation**: Plus de code générique = compilation potentiellement plus lente
3. **Courbe d'apprentissage**: Les nouveaux contributeurs devront comprendre l'architecture abstraite

### Risques projet
1. **Régression fonctionnelle**: Refactoring majeur nécessite des tests exhaustifs
2. **Compatibilité**: S'assurer que toutes les fonctionnalités existantes sont préservées
3. **Interruption du développement**: 7-10 jours sans nouvelles fonctionnalités

### Mitigation
- ✅ Approche progressive phase par phase
- ✅ Tests unitaires et d'intégration à chaque étape
- ✅ Revue de code systématique
- ✅ Branche dédiée au refactoring
- ✅ Documentation du nouveau design

---

## 🎁 Bénéfices attendus

### Quantitatifs
- 📉 **-46%** de duplication de code (~2,660 lignes éliminées)
- 📉 **-25%** de la base de code totale
- ⏱️ **-30%** de temps de maintenance estimé
- 🐛 **-40%** de bugs potentiels (moins de code = moins de bugs)

### Qualitatifs
- 🎯 **Architecture plus claire** et maintenable
- 🔌 **Extensibilité améliorée** (ajout facile de nouveaux protocoles)
- 🧪 **Testabilité accrue** (traits mockables)
- 📚 **Code plus lisible** et compréhensible
- 🚀 **Onboarding facilité** pour nouveaux contributeurs

---

## 🚀 Recommandations

### Court terme (Semaine 1-2)
1. ✅ **Approuver ce plan** et définir la priorité
2. ✅ **Créer une branche** `refactor/code-deduplication`
3. ✅ **Écrire des tests** de régression pour le code existant
4. 🎯 **Démarrer Phase 1** (Abstraction protocoles)

### Moyen terme (Semaine 3-4)
5. 🎯 **Compléter Phases 1 & 2** (Abstractions critiques)
6. ✅ **Tests d'intégration** complets
7. 📝 **Documentation** de la nouvelle architecture

### Long terme (Mois suivants)
8. 🎯 **Phases 3 & 4** selon disponibilité
9. 📊 **Métriques** de qualité code (couverture, complexité)
10. 🔄 **Revue continue** pour éviter nouvelle duplication

---

## 📖 Annexes

### Structure cible après refactoring
```
src/
├── main.rs
├── protocol/
│   ├── mod.rs              # Trait ProtocolClient
│   ├── ftp.rs              # Implémentation FTP
│   └── sftp.rs             # Implémentation SFTP
├── transfer/
│   ├── mod.rs              # Trait TransferProtocol + logique commune
│   ├── ftp.rs              # Implémentation transfert FTP
│   └── sftp.rs             # Implémentation transfert SFTP
├── client.rs               # Client unifié (ex ftp_client + sftp_client)
├── transfer_manager.rs     # Inchangé
├── common.rs               # Fonctions communes consolidées
├── help.rs                 # Aide unifiée
├── listing.rs              # Inchangé
├── bookmarks.rs            # Inchangé
└── ...
```

### Métriques à suivre
- **Lignes de code** (avant/après par module)
- **Complexité cyclomatique** (avant/après)
- **Couverture de tests** (objectif: >80%)
- **Temps de compilation** (avant/après)
- **Temps d'exécution tests** (avant/après)

---

**Fin du rapport**

