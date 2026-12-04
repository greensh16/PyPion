#!/usr/bin/env cargo run --example silo_summary
//! Silo file streaming summary tool
//!
//! This example demonstrates the streaming parser by generating a comprehensive
//! summary of a Silo file without loading all data into memory.
//!
//! Usage: cargo run --example silo_summary -- [FILE_PATH]
//!
//! If no file path is provided, it will try to use the test data file.

use rusilo::real_silo::RealSiloReader;
use rusilo::{SiloObjectType, SiloResult, StreamingSiloParser};
use std::env;
use std::path::Path;

const DEFAULT_TEST_FILE: &str = "tests/fixtures/rectilinear.silo";

fn main() -> SiloResult<()> {
    let args: Vec<String> = env::args().collect();

    // Get file path from command line or use default test file
    let file_path = if args.len() > 1 {
        &args[1]
    } else {
        DEFAULT_TEST_FILE
    };

    println!("=== Silo File Streaming Summary Tool ===");
    println!("File: {}", file_path);

    // Check if file exists
    if !Path::new(file_path).exists() {
        eprintln!("Error: File not found: {}", file_path);
        eprintln!("Usage: cargo run --example silo_summary -- [FILE_PATH]");
        std::process::exit(1);
    }

    // Get file size for progress indication
    let file_size = std::fs::metadata(file_path).map(|m| m.len()).unwrap_or(0);

    println!(
        "File size: {} bytes ({:.2} MB)",
        file_size,
        file_size as f64 / (1024.0 * 1024.0)
    );
    println!();

    let start_time = std::time::Instant::now();

    // Try real Silo format first
    println!("Opening file...");
    println!("Attempting to parse as real Silo format...");

    match RealSiloReader::open(file_path) {
        Ok(reader) => {
            println!("Successfully opened as real Silo format!");
            let summary = reader.generate_summary(file_path.to_string());
            summary.print();

            let total_time = start_time.elapsed();
            println!("=== Performance Summary ===");
            println!("Total time: {:.2?}", total_time);
            println!(
                "File size: {} bytes ({:.2} GB)",
                reader.file_size(),
                reader.file_size() as f64 / (1024.0 * 1024.0 * 1024.0)
            );
            println!("Endianness: {:?}", reader.endianness());
            return Ok(());
        }
        Err(e) => {
            println!("Could not parse as real Silo format: {}", e);
            println!("Trying with synthetic PDB parser...");
        }
    }

    // Fall back to synthetic PDB parser
    let mut parser = match StreamingSiloParser::open(file_path) {
        Ok(parser) => parser,
        Err(e) => {
            eprintln!("Error opening file with any parser: {}", e);
            std::process::exit(1);
        }
    };

    let open_time = start_time.elapsed();
    println!("File opened in {:.2?}", open_time);

    // Generate summary
    println!("Analyzing file structure...");
    let summary_start = std::time::Instant::now();
    let summary = parser.generate_summary()?;
    let summary_time = summary_start.elapsed();

    println!("Analysis completed in {:.2?}", summary_time);
    println!();

    // Print comprehensive summary
    summary.print();

    // Additional detailed information
    println!("=== Technical Details ===");
    println!("Endianness: {:?}", parser.endianness());

    let header = parser.header();
    println!("PDB Header:");
    println!("  Magic: 0x{:08X}", header.magic);
    println!("  Version: {}", header.version);
    println!("  Symbol table offset: {}", header.symbol_table_offset);
    println!("  Symbol table size: {} bytes", header.symbol_table_size);
    println!("  Data offset: {}", header.data_offset);
    println!();

    // Performance summary
    let total_time = start_time.elapsed();
    println!("=== Performance Summary ===");
    println!("File open time: {:.2?}", open_time);
    println!("Analysis time: {:.2?}", summary_time);
    println!("Total time: {:.2?}", total_time);
    println!("Objects processed: {}", summary.total_objects);
    if total_time.as_secs_f64() > 0.0 {
        println!(
            "Processing rate: {:.0} objects/second",
            summary.total_objects as f64 / total_time.as_secs_f64()
        );
    }
    println!();

    // Demonstrate object type queries
    demonstrate_object_queries(&mut parser)?;

    println!("=== Summary Complete ===");

    Ok(())
}

/// Demonstrate searching for specific object types
fn demonstrate_object_queries(parser: &mut StreamingSiloParser) -> SiloResult<()> {
    println!("=== Object Type Analysis ===");

    // Find all mesh types
    let mesh_types = [
        (SiloObjectType::DBQuadMesh, "Quad Meshes"),
        (SiloObjectType::DBUcdMesh, "UCD Meshes"),
        (SiloObjectType::DBPointMesh, "Point Meshes"),
        (SiloObjectType::DBCsgMesh, "CSG Meshes"),
    ];

    for (obj_type, type_name) in &mesh_types {
        let objects = parser.stream_objects_by_type(*obj_type)?;
        if !objects.is_empty() {
            println!("{}: {}", type_name, objects.len());

            // Show details for first few objects
            for (i, name) in objects.iter().enumerate() {
                if i >= 3 {
                    break;
                } // Show max 3 examples

                if let Some(info) = parser.get_object_info(name) {
                    println!("  {} - {} ({})", name, info.type_name, info.size_human());
                }
            }
            if objects.len() > 3 {
                println!("  ... and {} more", objects.len() - 3);
            }
        }
    }

    // Find all variable types
    let var_types = [
        (SiloObjectType::DBQuadVar, "Quad Variables"),
        (SiloObjectType::DBUcdVar, "UCD Variables"),
        (SiloObjectType::DBPointVar, "Point Variables"),
        (SiloObjectType::DBCsgVar, "CSG Variables"),
    ];

    for (obj_type, type_name) in &var_types {
        let objects = parser.stream_objects_by_type(*obj_type)?;
        if !objects.is_empty() {
            println!("{}: {}", type_name, objects.len());

            // Show details for first few objects
            for (i, name) in objects.iter().enumerate() {
                if i >= 3 {
                    break;
                }

                if let Some(info) = parser.get_object_info(name) {
                    println!("  {} - {} ({})", name, info.type_name, info.size_human());
                }
            }
            if objects.len() > 3 {
                println!("  ... and {} more", objects.len() - 3);
            }
        }
    }

    // Find materials
    let material_objects = parser.stream_objects_by_type(SiloObjectType::DBMaterial)?;
    if !material_objects.is_empty() {
        println!("Materials: {}", material_objects.len());
        for (i, name) in material_objects.iter().enumerate() {
            if i >= 5 {
                break;
            }
            if let Some(info) = parser.get_object_info(name) {
                println!("  {} - {}", name, info.size_human());
            }
        }
        if material_objects.len() > 5 {
            println!("  ... and {} more", material_objects.len() - 5);
        }
    }

    println!();
    Ok(())
}
