use std::sync::{Arc, Mutex};
use crate::mutex_utils::safe_lock;
use std::thread;
use std::io::{Read, Write};
use suppaftp::{FtpStream, FtpError};
use owo_colors::OwoColorize;

use crate::transfer_manager::{TransferManager, TransferTask, BatchTransferTask, FileStatus};

/// Background FTP download function
pub fn background_ftp_download(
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
        let result = perform_ftp_download(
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

fn perform_ftp_download(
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
    
    // Connect to FTP server
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;
    ftp.login(user, password)?;

    // Set binary mode for all transfers (required for resume and binary files)
    ftp.transfer_type(suppaftp::types::FileType::Binary)?;

    // Change to the remote directory
    ftp.cwd(remote_dir)?;

    // Get file size
    let file_size = ftp.size(remote_file).ok();

    // Update total bytes in progress
    if let Some(size) = file_size {
        if let Ok(mut progress) = safe_lock(&task, "transfer::task").progress.lock() {
            progress.total_bytes = size as u64;
        }
    }

    // Open/create local file for writing
    let mut file = if resume_offset > 0 {
        // Resume mode: open in append mode
        std::fs::OpenOptions::new()
            .write(true)
            .append(true)
            .open(local_file)
            .map_err(|e| FtpError::ConnectionError(e))?
    } else {
        // New transfer: create file
        std::fs::File::create(local_file)
            .map_err(|e| FtpError::ConnectionError(e))?
    };

    // Set REST position if resuming
    if resume_offset > 0 {
        ftp.resume_transfer(resume_offset as usize)?;
    }

    // Perform download (no progress bar for background transfers)
    let task_clone = Arc::clone(task);
    let result = ftp.retr(remote_file, |stream| {
        let mut buffer = [0u8; 8192];
        let mut total_bytes = resume_offset;

        loop {
            // Check for cancellation (no ESC check for background transfers)
            if safe_lock(&task_clone, "transfer::task_clone").is_cancelled() {
                return Err(FtpError::ConnectionError(
                    std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer cancelled by user")
                ));
            }

            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    file.write_all(&buffer[..n])
                        .map_err(FtpError::ConnectionError)?;
                    total_bytes += n as u64;

                    // Update progress (internal only)
                    safe_lock(&task_clone, "transfer::task_clone").update_progress(total_bytes);
                }
                Err(e) => return Err(FtpError::ConnectionError(e)),
            }
        }

        Ok(())
    });

    result.map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
}

/// Background FTP upload function
pub fn background_ftp_upload(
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
        let result = perform_ftp_upload(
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

fn perform_ftp_upload(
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
    
    // Connect to FTP server
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;
    ftp.login(user, password)?;

    // Set binary mode for all transfers (required for resume and binary files)
    ftp.transfer_type(suppaftp::types::FileType::Binary)?;

    // Change to the remote directory
    ftp.cwd(remote_dir)?;

    // Open local file
    let mut file = std::fs::File::open(local_file)?;
    let file_size = file.metadata()?.len();

    // Update total bytes in progress
    if let Ok(mut progress) = safe_lock(&task, "transfer::task").progress.lock() {
        progress.total_bytes = file_size;
    }

    // Seek to resume position if needed
    if resume_offset > 0 {
        use std::io::Seek;
        file.seek(std::io::SeekFrom::Start(resume_offset))?;
        ftp.resume_transfer(resume_offset as usize)?;
    }

    // Create a wrapper that updates progress and checks for cancellation (no progress bar for background)
    struct ProgressReader<R> {
        inner: R,
        task: Arc<Mutex<TransferTask>>,
        total_bytes: u64,
    }

    impl<R: Read> Read for ProgressReader<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            // Check for cancellation (no ESC check for background transfers)
            if safe_lock(&self.task, "ProgressReader::read").is_cancelled() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Transfer cancelled by user"
                ));
            }

            let n = self.inner.read(buf)?;
            self.total_bytes += n as u64;

            // Update progress (internal only)
            safe_lock(&self.task, "ProgressReader::read").update_progress(self.total_bytes);

            Ok(n)
        }
    }

    let mut reader = ProgressReader {
        inner: file,
        task: Arc::clone(task),
        total_bytes: resume_offset,
    };

    let result = ftp.put_file(remote_file, &mut reader);

    match result {
        Ok(_) => Ok(()),
        Err(e) => {
            Err(Box::new(e) as Box<dyn std::error::Error>)
        }
    }
}

/// Background FTP batch download function
pub fn background_ftp_batch_download(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_dir: String,
    task: Arc<Mutex<BatchTransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_ftp_batch_download(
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

fn perform_ftp_batch_download(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Connect to FTP server
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;
    ftp.login(user, password)?;

    // Set binary mode for all transfers
    ftp.transfer_type(suppaftp::types::FileType::Binary)?;

    // Change to the remote directory
    ftp.cwd(remote_dir)?;

    let mut total_transferred = 0u64;

    // Process files from current_index onwards
    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            // Properly close FTP connection before exiting
            let _ = ftp.quit();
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
        let download_result = download_single_file(
            &mut ftp,
            &file_info.remote_path,
            &file_info.local_path,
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
                    
                    // If cancelled, stop processing and close connection properly
                    if err_msg.contains("cancelled by user") {
                        let _ = ftp.quit();
                        return Err(e);
                    }
                }
            }

            // Move to next file
            task_lock.current_index += 1;
        }
    }

    // Close FTP connection properly
    let _ = ftp.quit();
    Ok(())
}

