# Test des barres de progression

## Fonctionnalités implémentées ✅

Les barres de progression ont été ajoutées aux commandes de transfert pour FTP et SFTP :
- `get` / `download` - Téléchargement de fichiers distants
- `put` / `upload` - Upload de fichiers locaux
- **🆕 Interruption par Échap** - Annulez n'importe quel transfert en appuyant sur la touche **Échap**

## Ce qui est affiché

Pour chaque transfert, vous verrez :
- 📊 **Barre de progression visuelle** avec des caractères `#>-`
- 📈 **Pourcentage de progression** (ex: 45%)
- 💾 **Taille transférée / Taille totale** (ex: 2.5 MB / 5.0 MB)
- ⏱️ **ETA (temps restant estimé)** calculé automatiquement
- 🚀 **Vitesse de transfert** (KB/s ou MB/s) calculée par indicatif
- ⌨️ **Indication "Press ESC to cancel"** pour rappeler qu'on peut interrompre

## Format de la barre de progression

```
Downloading file.zip [################>-----------------------] 2.5MB/5.0MB (00:05) - Press ESC to cancel
                      ^                                         ^         ^     ^      ^
                      Barre visuelle                           Bytes    Total  ETA   Rappel ESC
```

## Comment tester

### 1. Télécharger un fichier (get)
```bash
# Lancer RustyFTP
cargo run -- ftp://example.com

# Dans le REPL
ftp:/home/user> get largefile.zip
Downloading largefile.zip [################>-----------] 15MB/25MB (00:12)
✓ Successfully downloaded largefile.zip to largefile.zip
```

### 2. Uploader un fichier (put)
```bash
ftp:/home/user> put localfile.pdf remotefile.pdf
Uploading localfile.pdf [##########################>----] 8MB/10MB (00:03)
✓ Successfully uploaded localfile.pdf to remotefile.pdf
```

### 3. Fichiers de taille inconnue
Pour les serveurs qui ne fournissent pas la taille du fichier, une barre de progression spinner est affichée :
```
Downloading file.txt (unknown size) - Press ESC to cancel ⠋
```

### 4. Interruption d'un transfert en cours 🆕
Pendant n'importe quel transfert (upload ou download), vous pouvez l'annuler à tout moment :
```bash
ftp:/home/user> get hugefile.zip
Downloading hugefile.zip [#########>---------------------] 5MB/12MB (00:15) - Press ESC to cancel
# Appuyez sur Échap...
Download cancelled by user
✗ Transfer cancelled by user
```

**Avantages :**
- ✅ Fonctionne pour FTP et SFTP
- ✅ Fonctionne pour upload et download
- ✅ Annulation instantanée (vérification à chaque bloc de 8KB)
- ✅ Message clair de confirmation de l'annulation
- ✅ Pas besoin de Ctrl+C qui couperait toute la session

## Détails techniques

### FTP Client
- Utilise `ftp.size()` pour obtenir la taille du fichier avant le téléchargement
- Buffer de 8192 bytes pour des mises à jour fluides
- Wrapper `ProgressReader` pour l'upload avec suivi de progression

### SFTP Client
- Utilise `remote.stat()` pour obtenir la taille du fichier
- Buffer de 8192 bytes pour la lecture/écriture
- Mise à jour incrémentale de la barre à chaque chunk lu/écrit

### Configuration de la barre
```rust
ProgressStyle::default_bar()
    .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")
    .progress_chars("#>-")
```

## Performances

- **Buffer size**: 8192 bytes (optimal pour la plupart des connexions réseau)
- **Overhead**: Minimal, les mises à jour sont faites seulement après chaque chunk
- **Thread-safe**: Utilise les primitives internes d'indicatif

## Prochaines améliorations possibles

- [ ] Afficher la vitesse moyenne à la fin du transfert
- [ ] Support pour les transferts multiples simultanés
- [ ] Option pour désactiver la barre de progression (`--no-progress`)
- [ ] Barre de progression pour les commandes par lots (mget/mput)

## Dépendance ajoutée

```toml
indicatif = "0.17"  # Barres de progression
crossterm = "0.28"  # Détection des touches clavier (Échap)
```

---

**Date d'implémentation** : 14 novembre 2025
**Tâche** : #6 - Barres de progression pour transfers (avec interruption par Échap)
