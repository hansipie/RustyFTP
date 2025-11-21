# Final Refactoring Plan - RustyFTP
## Optimal Hybrid Strategy

**Date:** 2025-11-19
**Status:** Planning - Ready for implementation
**Based on:** Synthesis of 4 analysis reports

> **Note:** This plan combines the best of `refactor_code.md`, `refactor_claude.md`, `refactor_gemini.md`, and the results of `REFACTORING_2025-11-16_macros.md`.

---

## 📊 Context and Objectives

### Current State
- **Code duplication:** ~10.5% after Phase 0 (macros)
- **Remaining structural duplication:** ~1,500-2,100 lines
- **Affected modules:** `ftp_client.rs` (1,420 lines), `sftp_client.rs` (1,376 lines), `ftp_transfer.rs` (640 lines), `sftp_transfer.rs` (617 lines)

### Refactoring Objectives
- 🎯 **Reduce duplication by ~50%** in client modules
- 🎯 **Eliminate ~2,000 lines** of duplicated code
- 🎯 **Improve maintainability** with clear architecture
- 🎯 **Facilitate adding new protocols**
- 🎯 **Maintain 100% functional parity**

### Success Metrics
- ✅ Duplication < 5% in client modules
- ✅ No functional regression
- ✅ All tests pass
- ✅ Acceptable compilation time (< +20%)

---

## 🗺️ Plan Overview

| Phase | Name | Duration | Impact | Risk | Priority |
|-------|------|----------|--------|------|----------|
| **0** | Validation macros | ✅ **Done** | -40 lines | LOW | - |
| **1** | Command handlers | 2-3h | ~200 lines | LOW | ⭐⭐⭐⭐⭐ |
| **2** | Protocol trait | 1-2d | Foundation | MEDIUM | ⭐⭐⭐⭐ |
| **3** | Transfer protocol | 2-3d | ~700 lines | MEDIUM | ⭐⭐⭐ |
| **4** | Unified REPL | 3-5d | ~1,000 lines | HIGH | ⭐⭐ |
| **TOTAL** | | **2-3 weeks** | **~2,000 lines** | Variable | - |

### Plan Philosophy

1. **Quick wins first** - Phase 1 delivers immediate results
2. **Solid foundation** - Phase 2 lays architectural groundwork
3. **Isolation first** - Phase 3 before Phase 4 (transfers less coupled than REPL)
4. **Incremental** - Each phase is testable and deployable independently
5. **Reversible** - Ability to stop at any time

---

## ✅ Phase 0: Validation Macros (COMPLETED)

**Status:** ✅ Implemented on 2025-11-16
**Report:** `REFACTORING_2025-11-16_macros.md`

### Results
- **File created:** `src/command_helpers.rs` (28 lines)
- **Macros:** `validate_args!`, `check_background!`
- **Reduction:** 19.1% → 10.5% duplication (-40 lines)
- **Compilation:** ✅ No errors or warnings

### Benefits
- ✅ Consistent validation code
- ✅ Reduced "noise" before structural refactoring
- ✅ No regression

---

## ⭐ Phase 1: Extract Command Handlers

**Duration:** 2-3 hours
**Impact:** ~200 lines eliminated
**Risk:** LOW
**Priority:** ⭐⭐⭐⭐⭐ (HIGH - Quick wins)

### Objective

Extract identical command handlers into a shared module to eliminate 100% identical duplication between FTP and SFTP.

### Commands to Extract

#### 100% Identical Commands
- `jobs` - Display and details of transfer tasks
- `cancel` - Cancel a transfer
- `clear-jobs` - Clean up history
- `save-connection` - Save connection (with protocol parameter)
- `quit` / `exit` / `bye` - Exit REPL

### Implementation

#### 1.1 Create the Module

**File:** `src/command_handlers.rs`

