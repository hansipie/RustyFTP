# RustyFTP

Un client FTP et SFTP en ligne de commande écrit en Rust, offrant une interface interactive pour gérer vos fichiers sur des serveurs distants.

## Fonctionnalités

- Support du protocole **FTP** (File Transfer Protocol)
- Support du protocole **SFTP** (SSH File Transfer Protocol)
- Support de **FTPS** (FTP sécurisé)
- Interface interactive en ligne de commande
- Saisie sécurisée du mot de passe
- Commandes intuitives pour la gestion des fichiers

## Prérequis

- Rust 1.86.0 ou supérieur
- Cargo (gestionnaire de paquets Rust)

## Installation

### Cloner et compiler le projet

```bash
git clone <votre-repo>
cd rustyftp
cargo build --release
```

L'exécutable sera généré dans `target/release/rustyftp` (ou `rustyftp.exe` sur Windows).

## Utilisation

### Syntaxe générale

```bash
rustyftp <COMMANDE> [OPTIONS]
```

### Se connecter en FTP

```bash
# FTP standard
rustyftp ftp --host <serveur> --user <utilisateur>

# FTP avec port personnalisé
rustyftp ftp --host <serveur> --port <port> --user <utilisateur>

# FTP sécurisé (FTPS)
rustyftp ftp --host <serveur> --user <utilisateur> --secure
```

### Se connecter en SFTP

```bash
# SFTP standard (port 22)
rustyftp sftp --host <serveur> --user <utilisateur>

# SFTP avec port personnalisé
rustyftp sftp --host <serveur> --port <port> --user <utilisateur>
```

### Exemples

```bash
# Connexion FTP à un serveur
cargo run -- ftp --host ftp.example.com --user john

# Connexion SFTP à un serveur
cargo run -- sftp --host ssh.example.com --user admin

# Connexion FTPS avec port personnalisé
cargo run -- ftp --host secure.example.com --port 990 --user john --secure
```

## Commandes interactives

Une fois connecté au serveur, vous disposez des commandes suivantes :

### Commandes communes (FTP et SFTP)

| Commande | Description | Exemple |
|----------|-------------|---------|
| `help` | Afficher l'aide | `help` |
| `ls [chemin]` | Lister les fichiers | `ls` ou `ls /dossier` |
| `pwd` | Afficher le répertoire courant | `pwd` |
| `cd <répertoire>` | Changer de répertoire | `cd /home/user` |
| `mkdir <répertoire>` | Créer un répertoire | `mkdir nouveau_dossier` |
| `rmdir <répertoire>` | Supprimer un répertoire | `rmdir ancien_dossier` |
| `get <distant> [local]` | Télécharger un fichier | `get fichier.txt` |
| `put <local> [distant]` | Envoyer un fichier | `put document.pdf` |
| `delete <fichier>` | Supprimer un fichier | `delete old_file.txt` |
| `rename <ancien> <nouveau>` | Renommer un fichier | `rename old.txt new.txt` |
| `quit` | Quitter et se déconnecter | `quit` |

### Commandes spécifiques SFTP

| Commande | Description | Exemple |
|----------|-------------|---------|
| `stat <fichier>` | Afficher les statistiques d'un fichier | `stat fichier.txt` |

### Exemples d'utilisation interactive

```
ftp> ls
drwxr-xr-x   5 user  group     4096 Jan 15 10:30 documents
-rw-r--r--   1 user  group    12345 Jan 15 10:31 readme.txt

ftp> cd documents
Changed directory to documents

ftp> get important.pdf
Downloaded important.pdf to important.pdf

ftp> put local_file.txt remote_file.txt
Uploaded local_file.txt to remote_file.txt

ftp> quit
Disconnecting...
```

## Options de ligne de commande

### Pour FTP

```
Options:
  -h, --host <HOST>      Nom d'hôte ou adresse IP du serveur
  -p, --port <PORT>      Numéro de port (défaut: 21)
  -u, --user <USER>      Nom d'utilisateur
  -s, --secure           Utiliser FTP sécurisé (FTPS)
      --help             Afficher l'aide
```

### Pour SFTP

```
Options:
  -h, --host <HOST>      Nom d'hôte ou adresse IP du serveur
  -p, --port <PORT>      Numéro de port (défaut: 22)
  -u, --user <USER>      Nom d'utilisateur
      --help             Afficher l'aide
```

## Dépendances

Le projet utilise les crates Rust suivantes :

- **clap** (4.5) - Parsing des arguments de ligne de commande
- **suppaftp** (6.0) - Client FTP/FTPS
- **ssh2** (0.9) - Client SSH/SFTP
- **anyhow** (1.0) - Gestion des erreurs
- **rpassword** (7.3) - Saisie sécurisée du mot de passe

## Sécurité

- Les mots de passe sont saisis de manière sécurisée et ne s'affichent pas à l'écran
- Support du chiffrement via FTPS et SFTP
- Aucun stockage des identifiants en clair

## Développement

### Compiler en mode debug

```bash
cargo build
```

### Compiler en mode release (optimisé)

```bash
cargo build --release
```

### Exécuter les tests

```bash
cargo test
```

### Exécuter avec cargo

```bash
cargo run -- ftp --host example.com --user admin
```

## Structure du projet

```
rustyftp/
├── Cargo.toml           # Configuration et dépendances
├── README.md            # Ce fichier
└── src/
    ├── main.rs          # Point d'entrée et parsing des arguments
    ├── ftp_client.rs    # Implémentation du client FTP/FTPS
    └── sftp_client.rs   # Implémentation du client SFTP
```

## Licence

Ce projet est fourni à des fins éducatives.

## Contribution

Les contributions sont les bienvenues ! N'hésitez pas à ouvrir une issue ou une pull request.

## Auteur

Créé avec Rust et Claude Code
