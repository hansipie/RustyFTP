use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;
use ssh2::Session;
use std::net::TcpStream;
use std::path::Path;
use std::io::{Read, Write};

use crate::banner::print_banner;
use crate::common::{
    CommandCompleter, format_prompt, get_history_path, KeyAction, check_key_action,
    execute_lcd, execute_lpwd, execute_lls, print_sftp_help, print_jobs, print_job_details,
    parse_command_line, create_simple_progress_bar, confirm, print_unknown_command,
};
use crate::help::print_sftp_command_help;
use crate::listing::{FileEntry, SortBy, print_simple, print_detailed, sort_entries};
use crate::transfer_manager::{TransferManager, TransferDirection, format_bytes};
use crate::sftp_transfer::{background_sftp_download, background_sftp_upload};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// Resolve a path (absolute or relative) against the current directory
fn resolve_path(current_dir: &str, path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()  // Absolute path
    } else {
        // Relative path - resolve against current_dir
        format!("{}/{}", current_dir.trim_end_matches('/'), path)
    }
}

/// Reconnect to SFTP server (used after transfer interruption)
fn reconnect_sftp(host: &str, port: u16, user: &str, password: &str) -> Result<(Session, ssh2::Sftp)> {
    verbose_info!("Reconnecting to {}:{} via SSH", host, port);
    let tcp = TcpStream::connect(format!("{}:{}", host, port))
        .context("Failed to reconnect to SSH server")?;

    let mut sess = Session::new().context("Failed to create SSH session")?;
    sess.set_tcp_stream(tcp);
    verbose_info!("Performing SSH handshake");
    sess.handshake().context("Failed to perform SSH handshake")?;

    verbose_info!("Authenticating as user '{}'", user);
    sess.userauth_password(user, password)
        .context("Failed to authenticate")?;

    if !sess.authenticated() {
        anyhow::bail!("Authentication failed");
    }
    verbose_resp!("Authentication successful");

    verbose_info!("Opening SFTP subsystem");
    let sftp = sess.sftp().context("Failed to create SFTP session")?;
    verbose_resp!("SFTP session established");

    Ok((sess, sftp))
}

/// Check if an SSH2 error is a connection error that warrants a retry
fn is_ssh_connection_error(err: &ssh2::Error) -> bool {
    use ssh2::ErrorCode;
    matches!(err.code(),
        ErrorCode::Session(_) |
        ErrorCode::SFTP(_)
    ) || err.message().contains("broken pipe")
      || err.message().contains("connection")
      || err.message().contains("Connection")
}

/// Macro to execute SFTP commands with automatic reconnection on connection errors
macro_rules! sftp_retry {
    ($sess:expr, $sftp:expr, $host:expr, $port:expr, $user:expr, $password:expr, $current_dir:expr, $operation:expr) => {{
        let result = $operation(&$sess, &$sftp);

        if let Err(ref e) = result {
            // Check if this is an ssh2::Error that indicates connection loss
            if let Some(ssh_err) = e.downcast_ref::<ssh2::Error>() {
                if is_ssh_connection_error(ssh_err) {
                    eprintln!("{}", "Connection lost. Reconnecting...".yellow());

                    match reconnect_sftp($host, $port, $user, $password) {
                        Ok((new_sess, new_sftp)) => {
                            // Restore current directory after reconnection
                            let _ = new_sftp.realpath(&std::path::Path::new(&$current_dir));
                            $sess = new_sess;
                            $sftp = new_sftp;

                            eprintln!("{}", "Reconnected. Retrying command...".green());
                            $operation(&$sess, &$sftp)
                        }
                        Err(reconnect_err) => {
                            eprintln!("{}", format!("Failed to reconnect: {}", reconnect_err).red());
                            result
                        }
                    }
                } else {
                    result
                }
            } else {
                result
            }
        } else {
            result
        }
    }};
}

