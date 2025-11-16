use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, AtomicBool, Ordering}};
use std::time::{SystemTime, Duration, Instant};
use owo_colors::OwoColorize;

/// Unique identifier for a transfer
pub type TransferId = usize;

/// Direction of transfer
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransferDirection {
    Upload,
    Download,
}

impl std::fmt::Display for TransferDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransferDirection::Upload => write!(f, "Upload"),
            TransferDirection::Download => write!(f, "Download"),
        }
    }
}

/// Status of a transfer
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransferStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// Status of an individual file within a batch transfer
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
}

impl std::fmt::Display for TransferStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransferStatus::Running => write!(f, "{}", "Running".cyan()),
            TransferStatus::Completed => write!(f, "{}", "Completed".green()),
            TransferStatus::Failed => write!(f, "{}", "Failed".red()),
            TransferStatus::Cancelled => write!(f, "{}", "Cancelled".yellow()),
        }
    }
}

impl std::fmt::Display for FileStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileStatus::Pending => write!(f, "{}", "Pending".dimmed()),
            FileStatus::InProgress => write!(f, "{}", "In Progress".cyan()),
            FileStatus::Completed => write!(f, "{}", "Completed".green()),
            FileStatus::Failed => write!(f, "{}", "Failed".red()),
        }
    }
}

/// Progress information for a transfer
#[derive(Debug, Clone)]
pub struct ProgressInfo {
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub started_at: Instant,
}

impl ProgressInfo {
    pub fn new(total_bytes: u64) -> Self {
        Self {
            bytes_transferred: 0,
            total_bytes,
            started_at: Instant::now(),
        }
    }

    pub fn percent(&self) -> u8 {
        if self.total_bytes == 0 {
            0
        } else {
            ((self.bytes_transferred as f64 / self.total_bytes as f64) * 100.0) as u8
        }
    }

    pub fn speed(&self) -> f64 {
        let elapsed = self.started_at.elapsed().as_secs_f64();
        if elapsed > 0.0 {
            self.bytes_transferred as f64 / elapsed
        } else {
            0.0
        }
    }

    pub fn eta(&self) -> Option<Duration> {
        if self.bytes_transferred == 0 {
            return None;
        }

        let speed = self.speed();
        if speed <= 0.0 {
            return None;
        }

        let remaining_bytes = self.total_bytes.saturating_sub(self.bytes_transferred);
        let seconds = (remaining_bytes as f64 / speed) as u64;
        Some(Duration::from_secs(seconds))
    }
}

/// Information about a transfer task
pub struct TransferTask {
    pub id: TransferId,
    pub file_name: String,
    pub remote_path: String,
    pub local_path: String,
    pub direction: TransferDirection,
    pub status: Arc<Mutex<TransferStatus>>,
    pub progress: Arc<Mutex<ProgressInfo>>,
    pub cancel_flag: Arc<AtomicBool>,
    pub started_at: SystemTime,
    pub completed_at: Option<SystemTime>,
    pub error_message: Option<String>,
    pub resume_from: u64,
}

impl TransferTask {
    pub fn new(
        id: TransferId,
        file_name: String,
        remote_path: String,
        local_path: String,
        direction: TransferDirection,
        total_bytes: u64,
    ) -> Self {
        Self {
            id,
            file_name,
            remote_path,
            local_path,
            direction,
            status: Arc::new(Mutex::new(TransferStatus::Running)),
            progress: Arc::new(Mutex::new(ProgressInfo::new(total_bytes))),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            started_at: SystemTime::now(),
            completed_at: None,
            error_message: None,
            resume_from: 0,
        }
    }

    pub fn with_resume(
        id: TransferId,
        file_name: String,
        remote_path: String,
        local_path: String,
        direction: TransferDirection,
        total_bytes: u64,
        resume_from: u64,
    ) -> Self {
        let mut task = Self::new(id, file_name, remote_path, local_path, direction, total_bytes);
        task.resume_from = resume_from;
        // Initialize progress with resume offset
        if let Ok(mut progress) = task.progress.lock() {
            progress.bytes_transferred = resume_from;
        }
        task
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Cancelled;
        }
    }

    pub fn mark_completed(&mut self) {
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Completed;
        }
        self.completed_at = Some(SystemTime::now());
    }

    pub fn mark_failed(&mut self, error: String) {
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Failed;
        }
        self.completed_at = Some(SystemTime::now());
        self.error_message = Some(error);
    }

    pub fn get_status(&self) -> TransferStatus {
        *self.status.lock().unwrap()
    }

    pub fn get_progress(&self) -> ProgressInfo {
        self.progress.lock().unwrap().clone()
    }

    pub fn update_progress(&self, bytes_transferred: u64) {
        if let Ok(mut progress) = self.progress.lock() {
            progress.bytes_transferred = bytes_transferred;
        }
    }

    pub fn duration(&self) -> Duration {
        if let Some(completed) = self.completed_at {
            completed.duration_since(self.started_at).unwrap_or_default()
        } else {
            SystemTime::now().duration_since(self.started_at).unwrap_or_default()
        }
    }
}

