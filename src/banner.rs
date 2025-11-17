use owo_colors::OwoColorize;
use crossterm::terminal;

/// Display the RustyFTP banner with version and protocol information
pub fn print_banner(protocol: &str, version: &str) {
    let banner_art = r#" ▐▛███▜▌   RustyFTP"#;
    let banner_line2 = r#"▝▜█████▛▘"#;
    let banner_line3 = r#"  ▘▘ ▝▝"#;

    // Print banner with protocol and version info
    println!("{} {}",
        banner_art.cyan().bold(),
        format!("v{}", version).dimmed()
    );
    println!("{}  {} · Rust",
        banner_line2.cyan().bold(),
        protocol.yellow()
    );
    println!("{}    {}",
        banner_line3.cyan().bold(),
        std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "~".to_string())
            .dimmed()
    );
    println!();
}

/// Format and return the status line with connection info on left and local path on right
/// Format: "  protocol://host/remote/path                                local: /path/to/local"
pub fn format_status_line(protocol: &str, host: &str, local_path: &str, remote_path: &str) -> String {
    // Get terminal width, default to 120 if unable to determine
    let term_width = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(120);

    // Format left side (connection info with indent)
    let left_text = format!("  {}://{}:{}", protocol.to_lowercase(), host, remote_path);

    // Format right side (local path)
    let right_text = local_path.to_string();

    // Calculate available width for each side
    let total_content_width = term_width.saturating_sub(2); // Leave 2 chars margin
    let max_left_len = left_text.len().min(total_content_width / 2);
    let max_right_len = total_content_width.saturating_sub(max_left_len);

    // Truncate if necessary
    let truncated_left = if left_text.len() > max_left_len {
        format!("  {}...", &left_text[2..].chars().take(max_left_len.saturating_sub(5)).collect::<String>())
    } else {
        left_text.clone()
    };

    let truncated_right = if right_text.len() > max_right_len {
        let skip = right_text.len().saturating_sub(max_right_len.saturating_sub(3));
        format!("...{}", &right_text[skip..])
    } else {
        right_text.clone()
    };

    // Calculate padding between left and right
    let content_len = truncated_left.len() + truncated_right.len();
    let padding = if content_len < term_width {
        term_width.saturating_sub(content_len)
    } else {
        1
    };

    format!("{}{}{}",
        truncated_left,
        " ".repeat(padding),
        truncated_right
    )
}

/// Print a horizontal separator line
pub fn print_separator() {
    let term_width = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(120);

    println!("{}", "─".repeat(term_width).dimmed());
}
