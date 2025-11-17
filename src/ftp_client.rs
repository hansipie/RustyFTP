use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;
use suppaftp::{FtpStream, FtpError};
use indicatif::ProgressBar;
use std::io::{Read, Write};

use crate::banner::{print_banner, format_status_line, print_separator};
use crate::common::{
    CommandCompleter, format_prompt, get_history_path, KeyAction, check_key_action,
    execute_lcd, execute_lpwd, execute_lls, print_ftp_help, print_jobs, print_job_details,
    create_simple_progress_bar, parse_command_line, confirm, print_unknown_command,
};
use crate::help::print_ftp_command_help;
use crate::listing::{FileEntry, SortBy, print_simple, print_detailed, sort_entries};
use crate::transfer_manager::{TransferManager, TransferDirection, format_bytes};
use crate::ftp_transfer::{background_ftp_download, background_ftp_upload};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// Reconnect to FTP server (used after transfer cancellation)
fn reconnect_ftp(host: &str, port: u16, user: &str, password: &str, _secure: bool) -> Result<FtpStream> {
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))
        .context("Failed to reconnect to FTP server")?;
    ftp.login(user, password)
        .context("Failed to login after reconnect")?;

    // Set binary mode for all transfers (required for resume and binary files)
    ftp.transfer_type(suppaftp::types::FileType::Binary)
        .context("Failed to set binary transfer mode")?;

    Ok(ftp)
}

/// Check if an FTP error is a connection error that warrants a retry
fn is_connection_error(err: &FtpError) -> bool {
    matches!(err,
        FtpError::ConnectionError(_) |
        FtpError::SecureError(_) |
        FtpError::BadResponse
    )
}

