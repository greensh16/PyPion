//! Utility functions and helpers for working with Silo files.

use crate::error::{SiloError, SiloResult};
use std::path::Path;

/// Validates that a file exists and appears to be a Silo file.
///
/// This function performs basic checks to determine if a file
/// might be a valid Silo file before attempting to open it.
pub fn validate_silo_file<P: AsRef<Path>>(path: P) -> SiloResult<()> {
    let path = path.as_ref();

    // Check if file exists
    if !path.exists() {
        return Err(SiloError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("File does not exist: {}", path.display()),
        )));
    }

    // Check if it's a file (not a directory)
    if !path.is_file() {
        return Err(SiloError::InvalidFormat(format!(
            "Path is not a file: {}",
            path.display()
        )));
    }

    // Check file extension (common Silo extensions)
    if let Some(ext) = path.extension() {
        let ext_str = ext.to_string_lossy().to_lowercase();
        match ext_str.as_str() {
            "silo" | "pdb" | "h5" | "hdf5" => {
                // Valid extensions
            }
            _ => {
                // Warning but not error - Silo files don't always have standard extensions
                eprintln!(
                    "Warning: File '{}' doesn't have a standard Silo extension (.silo, .pdb, .h5, .hdf5)",
                    path.display()
                );
            }
        }
    }

    Ok(())
}

/// Sanitizes an object name for use in Silo files.
///
/// Removes or replaces characters that might cause issues
/// in Silo object names.
pub fn sanitize_object_name(name: &str) -> String {
    let mut sanitized = String::with_capacity(name.len());

    for c in name.chars() {
        match c {
            // Keep alphanumeric characters
            'a'..='z' | 'A'..='Z' | '0'..='9' => sanitized.push(c),
            // Replace problematic characters with underscore
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => sanitized.push('_'),
            // Keep some safe special characters
            '_' | '-' | '.' => sanitized.push(c),
            // Skip other characters
            _ => {}
        }
    }

    // Ensure name isn't empty and doesn't start with a number
    if sanitized.is_empty() {
        sanitized = "unnamed".to_string();
    } else if sanitized.chars().next().unwrap().is_ascii_digit() {
        sanitized = format!("obj_{}", sanitized);
    }

    sanitized
}

/// Converts a byte slice to a string, handling potential encoding issues.
pub fn bytes_to_string(bytes: &[u8]) -> SiloResult<String> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(s.to_string()),
        Err(_) => {
            // Try to convert as best as possible, replacing invalid UTF-8
            Ok(String::from_utf8_lossy(bytes).to_string())
        }
    }
}

/// Converts a null-terminated C string from bytes.
pub fn cstring_from_bytes(bytes: &[u8]) -> SiloResult<String> {
    // Find the null terminator
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes_to_string(&bytes[..end])
}

/// Rounds a floating-point number to avoid precision issues.
pub fn round_to_precision(value: f64, precision: u32) -> f64 {
    let multiplier = 10_f64.powi(precision as i32);
    (value * multiplier).round() / multiplier
}

/// Checks if two floating-point values are approximately equal.
pub fn approx_equal(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() < tolerance
}

/// Formats a byte size in human-readable format.
pub fn format_byte_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    const THRESHOLD: f64 = 1024.0;

    if bytes == 0 {
        return "0 B".to_string();
    }

    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= THRESHOLD && unit_idx < UNITS.len() - 1 {
        size /= THRESHOLD;
        unit_idx += 1;
    }

    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.1} {}", size, UNITS[unit_idx])
    }
}

/// Generates a unique temporary filename.
pub fn generate_temp_filename(prefix: &str, extension: &str) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();

    format!("{}_{}.{}", prefix, timestamp, extension)
}

/// Validates that an array index is within bounds.
pub fn validate_index(index: usize, len: usize, name: &str) -> SiloResult<()> {
    if index >= len {
        Err(SiloError::InvalidName(format!(
            "{} index {} is out of bounds (length: {})",
            name, index, len
        )))
    } else {
        Ok(())
    }
}

/// Validates that dimensions match expected values.
pub fn validate_dimensions(actual: &[usize], expected: &[usize], name: &str) -> SiloResult<()> {
    if actual.len() != expected.len() {
        return Err(SiloError::InvalidFormat(format!(
            "{} has {} dimensions but expected {}",
            name,
            actual.len(),
            expected.len()
        )));
    }

    for (i, (&actual_dim, &expected_dim)) in actual.iter().zip(expected.iter()).enumerate() {
        if actual_dim != expected_dim {
            return Err(SiloError::InvalidFormat(format!(
                "{} dimension {} is {} but expected {}",
                name, i, actual_dim, expected_dim
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_object_name() {
        assert_eq!(sanitize_object_name("valid_name"), "valid_name");
        assert_eq!(
            sanitize_object_name("name/with\\bad:chars"),
            "name_with_bad_chars"
        );
        assert_eq!(sanitize_object_name("123numeric"), "obj_123numeric");
        assert_eq!(sanitize_object_name(""), "unnamed");
        assert_eq!(sanitize_object_name("file.extension"), "file.extension");
    }

    #[test]
    fn test_approx_equal() {
        assert!(approx_equal(1.0, 1.0, 1e-10));
        assert!(approx_equal(1.0, 1.0000001, 1e-6));
        assert!(!approx_equal(1.0, 2.0, 1e-10));
    }

    #[test]
    fn test_format_byte_size() {
        assert_eq!(format_byte_size(0), "0 B");
        assert_eq!(format_byte_size(512), "512 B");
        assert_eq!(format_byte_size(1024), "1.0 KB");
        assert_eq!(format_byte_size(1536), "1.5 KB");
        assert_eq!(format_byte_size(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn test_validate_index() {
        assert!(validate_index(0, 5, "test").is_ok());
        assert!(validate_index(4, 5, "test").is_ok());
        assert!(validate_index(5, 5, "test").is_err());
    }

    #[test]
    fn test_validate_dimensions() {
        assert!(validate_dimensions(&[3, 4, 5], &[3, 4, 5], "test").is_ok());
        assert!(validate_dimensions(&[3, 4], &[3, 4, 5], "test").is_err());
        assert!(validate_dimensions(&[3, 4, 6], &[3, 4, 5], "test").is_err());
    }
}
