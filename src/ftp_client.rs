use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;
use rustyline::completion::Pair;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::Helper;
use suppaftp::{FtpStream, FtpError};
use std::sync::{Arc, Mutex};

/// Commands completer for rustyline
struct FtpCompleter {
    commands: Vec<String>,
    remote_files: Arc<Mutex<Vec<String>>>,
}

impl FtpCompleter {
    fn new() -> Self {
        Self {
            commands: vec![
                "help".to_string(),
                "ls".to_string(),
                "list".to_string(),
                "pwd".to_string(),
                "cd".to_string(),
                "mkdir".to_string(),
                "rmdir".to_string(),
                "get".to_string(),
                "download".to_string(),
                "put".to_string(),
                "upload".to_string(),
                "delete".to_string(),
                "rm".to_string(),
                "rename".to_string(),
                "mv".to_string(),
                "lcd".to_string(),
                "lpwd".to_string(),
                "lls".to_string(),
                "quit".to_string(),
                "exit".to_string(),
                "bye".to_string(),
            ],
            remote_files: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl rustyline::completion::Completer for FtpCompleter {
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
            
            // Commands that work with remote files/directories
            let remote_commands = ["cd", "get", "download", "delete", "rm", "rename", "mv", "rmdir", "ls", "list"];
            
            if remote_commands.contains(&command) {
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

impl Hinter for FtpCompleter {
    type Hint = String;
}

impl Highlighter for FtpCompleter {}

impl Validator for FtpCompleter {}

impl Helper for FtpCompleter {}

/// Format the prompt with path truncation
/// Example: "ftp:/very/long/path/to/directory>" becomes "ftp:/.../directory>"
fn format_prompt(protocol: &str, path: &str) -> String {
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
fn get_history_path() -> std::path::PathBuf {
    let mut path = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    path.push(".rustyftp");
    std::fs::create_dir_all(&path).ok();
    path.push("history");
    path
}

pub fn run_ftp_client(host: &str, port: u16, user: &str, password: &str, secure: bool) -> Result<()> {
    println!("Connecting to {}:{} via FTP{}...", host, port, if secure { "S" } else { "" });

    let mut ftp = if secure {
        let mut ftp = FtpStream::connect(format!("{}:{}", host, port))
            .context("Failed to connect to FTP server")?;
        ftp.login(user, password)
            .context("Failed to login")?;
        ftp
    } else {
        let mut ftp = FtpStream::connect(format!("{}:{}", host, port))
            .context("Failed to connect to FTP server")?;
        ftp.login(user, password)
            .context("Failed to login")?;
        ftp
    };

    println!("{}", "Connected successfully!".green());
    println!("Type 'help' for available commands");

    // Get initial working directory
    let mut current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());

    // Setup rustyline with completion
    let completer = FtpCompleter::new();
    let remote_files_ref = Arc::clone(&completer.remote_files);
    let mut rl: Editor<FtpCompleter, FileHistory> = Editor::new()?;
    rl.set_helper(Some(completer));

    // Load history
    let history_path = get_history_path();
    if rl.load_history(&history_path).is_err() {
        // History file doesn't exist yet, that's okay
    }

    loop {
        let prompt = format_prompt("ftp", &current_dir);
        let readline = rl.readline(&prompt);

        match readline {
            Ok(input) => {
                let input = input.trim();

                if input.is_empty() {
                    continue;
                }

                // Add to history
                rl.add_history_entry(input)?;

                let parts: Vec<&str> = input.split_whitespace().collect();
                let command = parts[0];

                match command {
                    "help" => {
                        print_help();
                    }
                    "ls" | "list" => {
                        match ftp.list(parts.get(1).copied()) {
                            Ok(files) => {
                                // Extract filenames for completion cache
                                let filenames: Vec<String> = files.iter()
                                    .filter_map(|line| {
                                        // Extract filename from ls output (last field)
                                        line.split_whitespace().last().map(|s| s.to_string())
                                    })
                                    .collect();
                                
                                // Update completion cache
                                if let Ok(mut remote) = remote_files_ref.lock() {
                                    *remote = filenames;
                                }
                                
                                for file in files {
                                    // Try to detect if it's a directory (starts with 'd' in Unix permissions)
                                    if file.starts_with('d') {
                                        println!("{}", file.blue());
                                    } else {
                                        println!("{}", file);
                                    }
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error listing files: {}", e).red()),
                        }
                    }
                    "pwd" => {
                        match ftp.pwd() {
                            Ok(path) => println!("{}", path),
                            Err(e) => eprintln!("{}", format!("Error getting current directory: {}", e).red()),
                        }
                    }
                    "cd" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: cd <directory>".red());
                            continue;
                        }
                        
                        // Update file cache after successful cd
                        let update_cache = |ftp: &mut FtpStream| {
                            if let Ok(files) = ftp.list(None) {
                                let filenames: Vec<String> = files.iter()
                                    .filter_map(|line| line.split_whitespace().last().map(|s| s.to_string()))
                                    .collect();
                                if let Ok(mut remote) = remote_files_ref.lock() {
                                    *remote = filenames;
                                }
                            }
                        };
                        match ftp.cwd(parts[1]) {
                            Ok(_) => {
                                // Update current directory
                                current_dir = ftp.pwd().unwrap_or_else(|_| current_dir.clone());
                                println!("{}", format!("Changed directory to {}", current_dir).green());
                                // Update completion cache with new directory contents
                                update_cache(&mut ftp);
                            }
                            Err(e) => eprintln!("{}", format!("Error changing directory: {}", e).red()),
                        }
                    }
                    "mkdir" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: mkdir <directory>".red());
                            continue;
                        }
                        match ftp.mkdir(parts[1]) {
                            Ok(_) => println!("{}", format!("Created directory {}", parts[1]).green()),
                            Err(e) => eprintln!("{}", format!("Error creating directory: {}", e).red()),
                        }
                    }
                    "rmdir" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: rmdir <directory>".red());
                            continue;
                        }
                        match ftp.rmdir(parts[1]) {
                            Ok(_) => println!("{}", format!("Removed directory {}", parts[1]).green()),
                            Err(e) => eprintln!("{}", format!("Error removing directory: {}", e).red()),
                        }
                    }
                    "get" | "download" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: get <remote_file> [local_file]".red());
                            continue;
                        }
                        let remote_file = parts[1];
                        let local_file = parts.get(2).unwrap_or(&remote_file);

                        match ftp.retr(remote_file, |stream| {
                            let mut file = std::fs::File::create(local_file)
                                .map_err(FtpError::ConnectionError)?;
                            let mut buffer = Vec::new();
                            stream.read_to_end(&mut buffer)
                                .map_err(FtpError::ConnectionError)?;
                            std::io::Write::write_all(&mut file, &buffer)
                                .map_err(FtpError::ConnectionError)?;
                            Ok(())
                        }) {
                            Ok(_) => println!("{}", format!("Downloaded {} to {}", remote_file, local_file).green()),
                            Err(e) => eprintln!("{}", format!("Error downloading file: {}", e).red()),
                        }
                    }
                    "put" | "upload" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: put <local_file> [remote_file]".red());
                            continue;
                        }
                        let local_file = parts[1];
                        let remote_file = parts.get(2).unwrap_or(&local_file);

                        match std::fs::File::open(local_file) {
                            Ok(mut file) => {
                                match ftp.put_file(remote_file, &mut file) {
                                    Ok(_) => println!("{}", format!("Uploaded {} to {}", local_file, remote_file).green()),
                                    Err(e) => eprintln!("{}", format!("Error uploading file: {}", e).red()),
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error opening local file: {}", e).red()),
                        }
                    }
                    "delete" | "rm" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: delete <file>".red());
                            continue;
                        }
                        match ftp.rm(parts[1]) {
                            Ok(_) => println!("{}", format!("Deleted {}", parts[1]).green()),
                            Err(e) => eprintln!("{}", format!("Error deleting file: {}", e).red()),
                        }
                    }
                    "rename" | "mv" => {
                        if parts.len() < 3 {
                            eprintln!("{}", "Usage: rename <old_name> <new_name>".red());
                            continue;
                        }
                        match ftp.rename(parts[1], parts[2]) {
                            Ok(_) => println!("{}", format!("Renamed {} to {}", parts[1], parts[2]).green()),
                            Err(e) => eprintln!("{}", format!("Error renaming file: {}", e).red()),
                        }
                    }
                    "lcd" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: lcd <directory>".red());
                            continue;
                        }
                        match std::env::set_current_dir(parts[1]) {
                            Ok(_) => {
                                let cwd = std::env::current_dir().unwrap_or_default();
                                println!("{}", format!("Local directory changed to {}", cwd.display()).green());
                            }
                            Err(e) => eprintln!("{}", format!("Error changing local directory: {}", e).red()),
                        }
                    }
                    "lpwd" => {
                        match std::env::current_dir() {
                            Ok(path) => println!("{}", path.display()),
                            Err(e) => eprintln!("{}", format!("Error getting local directory: {}", e).red()),
                        }
                    }
                    "lls" => {
                        let path = parts.get(1).map(|s| *s).unwrap_or(".");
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
                            }
                            Err(e) => eprintln!("{}", format!("Error listing local files: {}", e).red()),
                        }
                    }
                    "quit" | "exit" | "bye" => {
                        println!("{}", "Disconnecting...".yellow());
                        let _ = ftp.quit();
                        break;
                    }
                    _ => {
                        eprintln!("{}", format!("Unknown command: {}. Type 'help' for available commands.", command).red());
                    }
                }
            }
            Err(ReadlineError::Interrupted) => {
                println!("{}", "CTRL-C pressed, use 'quit' to exit".yellow());
                continue;
            }
            Err(ReadlineError::Eof) => {
                println!("{}", "CTRL-D pressed, disconnecting...".yellow());
                let _ = ftp.quit();
                break;
            }
            Err(err) => {
                eprintln!("{}", format!("Error: {:?}", err).red());
                break;
            }
        }
    }

    // Save history
    rl.save_history(&history_path)?;

    Ok(())
}

fn print_help() {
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