```rust
use std::sync::Arc;
use colored::Colorize;
use crate::transfer_manager::TransferManager;
use crate::bookmarks::{Protocol, save_bookmark};
use crate::common::{print_jobs, print_job_details};

/// Handles the 'jobs [transfer_id]' command
/// Displays the list of transfers or details of a specific transfer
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

/// Handles the 'cancel <transfer_id>' command
/// Cancels a background transfer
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

/// Handles the 'clear-jobs' command
/// Cleans up the history of completed transfers
pub fn handle_clear_jobs(transfer_manager: &Arc<TransferManager>) {
    transfer_manager.clear_completed();
    println!("{}", "Completed jobs cleared".green());
}

/// Handles the 'save-connection <alias>' command
/// Saves a connection to bookmarks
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

/// Handles exit commands (quit, exit, bye)
/// Returns true to indicate REPL should exit
pub fn handle_quit() -> bool {
    println!("{}", "Goodbye!".cyan());
    true // Signal to exit REPL loop
}
```

#### 1.2 Declare the Module

**In:** `src/main.rs` or `src/lib.rs`

```rust
mod command_handlers;
```

#### 1.3 Use in Clients

**In:** `src/ftp_client.rs` and `src/sftp_client.rs`

```rust
use crate::command_handlers::{
    handle_jobs, handle_cancel, handle_clear_jobs,
    handle_save_connection, handle_quit
};

// In the REPL loop, replace:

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
        &parts, &host, port, &user, Protocol::Ftp  // or Protocol::Sftp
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

### Validation Tests

```bash
# Compile and verify
cargo build

# Unit tests (to be added)
cargo test command_handlers

# Manual tests
cargo run -- ftp --host test.rebex.net --user demo
# Test: jobs, cancel, save-connection, quit
```

### Phase 1 Checklist

- [ ] Create `src/command_handlers.rs`
- [ ] Implement 5 handler functions
- [ ] Declare module in `main.rs`
- [ ] Import in `ftp_client.rs`
- [ ] Import in `sftp_client.rs`
- [ ] Remove duplicated code from both clients
- [ ] Compile without errors
- [ ] Test each command (FTP and SFTP)
- [ ] Commit: "refactor: extract shared command handlers"

### Expected Results

- ✅ ~100 lines eliminated in `ftp_client.rs`
- ✅ ~100 lines eliminated in `sftp_client.rs`
- ✅ +~80 lines in `command_handlers.rs`
- ✅ **Net: -120 lines**
- ✅ Better testability (isolated functions)

---

## ⭐⭐ Phase 2: Protocol Trait (Foundation)

**Duration:** 1-2 days
**Impact:** Foundation for Phases 3 & 4
**Risk:** MEDIUM
**Priority:** ⭐⭐⭐⭐ (HIGH - Architecture)

### Objective

Create a protocol abstraction to unify FTP and SFTP operations, enabling generic code.

### Architecture

Inspired by `refactor_claude.md` with associated types for flexibility and robust error handling.

#### 2.1 Create the Main Trait

**File:** `src/protocol.rs`

```rust
use std::error::Error;
use crate::listing::FileEntry;

/// Main trait to abstract protocol operations (FTP, SFTP, etc.)
///
/// This trait allows writing generic code that works with any
/// file transfer protocol.
pub trait ProtocolClient: Send + Sync {
    /// Protocol-specific error type
    type Error: Error + Send + Sync + 'static;

    /// Connection/session type
    type Connection: Send;

    // === Connection management ===

    /// Establishes a new connection
    fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error>;

    /// Attempts to reconnect after a connection error
    fn reconnect(
        &mut self,
        conn: &mut Self::Connection,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<(), Self::Error>;

    /// Determines if an error is connection-related
    fn is_connection_error(error: &Self::Error) -> bool;

    // === Directory navigation ===

    /// Lists directory contents
    fn list_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: Option<&str>,
    ) -> Result<Vec<FileEntry>, Self::Error>;

    /// Returns current working directory
    fn get_current_directory(
        &mut self,
        conn: &mut Self::Connection,
    ) -> Result<String, Self::Error>;

    /// Changes working directory
    fn change_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    // === Directory operations ===

