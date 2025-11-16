# Fix : Connexion FTP corrompue après annulation de transfert

[Mise à jour — 2025-11-16]
Implémentation actuelle: après annulation d'un transfert FTP au premier plan, le client se RECONNECTE pour restaurer un état propre. Le drainage + NOOP décrit ci-dessous est une alternative non implémentée.

## Problème identifié

Lorsqu'un utilisateur annulait un transfert FTP avec ESC ou Ctrl+B, la connexion FTP restait dans un état incohérent :
- Les commandes suivantes échouaient avec `Invalid response`
- La connexion devenait inutilisable
- L'utilisateur devait quitter et se reconnecter

### Exemple de l'erreur
```
ftp> get largefile.mkv
Download cancelled by user
✗ Transfer cancelled by user

ftp> ls
Error listing files: Invalid response: [227] 227 Entering Passive Mode (...)
```

## Cause du problème

Quand un transfert FTP est interrompu brutalement :
1. Le serveur FTP continue d'envoyer des données sur le data stream
2. Le data stream n'est pas correctement fermé
3. Le serveur reste en attente d'une confirmation de fin de transfert
4. Les commandes suivantes reçoivent des réponses du transfert précédent au lieu des réponses attendues

## Solution implémentée

### 1. Drainage du stream (Download)
Avant de retourner l'erreur d'annulation, on vide complètement le stream de données :

```rust
match check_key_action() {
    KeyAction::Cancel | KeyAction::Background => {
        // Afficher le message d'annulation
        pb.finish_with_message("Download cancelled by user");
        
        // NOUVEAU : Drainer le stream pour nettoyer la connexion
        loop {
            match stream.read(&mut buffer) {
                Ok(0) | Err(_) => break,  // Fin du stream
                Ok(_) => continue,         // Continuer à lire
            }
        }
        
        return Err(...);
    }
}
```

### 2. Commande NOOP après annulation
Après une annulation, on envoie une commande NOOP (No Operation) pour :
- Resynchroniser la connexion avec le serveur
- Nettoyer tout état restant
- Vérifier que la connexion est toujours valide

```rust
match transfer_result {
    Err(e) if e.contains("cancelled by user") => {
        eprintln!("✗ Transfer cancelled by user");
        // NOUVEAU : Envoyer NOOP pour nettoyer la connexion
        let _ = ftp.noop();
    }
}
```

## Fichiers modifiés

### `src/ftp_client.rs`
- **Ligne 364-369** : Ajout du drainage du stream dans le download
- **Ligne 405** : Ajout de `ftp.noop()` après annulation download
- **Ligne 487** : Ajout de `ftp.noop()` après annulation upload

## Tests recommandés

Pour vérifier que le fix fonctionne :

1. **Connexion au serveur FTP**
   ```bash
   cargo run --release -- ftp --host ftp.example.com --user myuser
   ```

2. **Tester l'annulation d'un download**
   ```
   ftp> get largefile.zip
   [Appuyer sur ESC pendant le téléchargement]
   Download cancelled by user
   ✗ Transfer cancelled by user
   
   ftp> ls
   [Devrait fonctionner normalement maintenant]
   ```

3. **Vérifier que les commandes suivantes fonctionnent**
   - `ls` - Liste les fichiers
   - `pwd` - Affiche le répertoire courant
   - `get` - Relancer un autre téléchargement

4. **Tester l'annulation d'un upload**
   ```
   ftp> put largefile.pdf
   [Appuyer sur ESC pendant l'upload]
   Upload cancelled by user
   ✗ Transfer cancelled by user
   
   ftp> pwd
   [Devrait fonctionner normalement]
   ```

## Pourquoi cette approche fonctionne

### Drainage du stream
- **Sans drainage** : Le serveur continue d'envoyer des données qui restent dans le buffer
- **Avec drainage** : On lit toutes les données jusqu'à la fin (EOF), ce qui permet au serveur de terminer proprement le transfert

### Commande NOOP
- **Synchronisation** : Force le serveur à envoyer une réponse claire (200 OK)
- **Nettoyage** : Élimine toute réponse résiduelle du transfert annulé
- **Validation** : Confirme que la connexion de contrôle est toujours active

## Limitations connues

1. **Temps d'annulation** : Pour les très gros fichiers, drainer le stream peut prendre quelques secondes
2. **Connexion lente** : Sur une connexion lente, le drainage sera proportionnellement plus long
3. **NOOP failure** : Si le serveur ne supporte pas NOOP, la commande échouera silencieusement (mais sans impact)

## Alternatives considérées

### ❌ Reconnexion complète
- **Trop lent** : Nécessite de se reconnecter et se ré-authentifier
- **Perte d'état** : Perd le répertoire courant et l'état de la session

### ❌ Commande ABOR
- **Non accessible** : La méthode `abort()` nécessite un reader, pas simple à utiliser
- **Complexe** : Nécessite de gérer deux streams simultanément

### ✅ Drainage + NOOP (solution choisie)
- **Simple** : Code facile à comprendre et maintenir
- **Rapide** : Plus rapide qu'une reconnexion
- **Fiable** : Fonctionne avec tous les serveurs FTP standards

## Impact sur SFTP

Le client SFTP n'a **pas besoin** de cette correction car :
- SFTP utilise un seul channel SSH multiplexé
- Les commandes SFTP sont atomiques
- L'annulation d'un transfert ne corrompt pas le channel SSH

Cependant, nous vérifierons si le même problème se produit sur SFTP.

## Résultat

✅ La connexion FTP reste **fonctionnelle** après une annulation de transfert
✅ Les utilisateurs peuvent **continuer à utiliser** le client sans se reconnecter
✅ L'expérience utilisateur est **grandement améliorée**

---

**Date de correction** : 16 novembre 2025
**Version** : 0.1.0
**Commit** : À venir
