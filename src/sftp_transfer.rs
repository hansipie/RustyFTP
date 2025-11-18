use std::sync::{Arc, Mutex};
use crate::mutex_utils::safe_lock;
use std::thread;
use std::io::{Read, Write};
use ssh2::Session;
use std::net::TcpStream;
use owo_colors::OwoColorize;
use std::path::Path;

use crate::transfer_manager::{TransferManager, TransferTask, BatchTransferTask, FileStatus};

/// Background SFTP download function
pub fn background_sftp_download(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_file: String,
    local_file: String,
    remote_dir: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_sftp_download(
            &host,
            port,
            &user,
            &password,
            &remote_file,
            &local_file,
            &remote_dir,
            &task,
        );

        let transfer_id = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match result {
                Ok(_) => {
                    task_lock.mark_completed();
                    println!("\n{}", format!("✓ Transfer #{} completed: {}", task_lock.id, task_lock.file_name).green());
                }
                Err(e) => {
                    let err_msg = format!("{}", e);
                    if err_msg.contains("cancelled by user") {
                        // Already handled
                    } else {
                        task_lock.mark_failed(err_msg.clone());
                        eprintln!("\n{}", format!("✗ Transfer #{} failed: {}", task_lock.id, err_msg).red());
                    }
                }
            }
            task_lock.id
        };

        // Move transfer to completed list
        manager.complete_transfer(transfer_id);
    });
}

fn perform_sftp_download(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_file: &str,
    local_file: &str,
    remote_dir: &str,
    task: &Arc<Mutex<TransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Get resume offset
    let resume_offset = safe_lock(&task, "transfer::task").resume_from;
    
    // Connect to SSH server
    let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
    let mut sess = Session::new()?;
    sess.set_tcp_stream(tcp);
    sess.handshake()?;
    sess.userauth_password(user, password)?;

    // Create SFTP session
    let sftp = sess.sftp()?;

    // Resolve full remote path
    let full_remote_path = if remote_file.starts_with('/') {
        remote_file.to_string()
    } else {
        format!("{}/{}", remote_dir.trim_end_matches('/'), remote_file)
    };

    // Open remote file
    let mut remote = sftp.open(Path::new(&full_remote_path))?;

    // Get file size
    let file_size = remote.stat().ok().and_then(|s| s.size);

    // Update total bytes in progress
    if let Some(size) = file_size {
        if let Ok(mut progress) = safe_lock(&task, "transfer::task").progress.lock() {
            progress.total_bytes = size;
        }
    }

    // Open/create local file
    let mut local = if resume_offset > 0 {
        // Resume mode: open in append mode and seek remote file
        use std::io::Seek;
        remote.seek(std::io::SeekFrom::Start(resume_offset))?;
        std::fs::OpenOptions::new()
            .write(true)
            .append(true)
            .open(local_file)?
    } else {
        // New transfer: create file
        std::fs::File::create(local_file)?
    };

    // Perform download
    let mut buffer = [0u8; 8192];
    let mut total_bytes = resume_offset;

    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        match remote.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                local.write_all(&buffer[..n])?;
                total_bytes += n as u64;

                // Update progress
                safe_lock(&task, "sftp::update").update_progress(total_bytes);
            }
            Err(e) => return Err(Box::new(e)),
        }
    }

    Ok(())
}

/// Background SFTP upload function
pub fn background_sftp_upload(
    host: String,
    port: u16,
    user: String,
    password: String,
    local_file: String,
    remote_file: String,
    remote_dir: String,
    task: Arc<Mutex<TransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_sftp_upload(
            &host,
            port,
            &user,
            &password,
            &local_file,
            &remote_file,
            &remote_dir,
            &task,
        );

        let transfer_id = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match result {
                Ok(_) => {
                    task_lock.mark_completed();
                    println!("\n{}", format!("✓ Transfer #{} completed: {}", task_lock.id, task_lock.file_name).green());
                }
                Err(e) => {
                    let err_msg = format!("{}", e);
                    if err_msg.contains("cancelled by user") {
                        // Already handled
                    } else {
                        task_lock.mark_failed(err_msg.clone());
                        eprintln!("\n{}", format!("✗ Transfer #{} failed: {}", task_lock.id, err_msg).red());
                    }
                }
            }
            task_lock.id
        };

        // Move transfer to completed list
        manager.complete_transfer(transfer_id);
    });
}

