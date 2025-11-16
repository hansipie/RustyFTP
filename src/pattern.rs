/// Module for pattern matching and filtering files

/// Check if a filename matches a glob pattern
/// Supports wildcards: * (any characters) and ? (single character)
pub fn matches_pattern(filename: &str, pattern: &str) -> bool {
    // Simple glob pattern matching implementation
    let mut pattern_chars = pattern.chars().peekable();
    let mut filename_chars = filename.chars().peekable();

    loop {
        match (pattern_chars.peek(), filename_chars.peek()) {
            (None, None) => return true,  // Both exhausted, match!
            (Some(&'*'), _) => {
                pattern_chars.next();

                // If * is at the end, it matches everything
                if pattern_chars.peek().is_none() {
                    return true;
                }

                // Try to match the rest of the pattern with remaining filename
                while filename_chars.peek().is_some() {
                    if matches_pattern(
                        &filename_chars.clone().collect::<String>(),
                        &pattern_chars.clone().collect::<String>()
                    ) {
                        return true;
                    }
                    filename_chars.next();
                }
                return false;
            }
            (Some(&'?'), Some(_)) => {
                // ? matches any single character
                pattern_chars.next();
                filename_chars.next();
            }
            (Some(&p), Some(&f)) if p == f => {
                // Exact character match
                pattern_chars.next();
                filename_chars.next();
            }
            _ => return false,  // Mismatch
        }
    }
}

/// Filter a list of filenames by a pattern
pub fn filter_by_pattern(filenames: &[String], pattern: &str) -> Vec<String> {
    filenames
        .iter()
        .filter(|name| matches_pattern(name, pattern))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_match() {
        assert!(matches_pattern("file.txt", "file.txt"));
        assert!(!matches_pattern("file.txt", "other.txt"));
    }

    #[test]
    fn test_wildcard_star() {
        assert!(matches_pattern("file.txt", "*.txt"));
        assert!(matches_pattern("document.pdf", "*.pdf"));
        assert!(matches_pattern("test.backup.txt", "*.txt"));
        assert!(!matches_pattern("file.pdf", "*.txt"));

        assert!(matches_pattern("file.txt", "file.*"));
        assert!(matches_pattern("file.pdf", "file.*"));

        assert!(matches_pattern("test_file_123.txt", "test*123.txt"));
    }

    #[test]
    fn test_wildcard_question() {
        assert!(matches_pattern("file1.txt", "file?.txt"));
        assert!(matches_pattern("fileA.txt", "file?.txt"));
        assert!(!matches_pattern("file12.txt", "file?.txt"));

        assert!(matches_pattern("test.txt", "????.txt"));
        assert!(!matches_pattern("tests.txt", "????.txt"));
    }

    #[test]
    fn test_combined_wildcards() {
        assert!(matches_pattern("test_file_1.txt", "test_*.txt"));
        assert!(matches_pattern("backup_2023_05.tar.gz", "backup_*.tar.gz"));
        assert!(matches_pattern("log_01.txt", "log_??.txt"));
    }

    #[test]
    fn test_filter_by_pattern() {
        let files = vec![
            "file1.txt".to_string(),
            "file2.txt".to_string(),
            "document.pdf".to_string(),
            "image.png".to_string(),
            "test.txt".to_string(),
        ];

        let result = filter_by_pattern(&files, "*.txt");
        assert_eq!(result.len(), 3);
        assert!(result.contains(&"file1.txt".to_string()));
        assert!(result.contains(&"file2.txt".to_string()));
        assert!(result.contains(&"test.txt".to_string()));

        let result = filter_by_pattern(&files, "file?.txt");
        assert_eq!(result.len(), 2);
        assert!(result.contains(&"file1.txt".to_string()));
        assert!(result.contains(&"file2.txt".to_string()));
    }
}
