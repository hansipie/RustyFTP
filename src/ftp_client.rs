use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;
use suppaftp::{FtpStream, FtpError};
use indicatif::{ProgressBar, ProgressStyle};
use std::io::{Read, Write};

use crate::common::{
    CommandCompleter, format_prompt, get_history_path, KeyAction, check_key_action,
    execute_lcd, execute_lpwd, execute_lls, print_ftp_help, print_jobs,
};

/// Reconnect to FTP server (used after transfer cancellation)
fn reconnect_ftp(host: &str, port: u16, user: &str, password: &str, _secure: bool) -> Result<FtpStream> {
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))
        .context("Failed to reconnect to FTP server")?;
    ftp.login(user, password)
        .context("Failed to login after reconnect")?;
    Ok(ftp)
}

pub fn run_ftp_client(host: &str, port: u16, user: &str, password: &str, secure: bool) -> Result<()> {
    println!("Connecting to {}:{} via FTP{}...", host, port, if secure { "S" } else { "" });

    let mut ftp = reconnect_ftp(host, port, user, password, secure)?;

    println!("{}", "Connected successfully!".green());
    println!("Type 'help' for available commands");

    // Get initial working directory
    let mut current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());

    // Setup rustyline with completion
    let commands = vec![
        "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
        "get", "download", "put", "upload", "delete", "rm",
        "rename", "mv", "lcd", "lpwd", "lls", "jobs",
        "quit", "exit", "bye",
    ].into_iter().map(String::from).collect();

    let remote_commands = vec!["cd", "get", "download", "delete", "rm", "rename", "mv", "rmdir", "ls", "list"];

    let completer = CommandCompleter::new(commands, remote_commands);
    let remote_files_ref = completer.remote_files_ref();
    let mut rl: Editor<CommandCompleter, FileHistory> = Editor::new()?;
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
                        print_ftp_help();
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

                        // Get file size first
                        let file_size = ftp.size(remote_file).ok();
                        
                        let transfer_result = ftp.retr(remote_file, |stream| {
                            let mut file = std::fs::File::create(local_file)
                                .map_err(FtpError::ConnectionError)?;

                            // Setup progress bar
                            let pb = if let Some(size) = file_size {
                                let pb = ProgressBar::new(size as u64);
                                pb.set_style(ProgressStyle::default_bar()
                                    .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) {dim}- ESC to cancel{dim}")
                                    .unwrap()
                                    .progress_chars("#>-"));
                                pb.set_message(format!("Downloading {}", remote_file));
                                Some(pb)
                            } else {
                                let pb = ProgressBar::new_spinner();
                                pb.set_message(format!("Downloading {} (unknown size) {}", remote_file, "- ESC to cancel".dimmed()));
                                Some(pb)
                            };

                            let mut buffer = [0u8; 8192];

                            loop {
                                // Check for ESC to cancel
                                match check_key_action() {
                                    KeyAction::Cancel => {
                                        if let Some(ref pb) = pb {
                                            pb.finish_with_message(format!("Download cancelled by user"));
                                        }
                                        // Note: We don't drain the stream as it would freeze the app
                                        // The NOOP command after will resync the connection
                                        return Err(FtpError::ConnectionError(
                                            std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer cancelled by user")
                                        ));
                                    }
                                    KeyAction::Background => {} // Reserved for future use
                                    KeyAction::None => {}
                                }

                                match stream.read(&mut buffer) {
                                    Ok(0) => break,
                                    Ok(n) => {
                                        file.write_all(&buffer[..n])
                                            .map_err(FtpError::ConnectionError)?;
                                        if let Some(ref pb) = pb {
                                            pb.inc(n as u64);
                                        }
                                    }
                                    Err(e) => return Err(FtpError::ConnectionError(e)),
                                }
                            }

                            if let Some(pb) = pb {
                                pb.finish_with_message(format!("Downloaded {}", remote_file));
                            }
                            Ok(())
                        });

                        match transfer_result {
                            Ok(_) => println!("{}", format!("✓ Successfully downloaded {} to {}", remote_file, local_file).green()),
                            Err(e) => {
                                let err_msg = format!("{}", e);
                                if err_msg.contains("cancelled by user") {
                                    eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                    // Reconnect to restore clean connection state
                                    eprintln!("{}", "Reconnecting to server...".cyan());
                                    match reconnect_ftp(host, port, user, password, secure) {
                                        Ok(new_ftp) => {
                                            ftp = new_ftp;
                                            // Try to restore the working directory
                                            if ftp.cwd(&current_dir).is_ok() {
                                                eprintln!("{}", "✓ Reconnected successfully".green());
                                            } else {
                                                current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());
                                                eprintln!("{}", format!("✓ Reconnected (directory reset to {})", current_dir).green());
                                            }
                                        }
                                        Err(e) => eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red()),
                                    }
                                } else {
                                    eprintln!("{}", format!("Error downloading file: {}", e).red());
                                }
                            }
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
                            Ok(file) => {
                                // Get file size for progress bar
                                let file_size = file.metadata().ok().map(|m| m.len());
                                
                                // Setup progress bar
                                let pb = if let Some(size) = file_size {
                                    let pb = ProgressBar::new(size);
                                    pb.set_style(ProgressStyle::default_bar()
                                        .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) {dim}- ESC to cancel{dim}")
                                        .unwrap()
                                        .progress_chars("#>-"));
                                    pb.set_message(format!("Uploading {}", local_file));
                                    Some(pb)
                                } else {
                                    None
                                };
                                
                                // Create a wrapper that updates progress and checks for ESC
                                struct ProgressReader<R> {
                                    inner: R,
                                    pb: Option<ProgressBar>,
                                }
                                
                                impl<R: Read> Read for ProgressReader<R> {
                                    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                                        // Check for ESC to cancel
                                        match check_key_action() {
                                            KeyAction::Cancel => {
                                                if let Some(ref pb) = self.pb {
                                                    pb.finish_with_message(format!("Upload cancelled by user"));
                                                }
                                                return Err(std::io::Error::new(
                                                    std::io::ErrorKind::Interrupted,
                                                    "Transfer cancelled by user"
                                                ));
                                            }
                                            KeyAction::Background => {} // Reserved for future use
                                            KeyAction::None => {}
                                        }
                                        
                                        let n = self.inner.read(buf)?;
                                        if let Some(ref pb) = self.pb {
                                            pb.inc(n as u64);
                                        }
                                        Ok(n)
                                    }
                                }
                                
                                let mut reader = ProgressReader {
                                    inner: file,
                                    pb: pb.clone(),
                                };
                                
                                let upload_result = ftp.put_file(remote_file, &mut reader);

                                match upload_result {
                                    Ok(_) => {
                                        if let Some(pb) = pb {
                                            pb.finish_with_message(format!("Uploaded {}", local_file));
                                        }
                                        println!("{}", format!("✓ Successfully uploaded {} to {}", local_file, remote_file).green());
                                    }
                                    Err(e) => {
                                        let err_msg = format!("{}", e);
                                        if err_msg.contains("cancelled by user") {
                                            eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                            // Reconnect to restore clean connection state
                                            eprintln!("{}", "Reconnecting to server...".cyan());
                                            match reconnect_ftp(host, port, user, password, secure) {
                                                Ok(new_ftp) => {
                                                    ftp = new_ftp;
                                                    // Try to restore the working directory
                                                    if ftp.cwd(&current_dir).is_ok() {
                                                        eprintln!("{}", "✓ Reconnected successfully".green());
                                                    } else {
                                                        current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());
                                                        eprintln!("{}", format!("✓ Reconnected (directory reset to {})", current_dir).green());
                                                    }
                                                }
                                                Err(e) => eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red()),
                                            }
                                        } else {
                                            eprintln!("{}", format!("Error uploading file: {}", e).red());
                                        }
                                    }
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
                        if let Err(e) = execute_lcd(&parts) {
                            eprintln!("{}", e.red());
                        }
                    }
                    "lpwd" => {
                        if let Err(e) = execute_lpwd() {
                            eprintln!("{}", e.red());
                        }
                    }
                    "lls" => {
                        if let Err(e) = execute_lls(&parts) {
                            eprintln!("{}", e.red());
                        }
                    }
                    "jobs" => {
                        print_jobs();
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
