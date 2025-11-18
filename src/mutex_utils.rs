//! Utilities for safe mutex handling
//!
//! This module provides helper functions to handle poisoned mutexes gracefully
//! instead of panicking with unwrap().

use std::sync::{Mutex, MutexGuard};

/// Lock a mutex and recover from poison errors
///
/// If the mutex is poisoned (because a thread panicked while holding the lock),
/// this function will log a warning and recover the data instead of panicking.
///
/// # Arguments
/// * `mutex` - The mutex to lock
/// * `context` - A description of where this lock is being acquired (for logging)
///
/// # Returns
/// A `MutexGuard` containing the locked data
///
/// # Examples
/// ```no_run
/// use std::sync::{Arc, Mutex};
///
/// let data = Arc::new(Mutex::new(vec![1, 2, 3]));
/// let guard = safe_lock(&data, "my_function");
/// ```
pub fn safe_lock<'a, T>(mutex: &'a Mutex<T>, context: &str) -> MutexGuard<'a, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            eprintln!("⚠️  Warning: Mutex poisoned at '{}', recovering data", context);
            poisoned.into_inner()
        }
    }
}

/// Helper macro to safely lock a mutex with automatic context
///
/// This macro locks a mutex and provides the call site as context for error messages.
///
/// # Examples
/// ```no_run
/// use std::sync::Mutex;
///
/// let data = Mutex::new(42);
/// let guard = lock_safe!(data);
/// ```
#[macro_export]
macro_rules! lock_safe {
    ($mutex:expr) => {
        $crate::mutex_utils::safe_lock(&$mutex, concat!(file!(), ":", line!()))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn test_safe_lock_normal() {
        let mutex = Mutex::new(42);
        let guard = safe_lock(&mutex, "test");
        assert_eq!(*guard, 42);
    }

    #[test]
    fn test_safe_lock_recovers_from_poison() {
        let mutex = Arc::new(Mutex::new(42));
        let mutex_clone = Arc::clone(&mutex);

        // Poison the mutex by panicking while holding the lock
        let handle = thread::spawn(move || {
            let _guard = mutex_clone.lock().unwrap();
            panic!("Intentional panic to poison mutex");
        });

        // Wait for thread to panic
        let _ = handle.join();

        // Mutex should be poisoned, but safe_lock should recover
        let guard = safe_lock(&mutex, "test_recovery");
        assert_eq!(*guard, 42);
    }
}