fn perform_sftp_upload(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    local_file: &str,
    remote_file: &str,
    remote_dir: &str,
    task: &Arc<Mutex<TransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Get resume offset
    let resume_offset = safe_lock(&task, "transfer::task").resume_from;
    
    // Connect to SSH server
    let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
    let mut sess = Session::new()?;
    sess.set_tcp_stream(tcp);
    sess.handshake()?;
    sess.userauth_password(user, password)?;

    // Create SFTP session
    let sftp = sess.sftp()?;

    // Open local file
    let mut local = std::fs::File::open(local_file)?;
    let file_size = local.metadata()?.len();

    // Update total bytes in progress
    if let Ok(mut progress) = safe_lock(&task, "transfer::task").progress.lock() {
        progress.total_bytes = file_size;
    }

    // Resolve full remote path
    let full_remote_path = if remote_file.starts_with('/') {
        remote_file.to_string()
    } else {
        format!("{}/{}", remote_dir.trim_end_matches('/'), remote_file)
    };

    // Open or create remote file
    let mut remote = if resume_offset > 0 {
        // Resume mode: open existing file in append mode and seek local file
        use std::io::Seek;
        local.seek(std::io::SeekFrom::Start(resume_offset))?;
        
        // Open remote file and seek to resume position
        let mut f = sftp.open(Path::new(&full_remote_path))?;
        f.seek(std::io::SeekFrom::Start(resume_offset))?;
        f
    } else {
        // New transfer: create file
        sftp.create(Path::new(&full_remote_path))?
    };

    // Perform upload
    let mut buffer = [0u8; 8192];
    let mut total_bytes = resume_offset;

    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        match local.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                remote.write_all(&buffer[..n])?;
                total_bytes += n as u64;

                // Update progress
                safe_lock(&task, "sftp::update").update_progress(total_bytes);
            }
            Err(e) => return Err(Box::new(e)),
        }
    }

    Ok(())
}

/// Background SFTP batch download function
pub fn background_sftp_batch_download(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_dir: String,
    task: Arc<Mutex<BatchTransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_sftp_batch_download(
            &host,
            port,
            &user,
            &password,
            &remote_dir,
            &task,
        );

        let transfer_id = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match result {
                Ok(_) => {
                    task_lock.mark_completed();
                    let completed = task_lock.completed_count();
                    let failed = task_lock.failed_count();
                    println!("\n{}", format!("✓ Batch transfer #{} completed: {} succeeded, {} failed",
                        task_lock.id, completed, failed).green());
                }
                Err(e) => {
                    task_lock.mark_failed();
                    if !e.to_string().contains("cancelled by user") {
                        eprintln!("\n{}", format!("✗ Batch transfer #{} failed: {}", task_lock.id, e).red());
                    }
                }
            }
            task_lock.id
        };

        // Move transfer to completed list
        manager.complete_batch_transfer(transfer_id);
    });
}

fn perform_sftp_batch_download(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Connect to SSH server
    let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
    let mut sess = Session::new()?;
    sess.set_tcp_stream(tcp);
    sess.handshake()?;
    sess.userauth_password(user, password)?;

    // Create SFTP session
    let sftp = sess.sftp()?;

    let mut total_transferred = 0u64;

    // Process files from current_index onwards
    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            // SSH sessions don't need explicit quit like FTP, but we should return error
            return Err("Transfer cancelled by user".into());
        }

        // Get current file info
        let (current_idx, file_info) = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            let idx = task_lock.current_index;

            if idx >= task_lock.files.len() {
                // All files processed
                break;
            }

            let file_info = task_lock.files[idx].clone();
            task_lock.files[idx].status = FileStatus::InProgress;
            (idx, file_info)
        };

        // Download this file
        let download_result = download_single_sftp_file(
            &sftp,
            &file_info.remote_path,
            &file_info.local_path,
            remote_dir,
            task,
            &mut total_transferred,
        );

        // Update file status
        {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match download_result {
                Ok(bytes) => {
                    task_lock.files[current_idx].status = FileStatus::Completed;
                    task_lock.files[current_idx].bytes_transferred = bytes;
                }
                Err(e) => {
                    let err_msg = format!("{}", e);
                    task_lock.files[current_idx].status = FileStatus::Failed;
                    task_lock.files[current_idx].error_message = Some(err_msg.clone());
                    
                    // If cancelled, stop processing
                    if err_msg.contains("cancelled by user") {
                        return Err(e);
                    }
                }
            }

            // Move to next file
            task_lock.current_index += 1;
        }
    }

    Ok(())
}

