//! Helper macros for command parsing and validation

/// Validate command arguments length
#[macro_export]
macro_rules! validate_args {
    ($parts:expr, $min:expr, $usage:expr) => {
        if $parts.len() < $min {
            eprintln!("{}", $usage.red());
            continue;
        }
    };
    ($parts:expr, $min:expr, $usage:expr, $help:expr) => {
        if $parts.len() < $min {
            eprintln!("{}", $usage.red());
            eprintln!("{}", $help);
            continue;
        }
    };
}

/// Check if last argument is & for background transfer
#[macro_export]
macro_rules! check_background {
    ($parts:expr) => {{
        let background = $parts.last().map(|s| s.as_str() == "&").unwrap_or(false);
        let arg_count = if background { $parts.len() - 1 } else { $parts.len() };
        (background, arg_count)
    }};
}
