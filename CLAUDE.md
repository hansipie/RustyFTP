# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Information

**Project Name:** RustyFTP (binary: `rustyftp`)

## Feature Tracking

**IMPORTANT:** The implementation roadmap and feature tracking for UX improvements is maintained in `TODO.md`. Always refer to this file for:
- Feature priorities and status
- Implementation phases
- Crate dependencies for new features
- Detailed specifications for each enhancement

When working on new features, update `TODO.md` to check off completed items and track progress.

## Build and Run Commands

```bash
# Build in debug mode
cargo build

# Build optimized release binary
cargo build --release

# Run the application (requires subcommand)
cargo run -- ftp --host <server> --user <username>
cargo run -- sftp --host <server> --user <username>

# Run tests
cargo test
```

## Architecture Overview

This is a command-line FTP/SFTP client with a REPL-style interactive interface. The architecture follows a modular design with protocol-specific implementations:

### Main Entry Point (`main.rs`)
- Uses `clap` with derive macros for CLI argument parsing
- Defines two subcommands: `ftp` and `sftp`
- Prompts for password securely using `rpassword`
- Delegates to protocol-specific client modules

### Protocol Modules

**`ftp_client.rs`** - FTP/FTPS implementation:
- Uses the `suppaftp` crate with `FtpStream`
- Both secure (FTPS) and standard FTP use the same connection flow (implementation could be improved to differentiate)
- Interactive REPL loop with stdin/stdout for command processing
- File downloads use a closure-based callback pattern with `ftp.retr()`
- Error conversion: IO errors must be mapped to `FtpError::ConnectionError` inside callbacks

**`sftp_client.rs`** - SFTP implementation:
- Uses the `ssh2` crate with `Session` and SFTP subsystem
- Establishes TCP connection → SSH handshake → password auth → SFTP session
- Interactive REPL loop similar to FTP client
- Includes additional `stat` command for file metadata
- File operations use standard `std::io::copy` pattern

### Command Processing Pattern

Both clients share a similar architecture:
1. Read-Eval-Print Loop (REPL) with custom prompt (`ftp>` or `sftp>`)
2. Whitespace-tokenized command parsing
3. Pattern matching on command strings with aliases (e.g., `ls`/`list`, `get`/`download`)
4. Error handling with `eprintln!` for user-friendly error messages
5. Graceful exit on `quit`/`exit`/`bye`

### Error Handling

- Uses `anyhow::Result` for top-level error propagation with context
- Protocol-specific errors (FtpError, ssh2::Error) are handled at the operation level
- User-facing errors are printed with `eprintln!`, not propagated to main

## Key Implementation Details

### FTP File Download
The `ftp.retr()` method requires a closure that receives a stream. All IO errors within this closure must be converted to `FtpError`:

```rust
.map_err(FtpError::ConnectionError)?
```

### SFTP Session Lifecycle
SFTP requires maintaining the SSH session and SFTP subsystem throughout the interactive session. The `sess` and `sftp` variables must remain in scope for the entire REPL loop.

### Command Parsing
Both clients use simple whitespace splitting. This means file paths with spaces are not currently supported. Arguments are accessed with `parts.get(n)` with fallback defaults using `.unwrap_or()`.

## Dependencies

- `clap` 4.5 with derive features - CLI parsing
- `suppaftp` 6.0 with secure features - FTP/FTPS client
- `ssh2` 0.9 - SSH/SFTP client
- `anyhow` 1.0 - Error handling
- `rpassword` 7.3 - Secure password input
- genere les fichiers *.md dans un repertoire  'docs', a l'exception de TODO.md, CLAUDE.md et README.md qui doivent rester a la racine