fn download_single_sftp_file(
    sftp: &ssh2::Sftp,
    remote_file: &str,
    local_file: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
    total_transferred: &mut u64,
) -> Result<u64, Box<dyn std::error::Error>> {
    // Resolve full remote path
    let full_remote_path = if remote_file.starts_with('/') {
        remote_file.to_string()
    } else {
        format!("{}/{}", remote_dir.trim_end_matches('/'), remote_file)
    };

    // Open remote file
    let mut remote = sftp.open(Path::new(&full_remote_path))?;

    // Open/create local file
    let mut local = std::fs::File::create(local_file)?;

    let mut file_bytes = 0u64;
    let mut buffer = [0u8; 8192];

    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        match remote.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                local.write_all(&buffer[..n])?;
                file_bytes += n as u64;

                // Update global progress
                *total_transferred += n as u64;
                safe_lock(&task, "sftp_batch::update").update_global_progress(*total_transferred);
            }
            Err(e) => return Err(Box::new(e)),
        }
    }

    Ok(file_bytes)
}

/// Background SFTP batch upload function
pub fn background_sftp_batch_upload(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_dir: String,
    task: Arc<Mutex<BatchTransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_sftp_batch_upload(
            &host,
            port,
            &user,
            &password,
            &remote_dir,
            &task,
        );

        let transfer_id = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match result {
                Ok(_) => {
                    task_lock.mark_completed();
                    let completed = task_lock.completed_count();
                    let failed = task_lock.failed_count();
                    println!("\n{}", format!("✓ Batch transfer #{} completed: {} succeeded, {} failed",
                        task_lock.id, completed, failed).green());
                }
                Err(e) => {
                    task_lock.mark_failed();
                    if !e.to_string().contains("cancelled by user") {
                        eprintln!("\n{}", format!("✗ Batch transfer #{} failed: {}", task_lock.id, e).red());
                    }
                }
            }
            task_lock.id
        };

        // Move transfer to completed list
        manager.complete_batch_transfer(transfer_id);
    });
}

fn perform_sftp_batch_upload(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Connect to SSH server
    let tcp = TcpStream::connect(format!("{}:{}", host, port))?;
    let mut sess = Session::new()?;
    sess.set_tcp_stream(tcp);
    sess.handshake()?;
    sess.userauth_password(user, password)?;

    // Create SFTP session
    let sftp = sess.sftp()?;

    let mut total_transferred = 0u64;

    // Process files from current_index onwards
    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            // SSH sessions don't need explicit quit like FTP, but we should return error
            return Err("Transfer cancelled by user".into());
        }

        // Get current file info
        let (current_idx, file_info) = {
            let mut task_lock = safe_lock(&task, "transfer::task");
            let idx = task_lock.current_index;

            if idx >= task_lock.files.len() {
                // All files processed
                break;
            }

            let file_info = task_lock.files[idx].clone();
            task_lock.files[idx].status = FileStatus::InProgress;
            (idx, file_info)
        };

        // Upload this file
        let upload_result = upload_single_sftp_file(
            &sftp,
            &file_info.local_path,
            &file_info.remote_path,
            remote_dir,
            task,
            &mut total_transferred,
        );

        // Update file status
        {
            let mut task_lock = safe_lock(&task, "transfer::task");
            match upload_result {
                Ok(bytes) => {
                    task_lock.files[current_idx].status = FileStatus::Completed;
                    task_lock.files[current_idx].bytes_transferred = bytes;
                }
                Err(e) => {
                    let err_msg = format!("{}", e);
                    task_lock.files[current_idx].status = FileStatus::Failed;
                    task_lock.files[current_idx].error_message = Some(err_msg.clone());
                    
                    // If cancelled, stop processing
                    if err_msg.contains("cancelled by user") {
                        return Err(e);
                    }
                }
            }

            // Move to next file
            task_lock.current_index += 1;
        }
    }

    Ok(())
}

fn upload_single_sftp_file(
    sftp: &ssh2::Sftp,
    local_file: &str,
    remote_file: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
    total_transferred: &mut u64,
) -> Result<u64, Box<dyn std::error::Error>> {
    // Open local file
    let mut local = std::fs::File::open(local_file)?;
    let file_size = local.metadata()?.len();

    // Resolve full remote path
    let full_remote_path = if remote_file.starts_with('/') {
        remote_file.to_string()
    } else {
        format!("{}/{}", remote_dir.trim_end_matches('/'), remote_file)
    };

    // Create remote file
    let mut remote = sftp.create(Path::new(&full_remote_path))?;

    let mut buffer = [0u8; 8192];

    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        match local.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                remote.write_all(&buffer[..n])?;

                // Update global progress
                *total_transferred += n as u64;
                safe_lock(&task, "sftp_batch::update").update_global_progress(*total_transferred);
            }
            Err(e) => return Err(Box::new(e)),
        }
    }

    Ok(file_size)
}
