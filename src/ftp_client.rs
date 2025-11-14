use anyhow::{Context, Result};
use std::io::{self, BufRead, Write};
use suppaftp::{FtpStream, FtpError};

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

    println!("Connected successfully!");
    println!("Type 'help' for available commands");

    let stdin = io::stdin();
    let mut reader = stdin.lock();

    loop {
        print!("ftp> ");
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
                            println!("{}", file);
                        }
                    }
                    Err(e) => eprintln!("Error listing files: {}", e),
                }
            }
            "pwd" => {
                match ftp.pwd() {
                    Ok(path) => println!("{}", path),
                    Err(e) => eprintln!("Error getting current directory: {}", e),
                }
            }
            "cd" => {
                if parts.len() < 2 {
                    eprintln!("Usage: cd <directory>");
                    continue;
                }
                match ftp.cwd(parts[1]) {
                    Ok(_) => println!("Changed directory to {}", parts[1]),
                    Err(e) => eprintln!("Error changing directory: {}", e),
                }
            }
            "mkdir" => {
                if parts.len() < 2 {
                    eprintln!("Usage: mkdir <directory>");
                    continue;
                }
                match ftp.mkdir(parts[1]) {
                    Ok(_) => println!("Created directory {}", parts[1]),
                    Err(e) => eprintln!("Error creating directory: {}", e),
                }
            }
            "rmdir" => {
                if parts.len() < 2 {
                    eprintln!("Usage: rmdir <directory>");
                    continue;
                }
                match ftp.rmdir(parts[1]) {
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
                    Ok(_) => println!("Downloaded {} to {}", remote_file, local_file),
                    Err(e) => eprintln!("Error downloading file: {}", e),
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
                    Ok(mut file) => {
                        match ftp.put_file(remote_file, &mut file) {
                            Ok(_) => println!("Uploaded {} to {}", local_file, remote_file),
                            Err(e) => eprintln!("Error uploading file: {}", e),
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
                match ftp.rm(parts[1]) {
                    Ok(_) => println!("Deleted {}", parts[1]),
                    Err(e) => eprintln!("Error deleting file: {}", e),
                }
            }
            "rename" | "mv" => {
                if parts.len() < 3 {
                    eprintln!("Usage: rename <old_name> <new_name>");
                    continue;
                }
                match ftp.rename(parts[1], parts[2]) {
                    Ok(_) => println!("Renamed {} to {}", parts[1], parts[2]),
                    Err(e) => eprintln!("Error renaming file: {}", e),
                }
            }
            "quit" | "exit" | "bye" => {
                println!("Disconnecting...");
                let _ = ftp.quit();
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
    println!("  cd <directory>          - Change directory");
    println!("  mkdir <directory>       - Create directory");
    println!("  rmdir <directory>       - Remove directory");
    println!("  get <remote> [local]    - Download file from server");
    println!("  put <local> [remote]    - Upload file to server");
    println!("  delete <file>           - Delete file");
    println!("  rename <old> <new>      - Rename file");
    println!("  quit                    - Disconnect and exit");
}
