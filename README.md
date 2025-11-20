# RustyFTP

A modern, feature-rich FTP/SFTP command-line client written in Rust with an interactive interface for managing files on remote servers.

## Features

### Protocol Support
- **FTP** - Standard File Transfer Protocol
- **FTPS** - FTP over TLS/SSL (secure mode)
- **SFTP** - SSH File Transfer Protocol

### User Interface
- **Interactive REPL** with command history
- **Auto-completion** for commands and remote paths
- **Smart prompt** with intelligent truncation for long paths
- **Colorized output** for better readability
- **Progress bars** with transfer speed and ETA
- **Interactive cancellation** (ESC key during transfers)
- **Background transfers** (Ctrl+B to background ongoing transfers)
- **Automatic resume** for interrupted transfers

### File Operations
- Upload and download files with progress tracking
- Background transfers with Ctrl+B during active transfers
- Automatic resume of interrupted transfers from last position
- Directory navigation and management
- File and directory operations (rename, delete, create)
- Local file system commands (lcd, lpwd, lls)
- Transfer management with jobs system

## Quick Start

### Prerequisites

- Rust 1.86.0 or higher
- Cargo (Rust package manager)

### Installation

Clone and build the project:

```bash
git clone <your-repo>
cd rustyftp
cargo build --release
```

The executable will be generated at `target/release/rustyftp` (or `rustyftp.exe` on Windows).

### Basic Usage

Connect to an FTP server:
```bash
# Standard FTP
rustyftp ftp --host ftp.example.com --user john

# Secure FTPS
rustyftp ftp --host secure.example.com --user john --secure

# Custom port
rustyftp ftp --host example.com --port 2121 --user john
```

Connect to an SFTP server:
```bash
# Standard SFTP (port 22)
rustyftp sftp --host ssh.example.com --user admin

# Custom port
rustyftp sftp --host example.com --port 2222 --user admin
```

### Development Usage

Run with cargo:
```bash
cargo run -- ftp --host ftp.example.com --user john
cargo run -- sftp --host ssh.example.com --user admin
```

## Interactive Commands

Once connected, you have access to these commands:

### Remote File Operations (FTP & SFTP)

| Command | Aliases | Description | Example |
|---------|---------|-------------|---------|
| `help` | - | Display help | `help` |
| `ls` | `list` | List files in directory | `ls` or `ls /folder` |
| `pwd` | - | Print working directory | `pwd` |
| `cd` | - | Change directory | `cd /home/user` |
| `mkdir` | - | Create directory | `mkdir new_folder` |
| `rmdir` | - | Remove directory | `rmdir old_folder` |
| `get` | `download` | Download file | `get file.txt` |
| `put` | `upload` | Upload file | `put document.pdf` |
| `delete` | `rm` | Delete file | `delete old_file.txt` |
| `rename` | `mv` | Rename file | `rename old.txt new.txt` |
| `quit` | `exit`, `bye` | Disconnect and quit | `quit` |

### Local File Operations

| Command | Description | Example |
|---------|-------------|---------|
| `lcd <path>` | Change local directory | `lcd /home/user` |
| `lpwd` | Print local working directory | `lpwd` |
| `lls [path]` | List local files | `lls` |

### Transfer Management

| Command | Description | Example |
|---------|-------------|---------|
| `jobs` | List all transfers | `jobs` |
| `jobs <id>` | Show transfer details | `jobs 1` |
| `cancel <id>` | Cancel a transfer | `cancel 1` |
| `clear-jobs` | Clear transfer history | `clear-jobs` |

### SFTP-Specific Commands

| Command | Description | Example |
|---------|-------------|---------|
| `stat <file>` | Display file statistics | `stat file.txt` |

## Advanced Features

### Background Transfers with Resume

RustyFTP supports moving active transfers to the background while continuing to use the interface. When you press **Ctrl+B** during a transfer, it automatically:

1. **Moves to background** - The transfer continues in a separate thread
2. **Resumes from current position** - No need to restart from the beginning
3. **Frees the interface** - You can continue browsing and managing files
4. **Tracks progress** - Use `jobs` to monitor all transfers

**Example workflow:**

```
ftp> get large_file.iso
[========>           ] 42% 5.2 MB/s ETA: 45s
# Press Ctrl+B here to background the transfer
✓ Moved to background transfer #1 (large_file.iso, resuming from 512.5 MB)
  Use 'jobs' to monitor progress

ftp> ls
# Continue working while the transfer completes in background
drwxr-xr-x   5 user  group     4096 Jan 15 10:30 documents

ftp> jobs
ID  Status      Type      Remote File         Size        Progress
1   Running     Download  large_file.iso      1.2 GB      67% (812 MB)

# Transfer completes in background
✓ Transfer #1 completed: large_file.iso
```

