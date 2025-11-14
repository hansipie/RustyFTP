use anyhow::{Context, Result};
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

    println!("Connected successfully!");
    println!("Type 'help' for available commands");

    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        print!("sftp> ");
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
                            let file_type = if stat.is_dir() {
                                "DIR"
                            } else {
                                "FILE"
                            };
                            println!("{:8} {:>12} {}",
                                file_type,
                                stat.size.unwrap_or(0),
                                path.display()
                            );
                        }
                    }
                    Err(e) => eprintln!("Error listing files: {}", e),
                }
            }
            "pwd" => {
                match sftp.realpath(Path::new(".")) {
                    Ok(path) => println!("{}", path.display()),
                    Err(e) => eprintln!("Error getting current directory: {}", e),
                }
            }
            "mkdir" => {
                if parts.len() < 2 {
                    eprintln!("Usage: mkdir <directory>");
                    continue;
                }
                match sftp.mkdir(Path::new(parts[1]), 0o755) {
                    Ok(_) => println!("Created directory {}", parts[1]),
                    Err(e) => eprintln!("Error creating directory: {}", e),
                }
            }
            "rmdir" => {
                if parts.len() < 2 {
                    eprintln!("Usage: rmdir <directory>");
                    continue;
                }
                match sftp.rmdir(Path::new(parts[1])) {
                    Ok(_) => println!("Removed directory {}", parts[1]),
                    Err(e) => eprintln!("Error removing directory: {}", e),
                }
            }
            "get" | "download" => {
                if parts.len() < 2 {
                    eprintln!("Usage: get <remote_file> [local_file]");
                    continue;
                }
                let remote_file = parts[1];
                let local_file = parts.get(2).unwrap_or(&remote_file);

                match sftp.open(Path::new(remote_file)) {
                    Ok(mut remote) => {
                        match std::fs::File::create(local_file) {
                            Ok(mut local) => {
                                match std::io::copy(&mut remote, &mut local) {
                                    Ok(bytes) => println!("Downloaded {} ({} bytes) to {}",
                                        remote_file, bytes, local_file),
                                    Err(e) => eprintln!("Error copying file: {}", e),
                                }
                            }
                            Err(e) => eprintln!("Error creating local file: {}", e),
                        }
                    }
                    Err(e) => eprintln!("Error opening remote file: {}", e),
                }
            }
            "put" | "upload" => {
                if parts.len() < 2 {
                    eprintln!("Usage: put <local_file> [remote_file]");
                    continue;
                }
                let local_file = parts[1];
                let remote_file = parts.get(2).unwrap_or(&local_file);

                match std::fs::File::open(local_file) {
                    Ok(mut local) => {
                        match sftp.create(Path::new(remote_file)) {
                            Ok(mut remote) => {
                                match std::io::copy(&mut local, &mut remote) {
                                    Ok(bytes) => println!("Uploaded {} ({} bytes) to {}",
                                        local_file, bytes, remote_file),
                                    Err(e) => eprintln!("Error copying file: {}", e),
                                }
                            }
                            Err(e) => eprintln!("Error creating remote file: {}", e),
                        }
                    }
                    Err(e) => eprintln!("Error opening local file: {}", e),
                }
            }
            "delete" | "rm" => {
                if parts.len() < 2 {
                    eprintln!("Usage: delete <file>");
                    continue;
                }
                match sftp.unlink(Path::new(parts[1])) {
                    Ok(_) => println!("Deleted {}", parts[1]),
                    Err(e) => eprintln!("Error deleting file: {}", e),
                }
            }
            "rename" | "mv" => {
                if parts.len() < 3 {
                    eprintln!("Usage: rename <old_name> <new_name>");
                    continue;
                }
                match sftp.rename(Path::new(parts[1]), Path::new(parts[2]), None) {
                    Ok(_) => println!("Renamed {} to {}", parts[1], parts[2]),
                    Err(e) => eprintln!("Error renaming file: {}", e),
                }
            }
            "stat" => {
                if parts.len() < 2 {
                    eprintln!("Usage: stat <file>");
                    continue;
                }
                match sftp.stat(Path::new(parts[1])) {
                    Ok(stat) => {
                        println!("File: {}", parts[1]);
                        println!("Size: {} bytes", stat.size.unwrap_or(0));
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
                    Err(e) => eprintln!("Error getting file stats: {}", e),
                }
            }
            "quit" | "exit" | "bye" => {
                println!("Disconnecting...");
                break;
            }
            _ => {
                eprintln!("Unknown command: {}. Type 'help' for available commands.", command);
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
