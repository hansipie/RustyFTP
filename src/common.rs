use owo_colors::OwoColorize;
use rustyline::completion::Pair;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::Helper;
use std::sync::{Arc, Mutex};
use std::io::{self, Write};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::time::Duration;
use strsim::jaro_winkler;
use crate::mutex_utils::safe_lock;

/// Parse command line respecting quoted strings
pub fn parse_command_line(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current_arg = String::new();
    let mut in_quotes = false;
    let chars = input.chars();

    for ch in chars {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            ' ' | '\t' if !in_quotes => {
                if !current_arg.is_empty() {
                    args.push(current_arg.clone());
                    current_arg.clear();
                }
            }
            _ => {
                current_arg.push(ch);
            }
        }
    }
    
    if !current_arg.is_empty() {
        args.push(current_arg);
    }
    
    args
}

/// Commands completer for rustyline (generic for both FTP and SFTP)
pub struct CommandCompleter {
    commands: Vec<String>,
    remote_files: Arc<Mutex<Vec<String>>>,
    remote_commands: Vec<&'static str>,
    local_commands: Vec<&'static str>,
}

impl CommandCompleter {
    pub fn new(commands: Vec<String>, remote_commands: Vec<&'static str>) -> Self {
        let local_commands = vec!["lcd", "lls", "put", "upload", "mput"];
        Self {
            commands,
            remote_files: Arc::new(Mutex::new(Vec::new())),
            remote_commands,
            local_commands,
        }
    }

    pub fn remote_files_ref(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.remote_files)
    }

    /// Get local files and directories for completion
    fn get_local_files(&self, partial_path: &str) -> Vec<String> {
        use std::path::Path;

        // Determine the directory to search and the prefix to match
        let (search_dir, prefix) = if partial_path.is_empty() {
            (".", "")
        } else {
            let path = Path::new(partial_path);
            if partial_path.ends_with('/') || partial_path.ends_with('\\') {
                // User typed a directory separator, complete from that directory
                (partial_path, "")
            } else if let Some(parent) = path.parent() {
                let parent_str = parent.to_str().unwrap_or(".");
                let parent_str = if parent_str.is_empty() { "." } else { parent_str };
                let file_name = path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                (parent_str, file_name)
            } else {
                (".", partial_path)
            }
        };

        // Read directory and collect matching entries
        let mut results = Vec::new();
        if let Ok(entries) = std::fs::read_dir(search_dir) {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    // Skip hidden files on Unix (starting with .)
                    if name.starts_with('.') && !prefix.starts_with('.') {
                        continue;
                    }

                    if name.starts_with(prefix) {
                        // Build the full path to return
                        let full_path = if search_dir == "." && !partial_path.contains('/') && !partial_path.contains('\\') {
                            name.clone()
                        } else {
                            let separator = if search_dir.contains('\\') { "\\" } else { "/" };
                            if search_dir == "." {
                                name.clone()
                            } else {
                                format!("{}{}{}", search_dir.trim_end_matches('/').trim_end_matches('\\'), separator, name)
                            }
                        };

                        // Add trailing separator for directories
                        if entry.path().is_dir() {
                            let separator = if full_path.contains('\\') { "\\" } else { "/" };
                            results.push(format!("{}{}", full_path, separator));
                        } else {
                            results.push(full_path);
                        }
                    }
                }
            }
        }

        results.sort();
        results
    }
}

impl rustyline::completion::Completer for CommandCompleter {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &rustyline::Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let line_prefix = &line[..pos];

        // Find the first whitespace to separate command from arguments
        let first_space = line_prefix.find(char::is_whitespace);

