use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use ssh2::Session;
use std::io::{self, BufRead, Write};
use std::net::TcpStream;
use std::path::Path;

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

    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        print!("{}", "sftp> ".cyan());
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
                let path = parts.get(1).copied().unwrap_or(".");
                match sftp.readdir(Path::new(path)) {
                    Ok(files) => {
                        for (path, stat) in files {
                            if stat.is_dir() {
                                println!("{:8} {:>12} {}",
                                    "DIR".blue(),
                                    stat.size.unwrap_or(0).to_string().yellow(),
                                    path.display().to_string().blue()
                                );
                            } else {
                                println!("{:8} {:>12} {}",
                                    "FILE",
                                    stat.size.unwrap_or(0).to_string().yellow(),
                                    path.display()
                                );
                            }
                        }
                    }
                    Err(e) => eprintln!("{}", format!("Error listing files: {}", e).red()),
                }
            }
            "pwd" => {
                match sftp.realpath(Path::new(".")) {
                    Ok(path) => println!("{}", path.display()),
                    Err(e) => eprintln!("{}", format!("Error getting current directory: {}", e).red()),
                }
            }
            "mkdir" => {
                if parts.len() < 2 {
                    eprintln!("{}", "Usage: mkdir <directory>".red());
                    continue;
                }
                match sftp.mkdir(Path::new(parts[1]), 0o755) {
                    Ok(_) => println!("{}", format!("Created directory {}", parts[1]).green()),
                    Err(e) => eprintln!("{}", format!("Error creating directory: {}", e).red()),
                }
            }
            "rmdir" => {
                if parts.len() < 2 {
                    eprintln!("{}", "Usage: rmdir <directory>".red());
                    continue;
                }
                match sftp.rmdir(Path::new(parts[1])) {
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

                match sftp.open(Path::new(remote_file)) {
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
                let remote_file = parts.get(2).unwrap_or(&local_file);

                match std::fs::File::open(local_file) {
                    Ok(mut local) => {
                        match sftp.create(Path::new(remote_file)) {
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
                match sftp.unlink(Path::new(parts[1])) {
                    Ok(_) => println!("{}", format!("Deleted {}", parts[1]).green()),
                    Err(e) => eprintln!("{}", format!("Error deleting file: {}", e).red()),
                }
            }
            "rename" | "mv" => {
                if parts.len() < 3 {
                    eprintln!("{}", "Usage: rename <old_name> <new_name>".red());
                    continue;
                }
                match sftp.rename(Path::new(parts[1]), Path::new(parts[2]), None) {
                    Ok(_) => println!("{}", format!("Renamed {} to {}", parts[1], parts[2]).green()),
                    Err(e) => eprintln!("{}", format!("Error renaming file: {}", e).red()),
                }
            }
            "stat" => {
                if parts.len() < 2 {
                    eprintln!("{}", "Usage: stat <file>".red());
                    continue;
                }
                match sftp.stat(Path::new(parts[1])) {
                    Ok(stat) => {
                        println!("File: {}", parts[1]);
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
            "quit" | "exit" | "bye" => {
                println!("{}", "Disconnecting...".yellow());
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
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local]    - Download file from server");
    println!("  put <local> [remote]    - Upload file to server");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!("  stat <file>             - Show file statistics");
    println!("  quit                    - Disconnect and exit");
}
