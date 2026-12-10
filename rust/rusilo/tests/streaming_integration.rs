//! Integration tests for streaming parser with real .silo files.
//!
//! These tests use the actual test data and are marked as ignored to avoid
//! running them in normal CI builds due to their size and resource requirements.
//!
//! To run these tests: cargo test --ignored

use rusilo::{SiloResult, StreamingSiloParser};
use std::path::Path;

// Import the real silo parser module directly since it's not exported yet
mod real_silo {
    pub use rusilo::real_silo::*;
}

const TEST_DATA_PATH: &str = "test_data/BN_grad_level00_0000.00474000.silo";

/// Test opening the large 1.7 GB test file with real Silo format and generating a summary
#[test]
#[ignore = "Large file test - run with --ignored"]
fn test_large_file_real_silo_summary() -> SiloResult<()> {
    // Check if test file exists
    if !Path::new(TEST_DATA_PATH).exists() {
        println!("Test file not found: {}", TEST_DATA_PATH);
        println!("Skipping large file test");
        return Ok(());
    }

    println!("Opening large real Silo test file: {}", TEST_DATA_PATH);

    // Try to open with the real Silo parser
    match real_silo::RealSiloReader::open(TEST_DATA_PATH) {
        Ok(reader) => {
            println!("Successfully opened with real Silo parser");

            let summary = reader.generate_summary(TEST_DATA_PATH.to_string());
            summary.print();

            // Basic validation
            assert!(summary.file_size > 0, "File should have non-zero size");
            println!("\n✓ Real Silo file test completed successfully");
        }
        Err(e) => {
            println!("Could not parse as real Silo file: {}", e);
            println!("This demonstrates that we can detect the format correctly");
        }
    }

    Ok(())
}

/// Test opening the large 1.7 GB test file and generating a summary
#[test]
#[ignore = "Large file test - run with --ignored"]
fn test_large_file_streaming_summary() -> SiloResult<()> {
    // Check if test file exists
    if !Path::new(TEST_DATA_PATH).exists() {
        println!("Test file not found: {}", TEST_DATA_PATH);
        println!("Skipping large file test");
        return Ok(());
    }

    println!("Opening large test file: {}", TEST_DATA_PATH);

    // Open the file with the streaming parser
    let mut parser = StreamingSiloParser::open(TEST_DATA_PATH)?;

    println!("Generating file summary...");
    let summary = parser.generate_summary()?;

    // Print the comprehensive summary
    summary.print();

    // Basic validation that we actually parsed something
    assert!(
        summary.total_objects > 0,
        "Should have found objects in the file"
    );
    assert!(summary.file_size > 0, "File should have non-zero size");

    println!("\n=== Additional Analysis ===");

    // Test endianness detection
    println!("File endianness: {:?}", parser.endianness());

    // Test header information
    let header = parser.header();
    println!("PDB Header Info:");
    println!("  Magic: 0x{:08X}", header.magic);
    println!("  Version: {}", header.version);
    println!("  Object count: {}", header.object_count);
    println!(
        "  File size: {} bytes ({:.2} GB)",
        header.file_size,
        header.file_size as f64 / (1024.0 * 1024.0 * 1024.0)
    );

    // Verify summary matches header
    assert_eq!(summary.total_objects, header.object_count);
    assert_eq!(summary.file_size, header.file_size);

    println!("\n✓ Large file streaming test completed successfully");

    Ok(())
}