        // If we're completing the command itself
        if first_space.is_none() {
            let candidates: Vec<Pair> = self.commands
                .iter()
                .filter(|cmd| cmd.starts_with(line_prefix))
                .map(|cmd| Pair {
                    display: cmd.clone(),
                    replacement: cmd.clone(),
                })
                .collect();
            Ok((0, candidates))
        } else if let Some(space_pos) = first_space {
            // We're completing an argument (file/directory name)
            let command = line_prefix[..space_pos].trim();

            // Check if this is a local file command
            if self.local_commands.contains(&command) {
                // Complete with local files
                let after_cmd = &line_prefix[space_pos..];
                let trimmed_start = after_cmd.len() - after_cmd.trim_start().len();
                let arg_start = space_pos + trimmed_start;

                let partial = &line_prefix[arg_start..];

                // Check if the partial starts with a quote and strip it for matching
                let (search_term, in_quotes, replacement_start) = if let Some(stripped) = partial.strip_prefix('"') {
                    (stripped, true, arg_start + 1)
                } else {
                    (partial, false, arg_start)
                };

                let local_files = self.get_local_files(search_term);
                let candidates: Vec<Pair> = local_files
                    .iter()
                    .map(|file| {
                        // Escape spaces in filenames for the replacement
                        let escaped = if file.contains(' ') {
                            if in_quotes {
                                // Already in quotes, complete and add closing quote
                                format!("{}\"", file)
                            } else {
                                // Add quotes around the filename
                                format!("\"{}\"", file)
                            }
                        } else {
                            file.clone()
                        };
                        Pair {
                            display: file.clone(),
                            replacement: escaped,
                        }
                    })
                    .collect();
                return Ok((replacement_start, candidates));
            } else if self.remote_commands.contains(&command) {
                // Complete with remote files
                let after_cmd = &line_prefix[space_pos..];
                let trimmed_start = after_cmd.len() - after_cmd.trim_start().len();
                let arg_start = space_pos + trimmed_start;

                let partial = &line_prefix[arg_start..];

                // Check if the partial starts with a quote and strip it for matching
                let (search_term, in_quotes, replacement_start) = if let Some(stripped) = partial.strip_prefix('"') {
                    (stripped, true, arg_start + 1)
                } else {
                    (partial, false, arg_start)
                };

                // Get remote files from cache
                if let Ok(remote_files) = self.remote_files.lock() {
                    let candidates: Vec<Pair> = remote_files
                        .iter()
                        .filter(|file| file.starts_with(search_term))
                        .map(|file| {
                            // Escape spaces in filenames for the replacement
                            let escaped = if file.contains(' ') {
                                if in_quotes {
                                    // Already in quotes, complete and add closing quote
                                    format!("{}\"", file)
                                } else {
                                    // Add quotes around the filename
                                    format!("\"{}\"", file)
                                }
                            } else {
                                file.clone()
                            };
                            Pair {
                                display: file.clone(),
                                replacement: escaped,
                            }
                        })
                        .collect();
                    return Ok((replacement_start, candidates));
                }
            }

            Ok((pos, vec![]))
        } else {
            Ok((pos, vec![]))
        }
    }
}

impl Hinter for CommandCompleter {
    type Hint = String;
}

impl Highlighter for CommandCompleter {}

impl Validator for CommandCompleter {}

impl Helper for CommandCompleter {}

/// Format the prompt with path truncation
/// Example: "ftp:/very/long/path/to/directory>" becomes "ftp:/.../directory>"
pub fn format_prompt(protocol: &str, path: &str) -> String {
    const MAX_PATH_LEN: usize = 40;

    let truncated_path = if path.len() > MAX_PATH_LEN {
        // Extract the last directory component
        if let Some(last_sep) = path.rfind('/') {
            let last_part = &path[last_sep..];
            if last_part.len() < MAX_PATH_LEN - 4 {
                format!("/...{}", last_part)
            } else {
                format!("/...{}", &last_part[..MAX_PATH_LEN - 4])
            }
        } else {
            format!("/...{}", &path[path.len().saturating_sub(MAX_PATH_LEN - 4)..])
        }
    } else {
        path.to_string()
    };

    format!("{}:{}> ", protocol, truncated_path)
}

/// Get history file path
pub fn get_history_path() -> std::path::PathBuf {
    let mut path = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    path.push(".rustyftp");
    std::fs::create_dir_all(&path).ok();
    path.push("history");
    path
}

/// Ask for user confirmation (y/n)
pub fn confirm(prompt: &str) -> bool {
    print!("{} ", format!("{} (y/n): ", prompt).yellow());
    let _ = io::stdout().flush();

    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_ok() {
        let answer = input.trim().to_lowercase();
        answer == "y" || answer == "yes"
    } else {
        false
    }
}