/// Information about a single file within a batch transfer
#[derive(Debug, Clone)]
pub struct BatchFileInfo {
    pub filename: String,
    pub remote_path: String,
    pub local_path: String,
    pub status: FileStatus,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub error_message: Option<String>,
}

impl BatchFileInfo {
    pub fn new(filename: String, remote_path: String, local_path: String, total_bytes: u64) -> Self {
        Self {
            filename,
            remote_path,
            local_path,
            status: FileStatus::Pending,
            bytes_transferred: 0,
            total_bytes,
            error_message: None,
        }
    }

    pub fn percent(&self) -> u8 {
        if self.total_bytes == 0 {
            0
        } else {
            ((self.bytes_transferred as f64 / self.total_bytes as f64) * 100.0) as u8
        }
    }
}

/// Information about a batch transfer task
pub struct BatchTransferTask {
    pub id: TransferId,
    pub pattern: String,
    pub direction: TransferDirection,
    pub files: Vec<BatchFileInfo>,
    pub current_index: usize,
    pub status: Arc<Mutex<TransferStatus>>,
    pub cancel_flag: Arc<AtomicBool>,
    pub started_at: SystemTime,
    pub completed_at: Option<SystemTime>,
    pub global_progress: Arc<Mutex<ProgressInfo>>,
}

impl BatchTransferTask {
    pub fn new(
        id: TransferId,
        pattern: String,
        direction: TransferDirection,
        files: Vec<BatchFileInfo>,
    ) -> Self {
        // Calculate total bytes for all files
        let total_bytes: u64 = files.iter().map(|f| f.total_bytes).sum();

        Self {
            id,
            pattern,
            direction,
            files,
            current_index: 0,
            status: Arc::new(Mutex::new(TransferStatus::Running)),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            started_at: SystemTime::now(),
            completed_at: None,
            global_progress: Arc::new(Mutex::new(ProgressInfo::new(total_bytes))),
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Cancelled;
        }
    }

    pub fn mark_completed(&mut self) {
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Completed;
        }
        self.completed_at = Some(SystemTime::now());
    }

    pub fn mark_failed(&mut self) {
        if let Ok(mut status) = self.status.lock() {
            *status = TransferStatus::Failed;
        }
        self.completed_at = Some(SystemTime::now());
    }

    pub fn get_status(&self) -> TransferStatus {
        *self.status.lock().unwrap()
    }

    pub fn update_global_progress(&self, total_transferred: u64) {
        if let Ok(mut progress) = self.global_progress.lock() {
            progress.bytes_transferred = total_transferred;
        }
    }

    pub fn get_global_progress(&self) -> ProgressInfo {
        self.global_progress.lock().unwrap().clone()
    }

    pub fn completed_count(&self) -> usize {
        self.files.iter().filter(|f| f.status == FileStatus::Completed).count()
    }

    pub fn failed_count(&self) -> usize {
        self.files.iter().filter(|f| f.status == FileStatus::Failed).count()
    }

    pub fn duration(&self) -> Duration {
        if let Some(completed) = self.completed_at {
            completed.duration_since(self.started_at).unwrap_or_default()
        } else {
            SystemTime::now().duration_since(self.started_at).unwrap_or_default()
        }
    }
}

/// Manager for background transfers
pub struct TransferManager {
    active_transfers: Arc<Mutex<HashMap<TransferId, Arc<Mutex<TransferTask>>>>>,
    completed_transfers: Arc<Mutex<VecDeque<Arc<Mutex<TransferTask>>>>>,
    active_batch_transfers: Arc<Mutex<HashMap<TransferId, Arc<Mutex<BatchTransferTask>>>>>,
    completed_batch_transfers: Arc<Mutex<VecDeque<Arc<Mutex<BatchTransferTask>>>>>,
    next_id: Arc<AtomicUsize>,
    max_history: usize,
}

impl TransferManager {
    pub fn new() -> Self {
        Self {
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            completed_transfers: Arc::new(Mutex::new(VecDeque::new())),
            active_batch_transfers: Arc::new(Mutex::new(HashMap::new())),
            completed_batch_transfers: Arc::new(Mutex::new(VecDeque::new())),
            next_id: Arc::new(AtomicUsize::new(1)),
            max_history: 50,
        }
    }

    pub fn create_transfer(
        &self,
        file_name: String,
        remote_path: String,
        local_path: String,
        direction: TransferDirection,
        total_bytes: u64,
    ) -> Arc<Mutex<TransferTask>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let task = Arc::new(Mutex::new(TransferTask::new(
            id,
            file_name,
            remote_path,
            local_path,
            direction,
            total_bytes,
        )));

