use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;
use ssh2::Session;
use std::net::TcpStream;
use std::path::Path;
use indicatif::{ProgressBar, ProgressStyle};
use std::io::{Read, Write};

use crate::common::{
    CommandCompleter, format_prompt, get_history_path, KeyAction, check_key_action,
    execute_lcd, execute_lpwd, execute_lls, print_sftp_help, print_jobs, print_job_details,
    parse_command_line,
};
use crate::transfer_manager::TransferManager;

/// Resolve a path (absolute or relative) against the current directory
fn resolve_path(current_dir: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()  // Absolute path
    } else {
        // Relative path - resolve against current_dir
        format!("{}/{}", current_dir.trim_end_matches('/'), path)
    }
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

    // Create transfer manager for background transfers
    let transfer_manager = TransferManager::new();

    // Get initial working directory
    let mut current_dir = sftp.realpath(Path::new("."))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/".to_string());

    // Setup rustyline with completion
    let commands = vec![
        "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
        "get", "download", "put", "upload", "delete", "rm",
        "rename", "mv", "stat", "lcd", "lpwd", "lls", "jobs", "cancel", "clear-jobs",
        "quit", "exit", "bye",
    ].into_iter().map(String::from).collect();

    let remote_commands = vec!["cd", "get", "download", "delete", "rm", "rename", "mv", "rmdir", "ls", "list", "stat"];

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

                let parts = parse_command_line(input);
                if parts.is_empty() {
                    continue;
                }
                let command = &parts[0];

                match command.as_str() {
                    "help" => {
                        print_sftp_help();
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
                        let full_path = resolve_path(&current_dir, &parts[1]);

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
                        let target_path = resolve_path(&current_dir, &parts[1]);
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
                        let target_path = resolve_path(&current_dir, &parts[1]);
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
                        let remote_file = resolve_path(&current_dir, &parts[1]);
                        let local_file = parts.get(2).map(|s| s.as_str()).unwrap_or(&parts[1]);

                        match sftp.open(Path::new(&remote_file)) {
                            Ok(mut remote) => {
                                // Get file size for progress bar
                                let file_size = remote.stat().ok().map(|s| s.size);
                                
                                match std::fs::File::create(local_file) {
                                    Ok(mut local) => {
                                        // Setup progress bar
                                        let pb = if let Some(size) = file_size {
                                            if let Some(size_val) = size {
                                                let pb = ProgressBar::new(size_val);
                                                pb.set_style(ProgressStyle::default_bar()
                                                    .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) {dim}- ESC to cancel{dim}")
                                                    .unwrap()
                                                    .progress_chars("#>-"));
                                                pb.set_message(format!("Downloading {}", parts[1]));
                                                Some(pb)
                                            } else {
                                                let pb = ProgressBar::new_spinner();
                                                pb.set_message(format!("Downloading {} (unknown size) {}", parts[1], "- ESC to cancel".dimmed()));
                                                Some(pb)
                                            }
                                        } else {
                                            let pb = ProgressBar::new_spinner();
                                            pb.set_message(format!("Downloading {} (unknown size) - Press ESC to cancel", parts[1]));
                                            Some(pb)
                                        };
                                        
                                        let mut buffer = [0u8; 8192];
                                        let mut total_bytes = 0u64;
                                        let mut cancelled = false;
                                        loop {
                                            // Check for ESC to cancel
                                            match check_key_action() {
                                                KeyAction::Cancel => {
                                                    if let Some(ref pb) = pb {
                                                        pb.finish_with_message(format!("Download cancelled by user"));
                                                    }
                                                    cancelled = true;
                                                    break;
                                                }
                                                KeyAction::None => {}
                                            }
                                            
                                            match remote.read(&mut buffer) {
                                                Ok(0) => break,
                                                Ok(n) => {
                                                    match local.write_all(&buffer[..n]) {
                                                        Ok(_) => {
                                                            total_bytes += n as u64;
                                                            if let Some(ref pb) = pb {
                                                                pb.inc(n as u64);
                                                            }
                                                        }
                                                        Err(e) => {
                                                            eprintln!("{}", format!("Error writing file: {}", e).red());
                                                            break;
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    eprintln!("{}", format!("Error reading file: {}", e).red());
                                                    break;
                                                }
                                            }
                                        }
                                        
                                        if cancelled {
                                            eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                        } else {
                                            if let Some(pb) = pb {
                                                pb.finish_with_message(format!("Downloaded {}", parts[1]));
                                            }
                                            println!("{}", format!("✓ Successfully downloaded {} ({} bytes) to {}",
                                                parts[1], total_bytes, local_file).green());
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
                        let local_file = &parts[1];
                        let remote_file = if let Some(remote) = parts.get(2) {
                            resolve_path(&current_dir, remote)
                        } else {
                            resolve_path(&current_dir, local_file)
                        };

                        match std::fs::File::open(local_file) {
                            Ok(mut local) => {
                                // Get file size for progress bar
                                let file_size = local.metadata().ok().map(|m| m.len());
                                
                                match sftp.create(Path::new(&remote_file)) {
                                    Ok(mut remote) => {
                                        // Setup progress bar
                                        let pb = if let Some(size) = file_size {
                                            let pb = ProgressBar::new(size);
                                            pb.set_style(ProgressStyle::default_bar()
                                                .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta}) - Press ESC to cancel")
                                                .unwrap()
                                                .progress_chars("#>-"));
                                            pb.set_message(format!("Uploading {}", local_file));
                                            Some(pb)
                                        } else {
                                            None
                                        };
                                        
                                        let mut buffer = [0u8; 8192];
                                        let mut total_bytes = 0u64;
                                        let mut cancelled = false;
                                        loop {
                                            // Check for ESC to cancel
                                            match check_key_action() {
                                                KeyAction::Cancel => {
                                                    if let Some(ref pb) = pb {
                                                        pb.finish_with_message(format!("Upload cancelled by user"));
                                                    }
                                                    cancelled = true;
                                                    break;
                                                }
                                                KeyAction::None => {}
                                            }
                                            
                                            match local.read(&mut buffer) {
                                                Ok(0) => break,
                                                Ok(n) => {
                                                    match remote.write_all(&buffer[..n]) {
                                                        Ok(_) => {
                                                            total_bytes += n as u64;
                                                            if let Some(ref pb) = pb {
                                                                pb.inc(n as u64);
                                                            }
                                                        }
                                                        Err(e) => {
                                                            eprintln!("{}", format!("Error writing file: {}", e).red());
                                                            break;
                                                        }
                                                    }
                                                }
                                                Err(e) => {
                                                    eprintln!("{}", format!("Error reading file: {}", e).red());
                                                    break;
                                                }
                                            }
                                        }
                                        
                                        if cancelled {
                                            eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                        } else {
                                            if let Some(pb) = pb {
                                                pb.finish_with_message(format!("Uploaded {}", local_file));
                                            }
                                            println!("{}", format!("✓ Successfully uploaded {} ({} bytes) to {}",
                                                local_file, total_bytes, remote_file).green());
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
                        let target_path = resolve_path(&current_dir, &parts[1]);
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
                        let old_path = resolve_path(&current_dir, &parts[1]);
                        let new_path = resolve_path(&current_dir, &parts[2]);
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
                        let target_path = resolve_path(&current_dir, &parts[1]);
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
                        let parts_refs: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                        if let Err(e) = execute_lcd(&parts_refs) {
                            eprintln!("{}", e.red());
                        }
                    }
                    "lpwd" => {
                        if let Err(e) = execute_lpwd() {
                            eprintln!("{}", e.red());
                        }
                    }
                    "lls" => {
                        let parts_refs: Vec<&str> = parts.iter().map(|s| s.as_str()).collect();
                        if let Err(e) = execute_lls(&parts_refs) {
                            eprintln!("{}", e.red());
                        }
                    }
                    "jobs" => {
                        if parts.len() == 1 {
                            // List all transfers
                            print_jobs(&transfer_manager);
                        } else if parts.len() == 2 {
                            // Show details for specific transfer
                            if let Ok(id) = parts[1].parse::<usize>() {
                                print_job_details(&transfer_manager, id);
                            } else {
                                eprintln!("{}", "Usage: jobs [transfer_id]".red());
                            }
                        } else {
                            eprintln!("{}", "Usage: jobs [transfer_id]".red());
                        }
                    }
                    "cancel" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: cancel <transfer_id>".red());
                            continue;
                        }
                        if let Ok(id) = parts[1].parse::<usize>() {
                            if transfer_manager.cancel_transfer(id) {
                                println!("{}", format!("Cancelled transfer #{}", id).yellow());
                            } else {
                                eprintln!("{}", format!("Transfer #{} not found or already completed", id).red());
                            }
                        } else {
                            eprintln!("{}", "Invalid transfer ID".red());
                        }
                    }
                    "clear-jobs" => {
                        let count = transfer_manager.clear_completed();
                        println!("{}", format!("Cleared {} completed transfers from history", count).green());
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
