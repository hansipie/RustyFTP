use owo_colors::OwoColorize;
use chrono::{DateTime, Utc, NaiveDateTime, Datelike};

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: Option<String>,
    pub modified: Option<DateTime<Utc>>,
    pub owner: Option<String>,
    pub group: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum SortBy {
    Name,
    Size,
    Date,
}

impl FileEntry {
    /// Parse FTP LIST output line (Unix format)
    /// Format: drwxr-xr-x   2 user group  4096 Jan 1 12:00 filename
    pub fn parse_ftp_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.split_whitespace().collect();

        if parts.is_empty() {
            return None;
        }

        // Check if first field looks like permissions (starts with - or d or l)
        if !parts[0].starts_with('-') && !parts[0].starts_with('d') && !parts[0].starts_with('l') {
            return None;
        }

        let is_dir = parts[0].starts_with('d');
        let permissions = Some(parts[0].to_string());

        // Try to parse standard Unix format
        if parts.len() >= 9 {
            let size = parts[4].parse::<u64>().unwrap_or(0);
            let owner = Some(parts[2].to_string());
            let group = Some(parts[3].to_string());

            // Try to parse date (format varies: "Jan 1 12:00" or "Jan 1 2024")
            let date_str = format!("{} {} {}", parts[5], parts[6], parts[7]);
            let modified = parse_ftp_date(&date_str);

            // Filename is everything from field 8 onwards
            let name = parts[8..].join(" ");

            Some(FileEntry {
                name,
                is_dir,
                size,
                permissions,
                modified,
                owner,
                group,
            })
        } else if parts.len() >= 4 {
            // Fallback for simpler formats
            let name = parts.last()?.to_string();
            Some(FileEntry {
                name,
                is_dir,
                size: 0,
                permissions,
                modified: None,
                owner: None,
                group: None,
            })
        } else {
            None
        }
    }

    /// Get icon for file type
    pub fn icon(&self) -> &str {
        if self.is_dir {
            "📁"
        } else {
            "📄"
        }
    }
}

/// Parse FTP date string (various formats)
fn parse_ftp_date(date_str: &str) -> Option<DateTime<Utc>> {
    // Try different date formats
    // Format 1: "Jan 1 12:00" (current year assumed)
    // Format 2: "Jan 1 2024"

    let parts: Vec<&str> = date_str.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }

    let month = match parts[0] {
        "Jan" => 1, "Feb" => 2, "Mar" => 3, "Apr" => 4,
        "May" => 5, "Jun" => 6, "Jul" => 7, "Aug" => 8,
        "Sep" => 9, "Oct" => 10, "Nov" => 11, "Dec" => 12,
        _ => return None,
    };

    let day = parts[1].parse::<u32>().ok()?;

    // Check if third part is a time (contains :) or a year
    if parts[2].contains(':') {
        // Current year, time specified
        let time_parts: Vec<&str> = parts[2].split(':').collect();
        if time_parts.len() != 2 {
            return None;
        }
        let hour = time_parts[0].parse::<u32>().ok()?;
        let minute = time_parts[1].parse::<u32>().ok()?;

        let year = Utc::now().year();
        let dt = NaiveDateTime::parse_from_str(
            &format!("{}-{:02}-{:02} {:02}:{:02}:00", year, month, day, hour, minute),
            "%Y-%m-%d %H:%M:%S"
        ).ok()?;

        Some(DateTime::from_naive_utc_and_offset(dt, Utc))
    } else {
        // Year specified, no time
        let year = parts[2].parse::<i32>().ok()?;
        let dt = NaiveDateTime::parse_from_str(
            &format!("{}-{:02}-{:02} 00:00:00", year, month, day),
            "%Y-%m-%d %H:%M:%S"
        ).ok()?;

        Some(DateTime::from_naive_utc_and_offset(dt, Utc))
    }
}

/// Format file size in human-readable format
pub fn format_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if size >= TB {
        format!("{:.1}T", size as f64 / TB as f64)
    } else if size >= GB {
        format!("{:.1}G", size as f64 / GB as f64)
    } else if size >= MB {
        format!("{:.1}M", size as f64 / MB as f64)
    } else if size >= KB {
        format!("{:.1}K", size as f64 / KB as f64)
    } else {
        format!("{}B", size)
    }
}

/// Format date in human-readable format
pub fn format_date(date: &Option<DateTime<Utc>>) -> String {
    match date {
        Some(dt) => dt.format("%b %d %H:%M").to_string(),
        None => "".to_string(),
    }
}

/// Print files in simple format (just names)
pub fn print_simple(entries: &[FileEntry]) {
    for entry in entries {
        if entry.is_dir {
            println!("{} {}", entry.icon(), entry.name.blue());
        } else {
            println!("{} {}", entry.icon(), entry.name);
        }
    }
}

