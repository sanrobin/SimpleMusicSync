use sha2::{Digest, Sha256};

/// Normalize a string for fingerprinting: lowercase, trim, remove punctuation.
pub fn normalize_string(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// Generate a fingerprint for a track based on normalized title, artist, and duration bucket.
/// Duration is bucketed to the nearest 2 seconds to allow for slight encoding differences.
pub fn generate_fingerprint(title: &str, artist: &str, duration_ms: u64) -> String {
    let norm_title = normalize_string(title);
    let norm_artist = normalize_string(artist);
    let duration_bucket = (duration_ms / 2000) * 2000; // Round to nearest 2s

    let input = format!("{}|{}|{}", norm_title, norm_artist, duration_bucket);
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let result = hasher.finalize();
    format!("{:x}", result)
}

/// Get the file extension (lowercase) from a file path.
pub fn get_extension(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
}

/// Get the file stem (filename without extension) from a path.
pub fn get_file_stem(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

/// Format a duration in milliseconds to a human-readable string (MM:SS or H:MM:SS).
pub fn format_duration(ms: u64) -> String {
    let total_seconds = ms / 1000;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;

    if hours > 0 {
        format!("{}:{:02}:{:02}", hours, minutes, seconds)
    } else {
        format!("{}:{:02}", minutes, seconds)
    }
}

/// Format bytes into a human-readable size string (KB, MB, GB).
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

/// Get current timestamp as ISO 8601 string.
pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_string() {
        assert_eq!(normalize_string("  Hello, World!  "), "hello world");
        assert_eq!(normalize_string("Don't Stop"), "dont stop");
        assert_eq!(normalize_string("A (B) C"), "a b c");
    }

    #[test]
    fn test_fingerprint_consistency() {
        let fp1 = generate_fingerprint("Hello World", "Artist Name", 240000);
        let fp2 = generate_fingerprint("hello world", "artist name", 240000);
        assert_eq!(fp1, fp2, "Fingerprints should be case-insensitive");

        let fp3 = generate_fingerprint("Hello World", "Artist Name", 241000);
        assert_eq!(fp1, fp3, "Fingerprints should bucket duration to 2s");
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(65000), "1:05");
        assert_eq!(format_duration(3661000), "1:01:01");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
        assert_eq!(format_bytes(1073741824), "1.0 GB");
    }
}
