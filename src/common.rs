use owo_colors::OwoColorize;
use rustyline::completion::Pair;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::Helper;
use std::sync::{Arc, Mutex};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::time::Duration;

/// Commands completer for rustyline (generic for both FTP and SFTP)
pub struct CommandCompleter {
    commands: Vec<String>,
    remote_files: Arc<Mutex<Vec<String>>>,
    remote_commands: Vec<&'static str>,
}

impl CommandCompleter {
    pub fn new(commands: Vec<String>, remote_commands: Vec<&'static str>) -> Self {
        Self {
            commands,
            remote_files: Arc::new(Mutex::new(Vec::new())),
            remote_commands,
        }
    }

    pub fn remote_files_ref(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.remote_files)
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

        // Parse the command and argument
        let parts: Vec<&str> = line_prefix.split_whitespace().collect();

        // If we're at the start or completing the command itself
        if parts.is_empty() || (parts.len() == 1 && !line_prefix.ends_with(char::is_whitespace)) {
            let candidates: Vec<Pair> = self.commands
                .iter()
                .filter(|cmd| cmd.starts_with(line_prefix))
                .map(|cmd| Pair {
                    display: cmd.clone(),
                    replacement: cmd.clone(),
                })
                .collect();
            Ok((0, candidates))
        } else if parts.len() >= 1 {
            // We're completing an argument (file/directory name)
            let command = parts[0];

            if self.remote_commands.contains(&command) {
                // Get the partial filename being typed
                let arg_start = if parts.len() > 1 {
                    line_prefix.rfind(char::is_whitespace).map(|i| i + 1).unwrap_or(0)
                } else {
                    pos
                };
                let partial = &line_prefix[arg_start..];

                // Get remote files from cache
                if let Ok(remote_files) = self.remote_files.lock() {
                    let candidates: Vec<Pair> = remote_files
                        .iter()
                        .filter(|file| file.starts_with(partial))
                        .map(|file| Pair {
                            display: file.clone(),
                            replacement: file.clone(),
                        })
                        .collect();
                    return Ok((arg_start, candidates));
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

/// Key actions detected during transfers
#[derive(Debug, PartialEq)]
pub enum KeyAction {
    None,
    Cancel,      // ESC key
    Background,  // Ctrl+B (reserved for future use)
}

/// Check for key presses (non-blocking) - ESC to cancel
pub fn check_key_action() -> KeyAction {
    if event::poll(Duration::from_millis(0)).unwrap_or(false) {
        if let Ok(Event::Key(key)) = event::read() {
            if key.kind == KeyEventKind::Press {
                if key.code == KeyCode::Esc {
                    return KeyAction::Cancel;
                }
                // Ctrl+B reserved for future background transfer support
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
            for entry in entries {
                if let Ok(entry) = entry {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if path.is_dir() {
                        println!("{}/", name.blue());
                    } else {
                        println!("{}", name);
                    }
                }
            }
            Ok(())
        }
        Err(e) => Err(format!("Error listing local files: {}", e)),
    }
}

/// Print help message for FTP commands
pub fn print_ftp_help() {
    println!("Available commands:");
    println!("{}", "  Remote commands:".bright_cyan());
    println!("  help                    - Show this help message");
    println!("  ls [path]               - List files in current or specified directory");
    println!("  pwd                     - Print working directory");
    println!("  cd <directory>          - Change directory");
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local]    - Download file from server");
    println!("  put <local> [remote]    - Upload file to server");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!();
    println!("{}", "  Local commands:".bright_cyan());
    println!("  lcd <directory>         - Change local directory");
    println!("  lpwd                    - Print local working directory");
    println!("  lls [path]              - List local files");
    println!();
    println!("{}", "  Other:".bright_cyan());
    println!("  quit                    - Disconnect and exit");
}

/// Print help message for SFTP commands
pub fn print_sftp_help() {
    println!("Available commands:");
    println!("{}", "  Remote commands:".bright_cyan());
    println!("  help                    - Show this help message");
    println!("  ls [path]               - List files in current or specified directory");
    println!("  pwd                     - Print working directory");
    println!("  cd <directory>          - Change directory");
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local]    - Download file from server");
    println!("  put <local> [remote]    - Upload file to server");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!("  stat <file>             - Show file statistics");
    println!();
    println!("{}", "  Local commands:".bright_cyan());
    println!("  lcd <directory>         - Change local directory");
    println!("  lpwd                    - Print local working directory");
    println!("  lls [path]              - List local files");
    println!();
    println!("{}", "  Other:".bright_cyan());
    println!("  quit                    - Disconnect and exit");
}

/// Print jobs/transfer history message
pub fn print_jobs() {
    println!("{}", "Transfer history (feature in development):".cyan());
    println!("  No transfer history available yet");
    println!("  {} Press ESC during transfers to cancel", "Tip:".yellow());
}