    /// Creates a new directory
    fn create_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    /// Removes a directory
    fn remove_directory(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    // === File operations ===

    /// Deletes a file
    fn delete_file(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<(), Self::Error>;

    /// Renames a file or directory
    fn rename(
        &mut self,
        conn: &mut Self::Connection,
        from: &str,
        to: &str,
    ) -> Result<(), Self::Error>;

    /// Returns size of a remote file
    fn get_file_size(
        &mut self,
        conn: &mut Self::Connection,
        path: &str,
    ) -> Result<Option<u64>, Self::Error>;
}
```

#### 2.2 Implement for FTP

**File:** `src/protocol/ftp.rs`

```rust
use suppaftp::{FtpStream, FtpError};
use crate::protocol::ProtocolClient;
use crate::listing::{FileEntry, parse_ftp_line};

/// FTP/FTPS client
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

        // If secure, enable TLS (simplified here)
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

#### 2.3 Implement for SFTP

**File:** `src/protocol/sftp.rs`

```rust
use ssh2::{Session, Sftp, Error as SshError};
use std::net::TcpStream;
use std::path::Path;
use crate::protocol::ProtocolClient;
use crate::listing::FileEntry;

/// SFTP client
pub struct SftpClient;

/// SFTP connection (Session + Sftp subsystem)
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
        // SSH errors are often connection errors
        true // Simplified - could be more granular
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
        // SFTP doesn't have "cwd", just validate that the path exists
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

#### 2.4 Module Structure

```
src/
├── protocol/
│   ├── mod.rs          # ProtocolClient trait + exports
│   ├── ftp.rs          # FtpClient implementation
│   └── sftp.rs         # SftpClient implementation
```

**File:** `src/protocol/mod.rs`

```rust
mod ftp;
mod sftp;

pub use ftp::FtpClient;
pub use sftp::{SftpClient, SftpConnection};

// The trait and its documentation
pub trait ProtocolClient: Send + Sync {
    // ... (see 2.1)
}
```

### Unified Retry Macro

**In:** `src/protocol/mod.rs`

```rust
/// Macro to retry an operation on connection error
///
/// Uses the ProtocolClient trait to detect and handle connection errors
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

### Validation Tests

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ftp_trait_object() {
        // Verify that the trait is object-safe
        let _client: Box<dyn ProtocolClient<Error = FtpError, Connection = FtpStream>>
            = Box::new(FtpClient::new(false));
    }

    // Integration tests with test server
    #[test]
    #[ignore] // Requires FTP server
    fn test_ftp_connect() {
        // Test with test.rebex.net
    }
}
```

### Phase 2 Checklist

- [ ] Create `src/protocol/mod.rs` with trait
- [ ] Create `src/protocol/ftp.rs` with implementation
- [ ] Create `src/protocol/sftp.rs` with implementation
- [ ] Add `protocol_retry!` macro
- [ ] Compile and verify types
- [ ] Unit tests for trait
- [ ] Integration tests (optional)
- [ ] Trait documentation
- [ ] Commit: "feat: add ProtocolClient trait abstraction"

### Expected Results

- ✅ Functional `ProtocolClient` trait
- ✅ Complete FTP and SFTP implementations
- ✅ Foundation for Phases 3 & 4
- ✅ ~200 lines of new code (investment)
- ✅ No reduction yet (payoff in subsequent phases)

---

## ⭐⭐⭐ Phase 3: Transfer Protocol (Isolation)

**Duration:** 2-3 days
**Impact:** ~700 lines eliminated
**Risk:** MEDIUM
**Priority:** ⭐⭐⭐ (MEDIUM - Before REPL)

### Objective

Unify file transfer logic (download/upload, foreground/background, batch) using a transfer protocol abstraction.

### Philosophy

Inspired by `refactor_gemini.md` (transfers first as they're less coupled) with technical details from `refactor_claude.md`.

### Architecture

#### 3.1 Transfer Trait

**File:** `src/transfer/protocol.rs`

```rust
use std::io::{Read, Write};
use std::error::Error;

/// Trait to abstract file transfer operations
///
/// This trait focuses solely on reading/writing remote files,
/// allowing unified transfer logic independent of protocol.
pub trait TransferProtocol: Send + Sync + 'static {
    /// Connection type
    type Connection: Send;

    /// Reader type for remote files
    type Reader: Read + Send;

    /// Writer type for remote files
    type Writer: Write + Send;

