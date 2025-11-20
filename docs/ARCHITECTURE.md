# RustyFTP Architecture

## Overview

RustyFTP is designed as a modular command-line application with a clear separation between the user interface, protocol implementations, and transfer management.

## Core Components

### 1. Entry Point (`main.rs`)
- Handles command-line argument parsing using `clap`.
- Initializes the application state.
- Routes execution to the appropriate client (FTP or SFTP) based on user input.
- Manages secure password input.

### 2. Protocol Clients
The application supports two main protocols, currently implemented as separate modules but sharing common patterns:

*   **FTP Client (`ftp_client.rs`)**:
    *   Manages FTP and FTPS connections using `suppaftp`.
    *   Handles authentication, directory navigation, and file operations.
    *   Implements the interactive REPL for FTP sessions.

*   **SFTP Client (`sftp_client.rs`)**:
    *   Manages SSH/SFTP connections using `ssh2`.
    *   Handles authentication (password-based), directory navigation, and file operations.
    *   Implements the interactive REPL for SFTP sessions.

### 3. Shared Functionality (`common.rs`)
Contains utility functions and structures used by both clients:
- **Input Parsing**: `parse_command_line` for handling user commands.
- **UI Helpers**: `format_prompt`, `confirm` for user interaction.
- **Path Handling**: Utilities for managing local and remote paths.

### 4. Transfer Management (`transfer_manager.rs`)
A dedicated system for handling file transfers, particularly in the background:
- **TransferManager**: The central coordinator that tracks all active and completed transfers.
- **TransferTask**: Represents a single transfer operation (upload or download) with its state (Running, Completed, Failed).
- **Progress Tracking**: Calculates speed, ETA, and percentage completion.
- **Concurrency**: Uses `Arc<Mutex<...>>` to safely share state between the background transfer threads and the main UI thread.

### 5. User Interface Modules
- **Listing (`listing.rs`)**: Handles the parsing and formatted display of file listings (ls/dir), supporting various server formats and coloring.
- **Help (`help.rs`)**: Provides context-aware help documentation for commands.
- **Banner (`banner.rs`)**: Displays the application startup banner.
- **Verbose (`verbose.rs`)**: Macros and utilities for verbose logging and debugging.

### 6. Configuration & State
- **Bookmarks (`bookmarks.rs`)**: Manages saved connections in `~/.rustyftp/connections.toml`.
- **History**: Uses `rustyline` to maintain command history in `~/.rustyftp/history`.

## Data Flow

1.  **Initialization**: `main` parses args -> connects to server -> initializes `TransferManager`.
2.  **Command Loop**: The client enters a REPL loop, waiting for user input.
3.  **Command Execution**:
    *   **Foreground**: Simple commands (ls, cd) are executed directly.
    *   **Background**: Transfer commands with `&` spawn a new thread via `TransferManager`.
4.  **Background Transfers**:
    *   A new connection is established for the background thread (to avoid blocking the main control connection).
    *   The file is transferred in chunks.
    *   Progress is updated in the shared `TransferTask`.
    *   The UI thread can query `TransferManager` (via `jobs` command) to display status.

## Future Architecture (Refactoring)

We are currently in the process of refactoring the codebase to reduce duplication between FTP and SFTP clients. The goal is to introduce a `FileTransferClient` trait that abstracts the protocol-specific details, allowing for a unified REPL and command handling logic.

See [REFACTORING_PLAN.md](REFACTORING_PLAN.md) for details.
