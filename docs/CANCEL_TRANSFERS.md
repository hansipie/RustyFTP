# Annulation des transferts

## Vue d'ensemble

RustyFTP permet d'annuler les transferts FTP et SFTP en cours avec deux touches au choix :
- **ESC** (Échap)
- **Ctrl+B**

Cette fonctionnalité est disponible pendant tous les uploads et downloads, avec ou sans barre de progression.

## Utilisation

[Mise à jour — 2025-11-16]
- Foreground (FTP/SFTP): ESC ou Ctrl+B annule immédiatement.
- Background (FTP): utiliser 'cancel <id>'; ESC/Ctrl+B n'ont pas d'effet.
- SFTP: pas de mode background.


### Pendant un téléchargement (download)

```
ftp> get largefile.zip
Downloading largefile.zip [###########>------------------] 234MB/512MB (1m 23s) - Press ESC to cancel
```

Appuyez sur **ESC** ou **Ctrl+B** pendant le transfert pour l'annuler immédiatement.

### Pendant un upload

```
ftp> put backup.tar.gz
Uploading backup.tar.gz [####################----------] 1.2GB/2.1GB (2m 15s) - Press ESC to cancel
```

Même chose : **ESC** ou **Ctrl+B** arrête le transfert.

## Détails techniques

### Implémentation

La détection des touches est **non-bloquante** grâce à `crossterm::event::poll()` avec un timeout de 0ms. Cela signifie que :

1. Le transfert continue normalement
2. Toutes les 8192 bytes (8KB), on vérifie rapidement si une touche a été pressée
3. Si **ESC** ou **Ctrl+B** est détectée, on arrête immédiatement
4. Aucun impact sur les performances du transfert

### Code KeyAction

```rust
enum KeyAction {
    None,       // Aucune touche détectée
    Cancel,     // ESC pressé
    Background, // Ctrl+B pressé (traité comme Cancel pour l'instant)
}

fn check_key_action() -> KeyAction {
    if event::poll(Duration::from_millis(0)).unwrap_or(false) {
        if let Ok(Event::Key(key)) = event::read() {
            if key.kind == KeyEventKind::Press {
                if key.code == KeyCode::Esc {
                    return KeyAction::Cancel;
                }
                if key.code == KeyCode::Char('b') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return KeyAction::Background;
                }
            }
        }
    }
    KeyAction::None
}
```

### Boucle de transfert

Dans chaque boucle de lecture/écriture :

```rust
loop {
    match check_key_action() {
        KeyAction::Cancel | KeyAction::Background => {
            pb.finish_with_message("Download cancelled by user");
            return Err(...);
        }
        KeyAction::None => {}
    }
    
    // Continuer le transfert...
    match stream.read(&mut buffer) {
        // ...
    }
}
```

## Historique des transferts (en développement)

La commande `jobs` est disponible mais en développement :

```
ftp> jobs
Transfer history (feature in development):
  No transfer history available yet
  Tip: Use ESC or Ctrl+B to cancel transfers
```

Cette commande affichera à l'avenir :
- Les transferts complétés
- Les transferts annulés
- Les transferts échoués
- Statistiques (taille, durée, vitesse moyenne)

## Dépendances

- **crossterm** 0.28 : Détection non-bloquante des touches
- **indicatif** 0.17 : Barres de progression

## Comportement par protocole

### FTP
- ✅ Download avec ESC/Ctrl+B
- ✅ Upload avec ESC/Ctrl+B
- ✅ Message de confirmation d'annulation
- ✅ Nettoyage propre de la connexion

### SFTP
- ✅ Download avec ESC/Ctrl+B
- ✅ Upload avec ESC/Ctrl+B
- ✅ Message de confirmation d'annulation
- ✅ Fermeture propre du canal SFTP

## Cas d'usage

1. **Transfert trop lent** : Vous réalisez que le transfert va prendre trop de temps
2. **Mauvais fichier** : Vous avez lancé le transfert du mauvais fichier par erreur
3. **Changement de priorité** : Vous devez faire quelque chose d'autre immédiatement
4. **Test de connexion** : Vous testiez juste si le transfert fonctionnait

## Limitations actuelles

- Les transferts ne peuvent pas être mis en pause et repris
- Pas de vrai système de tâches en arrière-plan (Ctrl+B = annulation pour l'instant)
- L'historique des transferts n'est pas encore persistant

## Future évolution

**Ctrl+B** pourra à l'avenir mettre un transfert en arrière-plan si nous implémentons :
- Multi-connexions FTP/SFTP
- Threading avec gestion de jobs
- Commandes `fg <id>` et `cancel <id>`

Pour l'instant, **Ctrl+B** annule simplement le transfert comme **ESC**.