pub fn run_sftp_client(host: &str, port: u16, user: &str, password: &str, verbose: bool) -> Result<()> {
    // Enable verbose mode if requested
    if verbose {
        crate::verbose::enable();
        verbose_info!("Verbose mode enabled");
    }

    // Display banner
    print_banner("SFTP", env!("CARGO_PKG_VERSION"));

    println!("Connecting to {}:{} via SFTP...", host, port);
    verbose_info!("Initiating SSH connection to {}:{}", host, port);

    let tcp = TcpStream::connect(format!("{}:{}", host, port))
        .context("Failed to connect to SSH server")?;

    let mut sess = Session::new().context("Failed to create SSH session")?;
    sess.set_tcp_stream(tcp);
    verbose_info!("Performing SSH handshake");
    sess.handshake().context("Failed to perform SSH handshake")?;

    verbose_info!("Authenticating as user '{}'", user);
    sess.userauth_password(user, password)
        .context("Failed to authenticate")?;

    if !sess.authenticated() {
        anyhow::bail!("Authentication failed");
    }
    verbose_resp!("Authentication successful");

    verbose_info!("Opening SFTP subsystem");
    let mut sftp = sess.sftp().context("Failed to create SFTP session")?;
    verbose_resp!("SFTP session established");

    println!("{}", "Connected successfully!".green());
    println!("Type 'help' for available commands");
    println!();

    // Store credentials for background transfers
    let host_str = host.to_string();
    let user_str = user.to_string();
    let password_str = password.to_string();

    // Create transfer manager for background transfers
    let transfer_manager = Arc::new(TransferManager::new());

    // Get initial working directory
    verbose_cmd!("REALPATH - Getting current directory");
    let mut current_dir = sftp.realpath(Path::new("."))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/".to_string());
    verbose_resp!("Current directory: {}", current_dir);

    // Setup rustyline with completion
    let commands = vec![
        "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
        "get", "download", "put", "upload", "mget", "mput",
        "delete", "rm", "rename", "mv", "stat", "lcd", "lpwd", "lls",
        "jobs", "cancel", "clear-jobs", "save-connection", "delete-connection", "verbose", "quit", "exit", "bye",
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

    // Initialize completion cache with current directory contents
    if let Ok(entries) = sftp.readdir(Path::new(&current_dir)) {
        let filenames: Vec<String> = entries.iter()
            .filter_map(|(path, _stat)| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .filter(|name| *name != "." && *name != "..")
                    .map(|name| name.to_string())
            })
            .collect();
        if let Ok(mut remote) = remote_files_ref.lock() {
            *remote = filenames;
        }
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
                        if parts.len() > 1 {
                            // Show help for specific command
                            print_sftp_command_help(&parts[1]);
                        } else {
                            // Show general help
                            print_sftp_help();
                        }
                    }
                    "ls" | "list" => {
                        // Parse options: -l (detailed), -S (sort by size), -t (sort by time)
                        let mut detailed = false;
                        let mut sort_by = SortBy::Name;
                        let mut path_arg = None;

                        for arg in parts.iter().skip(1) {
                            if arg.starts_with('-') {
                                for ch in arg.chars().skip(1) {
                                    match ch {
                                        'l' => detailed = true,
                                        'S' => sort_by = SortBy::Size,
                                        't' => sort_by = SortBy::Date,
                                        _ => eprintln!("{}", format!("Unknown option: -{}", ch).yellow()),
                                    }
                                }
                            } else {
                                path_arg = Some(arg.as_str());
                            }
                        }

                        // Use current_dir if no path specified, or resolve relative paths
                        let target_path = path_arg
                            .map(|p| resolve_path(&current_dir, p))
                            .unwrap_or_else(|| current_dir.clone());

                        verbose_cmd!("READDIR {}", target_path);
                        let target_path_copy = target_path.clone();
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.readdir(Path::new(&target_path_copy)).context("Failed to list directory")
                        }) {
                            Ok(files) => {
                                verbose_resp!("Received {} entries", files.len());
                                // Convert to FileEntry
                                let mut entries: Vec<FileEntry> = files.iter()
                                    .filter_map(|(path, stat)| {
                                        let filename = path.file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or_else(|| path.to_str().unwrap_or("?"))
                                            .to_string();

                                        // Convert Unix timestamp to DateTime if available
                                        let modified = stat.mtime.map(|mtime| {
                                            chrono::DateTime::from_timestamp(mtime as i64, 0)
                                                .unwrap_or_default()
                                        });

                                        // Convert permissions to string format
                                        let permissions = stat.perm.map(|perm| {
                                            format!("{}{}{}{}{}{}{}{}{}{}",
                                                if stat.is_dir() { 'd' } else { '-' },
                                                if perm & 0o400 != 0 { 'r' } else { '-' },
                                                if perm & 0o200 != 0 { 'w' } else { '-' },
                                                if perm & 0o100 != 0 { 'x' } else { '-' },
                                                if perm & 0o040 != 0 { 'r' } else { '-' },
                                                if perm & 0o020 != 0 { 'w' } else { '-' },
                                                if perm & 0o010 != 0 { 'x' } else { '-' },
                                                if perm & 0o004 != 0 { 'r' } else { '-' },
                                                if perm & 0o002 != 0 { 'w' } else { '-' },
                                                if perm & 0o001 != 0 { 'x' } else { '-' },
                                            )
                                        });

                                        Some(FileEntry {
                                            name: filename,
                                            is_dir: stat.is_dir(),
                                            size: stat.size.unwrap_or(0),
                                            permissions,
                                            modified,
                                            owner: stat.uid.map(|u| u.to_string()),
                                            group: stat.gid.map(|g| g.to_string()),
                                        })
                                    })
                                    .collect();

                                // Extract filenames for completion cache
                                let filenames: Vec<String> = entries.iter()
                                    .map(|e| e.name.clone())
                                    .collect();

                                // Update completion cache
                                if let Ok(mut remote) = remote_files_ref.lock() {
                                    *remote = filenames;
                                }

                                // Sort entries
                                sort_entries(&mut entries, sort_by);

                                // Display
                                if detailed {
                                    print_detailed(&entries);
                                } else {
                                    print_simple(&entries);
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error listing files: {}", e).red()),
                        }
                    }
                    "pwd" => {
                        verbose_info!("Current working directory: {}", current_dir);
                        println!("{}", current_dir);
                    }
                    "cd" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: cd <directory>".red());
                            continue;
                        }
                        let full_path = resolve_path(&current_dir, &parts[1]);
                        let full_path_copy = full_path.clone();

                        verbose_cmd!("STAT {}", full_path);
                        // Verify the directory exists by trying to stat it
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.stat(Path::new(&full_path_copy)).context("Failed to stat directory")
                        }) {
                            Ok(stat) => {
                                if stat.is_dir() {
                                    let full_path_copy2 = full_path.clone();
                                    verbose_cmd!("REALPATH {}", full_path);
                                    // Resolve to canonical path
                                    match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                                        sftp.realpath(Path::new(&full_path_copy2)).context("Failed to resolve path")
                                    }) {
                                        Ok(resolved) => {
                                            current_dir = resolved.display().to_string();
                                            verbose_resp!("Changed to directory: {}", current_dir);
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
                        validate_args!(parts, 2, "Usage: mkdir <directory>");
                        let target_path = resolve_path(&current_dir, &parts[1]);
                        let target_path_copy = target_path.clone();
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.mkdir(Path::new(&target_path_copy), 0o755).context("Failed to create directory")
                        }) {
                            Ok(_) => println!("{}", format!("Created directory {}", target_path).green()),
                            Err(e) => eprintln!("{}", format!("Error creating directory: {}", e).red()),
                        }
                    }
                    "rmdir" => {
                        validate_args!(parts, 2, "Usage: rmdir <directory> [-f]");

                        // Check for -f flag (force, no confirmation)
                        let force = parts.get(2).map(|s| s.as_str()) == Some("-f");
                        let target_path = resolve_path(&current_dir, &parts[1]);

                        if force || confirm(&format!("Remove directory '{}'?", parts[1])) {
                            let target_path_copy = target_path.clone();
                            match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                                sftp.rmdir(Path::new(&target_path_copy)).context("Failed to remove directory")
                            }) {
                                Ok(_) => println!("{}", format!("Removed directory {}", target_path).green()),
                                Err(e) => eprintln!("{}", format!("Error removing directory: {}", e).red()),
                            }
                        } else {
                            println!("{}", "Remove cancelled.".yellow());
                        }
                    }
                    "get" | "download" => {
                        validate_args!(parts, 2, "Usage: get <remote_file> [local_file] [&]",
                                      "       Add & at the end to run in background");

                        let (background, arg_count) = check_background!(parts);
                        validate_args!(parts, arg_count, "Usage: get <remote_file> [local_file] [&]");

                        let remote_file = &parts[1];
                        let local_file = if arg_count > 2 { &parts[2] } else { remote_file };

                        verbose_info!("Downloading '{}' to '{}'", remote_file, local_file);

                        if background {
                            // Background transfer
                            let full_remote_path = resolve_path(&current_dir, remote_file);
                            
                            // Try to get file size
                            let file_size = sftp.stat(Path::new(&full_remote_path))
                                .ok()
                                .and_then(|s| s.size)
                                .unwrap_or(0);

                            let task = transfer_manager.create_transfer(
                                remote_file.to_string(),
                                full_remote_path.clone(),
                                local_file.to_string(),
                                TransferDirection::Download,
                                file_size,
                            );

                            let task_id = task.lock().unwrap().id;
                            println!("{}", format!("Started background transfer #{} ({})", task_id, remote_file).cyan());
                            println!("  Use 'jobs' to monitor progress");

                            background_sftp_download(
                                host_str.clone(),
                                port,
                                user_str.clone(),
                                password_str.clone(),
                                full_remote_path,
                                local_file.to_string(),
                                current_dir.clone(),
                                task,
                                Arc::clone(&transfer_manager),
                            );
                        } else {
                            // Foreground transfer
                            let remote_path = resolve_path(&current_dir, remote_file);

                            verbose_cmd!("OPEN {}", remote_path);
                            match sftp.open(Path::new(&remote_path)) {
                                Ok(mut remote) => {
                                    // Get file size for progress bar
                                    let file_size = remote.stat().ok().and_then(|s| s.size);
                                    if let Some(size) = file_size {
                                        verbose_resp!("File size: {} bytes", size);
                                    }
                                    let pb = create_simple_progress_bar(remote_file, file_size);
                                    
                                    match std::fs::File::create(local_file) {
                                        Ok(mut local) => {
                                            let mut buffer = [0u8; 8192];
                                            let mut total_bytes = 0u64;
                                            let mut cancelled = false;
                                            let mut backgrounded = false;
                                            loop {
                                                // Check for ESC to cancel or Ctrl+B to background
                                                match check_key_action() {
                                                    KeyAction::Cancel => {
                                                        pb.finish_with_message("Download cancelled by user".to_string());
                                                        cancelled = true;
                                                        break;
                                                    }
                                                    KeyAction::Background => {
                                                        pb.finish_with_message("Moving to background...".to_string());
                                                        backgrounded = true;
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
                                                                pb.inc(n as u64);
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
                                            
                                            if backgrounded {
                                                // Get partial file size for resume
                                                drop(local);
                                                let resume_from = std::fs::metadata(local_file)
                                                    .ok()
                                                    .map(|m| m.len())
                                                    .unwrap_or(0);
                                                
                                                // Create background transfer task with resume
                                                let full_remote_path = resolve_path(&current_dir, remote_file);
                                                let file_size_bg = sftp.stat(Path::new(&full_remote_path))
                                                    .ok()
                                                    .and_then(|s| s.size)
                                                    .unwrap_or(0);

                                                let task = transfer_manager.create_transfer_with_resume(
                                                    remote_file.to_string(),
                                                    full_remote_path.clone(),
                                                    local_file.to_string(),
                                                    TransferDirection::Download,
                                                    file_size_bg,
                                                    resume_from,
                                                );

                                                let task_id = task.lock().unwrap().id;
                                                println!("{}", format!("✓ Moved to background transfer #{} ({}, resuming from {})", 
                                                    task_id, remote_file, format_bytes(resume_from)).cyan());
                                                println!("  Use 'jobs' to monitor progress");

                                                background_sftp_download(
                                                    host_str.clone(),
                                                    port,
                                                    user_str.clone(),
                                                    password_str.clone(),
                                                    full_remote_path,
                                                    local_file.to_string(),
                                                    current_dir.clone(),
                                                    task,
                                                    Arc::clone(&transfer_manager),
                                                );
                                            } else if cancelled {
                                                eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                            } else {
                                                pb.finish_with_message(format!("Downloaded {}", remote_file));
                                                println!("{}", format!("✓ Successfully downloaded {} ({} bytes) to {}",
                                                    remote_file, total_bytes, local_file).green());
                                            }
                                        }
                                        Err(e) => eprintln!("{}", format!("Error creating local file: {}", e).red()),
                                    }
                                }
                                Err(e) => eprintln!("{}", format!("Error opening remote file: {}", e).red()),
                            }
                        }
                    }
                    "put" | "upload" => {
                        validate_args!(parts, 2, "Usage: put <local_file> [remote_file] [&]",
                                      "       Add & at the end to run in background");

                        let (background, arg_count) = check_background!(parts);
                        validate_args!(parts, arg_count, "Usage: put <local_file> [remote_file] [&]");

                        let local_file = &parts[1];
                        let remote_file = if arg_count > 2 { &parts[2] } else { local_file };

                        if background {
                            // Background transfer
                            // Get file size
                            let file_size = std::fs::metadata(local_file).ok().map(|m| m.len()).unwrap_or(0);

                            let full_remote_path = resolve_path(&current_dir, remote_file);

                            let task = transfer_manager.create_transfer(
                                local_file.to_string(),
                                full_remote_path.clone(),
                                local_file.to_string(),
                                TransferDirection::Upload,
                                file_size,
                            );

                            let task_id = task.lock().unwrap().id;
                            println!("{}", format!("Started background transfer #{} ({})", task_id, local_file).cyan());
                            println!("  Use 'jobs' to monitor progress");

                            background_sftp_upload(
                                host_str.clone(),
                                port,
                                user_str.clone(),
                                password_str.clone(),
                                local_file.to_string(),
                                full_remote_path,
                                current_dir.clone(),
                                task,
                                Arc::clone(&transfer_manager),
                            );
                        } else {
                            // Foreground transfer
                            let full_remote_path = resolve_path(&current_dir, remote_file);

                            match std::fs::File::open(local_file) {
                                Ok(mut local) => {
                                    // Get file size for progress bar
                                    let file_size = local.metadata().ok().map(|m| m.len());
                                    let pb = create_simple_progress_bar(local_file, file_size);
                                    
                                    match sftp.create(Path::new(&full_remote_path)) {
                                        Ok(mut remote) => {
                                            let mut buffer = [0u8; 8192];
                                            let mut total_bytes = 0u64;
                                            let mut cancelled = false;
                                            let mut backgrounded = false;
                                            loop {
                                                // Check for ESC to cancel or Ctrl+B to background
                                                match check_key_action() {
                                                    KeyAction::Cancel => {
                                                        pb.finish_with_message("Upload cancelled by user".to_string());
                                                        cancelled = true;
                                                        break;
                                                    }
                                                    KeyAction::Background => {
                                                        pb.finish_with_message("Moving to background...".to_string());
                                                        backgrounded = true;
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
                                                                pb.inc(n as u64);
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
                                            
                                            if backgrounded {
                                                // Get partial remote file size for resume
                                                drop(remote);
                                                let resume_from = sftp.stat(Path::new(&full_remote_path))
                                                    .ok()
                                                    .and_then(|s| s.size)
                                                    .unwrap_or(0);
                                                
                                                // Create background transfer task with resume
                                                let file_size_bg = std::fs::metadata(local_file).ok().map(|m| m.len()).unwrap_or(0);

                                                let task = transfer_manager.create_transfer_with_resume(
                                                    local_file.to_string(),
                                                    full_remote_path.clone(),
                                                    local_file.to_string(),
                                                    TransferDirection::Upload,
                                                    file_size_bg,
                                                    resume_from,
                                                );

                                                let task_id = task.lock().unwrap().id;
                                                println!("{}", format!("✓ Moved to background transfer #{} ({}, resuming from {})", 
                                                    task_id, local_file, format_bytes(resume_from)).cyan());
                                                println!("  Use 'jobs' to monitor progress");

                                                background_sftp_upload(
                                                    host_str.clone(),
                                                    port,
                                                    user_str.clone(),
                                                    password_str.clone(),
                                                    local_file.to_string(),
                                                    full_remote_path,
                                                    current_dir.clone(),
                                                    task,
                                                    Arc::clone(&transfer_manager),
                                                );
                                            } else if cancelled {
                                                eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                            } else {
                                                pb.finish_with_message(format!("Uploaded {}", local_file));
                                                println!("{}", format!("✓ Successfully uploaded {} ({} bytes) to {}",
                                                    local_file, total_bytes, full_remote_path).green());
                                            }
                                        }
                                        Err(e) => eprintln!("{}", format!("Error creating remote file: {}", e).red()),
                                    }
                                }
                                Err(e) => eprintln!("{}", format!("Error opening local file: {}", e).red()),
                            }
                        }
                    }
                    "mget" => {
                        use crate::pattern::filter_by_pattern;
                        use crate::transfer_manager::{BatchFileInfo, TransferDirection};
                        use crate::sftp_transfer::background_sftp_batch_download;

                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: mget <pattern> [&]".red());
                            eprintln!("  Example: mget *.txt");
                            eprintln!("  Example: mget *.pdf & (background mode)");
                            continue;
                        }

                        let pattern = &parts[1];
                        let background = parts.len() > 2 && parts[2] == "&";

                        // Get list of files from current directory
                        let current_dir_copy = current_dir.clone();
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.readdir(Path::new(&current_dir_copy)).context("Failed to list directory")
                        }) {
                            Ok(files) => {
                                // Extract filenames (only files, not directories)
                                let filenames: Vec<String> = files.iter()
                                    .filter_map(|(path, stat)| {
                                        if !stat.is_dir() {
                                            path.file_name()
                                                .and_then(|n| n.to_str())
                                                .map(|s| s.to_string())
                                        } else {
                                            None
                                        }
                                    })
                                    .collect();

                                // Filter by pattern
                                let matching_files = filter_by_pattern(&filenames, pattern);

                                if matching_files.is_empty() {
                                    println!("{}", format!("No files matching pattern '{}'", pattern).yellow());
                                    continue;
                                }

                                println!("{}", format!("Found {} file(s) matching '{}':", matching_files.len(), pattern).cyan());
                                for file in &matching_files {
                                    println!("  - {}", file);
                                }
                                println!();

                                // Handle background mode
                                if background {
                                    // Prepare file info for batch transfer
                                    let mut batch_files = Vec::new();
                                    for remote_file in &matching_files {
                                        let remote_path = resolve_path(&current_dir, remote_file);
                                        let file_size = sftp.open(Path::new(&remote_path))
                                            .ok()
                                            .and_then(|mut f| f.stat().ok())
                                            .and_then(|s| s.size)
                                            .unwrap_or(0);

                                        batch_files.push(BatchFileInfo::new(
                                            remote_file.clone(),
                                            remote_file.clone(),  // remote_path
                                            remote_file.clone(),  // local_path (same as filename)
                                            file_size,
                                        ));
                                    }

                                    // Create batch transfer task
                                    let task = transfer_manager.create_batch_transfer(
                                        pattern.to_string(),
                                        TransferDirection::Download,
                                        batch_files,
                                    );

                                    let task_id = task.lock().unwrap().id;

                                    // Spawn background transfer
                                    background_sftp_batch_download(
                                        host_str.clone(),
                                        port,
                                        user_str.clone(),
                                        password_str.clone(),
                                        current_dir.clone(),
                                        task,
                                        Arc::clone(&transfer_manager),
                                    );

                                    println!("{}", format!("✓ Batch transfer #{} started in background for pattern '{}'", task_id, pattern).green());
                                    println!("{}", "  Use 'jobs' to monitor progress, 'cancel <id>' to cancel".dimmed());
                                    continue;
                                }

                                // Download each file
                                let mut success_count = 0;
                                let mut error_count = 0;
                                let mut cancelled = false;
                                let mut backgrounded = false;
                                let background_flag = Arc::new(AtomicBool::new(false));

                                for (file_idx, remote_file) in matching_files.iter().enumerate() {
                                    if cancelled || backgrounded {
                                        if cancelled {
                                            println!("{}", "Skipped remaining files due to cancellation".yellow());
                                        }
                                        break;
                                    }

                                    let remote_path = resolve_path(&current_dir, remote_file);
                                    println!("{}", format!("Downloading {}...", remote_file).cyan());

                                    match sftp.open(Path::new(&remote_path)) {
                                        Ok(mut remote) => {
                                            let file_size = remote.stat().ok().and_then(|s| s.size);
                                            let pb = create_simple_progress_bar(remote_file, file_size);

                                            match std::fs::File::create(remote_file) {
                                                Ok(mut local) => {
                                                    let mut buffer = [0u8; 8192];
                                                    let mut success = true;

                                                    loop {
                                                        // Check for user input
                                                        match check_key_action() {
                                                            KeyAction::Cancel => {
                                                                pb.abandon_with_message(format!("Cancelled {}", remote_file));
                                                                eprintln!("{}", format!("✗ {}: Cancelled", remote_file).yellow());
                                                                cancelled = true;
                                                                success = false;
                                                                break;
                                                            }
                                                            KeyAction::Background => {
                                                                pb.abandon_with_message("Moving to background...");
                                                                background_flag.store(true, Ordering::Relaxed);
                                                                backgrounded = true;
                                                                success = false;
                                                                break;
                                                            }
                                                            KeyAction::None => {}
                                                        }

                                                        match remote.read(&mut buffer) {
                                                            Ok(0) => break,
                                                            Ok(n) => {
                                                                if local.write_all(&buffer[..n]).is_err() {
                                                                    success = false;
                                                                    break;
                                                                }
                                                                pb.inc(n as u64);
                                                            }
                                                            Err(_) => {
                                                                success = false;
                                                                break;
                                                            }
                                                        }
                                                    }

                                                    if success {
                                                        pb.finish_with_message(format!("Downloaded {}", remote_file));
                                                        println!("{}", format!("✓ {}", remote_file).green());
                                                        success_count += 1;
                                                    } else if backgrounded {
                                                        println!();
                                                        println!("{}", "Moving batch transfer to background...".yellow());

                                                        // Prepare remaining files for background transfer
                                                        let mut batch_files = Vec::new();
                                                        for remaining_file in matching_files.iter().skip(file_idx) {
                                                            let remote_path = resolve_path(&current_dir, remaining_file);
                                                            let size = sftp.open(Path::new(&remote_path))
                                                                .ok()
                                                                .and_then(|mut f| f.stat().ok())
                                                                .and_then(|s| s.size)
                                                                .unwrap_or(0);

                                                            batch_files.push(BatchFileInfo::new(
                                                                remaining_file.clone(),
                                                                remaining_file.clone(),
                                                                remaining_file.clone(),
                                                                size,
                                                            ));
                                                        }

                                                        // Create and spawn batch transfer
                                                        let task = transfer_manager.create_batch_transfer(
                                                            pattern.to_string(),
                                                            TransferDirection::Download,
                                                            batch_files,
                                                        );
                                                        let task_id = task.lock().unwrap().id;

                                                        background_sftp_batch_download(
                                                            host_str.clone(),
                                                            port,
                                                            user_str.clone(),
                                                            password_str.clone(),
                                                            current_dir.clone(),
                                                            task,
                                                            Arc::clone(&transfer_manager),
                                                        );

                                                        println!("{}", format!("✓ Batch transfer #{} continues in background", task_id).green());
                                                        println!("{}", "  Use 'jobs' to monitor progress".dimmed());
                                                    } else if !cancelled {
                                                        eprintln!("{}", format!("✗ {}: Transfer error", remote_file).red());
                                                        error_count += 1;
                                                    } else {
                                                        error_count += 1;
                                                    }
                                                }
                                                Err(e) => {
                                                    eprintln!("{}", format!("✗ {}: {}", remote_file, e).red());
                                                    error_count += 1;
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            eprintln!("{}", format!("✗ {}: {}", remote_file, e).red());
                                            error_count += 1;
                                        }
                                    }
                                }

                                // Only show summary if not backgrounded
                                if !backgrounded {
                                    println!();
                                    println!("{}", format!("Summary: {} succeeded, {} failed", success_count, error_count).bold());
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error listing files: {}", e).red()),
                        }
                    }
                    "mput" => {
                        use glob::glob;
                        use crate::transfer_manager::{BatchFileInfo, TransferDirection};
                        use crate::sftp_transfer::background_sftp_batch_upload;

                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: mput <pattern> [&]".red());
                            eprintln!("  Example: mput *.txt");
                            eprintln!("  Example: mput *.pdf & (background mode)");
                            continue;
                        }

                        let pattern = &parts[1];
                        let background = parts.len() > 2 && parts[2] == "&";

                        // Use glob to find matching local files
                        match glob(pattern) {
                            Ok(paths) => {
                                let matching_files: Vec<String> = paths
                                    .filter_map(|entry| {
                                        entry.ok().and_then(|path| {
                                            path.to_str().map(|s| s.to_string())
                                        })
                                    })
                                    .collect();

                                if matching_files.is_empty() {
                                    println!("{}", format!("No files matching pattern '{}'", pattern).yellow());
                                    continue;
                                }

                                println!("{}", format!("Found {} file(s) matching '{}':", matching_files.len(), pattern).cyan());
                                for file in &matching_files {
                                    println!("  - {}", file);
                                }
                                println!();

                                // Handle background mode
                                if background {
                                    // Prepare file info for batch transfer
                                    let mut batch_files = Vec::new();
                                    for local_file in &matching_files {
                                        let file_size = std::fs::metadata(local_file).ok().map(|m| m.len()).unwrap_or(0);
                                        let remote_file = std::path::Path::new(local_file)
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or(local_file);

                                        batch_files.push(BatchFileInfo::new(
                                            local_file.clone(),  // filename (display)
                                            remote_file.to_string(),  // remote_path
                                            local_file.clone(),  // local_path
                                            file_size,
                                        ));
                                    }

                                    // Create batch transfer task
                                    let task = transfer_manager.create_batch_transfer(
                                        pattern.to_string(),
                                        TransferDirection::Upload,
                                        batch_files,
                                    );

                                    let task_id = task.lock().unwrap().id;

                                    // Spawn background transfer
                                    background_sftp_batch_upload(
                                        host_str.clone(),
                                        port,
                                        user_str.clone(),
                                        password_str.clone(),
                                        current_dir.clone(),
                                        task,
                                        Arc::clone(&transfer_manager),
                                    );

                                    println!("{}", format!("✓ Batch transfer #{} started in background for pattern '{}'", task_id, pattern).green());
                                    println!("{}", "  Use 'jobs' to monitor progress, 'cancel <id>' to cancel".dimmed());
                                    continue;
                                }

                                // Upload each file
                                let mut success_count = 0;
                                let mut error_count = 0;
                                let mut cancelled = false;
                                let mut backgrounded = false;
                                let background_flag = Arc::new(AtomicBool::new(false));

                                for (file_idx, local_file) in matching_files.iter().enumerate() {
                                    if cancelled || backgrounded {
                                        if cancelled {
                                            println!("{}", "Skipped remaining files due to cancellation".yellow());
                                        }
                                        break;
                                    }

                                    // Extract just the filename (not the full path) for remote
                                    let filename = std::path::Path::new(local_file)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(local_file);

                                    let remote_path = resolve_path(&current_dir, filename);
                                    println!("{}", format!("Uploading {}...", local_file).cyan());

                                    match std::fs::File::open(local_file) {
                                        Ok(mut local) => {
                                            let file_size = local.metadata().ok().map(|m| m.len());
                                            let pb = create_simple_progress_bar(local_file, file_size);

                                            match sftp.create(Path::new(&remote_path)) {
                                                Ok(mut remote) => {
                                                    let mut buffer = [0u8; 8192];
                                                    let mut success = true;

                                                    loop {
                                                        // Check for user input
                                                        match check_key_action() {
                                                            KeyAction::Cancel => {
                                                                pb.abandon_with_message(format!("Cancelled {}", local_file));
                                                                eprintln!("{}", format!("✗ {}: Cancelled", local_file).yellow());
                                                                cancelled = true;
                                                                success = false;
                                                                break;
                                                            }
                                                            KeyAction::Background => {
                                                                pb.abandon_with_message("Moving to background...");
                                                                background_flag.store(true, Ordering::Relaxed);
                                                                backgrounded = true;
                                                                success = false;
                                                                break;
                                                            }
                                                            KeyAction::None => {}
                                                        }

                                                        match local.read(&mut buffer) {
                                                            Ok(0) => break,
                                                            Ok(n) => {
                                                                if remote.write_all(&buffer[..n]).is_err() {
                                                                    success = false;
                                                                    break;
                                                                }
                                                                pb.inc(n as u64);
                                                            }
                                                            Err(_) => {
                                                                success = false;
                                                                break;
                                                            }
                                                        }
                                                    }

                                                    if success {
                                                        pb.finish_with_message(format!("Uploaded {}", local_file));
                                                        println!("{}", format!("✓ {}", local_file).green());
                                                        success_count += 1;
                                                    } else if backgrounded {
                                                        println!();
                                                        println!("{}", "Moving batch transfer to background...".yellow());

                                                        // Prepare remaining files for background transfer
                                                        let mut batch_files = Vec::new();
                                                        for remaining_file in matching_files.iter().skip(file_idx) {
                                                            let size = std::fs::metadata(remaining_file).ok().map(|m| m.len()).unwrap_or(0);
                                                            let remote_name = std::path::Path::new(remaining_file)
                                                                .file_name()
                                                                .and_then(|n| n.to_str())
                                                                .unwrap_or(remaining_file);

                                                            batch_files.push(BatchFileInfo::new(
                                                                remaining_file.clone(),
                                                                remote_name.to_string(),
                                                                remaining_file.clone(),
                                                                size,
                                                            ));
                                                        }

                                                        // Create and spawn batch transfer
                                                        let task = transfer_manager.create_batch_transfer(
                                                            pattern.to_string(),
                                                            TransferDirection::Upload,
                                                            batch_files,
                                                        );
                                                        let task_id = task.lock().unwrap().id;

                                                        background_sftp_batch_upload(
                                                            host_str.clone(),
                                                            port,
                                                            user_str.clone(),
                                                            password_str.clone(),
                                                            current_dir.clone(),
                                                            task,
                                                            Arc::clone(&transfer_manager),
                                                        );

                                                        println!("{}", format!("✓ Batch transfer #{} continues in background", task_id).green());
                                                        println!("{}", "  Use 'jobs' to monitor progress".dimmed());
                                                    } else if !cancelled {
                                                        eprintln!("{}", format!("✗ {}: Transfer error", local_file).red());
                                                        error_count += 1;
                                                    } else {
                                                        error_count += 1;
                                                    }
                                                }
                                                Err(e) => {
                                                    eprintln!("{}", format!("✗ {}: {}", local_file, e).red());
                                                    error_count += 1;
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            eprintln!("{}", format!("✗ {}: {}", local_file, e).red());
                                            error_count += 1;
                                        }
                                    }
                                }

                                // Only show summary if not backgrounded
                                if !backgrounded {
                                    println!();
                                    println!("{}", format!("Summary: {} succeeded, {} failed", success_count, error_count).bold());
                                }
                            }
                            Err(e) => eprintln!("{}", format!("Error reading pattern: {}", e).red()),
                        }
                    }
                    "delete" | "rm" => {
                        validate_args!(parts, 2, "Usage: delete <file> [-f]");

                        // Check for -f flag (force, no confirmation)
                        let force = parts.get(2).map(|s| s.as_str()) == Some("-f");
                        let target_path = resolve_path(&current_dir, &parts[1]);

                        if force || confirm(&format!("Delete '{}'?", parts[1])) {
                            let target_path_copy = target_path.clone();
                            match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                                sftp.unlink(Path::new(&target_path_copy)).context("Failed to delete file")
                            }) {
                                Ok(_) => println!("{}", format!("Deleted {}", target_path).green()),
                                Err(e) => eprintln!("{}", format!("Error deleting file: {}", e).red()),
                            }
                        } else {
                            println!("{}", "Delete cancelled.".yellow());
                        }
                    }
                    "rename" | "mv" => {
                        validate_args!(parts, 3, "Usage: rename <old_name> <new_name>");
                        let old_path = resolve_path(&current_dir, &parts[1]);
                        let new_path = resolve_path(&current_dir, &parts[2]);
                        let old_path_copy = old_path.clone();
                        let new_path_copy = new_path.clone();
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.rename(Path::new(&old_path_copy), Path::new(&new_path_copy), None).context("Failed to rename file")
                        }) {
                            Ok(_) => println!("{}", format!("Renamed {} to {}", old_path, new_path).green()),
                            Err(e) => eprintln!("{}", format!("Error renaming file: {}", e).red()),
                        }
                    }
                    "stat" => {
                        validate_args!(parts, 2, "Usage: stat <file>");
                        let target_path = resolve_path(&current_dir, &parts[1]);
                        let target_path_copy = target_path.clone();
                        match sftp_retry!(sess, sftp, &host_str, port, &user_str, &password_str, current_dir, |_sess: &Session, sftp: &ssh2::Sftp| {
                            sftp.stat(Path::new(&target_path_copy)).context("Failed to get file stats")
                        }) {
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
                            let cancelled_individual = transfer_manager.cancel_transfer(id);
                            let cancelled_batch = transfer_manager.cancel_batch_transfer(id);
                            
                            if cancelled_individual || cancelled_batch {
                                let transfer_type = if cancelled_batch { "batch transfer" } else { "transfer" };
                                println!("{}", format!("Cancelled {} #{}", transfer_type, id).yellow());
                            } else {
                                eprintln!("{}", format!("Transfer #{} not found or already completed", id).red());
                            }
                        } else {
                            eprintln!("{}", "Invalid transfer ID".red());
                        }
                    }
                    "clear-jobs" => {
                        let count_individual = transfer_manager.clear_completed();
                        let count_batch = transfer_manager.clear_completed_batches();
                        let total = count_individual + count_batch;
                        
                        if total > 0 {
                            println!("{}", format!("Cleared {} completed transfer(s) from history ({} individual, {} batch)", 
                                                 total, count_individual, count_batch).green());
                        } else {
                            println!("{}", "No completed transfers to clear".yellow());
                        }
                    }
                    "save-connection" => {
                        use crate::bookmarks::{Connection, ConnectionsConfig, Protocol};
                        use crate::common::confirm;

                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: save-connection <name> [description]".red());
                            continue;
                        }

                        let conn_name = &parts[1];
                        let description = if parts.len() > 2 {
                            Some(parts[2..].join(" "))
                        } else {
                            None
                        };

                        let mut config = match ConnectionsConfig::load() {
                            Ok(c) => c,
                            Err(e) => {
                                eprintln!("{}", format!("Error loading connections config: {}", e).red());
                                continue;
                            }
                        };

                        // Check if connection already exists
                        if config.get_connection(conn_name).is_some() && !confirm(&format!("Connection '{}' already exists. Overwrite?", conn_name)) {
                            println!("{}", "Save cancelled.".yellow());
                            continue;
                        }

                        let connection = Connection {
                            protocol: Protocol::Sftp,
                            host: host_str.clone(),
                            port,
                            user: user_str.clone(),
                            description,
                        };

                        config.add_connection(conn_name.to_string(), connection);

                        match config.save() {
                            Ok(_) => {
                                println!("{}", format!("✓ Connection '{}' saved successfully", conn_name).green());
                                println!("  Connect using: {}", format!("rustyftp connect {}", conn_name).cyan());
                            }
                            Err(e) => {
                                eprintln!("{}", format!("Error saving connection: {}", e).red());
                            }
                        }
                    }
                    "delete-connection" => {
                        use crate::bookmarks::ConnectionsConfig;
                        use crate::common::confirm;

                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: delete-connection <name>".red());
                            continue;
                        }

                        let conn_name = &parts[1];

                        let mut config = match ConnectionsConfig::load() {
                            Ok(c) => c,
                            Err(e) => {
                                eprintln!("{}", format!("Error loading connections config: {}", e).red());
                                continue;
                            }
                        };

                        // Check if connection exists
                        if config.get_connection(conn_name).is_none() {
                            eprintln!("{}", format!("Connection '{}' not found", conn_name).red());
                            continue;
                        }

                        // Confirm deletion
                        if !confirm(&format!("Delete connection '{}'?", conn_name)) {
                            println!("{}", "Deletion cancelled.".yellow());
                            continue;
                        }

                        if config.remove_connection(conn_name) {
                            match config.save() {
                                Ok(_) => {
                                    println!("{}", format!("✓ Connection '{}' deleted successfully", conn_name).green());
                                }
                                Err(e) => {
                                    eprintln!("{}", format!("Error saving config: {}", e).red());
                                }
                            }
                        } else {
                            eprintln!("{}", format!("Failed to delete connection '{}'", conn_name).red());
                        }
                    }
                    "verbose" => {
                        if parts.len() < 2 {
                            let status = if crate::verbose::is_enabled() { "on" } else { "off" };
                            println!("Verbose mode is currently {}", status.bold());
                            println!("Usage: verbose on|off");
                        } else {
                            match parts[1].to_lowercase().as_str() {
                                "on" | "true" | "1" => {
                                    crate::verbose::enable();
                                    println!("{}", "Verbose mode enabled".green());
                                }
                                "off" | "false" | "0" => {
                                    crate::verbose::disable();
                                    println!("{}", "Verbose mode disabled".green());
                                }
                                _ => {
                                    eprintln!("{}", "Usage: verbose on|off".yellow());
                                }
                            }
                        }
                    }
                    "quit" | "exit" | "bye" => {
                        println!("{}", "Disconnecting...".yellow());
                        break;
                    }
                    _ => {
                        const AVAILABLE_COMMANDS: &[&str] = &[
                            "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
                            "get", "download", "put", "upload", "mget", "mput",
                            "delete", "rm", "rename", "mv", "stat", "lcd", "lpwd", "lls",
                            "jobs", "cancel", "clear-jobs", "save-connection", "delete-connection",
                            "verbose", "quit", "exit", "bye",
                        ];
                        print_unknown_command(command, AVAILABLE_COMMANDS);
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