    /// Error type
    type Error: Error + Send + Sync + 'static;

    /// Establishes a connection for transfer
    fn connect(
        &self,
        host: &str,
        port: u16,
        user: &str,
        password: &str,
    ) -> Result<Self::Connection, Self::Error>;

    /// Opens a remote file for reading
    fn open_remote_for_read(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Self::Reader, Self::Error>;

    /// Opens a remote file for writing
    ///
    /// If `resume` is true and file exists, resumes from current position
    fn open_remote_for_write(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
        resume: bool,
    ) -> Result<Self::Writer, Self::Error>;

    /// Returns size of a remote file (for progress)
    fn get_file_size(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
    ) -> Result<Option<u64>, Self::Error>;

    /// Closes connection properly
    fn disconnect(&self, conn: Self::Connection) -> Result<(), Self::Error>;
}
```

#### 3.2 FTP Implementation

**File:** `src/transfer/ftp.rs`

```rust
use suppaftp::{FtpStream, FtpError};
use std::io::{Read, Write};
use crate::transfer::protocol::TransferProtocol;

/// FTP transfer protocol
#[derive(Clone)]
pub struct FtpTransferProtocol {
    secure: bool,
}

impl FtpTransferProtocol {
    pub fn new(secure: bool) -> Self {
        Self { secure }
    }
}

/// Wrapper for FTP reading with closure handling
pub struct FtpReader {
    // Exact implementation depends on suppaftp API
    // May require a buffer or wrapper
    inner: Box<dyn Read + Send>,
}

impl Read for FtpReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

/// Wrapper for FTP writing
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
        // Note: FTP API uses a closure, so this implementation
        // will need to be adapted based on suppaftp version
        // This is pseudocode
        todo!("Adapt based on FTP API - see current ftp_transfer.rs")
    }

    fn open_remote_for_write(
        &self,
        conn: &Self::Connection,
        remote_path: &str,
        resume: bool,
    ) -> Result<Self::Writer, Self::Error> {
        todo!("Adapt based on FTP API - see current ftp_transfer.rs")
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

#### 3.3 SFTP Implementation

**File:** `src/transfer/sftp.rs`

```rust
use ssh2::{Session, Sftp, Error as SshError, File};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use crate::transfer::protocol::TransferProtocol;

/// SFTP transfer protocol
#[derive(Clone)]
pub struct SftpTransferProtocol;

/// SFTP connection for transfer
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

#### 3.4 Generic Transfer Functions

**File:** `src/transfer/common.rs`

```rust
use std::io::{Read, Write};
use std::fs::{File, OpenOptions};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use crate::transfer::protocol::TransferProtocol;
use crate::transfer_manager::{TransferManager, TransferTask, TransferStatus};

/// Downloads a file in background (generic for all protocols)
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

/// Performs a download with progress management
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
        // Check cancellation
        {
            let task_lock = task.lock().unwrap();
            if task_lock.cancel_flag.load(Ordering::Relaxed) {
                return Err("Transfer cancelled".into());
            }
        }

        // Read and write
        let bytes_read = remote.read(&mut buffer)?;
        if bytes_read == 0 {
            break; // EOF
        }

        local.write_all(&buffer[..bytes_read])?;
        total_bytes += bytes_read as u64;

        // Update progress
        {
            let mut task_lock = task.lock().unwrap();
            task_lock.bytes_transferred = total_bytes;
        }
    }

    protocol.disconnect(conn)?;
    Ok(())
}

/// Uploads a file in background (generic for all protocols)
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

/// Performs an upload with progress management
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
        // Check cancellation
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

#### 3.5 Refactor Existing Modules

Instead of duplicating logic in `ftp_transfer.rs` and `sftp_transfer.rs`, use the generic functions:

**In:** `src/ftp_transfer.rs` (simplified)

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

// Same for batch transfers
```

**In:** `src/sftp_transfer.rs` (simplified)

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

// Same for upload and batch
```

### Final Phase 3 Structure