### Keyboard Shortcuts During Transfers

| Key | Action |
|-----|--------|
| **ESC** | Cancel transfer and reconnect |
| **Ctrl+B** | Move transfer to background (with auto-resume) |

### Background Transfer Features

- **Automatic Resume** - Transfers continue from the exact byte they were interrupted
- **FTP REST Command** - Uses FTP's REST command for efficient resume
- **Binary Mode** - All FTP transfers use binary mode (required for resume and binary files)
- **SFTP Seek** - Uses file seeking for SFTP resume capability
- **No Data Loss** - Partial files are preserved and completed
- **Multiple Transfers** - Run multiple background transfers simultaneously

### Interactive Session Example

```
ftp> ls
drwxr-xr-x   5 user  group     4096 Jan 15 10:30 documents
-rw-r--r--   1 user  group    12345 Jan 15 10:31 readme.txt

ftp> cd documents
Changed directory to documents

ftp> get important.pdf
[====================] 100% 2.3 MB/s ETA: 0s
Downloaded important.pdf to important.pdf

ftp> lpwd
/home/local/user

ftp> put local_file.txt remote_file.txt
[====================] 100% 1.8 MB/s ETA: 0s
Uploaded local_file.txt to remote_file.txt

ftp> jobs
ID  Status      Type      Remote File         Size      Progress
1   Completed   Download  important.pdf       2.3 MB    100%
2   Completed   Upload    remote_file.txt     1.5 MB    100%

ftp> quit
Disconnecting...
```

## Command-Line Options

### FTP Command

```
rustyftp ftp [OPTIONS]

Options:
  -h, --host <HOST>      Server hostname or IP address
  -p, --port <PORT>      Port number (default: 21)
  -u, --user <USER>      Username
  -s, --secure           Use secure FTP (FTPS)
      --help             Display help
```

### SFTP Command

```
rustyftp sftp [OPTIONS]

Options:
  -h, --host <HOST>      Server hostname or IP address
  -p, --port <PORT>      Port number (default: 22)
  -u, --user <USER>      Username
      --help             Display help
```

## Architecture

RustyFTP follows a modular design with protocol-specific implementations:

- **main.rs** - Entry point and CLI argument parsing
- **common.rs** - Shared functionality between FTP and SFTP
- **ftp_client.rs** - FTP/FTPS client implementation
- **sftp_client.rs** - SFTP client implementation
- **transfer_manager.rs** - Background transfer management

For detailed technical documentation, see [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Dependencies

### Core Libraries
- **clap** 4.5 - Command-line argument parsing
- **anyhow** 1.0 - Error handling
- **rpassword** 7.3 - Secure password input

### Protocol Libraries
- **suppaftp** 6.0 - FTP/FTPS client
- **ssh2** 0.9 - SSH/SFTP client

### User Interface
- **rustyline** 14.0 - Interactive readline with history and completion
- **owo-colors** 4.0 - Output colorization
- **indicatif** 0.17 - Progress bars
- **crossterm** 0.28 - Terminal control and key detection

### Utilities
- **dirs** 5.0 - System directory paths
- **chrono** 0.4 - Date and time handling

## Security

- Passwords are entered securely without echoing to the screen
- Support for encrypted connections via FTPS and SFTP
- No credential storage in plaintext
- Secure authentication methods

## Development

### Building

```bash
# Debug build
cargo build

# Optimized release build
cargo build --release
```

### Testing

```bash
cargo test
```

### Linting

```bash
cargo clippy
```

### Documentation

```bash
cargo doc --open
```

## Project Structure

```
RustyFTP/
├── src/
│   ├── main.rs              # Entry point and CLI parsing
│   ├── common.rs            # Shared functionality
│   ├── ftp_client.rs        # FTP/FTPS client
│   ├── sftp_client.rs       # SFTP client
│   └── transfer_manager.rs  # Transfer management
├── docs/
│   ├── README.md            # Technical documentation
│   └── background-transfers.md  # Background transfer guide
├── Cargo.toml               # Project dependencies and config
├── CLAUDE.md                # Claude Code instructions
├── TODO.md                  # Feature roadmap
└── README.md                # This file
```

## Documentation

- [Technical Documentation](docs/ARCHITECTURE.md) - Detailed architecture and development guide
- [Background Transfers](docs/background-transfers.md) - Transfer management guide
- [Feature Roadmap](TODO.md) - Planned features and improvements

## Contributing

Contributions are welcome! Please follow these steps:

1. Update TODO.md to document planned features
2. Follow existing code patterns and architecture
3. Test on both FTP and SFTP protocols
4. Update relevant documentation
5. Submit a pull request

For detailed contribution guidelines, see [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md).

## License

This project is provided for educational purposes.

## Authors

Created with Rust and Claude Code