/// Print files in detailed format (table)
pub fn print_detailed(entries: &[FileEntry]) {
    if entries.is_empty() {
        return;
    }

    // Find max widths for alignment
    let max_size_width = entries.iter()
        .map(|e| format_size(e.size).len())
        .max()
        .unwrap_or(0)
        .max(4); // Minimum width for "SIZE" header

    let max_owner_width = entries.iter()
        .filter_map(|e| e.owner.as_ref().map(|s| s.len()))
        .max()
        .unwrap_or(0)
        .max(5); // Minimum width for "OWNER" header

    let max_group_width = entries.iter()
        .filter_map(|e| e.group.as_ref().map(|s| s.len()))
        .max()
        .unwrap_or(0)
        .max(5); // Minimum width for "GROUP" header

    // Print header
    println!("{} {:11} {:>width_size$} {:width_owner$} {:width_group$} {:12} {}",
        " ".bold(),
        "PERMS".bold(),
        "SIZE".bold(),
        "OWNER".bold(),
        "GROUP".bold(),
        "MODIFIED".bold(),
        "NAME".bold(),
        width_size = max_size_width,
        width_owner = max_owner_width,
        width_group = max_group_width,
    );

    // Print separator
    println!("{}", "─".repeat(80).dimmed());

    // Print entries
    for entry in entries {
        let perms = entry.permissions.as_deref().unwrap_or("-----------");
        let size_str = format_size(entry.size);
        let owner = entry.owner.as_deref().unwrap_or("-");
        let group = entry.group.as_deref().unwrap_or("-");
        let date_str = format_date(&entry.modified);

        if entry.is_dir {
            println!("{} {} {:>width_size$} {:width_owner$} {:width_group$} {:12} {} {}",
                entry.icon(),
                perms.blue(),
                size_str.yellow(),
                owner.dimmed(),
                group.dimmed(),
                date_str.dimmed(),
                entry.name.blue().bold(),
                "/".blue(),
                width_size = max_size_width,
                width_owner = max_owner_width,
                width_group = max_group_width,
            );
        } else {
            println!("{} {} {:>width_size$} {:width_owner$} {:width_group$} {:12} {}",
                entry.icon(),
                perms.dimmed(),
                size_str.yellow(),
                owner.dimmed(),
                group.dimmed(),
                date_str.dimmed(),
                entry.name,
                width_size = max_size_width,
                width_owner = max_owner_width,
                width_group = max_group_width,
            );
        }
    }
}