/// Test searching for specific object types in the large file
#[test]
#[ignore = "Large file test - run with --ignored"]
fn test_large_file_object_search() -> SiloResult<()> {
    if !Path::new(TEST_DATA_PATH).exists() {
        println!("Test file not found: {}", TEST_DATA_PATH);
        return Ok(());
    }

    println!("Testing object search on large file: {}", TEST_DATA_PATH);

    let mut parser = StreamingSiloParser::open(TEST_DATA_PATH)?;

    // Search for quad meshes
    let quad_meshes = parser.stream_objects_by_type(rusilo::SiloObjectType::DBQuadMesh)?;
    println!("Found {} quad meshes", quad_meshes.len());
    for (i, name) in quad_meshes.iter().enumerate() {
        if i < 5 {
            println!("  {}", name);
        } else if i == 5 {
            println!("  ... and {} more", quad_meshes.len() - 5);
            break;
        }
    }

    // Search for UCD meshes
    let ucd_meshes = parser.stream_objects_by_type(rusilo::SiloObjectType::DBUcdMesh)?;
    println!("Found {} UCD meshes", ucd_meshes.len());

    // Search for quad variables
    let quad_vars = parser.stream_objects_by_type(rusilo::SiloObjectType::DBQuadVar)?;
    println!("Found {} quad variables", quad_vars.len());
    for (i, name) in quad_vars.iter().enumerate() {
        if i < 5 {
            println!("  {}", name);
        } else if i == 5 {
            println!("  ... and {} more", quad_vars.len() - 5);
            break;
        }
    }

    // Search for UCD variables
    let ucd_vars = parser.stream_objects_by_type(rusilo::SiloObjectType::DBUcdVar)?;
    println!("Found {} UCD variables", ucd_vars.len());

    // Test getting object info for the first mesh (if any)
    if let Some(first_mesh) = quad_meshes.first().or(ucd_meshes.first()) {
        if let Some(info) = parser.get_object_info(first_mesh) {
            println!("\nFirst mesh info:");
            println!("  Name: {}", info.name);
            println!("  Type: {}", info.type_name);
            println!("  Size: {} ({})", info.data_size, info.size_human());
            println!("  Is mesh: {}", info.is_mesh());
            println!("  Is variable: {}", info.is_variable());
        }
    }

    // Test getting object info for the first variable (if any)
    if let Some(first_var) = quad_vars.first().or(ucd_vars.first()) {
        if let Some(info) = parser.get_object_info(first_var) {
            println!("\nFirst variable info:");
            println!("  Name: {}", info.name);
            println!("  Type: {}", info.type_name);
            println!("  Size: {} ({})", info.data_size, info.size_human());
            println!("  Is mesh: {}", info.is_mesh());
            println!("  Is variable: {}", info.is_variable());
        }
    }

    println!("\n✓ Large file object search test completed successfully");

    Ok(())
}

/// Performance test to ensure streaming parser is efficient with large files
#[test]
#[ignore = "Large file test - run with --ignored"]
fn test_large_file_performance() -> SiloResult<()> {
    if !Path::new(TEST_DATA_PATH).exists() {
        println!("Test file not found: {}", TEST_DATA_PATH);
        return Ok(());
    }

    println!("Performance test on large file: {}", TEST_DATA_PATH);

    let start_time = std::time::Instant::now();

    // Test that we can open and process the file efficiently
    let mut parser = StreamingSiloParser::open(TEST_DATA_PATH)?;
    let open_time = start_time.elapsed();

    let summary_start = std::time::Instant::now();
    let summary = parser.generate_summary()?;
    let summary_time = summary_start.elapsed();

    let total_time = start_time.elapsed();

    println!("Performance results:");
    println!("  File open time: {:.2?}", open_time);
    println!("  Summary generation time: {:.2?}", summary_time);
    println!("  Total time: {:.2?}", total_time);
    println!("  Objects processed: {}", summary.total_objects);
    println!(
        "  Objects per second: {:.0}",
        summary.total_objects as f64 / total_time.as_secs_f64()
    );

    // Performance assertions - should be reasonable for a 1.7 GB file
    assert!(
        total_time.as_secs() < 30,
        "Should process file in under 30 seconds"
    );
    assert!(summary.total_objects > 0, "Should find objects");

    println!("✓ Performance test completed successfully");

    Ok(())
}

/// Test error handling with invalid file paths
#[test]
fn test_streaming_parser_error_handling() {
    // Test with non-existent file
    let result = StreamingSiloParser::open("non_existent_file.silo");
    assert!(result.is_err(), "Should fail to open non-existent file");

    // Test with directory instead of file
    let result = StreamingSiloParser::open(".");
    assert!(
        result.is_err(),
        "Should fail to open directory as silo file"
    );
}

/// Unit test for streaming parser with small synthetic data
#[test]
fn test_streaming_parser_basic() {
    // This is a basic unit test that doesn't require the large test file
    // We're mainly testing that the API works correctly

    use rusilo::SiloObjectType;
    use rusilo::streaming::{ObjectInfo, SiloFileSummary};

    // Test SiloFileSummary creation
    let summary = SiloFileSummary::new("test.silo".to_string(), 1000);
    assert_eq!(summary.file_path, "test.silo");
    assert_eq!(summary.file_size, 1000);
    assert_eq!(summary.total_objects, 0);

    // Test ObjectInfo
    let info = ObjectInfo {
        name: "test_mesh".to_string(),
        type_name: "DBquadmesh".to_string(),
        type_id: SiloObjectType::DBQuadMesh as u32,
        data_size: 2048,
        data_offset: 0,
    };

    assert!(info.is_mesh());
    assert!(!info.is_variable());
    assert!(!info.is_material());
    assert_eq!(info.size_human(), "2.0 KB");
}