fn download_single_file(
    ftp: &mut FtpStream,
    remote_file: &str,
    local_file: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
    total_transferred: &mut u64,
) -> Result<u64, Box<dyn std::error::Error>> {
    // Open/create local file for writing
    let mut file = std::fs::File::create(local_file)
        .map_err(|e| FtpError::ConnectionError(e))?;

    let mut file_bytes = 0u64;

    // Perform download
    let task_clone = Arc::clone(task);
    let result = ftp.retr(remote_file, |stream| {
        let mut buffer = [0u8; 8192];

        loop {
            // Check for cancellation
            if safe_lock(&task_clone, "transfer::task_clone").is_cancelled() {
                return Err(FtpError::ConnectionError(
                    std::io::Error::new(std::io::ErrorKind::Interrupted, "Transfer cancelled by user")
                ));
            }

            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    file.write_all(&buffer[..n])
                        .map_err(FtpError::ConnectionError)?;
                    file_bytes += n as u64;

                    // Update global progress
                    *total_transferred += n as u64;
                    safe_lock(&task_clone, "batch_upload::update").update_global_progress(*total_transferred);
                }
                Err(e) => return Err(FtpError::ConnectionError(e)),
            }
        }

        Ok(())
    });

    result.map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
    Ok(file_bytes)
}

/// Background FTP batch upload function
pub fn background_ftp_batch_upload(
    host: String,
    port: u16,
    user: String,
    password: String,
    remote_dir: String,
    task: Arc<Mutex<BatchTransferTask>>,
    manager: Arc<TransferManager>,
) {
    thread::spawn(move || {
        let result = perform_ftp_batch_upload(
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

fn perform_ftp_batch_upload(
    host: &str,
    port: u16,
    user: &str,
    password: &str,
    remote_dir: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Connect to FTP server
    let mut ftp = FtpStream::connect(format!("{}:{}", host, port))?;
    ftp.login(user, password)?;

    // Set binary mode for all transfers
    ftp.transfer_type(suppaftp::types::FileType::Binary)?;

    // Change to the remote directory
    ftp.cwd(remote_dir)?;

    let mut total_transferred = 0u64;

    // Process files from current_index onwards
    loop {
        // Check for cancellation
        if safe_lock(&task, "transfer::task").is_cancelled() {
            // Properly close FTP connection before exiting
            let _ = ftp.quit();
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
        let upload_result = upload_single_file(
            &mut ftp,
            &file_info.local_path,
            &file_info.remote_path,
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
                    
                    // If cancelled, stop processing and close connection properly
                    if err_msg.contains("cancelled by user") {
                        let _ = ftp.quit();
                        return Err(e);
                    }
                }
            }

            // Move to next file
            task_lock.current_index += 1;
        }
    }

    // Close FTP connection properly
    let _ = ftp.quit();
    Ok(())
}

fn upload_single_file(
    ftp: &mut FtpStream,
    local_file: &str,
    remote_file: &str,
    task: &Arc<Mutex<BatchTransferTask>>,
    total_transferred: &mut u64,
) -> Result<u64, Box<dyn std::error::Error>> {
    // Open local file
    let file = std::fs::File::open(local_file)?;
    let file_size = file.metadata()?.len();

    // Create a wrapper that updates progress and checks for cancellation
    struct ProgressReader<R> {
        inner: R,
        task: Arc<Mutex<BatchTransferTask>>,
        total_transferred: Arc<Mutex<u64>>,
    }

    impl<R: Read> Read for ProgressReader<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            // Check for cancellation
            if safe_lock(&self.task, "Batch ProgressReader::read").is_cancelled() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Transfer cancelled by user"
                ));
            }

            let n = self.inner.read(buf)?;

            // Update total transferred
            let mut total = safe_lock(&self.total_transferred, "Batch ProgressReader::read");
            *total += n as u64;

            // Update global progress
            safe_lock(&self.task, "Batch ProgressReader::read").update_global_progress(*total);

            Ok(n)
        }
    }

    let total_arc = Arc::new(Mutex::new(*total_transferred));
    let mut reader = ProgressReader {
        inner: file,
        task: Arc::clone(task),
        total_transferred: Arc::clone(&total_arc),
    };

    let result = ftp.put_file(remote_file, &mut reader);

    // Update the outer total_transferred
    *total_transferred = *safe_lock(&total_arc, "batch_upload_file::sync_total");

    match result {
        Ok(_) => Ok(file_size),
        Err(e) => Err(Box::new(e) as Box<dyn std::error::Error>),
    }
}