/// Find similar commands using fuzzy matching
pub fn suggest_similar_command(input: &str, commands: &[&str]) -> Option<String> {
    const THRESHOLD: f64 = 0.7; // Minimum similarity score (0.0 to 1.0)

    let mut best_match: Option<(String, f64)> = None;

    for &cmd in commands {
        let similarity = jaro_winkler(input, cmd);

        if similarity >= THRESHOLD {
            if let Some((_, best_score)) = best_match {
                if similarity > best_score {
                    best_match = Some((cmd.to_string(), similarity));
                }
            } else {
                best_match = Some((cmd.to_string(), similarity));
            }
        }
    }

    best_match.map(|(cmd, _)| cmd)
}

/// Print "unknown command" message with suggestions
pub fn print_unknown_command(command: &str, available_commands: &[&str]) {
    eprintln!("{}", format!("Unknown command: {}", command).red());

    if let Some(suggestion) = suggest_similar_command(command, available_commands) {
        eprintln!("{}", format!("Did you mean '{}'?", suggestion).yellow());
    }

    eprintln!("Type 'help' for available commands.");
}

/// Key actions detected during transfers
#[derive(Debug, PartialEq)]
pub enum KeyAction {
    None,
    Cancel,      // ESC key
    Background,  // Ctrl+B - move transfer to background
}

/// Check for key presses (non-blocking) - ESC to cancel, Ctrl+B to background
pub fn check_key_action() -> KeyAction {
    if event::poll(Duration::from_millis(0)).unwrap_or(false) {
        if let Ok(Event::Key(key)) = event::read() {
            if key.kind == KeyEventKind::Press {
                if key.code == KeyCode::Esc {
                    return KeyAction::Cancel;
                }
                // Ctrl+B to move transfer to background
                if key.code == KeyCode::Char('b') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return KeyAction::Background;
                }
            }
        }
    }
    KeyAction::None
}

/// Execute local change directory command
pub fn execute_lcd(parts: &[&str]) -> Result<(), String> {
    if parts.len() < 2 {
        return Err("Usage: lcd <directory>".to_string());
    }
    match std::env::set_current_dir(parts[1]) {
        Ok(_) => {
            let cwd = std::env::current_dir().unwrap_or_default();
            println!("{}", format!("Local directory changed to {}", cwd.display()).green());
            Ok(())
        }
        Err(e) => Err(format!("Error changing local directory: {}", e)),
    }
}

/// Execute local print working directory command
pub fn execute_lpwd() -> Result<(), String> {
    match std::env::current_dir() {
        Ok(path) => {
            println!("{}", path.display());
            Ok(())
        }
        Err(e) => Err(format!("Error getting local directory: {}", e)),
    }
}

/// Execute local list files command
pub fn execute_lls(parts: &[&str]) -> Result<(), String> {
    let path = parts.get(1).copied().unwrap_or(".");
    match std::fs::read_dir(path) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() {
                    println!("{}/", name.blue());
                } else {
                    println!("{}", name);
                }
            }
            Ok(())
        }
        Err(e) => Err(format!("Error listing local files: {}", e)),
    }
}

/// Print help message for FTP commands
pub fn print_ftp_help() {
    use owo_colors::OwoColorize;

    println!("Available commands:");
    println!("{}", "  Remote commands:".bright_cyan());
    println!("  help [command]          - Show this help message or help for a specific command");
    println!("  ls [-l] [-S|-t] [path]  - List files (use -l for detailed view, -S to sort by size, -t by date)");
    println!("  pwd                     - Print working directory");
    println!("  cd <directory>          - Change directory");
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local] [&] - Download file (add & for background)");
    println!("  put <local> [remote] [&] - Upload file (add & for background)");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!();
    println!("{}", "  Transfer management:".bright_cyan());
    println!("  jobs [id]               - List transfers or show details");
    println!("  cancel <id>             - Cancel a transfer");
    println!("  clear-jobs              - Clear completed transfers");
    println!();
    println!("{}", "  During transfers:".bright_cyan());
    println!("  ESC                     - Cancel transfer");
    println!("  Ctrl+B                  - Move transfer to background");
    println!();
    println!("{}", "  Local commands:".bright_cyan());
    println!("  lcd <directory>         - Change local directory");
    println!("  lpwd                    - Print local working directory");
    println!("  lls [path]              - List local files");
    println!();
    println!("{}", "  Connection management:".bright_cyan());
    println!("  save-connection <name> [desc] - Save current connection for quick access");
    println!("  delete-connection <name>      - Delete a saved connection");
    println!();
    println!("{}", "  Other:".bright_cyan());
    println!("  verbose [on|off]        - Show or toggle verbose mode");
    println!("  quit                    - Disconnect and exit");
    println!();
    if crate::verbose::is_enabled() {
        println!("{}", "  VERBOSE MODE ENABLED".bright_green().bold());
        println!("  Protocol commands and responses are being logged");
        println!("  [VERBOSE] messages show detailed server communication");
    } else {
        println!("{}", "  Tip:".bright_yellow());
        println!("  Use 'verbose on' or -v flag to see detailed protocol messages");
        println!("  Example: rustyftp ftp --host server.com --user name -v");
    }
}

