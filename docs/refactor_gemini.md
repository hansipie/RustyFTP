# Rapport sur la Duplication de Code et Plan de Refactoring

## 📊 Rapport sur la Duplication de Code

L'analyse des fichiers sources principaux (`ftp_client.rs`, `sftp_client.rs`, `ftp_transfer.rs`, `sftp_transfer.rs`) a révélé trois zones majeures de duplication :

### 1. La Boucle REPL et la Gestion des Commandes

Les fonctions `run_ftp_client` et `run_sftp_client` sont structurellement identiques à 80%.

- **Initialisation** : Configuration de `rustyline`, chargement de l'historique, affichage de la bannière.
- **Boucle principale** : Lecture de l'entrée utilisateur, parsing de la ligne de commande (`parse_command_line`), et structure `match` pour dispatcher les commandes.
- **Commandes Locales** : La gestion de `lcd`, `lpwd`, `lls`, `clear-jobs`, `help` est copiée-collée.
- **Commandes Distantes** : La logique pour `ls`, `cd`, `mkdir`, etc., suit le même schéma, seule l'appel à la librairie sous-jacente change.

### 2. La Logique de Transfert de Fichiers

Les fichiers `ftp_transfer.rs` et `sftp_transfer.rs` contiennent une logique très similaire pour les téléchargements et les envois en arrière-plan.

- **Gestion des Tâches** : La création de threads (`thread::spawn`), la gestion des verrous (`Mutex`), la mise à jour de l'état (`mark_completed`, `mark_failed`) et la notification au `TransferManager` sont identiques.
- **Boucle de Lecture/Écriture** : La boucle qui lit le flux distant et écrit dans le fichier local (et vice-versa) est dupliquée, incluant la gestion de la reprise (resume) et la mise à jour de la progression.

### 3. La Gestion des Erreurs et Reconnexions

- Les macros `ftp_retry!` et `sftp_retry!` implémentent une logique de reconnexion quasi identique : détection de l'erreur, tentative de reconnexion, restauration du répertoire courant, et nouvel essai de la commande.

---

## 🗺️ Plan d'Action Proposé

### Phase 1 : Unification de la Logique de Transfert

L'objectif est de créer une fonction de transfert générique qui ne se soucie pas du protocole.

1. **Créer une abstraction `RemoteStream`** : Un trait qui définit les opérations nécessaires pour un transfert (lire, écrire, chercher/seek, obtenir la taille).
2. **Implémenter des Wrappers** : Créer des structures légères pour adapter `FtpStream` et `ssh2::File` à ce trait.
3. **Fonctions Génériques** : Écrire `perform_generic_download` et `perform_generic_upload` qui utilisent ce trait.
4. **Refactoriser** : Remplacer les corps des fonctions `perform_ftp_*` et `perform_sftp_*` par des appels à ces fonctions génériques.

### Phase 2 : Abstraction du Client

L'objectif est de n'avoir qu'une seule boucle REPL.

1. **Définir un Trait `RemoteClient`** :

    ```rust
    trait RemoteClient {
        fn pwd(&mut self) -> Result<String>;
        fn cwd(&mut self, path: &str) -> Result<()>;
        fn list(&mut self, path: Option<&str>) -> Result<Vec<FileEntry>>;
        // ... autres commandes (mkdir, rm, etc.)
    }
    ```

2. **Implémenter le Trait** : Créer des structures `FtpSession` et `SftpSession` qui implémentent ce trait en encapsulant la logique spécifique (et la logique de reconnexion).
3. **Fonction REPL Générique** : Créer une fonction `run_repl<C: RemoteClient>(client: C, ...)` dans un nouveau module (ex: `repl.rs` ou `client_core.rs`). Elle contiendra toute la logique de `rustyline` et le `match` des commandes.

### Phase 3 : Nettoyage

1. Supprimer le code dupliqué dans `ftp_client.rs` et `sftp_client.rs` pour ne garder que l'initialisation de la connexion et l'instanciation de la session.
2. Centraliser les macros de retry ou les intégrer directement dans les implémentations du trait `RemoteClient`.

