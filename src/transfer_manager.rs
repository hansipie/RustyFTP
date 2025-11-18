use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, AtomicBool, Ordering}};
use std::time::{SystemTime, Duration, Instant};
use owo_colors::OwoColorize;
use crate::mutex_utils::safe_lock;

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
        *safe_lock(&self.status, "TransferTask::get_status")
    }

    pub fn get_progress(&self) -> ProgressInfo {
        safe_lock(&self.progress, "TransferTask::get_progress").clone()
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
        *safe_lock(&self.status, "BatchTransferTask::get_status")
    }

    pub fn update_global_progress(&self, total_transferred: u64) {
        if let Ok(mut progress) = self.global_progress.lock() {
            progress.bytes_transferred = total_transferred;
        }
    }

    pub fn get_global_progress(&self) -> ProgressInfo {
        safe_lock(&self.global_progress, "BatchTransferTask::get_global_progress").clone()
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

        safe_lock(&self.active_transfers, "TransferManager::active_transfers").insert(id, Arc::clone(&task));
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

        safe_lock(&self.active_transfers, "TransferManager::active_transfers").insert(id, Arc::clone(&task));
        task
    }

    pub fn complete_transfer(&self, id: TransferId) {
        if let Some(task) = safe_lock(&self.active_transfers, "TransferManager::active_transfers").remove(&id) {
            let mut completed = safe_lock(&self.completed_transfers, "TransferManager::completed_transfers");
            completed.push_back(task);

            // Keep only the last max_history transfers
            while completed.len() > self.max_history {
                completed.pop_front();
            }
        }
    }

    pub fn cancel_transfer(&self, id: TransferId) -> bool {
        if let Some(task) = safe_lock(&self.active_transfers, "TransferManager::active_transfers").get(&id) {
            safe_lock(task, "TransferManager::cancel_transfer").cancel();
            true
        } else {
            false
        }
    }

    pub fn get_transfer(&self, id: TransferId) -> Option<Arc<Mutex<TransferTask>>> {
        safe_lock(&self.active_transfers, "TransferManager::active_transfers").get(&id).cloned()
            .or_else(|| {
                safe_lock(&self.completed_transfers, "TransferManager::completed_transfers")
                    .iter()
                    .find(|t| safe_lock(&t, "transfer_task").id == id)
                    .cloned()
            })
    }

    pub fn list_active_transfers(&self) -> Vec<Arc<Mutex<TransferTask>>> {
        safe_lock(&self.active_transfers, "TransferManager::active_transfers").values().cloned().collect()
    }

    pub fn list_all_transfers(&self) -> Vec<Arc<Mutex<TransferTask>>> {
        let mut transfers = self.list_active_transfers();
        transfers.extend(safe_lock(&self.completed_transfers, "TransferManager::completed_transfers").iter().cloned());
        transfers.sort_by_key(|t| safe_lock(&t, "transfer_task").id);
        transfers
    }

    pub fn clear_completed(&self) -> usize {
        let mut completed = safe_lock(&self.completed_transfers, "TransferManager::completed_transfers");
        let count = completed.len();
        completed.clear();
        count
    }

    pub fn active_count(&self) -> usize {
        safe_lock(&self.active_transfers, "TransferManager::active_transfers").len()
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

        safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").insert(id, Arc::clone(&task));
        task
    }

    pub fn complete_batch_transfer(&self, id: TransferId) {
        if let Some(task) = safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").remove(&id) {
            let mut completed = safe_lock(&self.completed_batch_transfers, "TransferManager::completed_batch_transfers");
            completed.push_back(task);

            // Keep only the last max_history transfers
            while completed.len() > self.max_history {
                completed.pop_front();
            }
        }
    }

    pub fn cancel_batch_transfer(&self, id: TransferId) -> bool {
        if let Some(task) = safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").get(&id) {
            safe_lock(task, "TransferManager::cancel_batch_transfer").cancel();
            true
        } else {
            false
        }
    }

    pub fn get_batch_transfer(&self, id: TransferId) -> Option<Arc<Mutex<BatchTransferTask>>> {
        safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").get(&id).cloned()
            .or_else(|| {
                safe_lock(&self.completed_batch_transfers, "TransferManager::completed_batch_transfers")
                    .iter()
                    .find(|t| safe_lock(&t, "transfer_task").id == id)
                    .cloned()
            })
    }

    pub fn list_active_batch_transfers(&self) -> Vec<Arc<Mutex<BatchTransferTask>>> {
        safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").values().cloned().collect()
    }

    pub fn list_all_batch_transfers(&self) -> Vec<Arc<Mutex<BatchTransferTask>>> {
        let mut transfers = self.list_active_batch_transfers();
        transfers.extend(safe_lock(&self.completed_batch_transfers, "TransferManager::completed_batch_transfers").iter().cloned());
        transfers.sort_by_key(|t| safe_lock(&t, "transfer_task").id);
        transfers
    }

    pub fn clear_completed_batches(&self) -> usize {
        let mut completed = safe_lock(&self.completed_batch_transfers, "TransferManager::completed_batch_transfers");
        let count = completed.len();
        completed.clear();
        count
    }

    pub fn active_batch_count(&self) -> usize {
        safe_lock(&self.active_batch_transfers, "TransferManager::active_batch_transfers").len()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_transfer_direction_display() {
        assert_eq!(format!("{}", TransferDirection::Upload), "Upload");
        assert_eq!(format!("{}", TransferDirection::Download), "Download");
    }

    #[test]
    fn test_transfer_status_equality() {
        assert_eq!(TransferStatus::Running, TransferStatus::Running);
        assert_eq!(TransferStatus::Completed, TransferStatus::Completed);
        assert_eq!(TransferStatus::Failed, TransferStatus::Failed);
        assert_eq!(TransferStatus::Cancelled, TransferStatus::Cancelled);

        assert_ne!(TransferStatus::Running, TransferStatus::Completed);
    }

    #[test]
    fn test_progress_info_percent() {
        let progress = ProgressInfo {
            bytes_transferred: 50,
            total_bytes: 100,
            started_at: Instant::now(),
        };

        assert_eq!(progress.percent(), 50);
    }

    #[test]
    fn test_progress_info_percent_zero_total() {
        let progress = ProgressInfo {
            bytes_transferred: 50,
            total_bytes: 0,
            started_at: Instant::now(),
        };

        assert_eq!(progress.percent(), 0);
    }

    #[test]
    fn test_progress_info_speed() {
        let mut progress = ProgressInfo::new(1000);
        progress.bytes_transferred = 500;

        // Wait a bit to have a non-zero elapsed time
        thread::sleep(Duration::from_millis(10));

        let speed = progress.speed();
        assert!(speed > 0.0);
    }

    #[test]
    fn test_progress_info_eta() {
        let mut progress = ProgressInfo::new(1000);
        progress.bytes_transferred = 0;

        // No bytes transferred yet, should return None
        assert!(progress.eta().is_none());

        progress.bytes_transferred = 100;
        thread::sleep(Duration::from_millis(10));

        // Some bytes transferred, should return Some
        let eta = progress.eta();
        assert!(eta.is_some());
    }

    #[test]
    fn test_transfer_task_creation() {
        let task = TransferTask::new(
            1,
            "test.txt".to_string(),
            "/remote/test.txt".to_string(),
            "/local/test.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        assert_eq!(task.id, 1);
        assert_eq!(task.file_name, "test.txt");
        assert_eq!(task.direction, TransferDirection::Download);
        assert_eq!(*task.status.lock().unwrap(), TransferStatus::Running);
        assert!(!task.cancel_flag.load(Ordering::Relaxed));
    }

    #[test]
    fn test_transfer_task_cancel() {
        let task = TransferTask::new(
            1,
            "test.txt".to_string(),
            "/remote/test.txt".to_string(),
            "/local/test.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        assert!(!task.is_cancelled());

        task.cancel_flag.store(true, Ordering::Relaxed);
        assert!(task.is_cancelled());
    }

    #[test]
    fn test_transfer_task_update_progress() {
        let task = Arc::new(Mutex::new(TransferTask::new(
            1,
            "test.txt".to_string(),
            "/remote/test.txt".to_string(),
            "/local/test.txt".to_string(),
            TransferDirection::Download,
            1000,
        )));

        {
            let t = task.lock().unwrap();
            t.update_progress(500);

            let progress = t.get_progress();
            assert_eq!(progress.bytes_transferred, 500);
            assert_eq!(progress.total_bytes, 1000);
        }
    }

    #[test]
    fn test_transfer_manager_creation() {
        let manager = TransferManager::new();
        assert_eq!(manager.active_count(), 0);
        assert_eq!(manager.list_all_transfers().len(), 0);
    }

    #[test]
    fn test_transfer_manager_unique_ids() {
        let manager = TransferManager::new();

        let task1 = manager.create_transfer(
            "file1.txt".to_string(),
            "/remote/file1.txt".to_string(),
            "/local/file1.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let task2 = manager.create_transfer(
            "file2.txt".to_string(),
            "/remote/file2.txt".to_string(),
            "/local/file2.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let task3 = manager.create_transfer(
            "file3.txt".to_string(),
            "/remote/file3.txt".to_string(),
            "/local/file3.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let id1 = task1.lock().unwrap().id;
        let id2 = task2.lock().unwrap().id;
        let id3 = task3.lock().unwrap().id;

        assert_ne!(id1, id2);
        assert_ne!(id2, id3);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_transfer_manager_create_and_get() {
        let manager = TransferManager::new();

        let task = manager.create_transfer(
            "test.txt".to_string(),
            "/remote/test.txt".to_string(),
            "/local/test.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let id = task.lock().unwrap().id;
        let retrieved = manager.get_transfer(id);
        assert!(retrieved.is_some());

        let retrieved_task = retrieved.unwrap();
        let locked = retrieved_task.lock().unwrap();
        assert_eq!(locked.file_name, "test.txt");
    }

    #[test]
    fn test_transfer_manager_active_count() {
        let manager = TransferManager::new();

        let task1 = manager.create_transfer(
            "test1.txt".to_string(),
            "/remote/test1.txt".to_string(),
            "/local/test1.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let _task2 = manager.create_transfer(
            "test2.txt".to_string(),
            "/remote/test2.txt".to_string(),
            "/local/test2.txt".to_string(),
            TransferDirection::Upload,
            2000,
        );

        assert_eq!(manager.active_count(), 2);

        // Mark one as completed
        let id1 = task1.lock().unwrap().id;
        {
            let t1 = task1.lock().unwrap();
            *t1.status.lock().unwrap() = TransferStatus::Completed;
        }
        manager.complete_transfer(id1);

        assert_eq!(manager.active_count(), 1);
    }

    #[test]
    fn test_transfer_manager_cancel() {
        let manager = TransferManager::new();

        let task = manager.create_transfer(
            "test.txt".to_string(),
            "/remote/test.txt".to_string(),
            "/local/test.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let id = task.lock().unwrap().id;
        let result = manager.cancel_transfer(id);
        assert!(result);

        let retrieved = manager.get_transfer(id).unwrap();
        let locked = retrieved.lock().unwrap();
        assert_eq!(*locked.status.lock().unwrap(), TransferStatus::Cancelled);
    }

    #[test]
    fn test_transfer_manager_cancel_nonexistent() {
        let manager = TransferManager::new();
        let result = manager.cancel_transfer(999);
        assert!(!result);
    }

    #[test]
    fn test_transfer_manager_clear_completed() {
        let manager = TransferManager::new();

        let task1 = manager.create_transfer(
            "completed.txt".to_string(),
            "/remote/completed.txt".to_string(),
            "/local/completed.txt".to_string(),
            TransferDirection::Download,
            1000,
        );

        let _task2 = manager.create_transfer(
            "running.txt".to_string(),
            "/remote/running.txt".to_string(),
            "/local/running.txt".to_string(),
            TransferDirection::Download,
            2000,
        );

        // Mark first as completed
        let id1 = task1.lock().unwrap().id;
        {
            let t = task1.lock().unwrap();
            *t.status.lock().unwrap() = TransferStatus::Completed;
        }
        manager.complete_transfer(id1);

        // Should have 1 active and 1 completed
        assert_eq!(manager.active_count(), 1);

        manager.clear_completed();

        // Only running transfer should remain active
        assert_eq!(manager.active_count(), 1);
        let transfers = manager.list_all_transfers();
        assert_eq!(transfers.len(), 1);

        let locked = transfers[0].lock().unwrap();
        assert_eq!(locked.file_name, "running.txt");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(100), "100 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1048576), "1.00 MB");
        assert_eq!(format_bytes(1073741824), "1.00 GB");
    }

    #[test]
    fn test_format_speed() {
        let speed = format_speed(1024.0);
        assert!(speed.contains("KB/s"));

        let speed = format_speed(1048576.0);
        assert!(speed.contains("MB/s"));
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(Duration::from_secs(30)), "30s");
        assert_eq!(format_duration(Duration::from_secs(90)), "1m 30s");
        assert_eq!(format_duration(Duration::from_secs(3665)), "1h 1m 5s");
    }

    #[test]
    fn test_file_status_equality() {
        assert_eq!(FileStatus::Pending, FileStatus::Pending);
        assert_eq!(FileStatus::InProgress, FileStatus::InProgress);
        assert_eq!(FileStatus::Completed, FileStatus::Completed);
        assert_eq!(FileStatus::Failed, FileStatus::Failed);

        assert_ne!(FileStatus::Pending, FileStatus::Completed);
    }
}