/// Print help message for SFTP commands
pub fn print_sftp_help() {
    use owo_colors::OwoColorize;

    println!("Available commands:");
    println!("{}", "  Remote commands:".bright_cyan());
    println!("  help [command]          - Show this help message or help for a specific command");
    println!("  ls [-l] [-S|-t] [path]  - List files (use -l for detailed view, -S to sort by size, -t by date)");
    println!("  pwd                     - Print working directory");
    println!("  cd <directory>          - Change directory");
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local] [&] - Download file (add & for background)");
    println!("  put <local> [remote] [&] - Upload file (add & for background)");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!("  stat <file>             - Show file statistics");
    println!();
    println!("{}", "  Transfer management:".bright_cyan());
    println!("  jobs [id]               - List transfers or show details");
    println!("  cancel <id>             - Cancel a transfer");
    println!("  clear-jobs              - Clear completed transfers");
    println!();
    println!("{}", "  During transfers:".bright_cyan());
    println!("  ESC                     - Cancel transfer");
    println!("  Ctrl+B                  - Move transfer to background");
    println!();
    println!("{}", "  Local commands:".bright_cyan());
    println!("  lcd <directory>         - Change local directory");
    println!("  lpwd                    - Print local working directory");
    println!("  lls [path]              - List local files");
    println!();
    println!("{}", "  Connection management:".bright_cyan());
    println!("  save-connection <name> [desc] - Save current connection for quick access");
    println!("  delete-connection <name>      - Delete a saved connection");
    println!();
    println!("{}", "  Other:".bright_cyan());
    println!("  verbose [on|off]        - Show or toggle verbose mode");
    println!("  quit                    - Disconnect and exit");
    println!();
    if crate::verbose::is_enabled() {
        println!("{}", "  VERBOSE MODE ENABLED".bright_green().bold());
        println!("  Protocol commands and responses are being logged");
        println!("  [VERBOSE] messages show detailed server communication");
    } else {
        println!("{}", "  Tip:".bright_yellow());
        println!("  Use 'verbose on' or -v flag to see detailed protocol messages");
        println!("  Example: rustyftp sftp --host server.com --user name -v");
    }
}

use crate::transfer_manager::{TransferManager, format_bytes, format_speed, format_duration};
use indicatif::{ProgressBar, ProgressStyle};

/// Create a simple progress bar without transfer ID (for foreground transfers)
pub fn create_simple_progress_bar(file_name: &str, file_size: Option<u64>) -> ProgressBar {
    use owo_colors::OwoColorize;
    
    if let Some(size) = file_size {
        let pb = ProgressBar::new(size);
        
        // Create the template with ANSI color codes directly
        let help_text = format!("{}", "- ESC to cancel or Ctrl+B to background".green());
        let template_str = format!("{{msg}} [{{bar:40.cyan/blue}}] {{bytes}}/{{total_bytes}} ({{eta}}) {}", help_text);
        
        if let Ok(style) = ProgressStyle::default_bar().template(&template_str) {
            pb.set_style(style.progress_chars("#>-"));
        }
        pb.set_message(format!("Downloading {}", file_name));
        pb
    } else {
        let pb = ProgressBar::new_spinner();
        let help_text = format!("{}", "- ESC to cancel or Ctrl+B to background".green());
        pb.set_message(format!("Downloading {} (unknown size) {}", file_name, help_text));
        pb
    }
}