/// Sort entries by specified criterion
pub fn sort_entries(entries: &mut [FileEntry], sort_by: SortBy) {
    match sort_by {
        SortBy::Name => {
            entries.sort_by(|a, b| {
                // Directories first, then by name
                match (a.is_dir, b.is_dir) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                }
            });
        }
        SortBy::Size => {
            entries.sort_by(|a, b| {
                // Directories first, then by size (descending)
                match (a.is_dir, b.is_dir) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    (true, true) => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    (false, false) => b.size.cmp(&a.size),
                }
            });
        }
        SortBy::Date => {
            entries.sort_by(|a, b| {
                // Directories first, then by date (most recent first)
                match (a.is_dir, b.is_dir) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => b.modified.cmp(&a.modified),
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_parse_ftp_line_standard_file() {
        let line = "-rw-r--r--   1 user group  1234 Jan 15 2024 testfile.txt";
        let entry = FileEntry::parse_ftp_line(line).unwrap();

        assert_eq!(entry.name, "testfile.txt");
        assert!(!entry.is_dir);
        assert_eq!(entry.size, 1234);
        assert_eq!(entry.permissions, Some("-rw-r--r--".to_string()));
        assert_eq!(entry.owner, Some("user".to_string()));
        assert_eq!(entry.group, Some("group".to_string()));
        assert!(entry.modified.is_some());
    }

    #[test]
    fn test_parse_ftp_line_directory() {
        let line = "drwxr-xr-x   2 admin staff  4096 Dec 25 12:00 mydir";
        let entry = FileEntry::parse_ftp_line(line).unwrap();

        assert_eq!(entry.name, "mydir");
        assert!(entry.is_dir);
        assert_eq!(entry.size, 4096);
        assert_eq!(entry.permissions, Some("drwxr-xr-x".to_string()));
        assert_eq!(entry.owner, Some("admin".to_string()));
        assert_eq!(entry.group, Some("staff".to_string()));
    }

    #[test]
    fn test_parse_ftp_line_filename_with_spaces() {
        let line = "-rw-r--r--   1 user group  5678 Mar 10 2024 my file with spaces.txt";
        let entry = FileEntry::parse_ftp_line(line).unwrap();

        assert_eq!(entry.name, "my file with spaces.txt");
        assert_eq!(entry.size, 5678);
    }

    #[test]
    fn test_parse_ftp_line_symlink() {
        let line = "lrwxrwxrwx   1 user group  10 Apr 1 2024 link";
        let entry = FileEntry::parse_ftp_line(line).unwrap();

        assert_eq!(entry.name, "link");
        assert!(!entry.is_dir); // symlinks are not directories in this simple parser
        assert_eq!(entry.permissions, Some("lrwxrwxrwx".to_string()));
    }

    #[test]
    fn test_parse_ftp_line_invalid() {
        let line = "invalid line without proper format";
        let entry = FileEntry::parse_ftp_line(line);

        assert!(entry.is_none());
    }

    #[test]
    fn test_parse_ftp_line_empty() {
        let entry = FileEntry::parse_ftp_line("");
        assert!(entry.is_none());
    }

    #[test]
    fn test_format_size_bytes() {
        assert_eq!(format_size(100), "100B");
        assert_eq!(format_size(0), "0B");
        assert_eq!(format_size(1023), "1023B");
    }

    #[test]
    fn test_format_size_kilobytes() {
        assert_eq!(format_size(1024), "1.0K");
        assert_eq!(format_size(1536), "1.5K");
        assert_eq!(format_size(10240), "10.0K");
    }

    #[test]
    fn test_format_size_megabytes() {
        assert_eq!(format_size(1048576), "1.0M"); // 1024 * 1024
        assert_eq!(format_size(5242880), "5.0M"); // 5 MB
    }

    #[test]
    fn test_format_size_gigabytes() {
        assert_eq!(format_size(1073741824), "1.0G"); // 1024^3
        assert_eq!(format_size(2147483648), "2.0G"); // 2 GB
    }

    #[test]
    fn test_format_size_terabytes() {
        assert_eq!(format_size(1099511627776), "1.0T"); // 1024^4
    }

    #[test]
    fn test_sort_entries_by_name() {
        let mut entries = vec![
            FileEntry {
                name: "zebra.txt".to_string(),
                is_dir: false,
                size: 100,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
            FileEntry {
                name: "apple.txt".to_string(),
                is_dir: false,
                size: 200,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
            FileEntry {
                name: "banana".to_string(),
                is_dir: true,
                size: 0,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
        ];

        sort_entries(&mut entries, SortBy::Name);

        // Directories should come first, then sorted alphabetically
        assert_eq!(entries[0].name, "banana");
        assert!(entries[0].is_dir);
        assert_eq!(entries[1].name, "apple.txt");
        assert_eq!(entries[2].name, "zebra.txt");
    }

    #[test]
    fn test_sort_entries_by_size() {
        let mut entries = vec![
            FileEntry {
                name: "small.txt".to_string(),
                is_dir: false,
                size: 100,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
            FileEntry {
                name: "large.txt".to_string(),
                is_dir: false,
                size: 5000,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
            FileEntry {
                name: "dir".to_string(),
                is_dir: true,
                size: 0,
                permissions: None,
                modified: None,
                owner: None,
                group: None,
            },
        ];

        sort_entries(&mut entries, SortBy::Size);

        // Directories first, then by size descending
        assert_eq!(entries[0].name, "dir");
        assert_eq!(entries[1].name, "large.txt");
        assert_eq!(entries[2].name, "small.txt");
    }

    #[test]
    fn test_sort_entries_by_date() {
        let mut entries = vec![
            FileEntry {
                name: "old.txt".to_string(),
                is_dir: false,
                size: 100,
                permissions: None,
                modified: Some(Utc.with_ymd_and_hms(2023, 1, 1, 0, 0, 0).unwrap()),
                owner: None,
                group: None,
            },
            FileEntry {
                name: "new.txt".to_string(),
                is_dir: false,
                size: 200,
                permissions: None,
                modified: Some(Utc.with_ymd_and_hms(2024, 12, 1, 0, 0, 0).unwrap()),
                owner: None,
                group: None,
            },
            FileEntry {
                name: "dir".to_string(),
                is_dir: true,
                size: 0,
                permissions: None,
                modified: Some(Utc.with_ymd_and_hms(2024, 6, 1, 0, 0, 0).unwrap()),
                owner: None,
                group: None,
            },
        ];

        sort_entries(&mut entries, SortBy::Date);

        // Directories first, then by date (most recent first)
        assert_eq!(entries[0].name, "dir");
        assert_eq!(entries[1].name, "new.txt");
        assert_eq!(entries[2].name, "old.txt");
    }

    #[test]
    fn test_file_entry_icon() {
        let file = FileEntry {
            name: "test.txt".to_string(),
            is_dir: false,
            size: 0,
            permissions: None,
            modified: None,
            owner: None,
            group: None,
        };
        assert_eq!(file.icon(), "📄");

        let dir = FileEntry {
            name: "test_dir".to_string(),
            is_dir: true,
            size: 0,
            permissions: None,
            modified: None,
            owner: None,
            group: None,
        };
        assert_eq!(dir.icon(), "📁");
    }

    #[test]
    fn test_format_date_some() {
        let date = Some(Utc.with_ymd_and_hms(2024, 3, 15, 14, 30, 0).unwrap());
        let formatted = format_date(&date);
        assert_eq!(formatted, "Mar 15 14:30");
    }

    #[test]
    fn test_format_date_none() {
        let formatted = format_date(&None);
        assert_eq!(formatted, "");
    }
}
