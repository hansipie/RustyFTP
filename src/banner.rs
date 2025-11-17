use owo_colors::OwoColorize;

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