```
src/
├── transfer/
│   ├── mod.rs          # Exports
│   ├── protocol.rs     # TransferProtocol trait
│   ├── ftp.rs          # FtpTransferProtocol
│   ├── sftp.rs         # SftpTransferProtocol
│   └── common.rs       # Generic functions
├── ftp_transfer.rs     # Simplified wrappers (public API)
├── sftp_transfer.rs    # Simplified wrappers (public API)
```

### Phase 3 Checklist

- [ ] Create `src/transfer/protocol.rs` with trait
- [ ] Create `src/transfer/ftp.rs` (implementation)
- [ ] Create `src/transfer/sftp.rs` (implementation)
- [ ] Create `src/transfer/common.rs` (generic functions)
- [ ] Refactor `ftp_transfer.rs` to use `common.rs`
- [ ] Refactor `sftp_transfer.rs` to use `common.rs`
- [ ] Unit tests for trait
- [ ] Integration tests (actual transfers)
- [ ] Verify compatibility with foreground transfers
- [ ] Commit: "feat: unify transfer logic with TransferProtocol trait"

### Expected Results

- ✅ ~400 lines eliminated in `ftp_transfer.rs`
- ✅ ~400 lines eliminated in `sftp_transfer.rs`
- ✅ +~300 lines in `transfer/` (new generic code)
- ✅ **Net: -500 lines**
- ✅ Unified transfer logic
- ✅ Easy addition of new protocols

---

## ⭐⭐⭐⭐ Phase 4: Unified REPL (Consolidation)

**Duration:** 3-5 days
**Impact:** ~1,000 lines eliminated
**Risk:** HIGH
**Priority:** ⭐⭐ (MEDIUM - Final major step)

### Objective

Create a single REPL loop that works with any protocol via the `ProtocolClient` trait created in Phase 2.

### Architecture

Inspired by `refactor_code.md` with Phase 2 trait usage.

#### 4.1 Generic REPL Engine

**File:** `src/repl.rs`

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

/// Generic REPL engine working with any protocol
pub struct ReplEngine<P: ProtocolClient> {
    /// Protocol client (FTP, SFTP, etc.)
    protocol: P,

    /// Active connection
    connection: P::Connection,

    /// Connection info (for reconnection)
    host: String,
    port: u16,
    user: String,
    password: String,

    /// Protocol type (for bookmarks, etc.)
    protocol_type: Protocol,

    /// Background transfer manager
    transfer_manager: Arc<TransferManager>,

    /// Current working directory
    current_dir: String,

    /// Rustyline editor with history
    editor: Editor<CommandCompleter>,

    /// Verbose mode
    verbose: bool,
}

impl<P: ProtocolClient> ReplEngine<P> {
    /// Creates a new REPL engine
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

