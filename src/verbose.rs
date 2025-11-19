//! Verbose logging module for protocol debugging
//!
//! This module provides utilities for verbose logging of FTP/SFTP protocol operations.

use std::sync::atomic::{AtomicBool, Ordering};

/// Global verbose mode flag
static VERBOSE: AtomicBool = AtomicBool::new(false);

/// Enable verbose mode
pub fn enable() {
    VERBOSE.store(true, Ordering::Relaxed);
}

/// Disable verbose mode
#[allow(dead_code)]
pub fn disable() {
    VERBOSE.store(false, Ordering::Relaxed);
}

/// Check if verbose mode is enabled
pub fn is_enabled() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

/// Print a verbose message if verbose mode is enabled
#[macro_export]
macro_rules! verbose {
    ($($arg:tt)*) => {
        if $crate::verbose::is_enabled() {
            eprintln!("{} {}", "[VERBOSE]".dimmed(), format!($($arg)*).dimmed());
        }
    };
}

/// Print a verbose command (sent to server)
#[macro_export]
macro_rules! verbose_cmd {
    ($($arg:tt)*) => {
        if $crate::verbose::is_enabled() {
            eprintln!("{} {} {}", "[VERBOSE]".dimmed(), ">>>".cyan(), format!($($arg)*).cyan());
        }
    };
}

/// Print a verbose response (received from server)
#[macro_export]
macro_rules! verbose_resp {
    ($($arg:tt)*) => {
        if $crate::verbose::is_enabled() {
            eprintln!("{} {} {}", "[VERBOSE]".dimmed(), "<<<".yellow(), format!($($arg)*).yellow());
        }
    };
}

/// Print a verbose info message
#[macro_export]
macro_rules! verbose_info {
    ($($arg:tt)*) => {
        if $crate::verbose::is_enabled() {
            eprintln!("{} {} {}", "[VERBOSE]".dimmed(), "[INFO]".blue(), format!($($arg)*).blue());
        }
    };
}

/// Print a verbose error message
#[macro_export]
macro_rules! verbose_err {
    ($($arg:tt)*) => {
        if $crate::verbose::is_enabled() {
            eprintln!("{} {} {}", "[VERBOSE]".dimmed(), "[ERROR]".red(), format!($($arg)*).red());
        }
    };
}