/// Print list of all transfers
pub fn print_jobs(manager: &TransferManager) {
    let transfers = manager.list_all_transfers();
    let batch_transfers = manager.list_all_batch_transfers();
    let total_transfers = transfers.len() + batch_transfers.len();

    if total_transfers == 0 {
        println!("{}", "No transfers found".yellow());
        println!("  {} Use 'get <file> &' or 'put <file> &' to start background transfers", "Tip:".cyan());
        println!("  {} Use 'mget <pattern> &' or 'mput <pattern> &' for batch transfers", "Tip:".cyan());
        return;
    }

    println!("{}", "Transfer Jobs:".bright_cyan());
    println!("{}", "─".repeat(100).dimmed());
    println!(
        "{:<4} {:<12} {:<10} {:<30} {:<15} {:<10} {:<12}",
        "ID", "STATUS", "TYPE", "FILE", "SIZE", "PROGRESS", "SPEED"
    );
    println!("{}", "─".repeat(100).dimmed());

    // Display individual transfers
    for transfer_arc in &transfers {
        let transfer = safe_lock(transfer_arc, "print_jobs::transfer");
        let progress = transfer.get_progress();
        let status = transfer.get_status();

        let progress_bar = if progress.total_bytes > 0 {
            let percent = progress.percent();
            let filled = (percent as usize) / 5; // 20 chars max
            let empty = 20 - filled;
            format!(
                "[{}{}] {}%",
                "█".repeat(filled),
                "░".repeat(empty),
                percent
            )
        } else {
            "[unknown]".to_string()
        };

        let speed_str = match status {
            crate::transfer_manager::TransferStatus::Running => {
                format_speed(progress.speed())
            }
            _ => "-".to_string(),
        };

        println!(
            "{:<4} {:<12} {:<10} {:<30} {:<15} {:<10} {:<12}",
            transfer.id,
            status.to_string(),
            transfer.direction.to_string(),
            if transfer.file_name.len() > 30 {
                format!("{}...", &transfer.file_name[..27])
            } else {
                transfer.file_name.clone()
            },
            format_bytes(progress.total_bytes),
            progress_bar,
            speed_str,
        );

        if let Some(ref error) = transfer.error_message {
            println!("     {}: {}", "Error".red(), error);
        }
    }

    // Display batch transfers
    for batch_arc in &batch_transfers {
        let batch = safe_lock(batch_arc, "print_jobs::batch");
        let status = batch.get_status();
        let progress = batch.get_global_progress();

        let progress_bar = if progress.total_bytes > 0 {
            let percent = progress.percent();
            let filled = (percent as usize) / 5; // 20 chars max
            let empty = 20 - filled;
            format!(
                "[{}{}] {}%",
                "█".repeat(filled),
                "░".repeat(empty),
                percent
            )
        } else {
            "[unknown]".to_string()
        };

        let speed_str = match status {
            crate::transfer_manager::TransferStatus::Running => {
                format_speed(progress.speed())
            }
            _ => "-".to_string(),
        };

        let file_display = format!("{} ({}/{})",
            batch.pattern,
            batch.completed_count(),
            batch.files.len()
        );

        println!(
            "{:<4} {:<12} {:<10} {:<30} {:<15} {:<10} {:<12}",
            batch.id,
            status.to_string(),
            format!("Batch {}", batch.direction),
            if file_display.len() > 30 {
                format!("{}...", &file_display[..27])
            } else {
                file_display
            },
            format_bytes(progress.total_bytes),
            progress_bar,
            speed_str,
        );
    }

    println!("{}", "─".repeat(100).dimmed());
    println!(
        "  {} Active: {} (+ {} batch) | Total: {} | Use 'jobs <id>' for details | 'cancel <id>' to cancel",
        "Summary:".cyan(),
        manager.active_count(),
        manager.active_batch_count(),
        total_transfers
    );
}