/// Macro to execute FTP commands with automatic reconnection on connection errors
macro_rules! ftp_retry {
    ($ftp:expr, $host:expr, $port:expr, $user:expr, $password:expr, $secure:expr, $current_dir:expr, $operation:expr) => {{
        let result = $operation(&mut $ftp);

        if let Err(ref e) = result {
            if is_connection_error(e) {
                eprintln!("{}", "Connection lost. Reconnecting...".yellow());

                match reconnect_ftp($host, $port, $user, $password, $secure) {
                    Ok(mut new_ftp) => {
                        // Restore current directory after reconnection
                        let _ = new_ftp.cwd(&$current_dir);
                        $ftp = new_ftp;

                        eprintln!("{}", "Reconnected. Retrying command...".green());
                        $operation(&mut $ftp)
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
    }};
}

pub fn run_ftp_client(host: &str, port: u16, user: &str, password: &str, secure: bool) -> Result<()> {
    // Display banner
    let protocol = if secure { "FTPS" } else { "FTP" };
    print_banner(protocol, env!("CARGO_PKG_VERSION"));

    println!("Connecting to {}:{} via {}...", host, port, protocol);

    let mut ftp = reconnect_ftp(host, port, user, password, secure)?;

    // Create transfer manager for background transfers
    let transfer_manager = Arc::new(TransferManager::new());

    // Store connection details for background transfers
    let host_str = host.to_string();
    let user_str = user.to_string();
    let password_str = password.to_string();

    println!("{}", "Connected successfully!".green());
    println!("Type 'help' for available commands");
    println!();

    // Get initial working directory
    let mut current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());

    // Setup rustyline with completion
    let commands = vec![
        "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
        "get", "download", "put", "upload", "mget", "mput",
        "delete", "rm", "rename", "mv", "lcd", "lpwd", "lls",
        "jobs", "cancel", "clear-jobs", "save-connection", "quit", "exit", "bye",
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

    // Initialize completion cache with current directory contents
    if let Ok(files) = ftp.list(None) {
        let filenames: Vec<String> = files.iter()
            .filter_map(|line| FileEntry::parse_ftp_line(line))
            .map(|e| e.name)
            .collect();
        if let Ok(mut remote) = remote_files_ref.lock() {
            *remote = filenames;
        }
    }

    loop {
        // Print separator and status line before each prompt
        print_separator();

        // Get current local directory
        let local_dir = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "~".to_string());

        // Print status line
        println!("{}", format_status_line(protocol, host, &local_dir, &current_dir).dimmed());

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

                let parts = parse_command_line(input);
                if parts.is_empty() {
                    continue;
                }
                let command = &parts[0];

                match command.as_str() {
                    "help" => {
                        if parts.len() > 1 {
                            // Show help for specific command
                            print_ftp_command_help(&parts[1]);
                        } else {
                            // Show general help
                            print_ftp_help();
                        }
                    }
                    "ls" | "list" => {
                        // Parse options: -l (detailed), -S (sort by size), -t (sort by time)
                        let mut detailed = false;
                        let mut sort_by = SortBy::Name;
                        let mut path_arg = None;

                        for i in 1..parts.len() {
                            let arg = &parts[i];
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

                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.list(path_arg)) {
                            Ok(files) => {
                                // Parse file entries
                                let mut entries: Vec<FileEntry> = files.iter()
                                    .filter_map(|line| FileEntry::parse_ftp_line(line))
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
                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.pwd()) {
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
                        let target_dir = parts[1].to_string();
                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.cwd(&target_dir)) {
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
                        validate_args!(parts, 2, "Usage: mkdir <directory>");
                        let dir_name = parts[1].to_string();
                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.mkdir(&dir_name)) {
                            Ok(_) => println!("{}", format!("Created directory {}", dir_name).green()),
                            Err(e) => eprintln!("{}", format!("Error creating directory: {}", e).red()),
                        }
                    }
                    "rmdir" => {
                        validate_args!(parts, 2, "Usage: rmdir <directory> [-f]");

                        // Check for -f flag (force, no confirmation)
                        let force = parts.get(2).map(|s| s.as_str()) == Some("-f");

                        if force || confirm(&format!("Remove directory '{}'?", parts[1])) {
                            let dir_name = parts[1].to_string();
                            match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.rmdir(&dir_name)) {
                                Ok(_) => println!("{}", format!("Removed directory {}", dir_name).green()),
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

                        if background {
                            // Background transfer
                            let task = transfer_manager.create_transfer(
                                remote_file.to_string(),
                                remote_file.to_string(),
                                local_file.to_string(),
                                TransferDirection::Download,
                                0, // Size will be updated by background thread
                            );

                            let task_id = task.lock().unwrap().id;
                            println!("{}", format!("Started background transfer #{} ({})", task_id, remote_file).cyan());
                            println!("  Use 'jobs' to monitor progress");

                            background_ftp_download(
                                host_str.clone(),
                                port,
                                user_str.clone(),
                                password_str.clone(),
                                remote_file.to_string(),
                                local_file.to_string(),
                                current_dir.clone(),
                                task,
                                Arc::clone(&transfer_manager),
                            );
                        } else {
                            // Foreground transfer (existing code)
                            let file_size = ftp.size(remote_file).ok();
                            let pb = create_simple_progress_bar(remote_file, file_size.map(|s| s as u64));

                            let mut bytes_transferred = 0u64;
                            let transfer_result = ftp.retr(remote_file, |stream| {
                                let mut file = std::fs::File::create(local_file)
                                    .map_err(FtpError::ConnectionError)?;

                                let mut buffer = [0u8; 8192];

                                loop {
                                    // Check for ESC to cancel or Ctrl+B to background
                                    match check_key_action() {
                                        KeyAction::Cancel => {
                                            pb.finish_with_message(format!("Download cancelled by user"));
                                            return Err(FtpError::ConnectionError(
                                                std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer cancelled by user")
                                            ));
                                        }
                                        KeyAction::Background => {
                                            pb.finish_with_message(format!("Moving to background..."));
                                            return Err(FtpError::ConnectionError(
                                                std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer moved to background")
                                            ));
                                        }
                                        KeyAction::None => {}
                                    }

                                    match stream.read(&mut buffer) {
                                        Ok(0) => break,
                                        Ok(n) => {
                                            file.write_all(&buffer[..n])
                                                .map_err(FtpError::ConnectionError)?;
                                            bytes_transferred += n as u64;
                                            pb.inc(n as u64);
                                        }
                                        Err(e) => return Err(FtpError::ConnectionError(e)),
                                    }
                                }

                                pb.finish_with_message(format!("Downloaded {}", remote_file));
                                Ok(())
                            });

                            match transfer_result {
                                Ok(_) => println!("{}", format!("✓ Successfully downloaded {} to {}", remote_file, local_file).green()),
                                Err(e) => {
                                    let err_msg = format!("{}", e);
                                    if err_msg.contains("moved to background") {
                                        // Get partial file size for resume
                                        let resume_from = std::fs::metadata(local_file)
                                            .ok()
                                            .map(|m| m.len())
                                            .unwrap_or(0);
                                        
                                        // Create background transfer task with resume
                                        let task = transfer_manager.create_transfer_with_resume(
                                            remote_file.to_string(),
                                            remote_file.to_string(),
                                            local_file.to_string(),
                                            TransferDirection::Download,
                                            file_size.map(|s| s as u64).unwrap_or(0),
                                            resume_from,
                                        );

                                        let task_id = task.lock().unwrap().id;
                                        println!("{}", format!("✓ Moved to background transfer #{} ({}, resuming from {})", 
                                            task_id, remote_file, format_bytes(resume_from)).cyan());
                                        println!("  Use 'jobs' to monitor progress");

                                        background_ftp_download(
                                            host_str.clone(),
                                            port,
                                            user_str.clone(),
                                            password_str.clone(),
                                            remote_file.to_string(),
                                            local_file.to_string(),
                                            current_dir.clone(),
                                            task,
                                            Arc::clone(&transfer_manager),
                                        );

                                        // Reconnect to restore clean connection state
                                        match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                            Ok(new_ftp) => {
                                                ftp = new_ftp;
                                                if ftp.cwd(&current_dir).is_ok() {
                                                    // Directory restored
                                                } else {
                                                    current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());
                                                }
                                            }
                                            Err(e) => eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red()),
                                        }
                                    } else if err_msg.contains("cancelled by user") {
                                        eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                        // Reconnect to restore clean connection state
                                        eprintln!("{}", "Reconnecting to server...".cyan());
                                        match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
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
                    }
                    "put" | "upload" => {
                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: put <local_file> [remote_file] [&]".red());
                            eprintln!("       Add & at the end to run in background");
                            continue;
                        }

                        // Check if last argument is &
                        let background = parts.last().map(|s| *s == "&").unwrap_or(false);
                        let arg_count = if background { parts.len() - 1 } else { parts.len() };

                        if arg_count < 2 {
                            eprintln!("{}", "Usage: put <local_file> [remote_file] [&]".red());
                            continue;
                        }

                        let local_file = &parts[1];
                        let remote_file = if arg_count > 2 { &parts[2] } else { local_file };

                        if background {
                            // Background transfer
                            // Get file size
                            let file_size = std::fs::metadata(local_file).ok().map(|m| m.len()).unwrap_or(0);

                            let task = transfer_manager.create_transfer(
                                local_file.to_string(),
                                remote_file.to_string(),
                                local_file.to_string(),
                                TransferDirection::Upload,
                                file_size,
                            );

                            let task_id = task.lock().unwrap().id;
                            println!("{}", format!("Started background transfer #{} ({})", task_id, local_file).cyan());
                            println!("  Use 'jobs' to monitor progress");

                            background_ftp_upload(
                                host_str.clone(),
                                port,
                                user_str.clone(),
                                password_str.clone(),
                                local_file.to_string(),
                                remote_file.to_string(),
                                current_dir.clone(),
                                task,
                                Arc::clone(&transfer_manager),
                            );
                        } else {
                            // Foreground transfer
                            match std::fs::File::open(local_file) {
                                Ok(file) => {
                                    // Get file size for progress bar
                                    let file_size = file.metadata().ok().map(|m| m.len());
                                    let pb = create_simple_progress_bar(local_file, file_size);
                                    pb.set_message(format!("Uploading {}", local_file));

                                    // Create a wrapper that updates progress and checks for ESC
                                    struct ProgressReader {
                                        inner: std::fs::File,
                                        pb: ProgressBar,
                                    }

                                    impl Read for ProgressReader {
                                        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                                            // Check for ESC to cancel or Ctrl+B to background
                                            match check_key_action() {
                                                KeyAction::Cancel => {
                                                    self.pb.finish_with_message(format!("Upload cancelled by user"));
                                                    return Err(std::io::Error::new(
                                                        std::io::ErrorKind::Interrupted,
                                                        "Transfer cancelled by user"
                                                    ));
                                                }
                                                KeyAction::Background => {
                                                    self.pb.finish_with_message(format!("Moving to background..."));
                                                    return Err(std::io::Error::new(
                                                        std::io::ErrorKind::Interrupted,
                                                        "Transfer moved to background"
                                                    ));
                                                }
                                                KeyAction::None => {}
                                            }

                                            let n = self.inner.read(buf)?;
                                            self.pb.inc(n as u64);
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
                                            pb.finish_with_message(format!("Uploaded {}", local_file));
                                            println!("{}", format!("✓ Successfully uploaded {} to {}", local_file, remote_file).green());
                                        }
                                        Err(e) => {
                                            let err_msg = format!("{}", e);
                                            if err_msg.contains("moved to background") {
                                                // Get file size and check if remote file exists for resume
                                                let file_size = std::fs::metadata(local_file).ok().map(|m| m.len()).unwrap_or(0);
                                                let resume_from = ftp.size(remote_file).ok().unwrap_or(0) as u64;
                                                
                                                // Create background transfer task with resume
                                                let task = transfer_manager.create_transfer_with_resume(
                                                    local_file.to_string(),
                                                    remote_file.to_string(),
                                                    local_file.to_string(),
                                                    TransferDirection::Upload,
                                                    file_size,
                                                    resume_from,
                                                );

                                                let task_id = task.lock().unwrap().id;
                                                println!("{}", format!("✓ Moved to background transfer #{} ({}, resuming from {})", 
                                                    task_id, local_file, format_bytes(resume_from)).cyan());
                                                println!("  Use 'jobs' to monitor progress");

                                                background_ftp_upload(
                                                    host_str.clone(),
                                                    port,
                                                    user_str.clone(),
                                                    password_str.clone(),
                                                    local_file.to_string(),
                                                    remote_file.to_string(),
                                                    current_dir.clone(),
                                                    task,
                                                    Arc::clone(&transfer_manager),
                                                );

                                                // Reconnect to restore clean connection state
                                                match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                                    Ok(new_ftp) => {
                                                        ftp = new_ftp;
                                                        if ftp.cwd(&current_dir).is_ok() {
                                                            // Directory restored
                                                        } else {
                                                            current_dir = ftp.pwd().unwrap_or_else(|_| "/".to_string());
                                                        }
                                                    }
                                                    Err(e) => eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red()),
                                                }
                                            } else if err_msg.contains("cancelled by user") {
                                                eprintln!("{}", "✗ Transfer cancelled by user".yellow());
                                                // Reconnect to restore clean connection state
                                                eprintln!("{}", "Reconnecting to server...".cyan());
                                                match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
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
                    }
                    "mget" => {
                        use crate::pattern::filter_by_pattern;
                        use crate::transfer_manager::{BatchFileInfo, TransferDirection};
                        use crate::ftp_transfer::background_ftp_batch_download;

                        if parts.len() < 2 {
                            eprintln!("{}", "Usage: mget <pattern> [&]".red());
                            eprintln!("  Example: mget *.txt");
                            eprintln!("  Example: mget *.pdf & (background mode)");
                            continue;
                        }

                        let pattern = &parts[1];
                        let background = parts.len() > 2 && parts[2] == "&";

                        // Get list of files from current directory
                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.list(None)) {
                            Ok(files) => {
                                // Parse filenames from LIST output
                                let filenames: Vec<String> = files.iter()
                                    .filter_map(|line| {
                                        let parts: Vec<&str> = line.split_whitespace().collect();
                                        if parts.len() >= 9 && !parts[0].starts_with('d') {
                                            // Not a directory, extract filename
                                            Some(parts[8..].join(" "))
                                        } else if parts.len() >= 4 && !parts[0].starts_with('d') {
                                            parts.last().map(|s| s.to_string())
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
                                        let file_size = ftp.size(remote_file).ok().map(|s| s as u64).unwrap_or(0);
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
                                    background_ftp_batch_download(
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
                                            println!("{}", format!("Skipped remaining files due to cancellation").yellow());
                                        }
                                        break;
                                    }

                                    println!("{}", format!("Downloading {}...", remote_file).cyan());

                                    let file_size = ftp.size(remote_file).ok();
                                    let pb = create_simple_progress_bar(remote_file, file_size.map(|s| s as u64));

                                    let bg_flag_clone = Arc::clone(&background_flag);
                                    let result = ftp.retr(remote_file, |stream| {
                                        let mut file = std::fs::File::create(remote_file)
                                            .map_err(FtpError::ConnectionError)?;

                                        let mut buffer = [0u8; 8192];
                                        loop {
                                            // Check for user input
                                            match check_key_action() {
                                                KeyAction::Cancel => {
                                                    pb.abandon_with_message(format!("Cancelled {}", remote_file));
                                                    return Err(FtpError::ConnectionError(
                                                        std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer cancelled by user")
                                                    ));
                                                }
                                                KeyAction::Background => {
                                                    pb.abandon_with_message(format!("Moving to background..."));
                                                    bg_flag_clone.store(true, Ordering::Relaxed);
                                                    return Err(FtpError::ConnectionError(
                                                        std::io::Error::new(std::io::ErrorKind::Interrupted, "Moving to background")
                                                    ));
                                                }
                                                KeyAction::None => {}
                                            }

                                            match stream.read(&mut buffer) {
                                                Ok(0) => break,
                                                Ok(n) => {
                                                    file.write_all(&buffer[..n])
                                                        .map_err(FtpError::ConnectionError)?;
                                                    pb.inc(n as u64);
                                                }
                                                Err(e) => return Err(FtpError::ConnectionError(e)),
                                            }
                                        }
                                        pb.finish_with_message(format!("Downloaded {}", remote_file));
                                        Ok(())
                                    });

                                    match result {
                                        Ok(_) => {
                                            println!("{}", format!("✓ {}", remote_file).green());
                                            success_count += 1;
                                        }
                                        Err(e) => {
                                            if e.to_string().contains("cancelled by user") {
                                                eprintln!("{}", format!("✗ {}: Cancelled", remote_file).yellow());
                                                cancelled = true;
                                            } else if e.to_string().contains("Moving to background") {
                                                backgrounded = true;
                                                println!();
                                                println!("{}", "Moving batch transfer to background...".yellow());

                                                // First, reconnect to restore clean connection state for main client
                                                println!("{}", "Reconnecting main connection...".dimmed());
                                                match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                                    Ok(new_ftp) => {
                                                        // Store old connection temporarily
                                                        let old_ftp = ftp;
                                                        ftp = new_ftp;
                                                        
                                                        // Restore working directory
                                                        if let Err(e) = ftp.cwd(&current_dir) {
                                                            eprintln!("{}", format!("Warning: Could not restore directory {}: {}", current_dir, e).yellow());
                                                        }

                                                        // Now prepare remaining files using the NEW clean connection
                                                        let mut batch_files = Vec::new();
                                                        for remaining_file in matching_files.iter().skip(file_idx) {
                                                            let size = ftp.size(remaining_file).ok().map(|s| s as u64).unwrap_or(0);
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

                                                        background_ftp_batch_download(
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
                                                        
                                                        // Explicitly drop old connection
                                                        drop(old_ftp);
                                                    }
                                                    Err(e) => {
                                                        eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red());
                                                        eprintln!("{}", "Connection may be unstable. Use 'quit' to exit.".yellow());
                                                    }
                                                }
                                            } else {
                                                eprintln!("{}", format!("✗ {}: {}", remote_file, e).red());
                                            }
                                            error_count += 1;
                                        }
                                    }
                                }

                                // If transfer was cancelled, reconnect to restore connection state
                                if cancelled {
                                    println!();
                                    println!("{}", "Reconnecting to restore connection...".yellow());
                                    match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                        Ok(new_ftp) => {
                                            ftp = new_ftp;
                                            // Restore working directory
                                            if let Err(e) = ftp.cwd(&current_dir) {
                                                eprintln!("{}", format!("Warning: Could not restore directory {}: {}", current_dir, e).yellow());
                                            }
                                            println!("{}", "Reconnected successfully.".green());
                                        }
                                        Err(e) => {
                                            eprintln!("{}", format!("Error reconnecting: {}", e).red());
                                            eprintln!("{}", "Connection may be unstable. Consider restarting.".yellow());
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
                        use crate::ftp_transfer::background_ftp_batch_upload;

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
                                    background_ftp_batch_upload(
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
                                            println!("{}", format!("Skipped remaining files due to cancellation").yellow());
                                        }
                                        break;
                                    }

                                    // Extract just the filename (not the full path) for remote
                                    let remote_file = std::path::Path::new(local_file)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(local_file);

                                    println!("{}", format!("Uploading {}...", local_file).cyan());

                                    match std::fs::File::open(local_file) {
                                        Ok(file) => {
                                            let file_size = file.metadata().ok().map(|m| m.len());
                                            let pb = create_simple_progress_bar(local_file, file_size);

                                            struct ProgressReader {
                                                inner: std::fs::File,
                                                pb: ProgressBar,
                                                cancelled: std::sync::Arc<std::sync::Mutex<bool>>,
                                                backgrounded: std::sync::Arc<AtomicBool>,
                                            }

                                            impl Read for ProgressReader {
                                                fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                                                    // Check for cancellation or background
                                                    match check_key_action() {
                                                        KeyAction::Cancel => {
                                                            self.pb.abandon_with_message("Cancelled");
                                                            if let Ok(mut c) = self.cancelled.lock() {
                                                                *c = true;
                                                            }
                                                            return Err(std::io::Error::new(
                                                                std::io::ErrorKind::Interrupted,
                                                                "Transfer cancelled by user"
                                                            ));
                                                        }
                                                        KeyAction::Background => {
                                                            self.pb.abandon_with_message("Moving to background...");
                                                            self.backgrounded.store(true, Ordering::Relaxed);
                                                            return Err(std::io::Error::new(
                                                                std::io::ErrorKind::Interrupted,
                                                                "Moving to background"
                                                            ));
                                                        }
                                                        KeyAction::None => {}
                                                    }

                                                    let n = self.inner.read(buf)?;
                                                    self.pb.inc(n as u64);
                                                    Ok(n)
                                                }
                                            }

                                            let cancelled_flag = std::sync::Arc::new(std::sync::Mutex::new(false));
                                            let mut reader = ProgressReader {
                                                inner: file,
                                                pb: pb.clone(),
                                                cancelled: cancelled_flag.clone(),
                                                backgrounded: Arc::clone(&background_flag),
                                            };

                                            match ftp.put_file(remote_file, &mut reader) {
                                                Ok(_) => {
                                                    pb.finish_with_message(format!("Uploaded {}", local_file));
                                                    println!("{}", format!("✓ {}", local_file).green());
                                                    success_count += 1;
                                                }
                                                Err(e) => {
                                                    if e.to_string().contains("cancelled by user") {
                                                        eprintln!("{}", format!("✗ {}: Cancelled", local_file).yellow());
                                                        cancelled = true;
                                                    } else if e.to_string().contains("Moving to background") {
                                                        backgrounded = true;
                                                        println!();
                                                        println!("{}", "Moving batch transfer to background...".yellow());

                                                        // First, reconnect to restore clean connection state for main client
                                                        println!("{}", "Reconnecting main connection...".dimmed());
                                                        match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                                            Ok(new_ftp) => {
                                                                ftp = new_ftp;
                                                                
                                                                // Restore working directory
                                                                if let Err(e) = ftp.cwd(&current_dir) {
                                                                    eprintln!("{}", format!("Warning: Could not restore directory {}: {}", current_dir, e).yellow());
                                                                }

                                                                // Now prepare remaining files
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

                                                                background_ftp_batch_upload(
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
                                                            }
                                                            Err(e) => {
                                                                eprintln!("{}", format!("✗ Failed to reconnect: {}", e).red());
                                                                eprintln!("{}", "Connection may be unstable. Use 'quit' to exit.".yellow());
                                                            }
                                                        }
                                                    } else {
                                                        eprintln!("{}", format!("✗ {}: {}", local_file, e).red());
                                                    }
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

                                // If transfer was cancelled, reconnect to restore connection state
                                if cancelled {
                                    println!();
                                    println!("{}", "Reconnecting to restore connection...".yellow());
                                    match reconnect_ftp(&host_str, port, &user_str, &password_str, secure) {
                                        Ok(new_ftp) => {
                                            ftp = new_ftp;
                                            // Restore working directory
                                            if let Err(e) = ftp.cwd(&current_dir) {
                                                eprintln!("{}", format!("Warning: Could not restore directory {}: {}", current_dir, e).yellow());
                                            }
                                            println!("{}", "Reconnected successfully.".green());
                                        }
                                        Err(e) => {
                                            eprintln!("{}", format!("Error reconnecting: {}", e).red());
                                            eprintln!("{}", "Connection may be unstable. Consider restarting.".yellow());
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

                        if force || confirm(&format!("Delete '{}'?", parts[1])) {
                            let file_name = parts[1].to_string();
                            match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.rm(&file_name)) {
                                Ok(_) => println!("{}", format!("Deleted {}", file_name).green()),
                                Err(e) => eprintln!("{}", format!("Error deleting file: {}", e).red()),
                            }
                        } else {
                            println!("{}", "Delete cancelled.".yellow());
                        }
                    }
                    "rename" | "mv" => {
                        validate_args!(parts, 3, "Usage: rename <old_name> <new_name>");
                        let old_name = parts[1].to_string();
                        let new_name = parts[2].to_string();
                        match ftp_retry!(ftp, &host_str, port, &user_str, &password_str, secure, current_dir, |ftp: &mut FtpStream| ftp.rename(&old_name, &new_name)) {
                            Ok(_) => println!("{}", format!("Renamed {} to {}", old_name, new_name).green()),
                            Err(e) => eprintln!("{}", format!("Error renaming file: {}", e).red()),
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
                        if config.get_connection(conn_name).is_some() {
                            if !confirm(&format!("Connection '{}' already exists. Overwrite?", conn_name)) {
                                println!("{}", "Save cancelled.".yellow());
                                continue;
                            }
                        }

                        let connection = Connection {
                            protocol: if secure { Protocol::Ftps } else { Protocol::Ftp },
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
                    "quit" | "exit" | "bye" => {
                        println!("{}", "Disconnecting...".yellow());
                        let _ = ftp.quit();
                        break;
                    }
                    _ => {
                        const AVAILABLE_COMMANDS: &[&str] = &[
                            "help", "ls", "list", "pwd", "cd", "mkdir", "rmdir",
                            "get", "download", "put", "upload", "mget", "mput",
                            "delete", "rm", "rename", "mv", "lcd", "lpwd", "lls",
                            "jobs", "cancel", "clear-jobs", "save-connection",
                            "quit", "exit", "bye",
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