        self.active_transfers.lock().unwrap().insert(id, Arc::clone(&task));
        task
    }

    pub fn create_transfer_with_resume(
        &self,
        file_name: String,
        remote_path: String,
        local_path: String,
        direction: TransferDirection,
        total_bytes: u64,
        resume_from: u64,
    ) -> Arc<Mutex<TransferTask>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let task = Arc::new(Mutex::new(TransferTask::with_resume(
            id,
            file_name,
            remote_path,
            local_path,
            direction,
            total_bytes,
            resume_from,
        )));

        self.active_transfers.lock().unwrap().insert(id, Arc::clone(&task));
        task
    }

    pub fn complete_transfer(&self, id: TransferId) {
        if let Some(task) = self.active_transfers.lock().unwrap().remove(&id) {
            let mut completed = self.completed_transfers.lock().unwrap();
            completed.push_back(task);

            // Keep only the last max_history transfers
            while completed.len() > self.max_history {
                completed.pop_front();
            }
        }
    }

    pub fn cancel_transfer(&self, id: TransferId) -> bool {
        if let Some(task) = self.active_transfers.lock().unwrap().get(&id) {
            task.lock().unwrap().cancel();
            true
        } else {
            false
        }
    }

    pub fn get_transfer(&self, id: TransferId) -> Option<Arc<Mutex<TransferTask>>> {
        self.active_transfers.lock().unwrap().get(&id).cloned()
            .or_else(|| {
                self.completed_transfers.lock().unwrap()
                    .iter()
                    .find(|t| t.lock().unwrap().id == id)
                    .cloned()
            })
    }

    pub fn list_active_transfers(&self) -> Vec<Arc<Mutex<TransferTask>>> {
        self.active_transfers.lock().unwrap().values().cloned().collect()
    }

    pub fn list_all_transfers(&self) -> Vec<Arc<Mutex<TransferTask>>> {
        let mut transfers = self.list_active_transfers();
        transfers.extend(self.completed_transfers.lock().unwrap().iter().cloned());
        transfers.sort_by_key(|t| t.lock().unwrap().id);
        transfers
    }

    pub fn clear_completed(&self) -> usize {
        let mut completed = self.completed_transfers.lock().unwrap();
        let count = completed.len();
        completed.clear();
        count
    }

    pub fn active_count(&self) -> usize {
        self.active_transfers.lock().unwrap().len()
    }

    // Batch transfer methods

    pub fn create_batch_transfer(
        &self,
        pattern: String,
        direction: TransferDirection,
        files: Vec<BatchFileInfo>,
    ) -> Arc<Mutex<BatchTransferTask>> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let task = Arc::new(Mutex::new(BatchTransferTask::new(
            id,
            pattern,
            direction,
            files,
        )));

        self.active_batch_transfers.lock().unwrap().insert(id, Arc::clone(&task));
        task
    }

    pub fn complete_batch_transfer(&self, id: TransferId) {
        if let Some(task) = self.active_batch_transfers.lock().unwrap().remove(&id) {
            let mut completed = self.completed_batch_transfers.lock().unwrap();
            completed.push_back(task);

            // Keep only the last max_history transfers
            while completed.len() > self.max_history {
                completed.pop_front();
            }
        }
    }

    pub fn cancel_batch_transfer(&self, id: TransferId) -> bool {
        if let Some(task) = self.active_batch_transfers.lock().unwrap().get(&id) {
            task.lock().unwrap().cancel();
            true
        } else {
            false
        }
    }

    pub fn get_batch_transfer(&self, id: TransferId) -> Option<Arc<Mutex<BatchTransferTask>>> {
        self.active_batch_transfers.lock().unwrap().get(&id).cloned()
            .or_else(|| {
                self.completed_batch_transfers.lock().unwrap()
                    .iter()
                    .find(|t| t.lock().unwrap().id == id)
                    .cloned()
            })
    }

    pub fn list_active_batch_transfers(&self) -> Vec<Arc<Mutex<BatchTransferTask>>> {
        self.active_batch_transfers.lock().unwrap().values().cloned().collect()
    }

    pub fn list_all_batch_transfers(&self) -> Vec<Arc<Mutex<BatchTransferTask>>> {
        let mut transfers = self.list_active_batch_transfers();
        transfers.extend(self.completed_batch_transfers.lock().unwrap().iter().cloned());
        transfers.sort_by_key(|t| t.lock().unwrap().id);
        transfers
    }

    pub fn clear_completed_batches(&self) -> usize {
        let mut completed = self.completed_batch_transfers.lock().unwrap();
        let count = completed.len();
        completed.clear();
        count
    }

    pub fn active_batch_count(&self) -> usize {
        self.active_batch_transfers.lock().unwrap().len()
    }
}

impl Default for TransferManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Format bytes as human-readable string
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.2} {}", size, UNITS[unit_index])
    }
}

/// Format speed as human-readable string
pub fn format_speed(bytes_per_sec: f64) -> String {
    format!("{}/s", format_bytes(bytes_per_sec as u64))
}

/// Format duration as human-readable string
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m {}s", secs / 3600, (secs % 3600) / 60, secs % 60)
    }
}