/// Print detailed information about a specific transfer
pub fn print_job_details(manager: &TransferManager, id: usize) {
    // Try to find as individual transfer first
    if let Some(transfer_arc) = manager.get_transfer(id) {
        let transfer = safe_lock(&transfer_arc, "print_job_details::transfer");
        let progress = transfer.get_progress();
        let status = transfer.get_status();

        println!("{}", format!("Transfer #{}", id).bright_cyan());
        println!("{}", "═".repeat(60).dimmed());
        println!("  {}: {}", "File".bright_white(), transfer.file_name);
        println!("  {}: {}", "Direction".bright_white(), transfer.direction);
        println!("  {}: {}", "Status".bright_white(), status);
        println!("  {}: {}", "Remote Path".bright_white(), transfer.remote_path);
        println!("  {}: {}", "Local Path".bright_white(), transfer.local_path);
        println!("{}", "─".repeat(60).dimmed());

        if progress.total_bytes > 0 {
            println!(
                "  {}: {} / {} ({}%)",
                "Progress".bright_white(),
                format_bytes(progress.bytes_transferred),
                format_bytes(progress.total_bytes),
                progress.percent()
            );

            let progress_bar = {
                let percent = progress.percent();
                let filled = (percent as usize * 40) / 100;
                let empty = 40 - filled;
                format!(
                    "[{}{}] {}%",
                    "█".repeat(filled).cyan(),
                    "░".repeat(empty).dimmed(),
                    percent
                )
            };
            println!("  {}", progress_bar);
        } else {
            println!("  {}: Unknown size", "Progress".bright_white());
        }

        if matches!(status, crate::transfer_manager::TransferStatus::Running) {
            println!("  {}: {}", "Speed".bright_white(), format_speed(progress.speed()));
            if let Some(eta) = progress.eta() {
                println!("  {}: {}", "ETA".bright_white(), format_duration(eta));
            }
        }

        println!("{}", "─".repeat(60).dimmed());
        println!("  {}: {}", "Started".bright_white(), {
            use std::time::UNIX_EPOCH;
            if let Ok(duration) = transfer.started_at.duration_since(UNIX_EPOCH) {
                let secs = duration.as_secs();
                chrono::DateTime::from_timestamp(secs as i64, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "Unknown".to_string())
            } else {
                "Unknown".to_string()
            }
        });

        if let Some(completed) = transfer.completed_at {
            println!("  {}: {}", "Completed".bright_white(), {
                use std::time::UNIX_EPOCH;
                if let Ok(duration) = completed.duration_since(UNIX_EPOCH) {
                    let secs = duration.as_secs();
                    chrono::DateTime::from_timestamp(secs as i64, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_else(|| "Unknown".to_string())
                } else {
                    "Unknown".to_string()
                }
            });
        }

        println!("  {}: {}", "Duration".bright_white(), format_duration(transfer.duration()));

        if let Some(ref error) = transfer.error_message {
            println!("{}", "─".repeat(60).dimmed());
            println!("  {}: {}", "Error".red(), error);
        }

        println!("{}", "═".repeat(60).dimmed());
        return;
    }

    // Try to find as batch transfer
    if let Some(batch_arc) = manager.get_batch_transfer(id) {
        let batch = safe_lock(&batch_arc, "print_job_details::batch");
        let status = batch.get_status();
        let progress = batch.get_global_progress();

        println!("{}", format!("Batch Transfer #{}", id).bright_cyan());
        println!("{}", "═".repeat(60).dimmed());
        println!("  {}: {}", "Pattern".bright_white(), batch.pattern);
        println!("  {}: {}", "Direction".bright_white(), batch.direction);
        println!("  {}: {}", "Status".bright_white(), status);
        println!("  {}: {} total", "Files".bright_white(), batch.files.len());
        println!("  {}: {} completed, {} failed", 
                 "Progress".bright_white(), 
                 batch.completed_count().to_string().green(),
                 batch.failed_count().to_string().red());
        println!("{}", "─".repeat(60).dimmed());

        if progress.total_bytes > 0 {
            println!(
                "  {}: {} / {} ({}%)",
                "Total Size".bright_white(),
                format_bytes(progress.bytes_transferred),
                format_bytes(progress.total_bytes),
                progress.percent()
            );

            let progress_bar = {
                let percent = progress.percent();
                let filled = (percent as usize * 40) / 100;
                let empty = 40 - filled;
                format!(
                    "[{}{}] {}%",
                    "█".repeat(filled).cyan(),
                    "░".repeat(empty).dimmed(),
                    percent
                )
            };
            println!("  {}", progress_bar);
        }

        if matches!(status, crate::transfer_manager::TransferStatus::Running) {
            println!("  {}: {}", "Speed".bright_white(), format_speed(progress.speed()));
            if let Some(eta) = progress.eta() {
                println!("  {}: {}", "ETA".bright_white(), format_duration(eta));
            }
        }

        println!("{}", "─".repeat(60).dimmed());
        println!("  {}: {}", "Started".bright_white(), {
            use std::time::UNIX_EPOCH;
            if let Ok(duration) = batch.started_at.duration_since(UNIX_EPOCH) {
                let secs = duration.as_secs();
                chrono::DateTime::from_timestamp(secs as i64, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "Unknown".to_string())
            } else {
                "Unknown".to_string()
            }
        });

        if let Some(completed) = batch.completed_at {
            println!("  {}: {}", "Completed".bright_white(), {
                use std::time::UNIX_EPOCH;
                if let Ok(duration) = completed.duration_since(UNIX_EPOCH) {
                    let secs = duration.as_secs();
                    chrono::DateTime::from_timestamp(secs as i64, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                        .unwrap_or_else(|| "Unknown".to_string())
                } else {
                    "Unknown".to_string()
                }
            });
        }

        println!("  {}: {}", "Duration".bright_white(), format_duration(batch.duration()));

        println!("{}", "─".repeat(60).dimmed());
        println!("  {}", "Files:".bright_white());
        for (idx, file) in batch.files.iter().enumerate() {
            let status_icon = match file.status {
                crate::transfer_manager::FileStatus::Completed => "✓".green().to_string(),
                crate::transfer_manager::FileStatus::Failed => "✗".red().to_string(),
                crate::transfer_manager::FileStatus::InProgress => "⋯".cyan().to_string(),
                crate::transfer_manager::FileStatus::Pending => "○".dimmed().to_string(),
            };
            
            print!("    {} {} ", status_icon, file.filename);
            
            if file.total_bytes > 0 {
                if file.status == crate::transfer_manager::FileStatus::InProgress {
                    print!("({} - {}%)", format_bytes(file.total_bytes).dimmed(), file.percent());
                } else {
                    print!("({})", format_bytes(file.total_bytes).dimmed());
                }
            }
            
            if let Some(ref error) = file.error_message {
                print!(" - {}: {}", "Error".red(), error);
            }
            
            println!();
            
            // Limit display to first 20 files if there are many
            if idx == 19 && batch.files.len() > 20 {
                println!("    {} ... and {} more files", "⋮".dimmed(), batch.files.len() - 20);
                break;
            }
        }

        println!("{}", "═".repeat(60).dimmed());
        return;
    }

    eprintln!("{}", format!("Transfer #{} not found", id).red());
}

/// Recursively collect local files matching a pattern
/// Returns a list of (relative_path, full_path) tuples
pub fn collect_local_files_recursive(base_dir: &str, pattern: &str) -> Result<Vec<(String, String)>, String> {
    use std::path::Path;

    let mut results = Vec::new();
    let base_path = Path::new(base_dir);

    if !base_path.exists() {
        return Err(format!("Directory does not exist: {}", base_dir));
    }

    fn visit_dirs(dir: &Path, base: &Path, pattern: &str, results: &mut Vec<(String, String)>) -> Result<(), String> {
        use crate::pattern::filter_by_pattern;

        if !dir.is_dir() {
            return Ok(());
        }

        let entries = std::fs::read_dir(dir)
            .map_err(|e| format!("Failed to read directory {}: {}", dir.display(), e))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Failed to read entry: {}", e))?;
            let path = entry.path();

            if path.is_file() {
                // Check if filename matches pattern
                if let Some(filename) = path.file_name().and_then(|n| n.to_str()) {
                    let matches = filter_by_pattern(&[filename.to_string()], pattern);
                    if !matches.is_empty() {
                        // Calculate relative path from base
                        let relative_path = path.strip_prefix(base)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .to_string();
                        let full_path = path.to_string_lossy().to_string();
                        results.push((relative_path, full_path));
                    }
                }
            } else if path.is_dir() {
                // Recursively visit subdirectories
                visit_dirs(&path, base, pattern, results)?;
            }
        }

        Ok(())
    }

    visit_dirs(base_path, base_path, pattern, &mut results)?;
    Ok(results)
}

/// Structure to hold information about a remote file or directory
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct RemoteFileInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_command_line_simple() {
        let result = parse_command_line("ls -l test");
        assert_eq!(result, vec!["ls", "-l", "test"]);
    }

    #[test]
    fn test_parse_command_line_with_quotes() {
        let result = parse_command_line("get \"my file.txt\"");
        assert_eq!(result, vec!["get", "my file.txt"]);
    }

    #[test]
    fn test_parse_command_line_multiple_quotes() {
        let result = parse_command_line("rename \"old name.txt\" \"new name.txt\"");
        assert_eq!(result, vec!["rename", "old name.txt", "new name.txt"]);
    }

    #[test]
    fn test_parse_command_line_empty() {
        let result = parse_command_line("");
        assert_eq!(result, Vec::<String>::new());
    }

    #[test]
    fn test_parse_command_line_whitespace() {
        let result = parse_command_line("  ls   -l  ");
        assert_eq!(result, vec!["ls", "-l"]);
    }

    #[test]
    fn test_parse_command_line_tabs() {
        let result = parse_command_line("cd\t/path/to/dir");
        assert_eq!(result, vec!["cd", "/path/to/dir"]);
    }

    #[test]
    fn test_parse_command_line_nested_spaces() {
        let result = parse_command_line("put \"path with  multiple   spaces.txt\"");
        assert_eq!(result, vec!["put", "path with  multiple   spaces.txt"]);
    }

    #[test]
    fn test_format_prompt_short_path() {
        let result = format_prompt("ftp", "/home/user");
        assert_eq!(result, "ftp:/home/user> ");
    }

    #[test]
    fn test_format_prompt_long_path() {
        let long_path = "/very/long/path/to/some/directory/with/many/subdirectories";
        let result = format_prompt("ftp", long_path);

        // Should be truncated and start with "ftp:/.../subdirectories> "
        assert!(result.starts_with("ftp:/..."));
        assert!(result.ends_with("> "));
        assert!(result.len() <= 50); // protocol + max path length + "> "
    }

    #[test]
    fn test_format_prompt_root() {
        let result = format_prompt("sftp", "/");
        assert_eq!(result, "sftp:/> ");
    }

    #[test]
    fn test_format_prompt_different_protocols() {
        let result1 = format_prompt("ftp", "/home");
        let result2 = format_prompt("sftp", "/home");

        assert!(result1.starts_with("ftp:"));
        assert!(result2.starts_with("sftp:"));
    }

    #[test]
    fn test_suggest_similar_command_exact_match() {
        let commands = vec!["ls", "cd", "pwd", "get", "put"];

        // High similarity should return suggestion
        let result = suggest_similar_command("lss", &commands);
        assert_eq!(result, Some("ls".to_string()));
    }

    #[test]
    fn test_suggest_similar_command_close_match() {
        let commands = vec!["ls", "cd", "pwd", "get", "put", "mkdir"];

        let result = suggest_similar_command("mkdi", &commands);
        assert_eq!(result, Some("mkdir".to_string()));
    }

    #[test]
    fn test_suggest_similar_command_no_match() {
        let commands = vec!["ls", "cd", "pwd"];

        // Very different command should not return suggestion
        let result = suggest_similar_command("xyz123", &commands);
        assert_eq!(result, None);
    }

    #[test]
    fn test_suggest_similar_command_multiple_candidates() {
        let commands = vec!["get", "put", "delete", "rename"];

        // Should return the best match
        let result = suggest_similar_command("del", &commands);
        assert_eq!(result, Some("delete".to_string()));
    }

    #[test]
    fn test_key_action_equality() {
        assert_eq!(KeyAction::None, KeyAction::None);
        assert_eq!(KeyAction::Cancel, KeyAction::Cancel);
        assert_eq!(KeyAction::Background, KeyAction::Background);

        assert_ne!(KeyAction::None, KeyAction::Cancel);
        assert_ne!(KeyAction::Cancel, KeyAction::Background);
    }
}
