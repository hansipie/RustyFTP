use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use std::io::{self, BufRead, Write};
use suppaftp::{FtpStream, FtpError};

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

    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        let prompt = format_prompt("ftp", &current_dir);
        print!("{}", prompt.cyan());
        io::stdout().flush()?;

        let mut input = String::new();
        reader.read_line(&mut input)?;
        let input = input.trim();

        if input.is_empty() {
            continue;
        }

        let parts: Vec<&str> = input.split_whitespace().collect();
        let command = parts[0];

        match command {
            "help" => {
                print_help();
            }
            "ls" | "list" => {
                match ftp.list(parts.get(1).copied()) {
                    Ok(files) => {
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
                match ftp.cwd(parts[1]) {
                    Ok(_) => {
                        // Update current directory
                        current_dir = ftp.pwd().unwrap_or_else(|_| current_dir.clone());
                        println!("{}", format!("Changed directory to {}", current_dir).green());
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

    Ok(())
}

fn print_help() {
    println!("Available commands:");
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
    println!("  quit                    - Disconnect and exit");
}