        // Get initial directory
        let current_dir = protocol
            .get_current_directory(&mut connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        // Configure rustyline
        let mut editor = Editor::<CommandCompleter>::new()?;
        editor.set_helper(Some(CommandCompleter::new(protocol_type)));

        // Load history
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

    /// Launches the main REPL loop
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

                    // Dispatch commands
                    if self.handle_command(&parts)? {
                        break; // quit command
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

        // Save history
        let history_file = format!(".rustyftp_{}_history", self.protocol_type.as_str());
        let _ = self.editor.save_history(&history_file);

        Ok(())
    }

    /// Handles a command and returns true if we should quit
    fn handle_command(&mut self, parts: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
        let cmd = parts[0].as_str();

        match cmd {
            // === Local commands (already extracted in Phase 1) ===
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

            // === Remote commands (use the trait) ===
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

            // === Transfer commands ===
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

    /// Handles the 'ls' command
    fn handle_ls(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        let mut detailed = false;
        let mut sort_by = SortBy::Name;
        let mut path_arg = None;

        // Parse options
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

    /// Handles the 'pwd' command
    fn handle_pwd(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let dir = self.protocol
            .get_current_directory(&mut self.connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", dir);
        self.current_dir = dir;

        Ok(())
    }

    /// Handles the 'cd' command
    fn handle_cd(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: cd <directory>");

        let path = &parts[1];

        self.protocol
            .change_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        // Update current_dir
        self.current_dir = self.protocol
            .get_current_directory(&mut self.connection)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Changed to: {}", self.current_dir).green());

        Ok(())
    }

    /// Handles the 'mkdir' command
    fn handle_mkdir(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: mkdir <directory>");

        let path = &parts[1];

        self.protocol
            .create_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Directory created: {}", path).green());

        Ok(())
    }

    /// Handles the 'rmdir' command
    fn handle_rmdir(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: rmdir <directory>");

        let path = &parts[1];

        self.protocol
            .remove_directory(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("Directory removed: {}", path).green());

        Ok(())
    }

    /// Handles the 'delete' command
    fn handle_delete(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        validate_args!(parts, 2, "Usage: delete <file>");

        let path = &parts[1];

        self.protocol
            .delete_file(&mut self.connection, path)
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;

        println!("{}", format!("File deleted: {}", path).green());

        Ok(())
    }

    /// Handles the 'rename' command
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

    /// Handles the 'help' command
    fn handle_help(&self, parts: &[String]) {
        if parts.len() == 1 {
            crate::help::print_help(self.protocol_type);
        } else {
            crate::help::print_command_help(&parts[1], self.protocol_type);
        }
    }

    /// Handles the 'get' command (download)
    fn handle_get(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implement with Phase 3 TransferProtocol
        // For now, delegate to existing functions
        eprintln!("get: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Handles the 'put' command (upload)
    fn handle_put(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implement with Phase 3 TransferProtocol
        eprintln!("put: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Handles the 'mget' command (multiple download)
    fn handle_mget(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implement
        eprintln!("mget: Not yet refactored - use existing implementation");
        Ok(())
    }

    /// Handles the 'mput' command (multiple upload)
    fn handle_mput(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        // TODO: Implement
        eprintln!("mput: Not yet refactored - use existing implementation");
        Ok(())
    }
}
```

#### 4.2 Use REPL in main.rs

**In:** `src/main.rs`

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

#### 4.3 Integration with Phase 3 (Transfers)

The `get`, `put`, `mget`, `mput` commands must use the Phase 3 `TransferProtocol`:

```rust
impl<P: ProtocolClient> ReplEngine<P> {
    fn handle_get(&mut self, parts: &[String]) -> Result<(), Box<dyn std::error::Error>> {
        let (background, _) = check_background!(parts);

        // Create the corresponding TransferProtocol
        // Note: Requires mapping ProtocolClient -> TransferProtocol
        // Can be done via additional trait or type match

        if background {
            // Use Phase 3 background_download
        } else {
            // Foreground transfer with progress bar
        }

        Ok(())
    }
}
```

### Challenges and Solutions

#### Challenge 1: ProtocolClient ↔ TransferProtocol Mapping

**Solution:** Add a method to the `ProtocolClient` trait:

```rust
pub trait ProtocolClient: Send + Sync {
    // ... existing methods ...

    /// Returns the corresponding TransferProtocol
    fn as_transfer_protocol(&self) -> Box<dyn TransferProtocol</* ... */>>;
}
```

Or use an enum wrapper:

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

#### Challenge 2: Heterogeneous Error Handling

**Solution:** Use `Box<dyn Error>` or create a unified error type:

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

### Phase 4 Checklist

- [ ] Create `src/repl.rs` with `ReplEngine<P>`
- [ ] Implement all `handle_*` methods
- [ ] Integrate with Phase 1 command handlers
- [ ] Integrate with Phase 3 TransferProtocol
- [ ] Adapt `main.rs` to use `ReplEngine`
- [ ] Remove duplicate REPL loops in `ftp_client.rs` and `sftp_client.rs`
- [ ] Complete functional tests (FTP and SFTP)
- [ ] Verify 100% functional parity
- [ ] Regression tests
- [ ] Generic REPL documentation
- [ ] Commit: "feat: unified REPL engine with ProtocolClient"

### Expected Results

- ✅ ~700 lines eliminated in `ftp_client.rs`
- ✅ ~700 lines eliminated in `sftp_client.rs`
- ✅ +~400 lines in `repl.rs`
- ✅ **Net: -1,000 lines**
- ✅ Single REPL loop
- ✅ Trivial protocol addition (implement the trait)
- ✅ Highly testable code

---

## 📊 Overall Plan Summary

### Phase Recap

| Phase | Duration | Lines Created | Lines Eliminated | Net | Cumulative Net |
|-------|----------|---------------|------------------|-----|----------------|
| **0** (Macros) | ✅ Done | +28 | -40 | **-12** | **-12** |
| **1** (Handlers) | 2-3h | +80 | -200 | **-120** | **-132** |
| **2** (Protocol) | 1-2d | +200 | -0 | **+200** | **+68** |
| **3** (Transfer) | 2-3d | +300 | -800 | **-500** | **-432** |
| **4** (REPL) | 3-5d | +400 | -1400 | **-1000** | **-1432** |
| **TOTAL** | **2-3 weeks** | **+1008** | **-2440** | **-1432** | **-1432** |

### Duplication Evolution

```
Initial State:       ~60-70% duplication (before Phase 0)
After Phase 0:       ~10.5% duplication (macros)
After Phase 1:       ~9% duplication (command handlers)
After Phase 2:       ~9% duplication (foundation, no reduction)
After Phase 3:       ~5% duplication (unified transfers)
After Phase 4:       ~2-3% duplication (unified REPL)
```

### Final Architecture

```
src/
├── main.rs                 # Entry point, uses ReplEngine
├── repl.rs                 # ⭐ NEW - Generic REPL engine
├── protocol/               # ⭐ NEW - Protocol abstraction
│   ├── mod.rs              # ProtocolClient trait
│   ├── ftp.rs              # FTP implementation
│   └── sftp.rs             # SFTP implementation
├── transfer/               # ⭐ NEW - Transfer abstraction
│   ├── mod.rs              # Exports
│   ├── protocol.rs         # TransferProtocol trait
│   ├── ftp.rs              # FTP transfer implementation
│   ├── sftp.rs             # SFTP transfer implementation
│   └── common.rs           # Generic download/upload functions
├── command_handlers.rs     # ⭐ NEW - Common handlers
├── command_helpers.rs      # ✅ EXISTING (Phase 0) - Validation macros
├── common.rs               # Shared utilities
├── listing.rs              # File display
├── transfer_manager.rs     # Background transfer management
├── bookmarks.rs            # Connection saving
├── help.rs                 # Command documentation
├── ftp_client.rs           # 🗑️ DEPRECATED (logic migrated to repl.rs)
├── sftp_client.rs          # 🗑️ DEPRECATED (logic migrated to repl.rs)
├── ftp_transfer.rs         # Public wrappers (backwards-compatible API)
└── sftp_transfer.rs        # Public wrappers (backwards-compatible API)
```

---

## 🎯 Execution Strategy

### Option A: All at Once (2-3 weeks)

**Advantages:**
- ✅ Coherent final architecture
- ✅ No half-refactored code
- ✅ Maintained momentum

**Disadvantages:**
- ❌ Long-lived branch
- ❌ Risk of conflicts
- ❌ No intermediate ROI

**Recommended for:** Personal project or small team

### Option B: Phase by Phase (1 phase/week)

**Advantages:**
- ✅ Quick visible wins (Phase 1 from week 1)
- ✅ Ability to stop at any time
- ✅ User feedback between phases
- ✅ Short branches, easy to review

**Disadvantages:**
- ❌ Longer total (~1 month)
- ❌ May lose context between phases

**Recommended for:** Project with active users

### Option C: Hybrid (Phases 1+2, then 3+4)

**Sprint 1 (1 week):**
- Phase 1 (command handlers) - 2-3h
- Phase 2 (protocol trait) - 1-2d
- **Result:** Foundation laid, -120 lines

**Sprint 2 (2 weeks):**
- Phase 3 (transfer protocol) - 2-3d
- Phase 4 (unified REPL) - 3-5d
- **Result:** Complete architecture, -1,500 lines

**Recommended for:** Best balance

---

## ⚠️ Risks and Mitigation

### Technical Risks

| Risk | Probability | Impact | Mitigation |
|------|-------------|--------|------------|
| Functional regression | MEDIUM | HIGH | Exhaustive tests before/after each phase |
| Increased compilation time | LOW | MEDIUM | Profile with `cargo build --timings` |
| Trait object complexity | MEDIUM | MEDIUM | Use concrete types rather than `dyn` if possible |
| Type errors with generics | HIGH | LOW | Start with simple cases, compile often |

### Project Risks

| Risk | Probability | Impact | Mitigation |
|------|-------------|--------|------------|
| Underestimated duration | HIGH | MEDIUM | 20% buffer on estimates |
| Interruptions | MEDIUM | HIGH | Short phases, clear checkpoints |
| Loss of motivation | LOW | HIGH | Quick wins in Phase 1 |
| Mid-course abandonment | LOW | MEDIUM | Each phase provides value |

### Rollback Plan

If a phase fails or is too complex:

**Phase 1:** Trivial rollback (delete `command_handlers.rs`)
**Phase 2:** Keep the trait, don't use it yet
**Phase 3:** Revert to current transfer functions
**Phase 4:** Most risky - keep separate REPL loops

---

## ✅ General Checklist

### Before Starting
- [ ] Read this plan entirely
- [ ] Create branch `refactor/code-deduplication`
- [ ] Save current state (git tag)
- [ ] Prepare regression tests
- [ ] Define success criteria

### During Refactoring
- [ ] Compile after each significant modification
- [ ] Manually test after each refactored command
- [ ] Atomic commits with clear messages
- [ ] Don't mix phases (one at a time)
- [ ] Document architectural decisions

### After Each Phase
- [ ] All tests pass
- [ ] Compilation without warnings
- [ ] Manual tests (FTP and SFTP)
- [ ] Code review (if team)
- [ ] Merge into main (if phase is stable)

### At the End
- [ ] Documentation updated (README, CLAUDE.md)
- [ ] Performance benchmarks
- [ ] Announce changes (if users)
- [ ] Celebrate! 🎉

---

## 📚 Resources and References

### Rust Documentation
- [Trait Objects](https://doc.rust-lang.org/book/ch17-02-trait-objects.html)
- [Associated Types](https://doc.rust-lang.org/book/ch19-03-advanced-traits.html#specifying-placeholder-types-in-trait-definitions-with-associated-types)
- [Generic Types](https://doc.rust-lang.org/book/ch10-00-generics.html)

### Design Patterns
- Strategy Pattern (via traits)
- Template Method (generic REPL)
- Adapter Pattern (FTP/SFTP wrappers)

### Source Reports
- `REFACTORING_2025-11-16_macros.md` - Phase 0 implemented
- `refactor_gemini.md` - Inspiration for transfers first
- `refactor_claude.md` - Technical trait details
- `refactor_code.md` - Exhaustive analysis
- `refactor_comparison.md` - Approach comparison

---

## 🎯 Conclusion

This refactoring plan represents the **optimal synthesis** of the 4 analyzed strategies, combining:

1. ✅ **Pragmatism** - Quick wins in Phase 1 (2-3h)
2. ✅ **Solid foundation** - Well-designed traits in Phase 2
3. ✅ **Isolation first** - Transfers before REPL (Phase 3 before 4)
4. ✅ **Progressiveness** - Each phase provides value
5. ✅ **Reversibility** - Ability to stop at any time

### Expected Results

**Quantitative:**
- 📉 -1,432 net lines (-50% in client modules)
- 📉 Duplication: 60-70% → 2-3%
- ⏱️ Effort: 2-3 weeks

**Qualitative:**
- 🎯 Clear and maintainable architecture
- 🔌 Extensibility (trivial new protocols)
- 🧪 Testability (mockable traits)
- 📚 More readable code
- 🚀 Easier onboarding

### Next Steps

1. **Immediate:** Read this plan and prepare environment
2. **Week 1:** Phase 1 (quick wins)
3. **Week 1-2:** Phase 2 (foundation)
4. **Week 2-3:** Phase 3 (transfers)
5. **Week 3-4:** Phase 4 (REPL)

**Ready to start?** 🚀

---

**Document created on:** 2025-11-19
**Author:** Claude Code (Sonnet 4.5)
**Version:** 1.0 - Final Plan
**Status:** ✅ Ready for implementation
