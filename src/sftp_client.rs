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
use ssh2::Session;
use std::net::TcpStream;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Commands completer for rustyline
struct SftpCompleter {
    commands: Vec<String>,
    remote_files: Arc<Mutex<Vec<String>>>,
}

impl SftpCompleter {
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
                "stat".to_string(),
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

impl rustyline::completion::Completer for SftpCompleter {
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
            let remote_commands = ["cd", "get", "download", "delete", "rm", "rename", "mv", "rmdir", "ls", "list", "stat"];
            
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

impl Hinter for SftpCompleter {
    type Hint = String;
}

impl Highlighter for SftpCompleter {}

impl Validator for SftpCompleter {}

impl Helper for SftpCompleter {}

/// Resolve a path (absolute or relative) against the current directory
fn resolve_path(current_dir: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()  // Absolute path
    } else {
        // Relative path - resolve against current_dir
        format!("{}/{}", current_dir.trim_end_matches('/'), path)
    }
}

/// Format the prompt with path truncation
/// Example: "sftp:/very/long/path/to/directory>" becomes "sftp:/.../directory>"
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

pub fn run_sftp_client(host: &str, port: u16, user: &str, password: &str) -> Result<()> {
    println!("Connecting to {}:{} via SFTP...", host, port);

    let tcp = TcpStream::connect(format!("{}:{}", host, port))
        .context("Failed to connect to SSH server")?;

    let mut sess = Session::new().context("Failed to create SSH session")?;
    sess.set_tcp_stream(tcp);
    sess.handshake().context("Failed to perform SSH handshake")?;

    sess.userauth_password(user, password)
        .context("Failed to authenticate")?;

    if !sess.authenticated() {
        anyhow::bail!("Authentication failed");
    }

    let sftp = sess.sftp().context("Failed to create SFTP session")?;

    println!("{}", "Connected successfully!".green());
    println!("Type 'help' for available commands");

    // Get initial working directory
    let mut current_dir = sftp.realpath(Path::new("."))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/".to_string());

    // Setup rustyline with completion
    let completer = SftpCompleter::new();
    let remote_files_ref = Arc::clone(&completer.remote_files);
    let mut rl: Editor<SftpCompleter, FileHistory> = Editor::new()?;
    rl.set_helper(Some(completer));

    // Load history
    let history_path = get_history_path();
    if rl.load_history(&history_path).is_err() {
        // History file doesn't exist yet, that's okay
    }

    loop {
        let prompt = format_prompt("sftp", &current_dir);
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
                        // Use current_dir if no path specified, or resolve relative paths
                        let target_path = parts.get(1)
                            .map(|p| resolve_path(&current_dir, p))
                            .unwrap_or_else(|| current_dir.clone());

                        match sftp.readdir(Path::new(&target_path)) {
                            Ok(files) => {
                                // Extract filenames for completion cache
                                let filenames: Vec<String> = files.iter()
                                    .filter_map(|(path, _)| {
                                        path.file_name()
                                            .and_then(|n| n.to_str())
                                            .map(|s| s.to_string())
                                    })
                                    .collect();
                                
                                // Update completion cache
                                if let Ok(mut remote) = remote_files_ref.lock() {
                                    *remote = filenames;
                                }
                                
                                for (path, stat) in files {
                                    // Extract just the filename, not the full path
                                    let filename = path.file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or_else(|| path.to_str().unwrap_or("?"));

                                    if stat.is_dir() {
                                        println!("{:8} {:>12} {}",
                                            "DIR".blue(),
                                            stat.size.unwrap_or(0).to_string().yellow(),
                                            filename.blue()
                                        );
                                    } else {
                                        println!("{:8} {:>12} {}",
                                            "FILE",
                                            stat.size.unwrap_or(0).to_string().yellow(),
                                            filename
                                        );
                                    }
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error listing files: {}", e).red()),
                        }
                    }
                    "pwd" => {
                        println!("{}", current_dir);
                    }
                    "cd" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: cd <directory>".red());
                            continue;
                        }
                        let full_path = resolve_path(&current_dir, parts[1]);

                        // Verify the directory exists by trying to stat it
                        match sftp.stat(Path::new(&full_path)) {
                            Ok(stat) => {
                                if stat.is_dir() {
                                    // Resolve to canonical path
                                    match sftp.realpath(Path::new(&full_path)) {
                                        Ok(resolved) => {
                                            current_dir = resolved.display().to_string();
                                            println!("{}", format!("Changed directory to {}", current_dir).green());
                                            
                                            // Update completion cache with new directory contents
                                            if let Ok(files) = sftp.readdir(Path::new(&current_dir)) {
                                                let filenames: Vec<String> = files.iter()
                                                    .filter_map(|(path, _)| {
                                                        path.file_name()
                                                            .and_then(|n| n.to_str())
                                                            .map(|s| s.to_string())
                                                    })
                                                    .collect();
                                                if let Ok(mut remote) = remote_files_ref.lock() {
                                                    *remote = filenames;
                                                }
                                            }
                                        }
                                        Err(e) => eprintln!("{}", format!("Error resolving path: {}", e).red()),
                                    }
                                } else {
                                    eprintln!("{}", format!("{}: Not a directory", full_path).red());
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error changing directory: {}", e).red()),
                        }
                    }
                    "mkdir" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: mkdir <directory>".red());
                            continue;
                        }
                        let target_path = resolve_path(&current_dir, parts[1]);
                        match sftp.mkdir(Path::new(&target_path), 0o755) {
                            Ok(_) => println!("{}", format!("Created directory {}", target_path).green()),
                            Err(e) => eprintln!("{}", format!("Error creating directory: {}", e).red()),
                        }
                    }
                    "rmdir" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: rmdir <directory>".red());
                            continue;
                        }
                        let target_path = resolve_path(&current_dir, parts[1]);
                        match sftp.rmdir(Path::new(&target_path)) {
                            Ok(_) => println!("{}", format!("Removed directory {}", target_path).green()),
                            Err(e) => eprintln!("{}", format!("Error removing directory: {}", e).red()),
                        }
                    }
                    "get" | "download" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: get <remote_file> [local_file]".red());
                            continue;
                        }
                        let remote_file = resolve_path(&current_dir, parts[1]);
                        let local_file = parts.get(2).unwrap_or(&parts[1]);

                        match sftp.open(Path::new(&remote_file)) {
                            Ok(mut remote) => {
                                match std::fs::File::create(local_file) {
                                    Ok(mut local) => {
                                        match std::io::copy(&mut remote, &mut local) {
                                            Ok(bytes) => println!("{}", format!("Downloaded {} ({} bytes) to {}",
                                                remote_file, bytes, local_file).green()),
                                            Err(e) => eprintln!("{}", format!("Error copying file: {}", e).red()),
                                        }
                                    }
                                    Err(e) => eprintln!("{}", format!("Error creating local file: {}", e).red()),
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error opening remote file: {}", e).red()),
                        }
                    }
                    "put" | "upload" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: put <local_file> [remote_file]".red());
                            continue;
                        }
                        let local_file = parts[1];
                        let remote_file = if let Some(remote) = parts.get(2) {
                            resolve_path(&current_dir, remote)
                        } else {
                            resolve_path(&current_dir, local_file)
                        };

                        match std::fs::File::open(local_file) {
                            Ok(mut local) => {
                                match sftp.create(Path::new(&remote_file)) {
                                    Ok(mut remote) => {
                                        match std::io::copy(&mut local, &mut remote) {
                                            Ok(bytes) => println!("{}", format!("Uploaded {} ({} bytes) to {}",
                                                local_file, bytes, remote_file).green()),
                                            Err(e) => eprintln!("{}", format!("Error copying file: {}", e).red()),
                                        }
                                    }
                                    Err(e) => eprintln!("{}", format!("Error creating remote file: {}", e).red()),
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
                        let target_path = resolve_path(&current_dir, parts[1]);
                        match sftp.unlink(Path::new(&target_path)) {
                            Ok(_) => println!("{}", format!("Deleted {}", target_path).green()),
                            Err(e) => eprintln!("{}", format!("Error deleting file: {}", e).red()),
                        }
                    }
                    "rename" | "mv" => {
                        if parts.len() < 3 {
                            eprintln!("{}", "Usage: rename <old_name> <new_name>".red());
                            continue;
                        }
                        let old_path = resolve_path(&current_dir, parts[1]);
                        let new_path = resolve_path(&current_dir, parts[2]);
                        match sftp.rename(Path::new(&old_path), Path::new(&new_path), None) {
                            Ok(_) => println!("{}", format!("Renamed {} to {}", old_path, new_path).green()),
                            Err(e) => eprintln!("{}", format!("Error renaming file: {}", e).red()),
                        }
                    }
                    "stat" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: stat <file>".red());
                            continue;
                        }
                        let target_path = resolve_path(&current_dir, parts[1]);
                        match sftp.stat(Path::new(&target_path)) {
                            Ok(stat) => {
                                println!("File: {}", target_path);
                                println!("Size: {} bytes", stat.size.unwrap_or(0).to_string().yellow());
                                println!("Type: {}", if stat.is_dir() { "Directory" } else { "File" });
                                if let Some(uid) = stat.uid {
                                    println!("UID: {}", uid);
                                }
                                if let Some(gid) = stat.gid {
                                    println!("GID: {}", gid);
                                }
                                if let Some(perm) = stat.perm {
                                    println!("Permissions: {:o}", perm);
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error getting file stats: {}", e).red()),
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
