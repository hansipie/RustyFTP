[Update — 2025-11-16]
- FTP: background transfers via '&' WITHOUT progress bar; track with 'jobs'; cancel with 'cancel <id>'.
- FTP: foreground transfers keep progress bars and ESC/Ctrl+B cancellation.
- SFTP: background transfers not yet supported (parity coming soon).

# Background Transfer Management

RustyFTP now supports background transfer management, allowing you to download/upload files without blocking the REPL interface.

## Overview

The background transfer management system is inspired by Claude Code's UX and offers:

- **Non-blocking transfers**: Transfers run in the background without blocking the REPL
- **Transfer tracking**: Each transfer receives a unique ID for easy tracking
- **History**: Completed transfers are kept in history
- **Cancellation**: Ability to cancel transfers in progress
- **Detailed information**: View progress, speed, ETA, etc.

## Architecture

### Main Components

#### `TransferManager`
The central manager that:
- Creates and tracks active transfers
- Maintains a history of completed transfers
- Assigns unique IDs to each transfer
- Allows transfer cancellation

#### `TransferTask`
Represents an individual transfer with:
- Unique ID
- File name and path (local and remote)
- Direction (Upload/Download)
- State (Running, Completed, Failed, Cancelled)
- Progress information (bytes transferred, speed, ETA)
- Timestamps (start, end)
- Error messages if any

#### `ProgressInfo`
Progress tracking:
- Bytes transferred / total
- Automatic percentage calculation
- Transfer speed calculation
- Estimated time remaining (ETA)

## Available Commands

### `jobs`
List all transfers (active and recent)

```
ftp> jobs
Transfer Jobs:
────────────────────────────────────────────────────────────────────────────────────────────────────
ID   STATUS       TYPE       FILE                           SIZE            PROGRESS   SPEED
────────────────────────────────────────────────────────────────────────────────────────────────────
1    Running      Download   large-file.zip                 500.00 MB       [████░░░░] 45%         5.20 MB/s
2    Completed    Upload     document.pdf                   2.50 MB         [████████] 100%        -
3    Failed       Download   archive.tar.gz                 1.20 GB         [██░░░░░░] 25%         -
     Error: Connection lost
────────────────────────────────────────────────────────────────────────────────────────────────────
  Summary: Active: 1 | Total: 3 | Use 'jobs <id>' for details | 'cancel <id>' to cancel
```

### `jobs <id>`
Display detailed information about a specific transfer

```
ftp> jobs 1
Transfer #1
════════════════════════════════════════════════════════════
  File: large-file.zip
  Direction: Download
  Status: Running
  Remote Path: /files/large-file.zip
  Local Path: large-file.zip
────────────────────────────────────────────────────────────
  Progress: 225.00 MB / 500.00 MB (45%)
  [████████████████░░░░░░░░░░░░░░░░░░░░░░░░] 45%
  Speed: 5.20 MB/s
  ETA: 52s
────────────────────────────────────────────────────────────
  Started: 2025-11-16 14:23:45
  Duration: 43s
════════════════════════════════════════════════════════════
```

### `cancel <id>`
Cancel a transfer in progress

```
ftp> cancel 1
Cancelled transfer #1
```

### `clear-jobs`
Clear the history of completed/failed transfers

```
ftp> clear-jobs
Cleared 5 completed transfers from history
```

## Transfer States

### Running (Cyan)
The transfer is currently executing

### Completed (Green)
The transfer completed successfully

### Failed (Red)
The transfer failed (with error message)

### Cancelled (Yellow)
The transfer was cancelled by the user

## Technical Details

### Thread Safety
- Use of `Arc<Mutex<>>` for safe sharing between threads
- `AtomicBool` for cancellation flags
- `AtomicUsize` for unique ID generation

### Memory Management
- History limited to the last 50 transfers by default
- Auto-cleanup of old transfers
- Manual cleanup available with `clear-jobs`

### Performance Calculations

#### Transfer Speed
```rust
speed = bytes_transferred / elapsed_time_seconds
```

#### ETA (Estimated Time of Arrival)
```rust
remaining_bytes = total_bytes - bytes_transferred
eta_seconds = remaining_bytes / speed
```

#### Percentage
```rust
percent = (bytes_transferred / total_bytes) * 100
```

## Data Formatting

### File Sizes
Automatic display in appropriate units:
- < 1024 bytes: "500 B"
- < 1 MB: "750.50 KB"
- < 1 GB: "500.25 MB"
- >= 1 GB: "1.50 GB"

### Transfer Speed
Format: `{size}/s`
Example: "5.20 MB/s"

### Duration
Adaptive format:
- < 60s: "45s"
- < 1h: "5m 23s"
- >= 1h: "1h 23m 45s"

### Progress Bars

#### Transfer List (20 characters)
```
[████████████░░░░░░░░] 60%
```

#### Transfer Details (40 characters)
```
[████████████████████████░░░░░░░░░░░░░░░░] 60%
```

## Upcoming Features

### Next Phase (TODO)
1. **Real Background Execution**:
   - Syntax `get <file> &` to launch a background transfer
   - Separate thread for each transfer
   - Non-blocking REPL during transfers

2. **Multiple Simultaneous Transfers**:
   - Support for multiple parallel downloads
   - Configurable limit on concurrent transfers

3. **Transfer Resume**:
   - Saving state of interrupted transfers
   - `resume <id>` command to resume a transfer

4. **Persistence**:
   - Saving history to disk
   - Preservation between sessions

5. **UI Improvements**:
   - Interactive menu to navigate transfers (Claude Code `/bashes` style)
   - Arrow key navigation
   - Quick keys (K for kill, R for retry, etc.)

## Usage Examples

### Scenario 1: Simple Download with Tracking
```bash
ftp> get large-file.zip
Downloading large-file.zip [████████░░] 80% | 400MB/500MB | 5.2MB/s | ETA: 19s
# Press ESC to cancel

ftp> jobs
# View transfer status
```

### Scenario 2: Multiple Transfers (future)
```bash
ftp> get file1.zip &
Started background transfer #1 (file1.zip)

ftp> get file2.zip &
Started background transfer #2 (file2.zip)

ftp> jobs
# View both transfers in progress

ftp> cancel 1
# Cancel the first transfer
```

### Scenario 3: Detailed Tracking
```bash
ftp> jobs 1
# View all info for transfer #1

ftp> jobs
# General list

ftp> clear-jobs
# Clean up history
```

## Development Notes

### Integration with FTP/SFTP Clients
The `TransferManager` is created during initialization of each client and is accessible throughout the REPL session.

### Common Code
Display functions (`print_jobs`, `print_job_details`) are in the `common` module to be shared between FTP and SFTP.

### Extensibility
The architecture allows easy addition of:
- New transfer states
- Additional metrics
- Configuration options
- Event notifications

## References

- [Claude Code Background Tasks Documentation](https://code.claude.com/docs)
- [CLI Progress Indicators Best Practices](https://clig.dev/)
- [indicatif crate](https://docs.rs/indicatif/) - used for progress bars
- [crossterm crate](https://docs.rs/crossterm/) - used for key detection
