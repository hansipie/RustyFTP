use std::sync::{Arc, Mutex};
use std::thread;
use std::io::{Read, Write};
use suppaftp::{FtpStream, FtpError};
use owo_colors::OwoColorize;

use crate::transfer_manager::{TransferManager, TransferTask};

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
            let mut task_lock = task.lock().unwrap();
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
    let resume_offset = task.lock().unwrap().resume_from;
    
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
        if let Ok(mut progress) = task.lock().unwrap().progress.lock() {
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
            if task_clone.lock().unwrap().is_cancelled() {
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
                    task_clone.lock().unwrap().update_progress(total_bytes);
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
            let mut task_lock = task.lock().unwrap();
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
    let resume_offset = task.lock().unwrap().resume_from;
    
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
    if let Ok(mut progress) = task.lock().unwrap().progress.lock() {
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
            if self.task.lock().unwrap().is_cancelled() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "Transfer cancelled by user"
                ));
            }

            let n = self.inner.read(buf)?;
            self.total_bytes += n as u64;

            // Update progress (internal only)
            self.task.lock().unwrap().update_progress(self.total_bytes);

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
