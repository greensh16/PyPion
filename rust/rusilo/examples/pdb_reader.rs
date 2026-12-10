#!/usr/bin/env cargo run --example pdb_reader
//! Example demonstrating the low-level PDB stream reader
//!
//! This example shows how to use the endian-aware PDB reader to parse
//! synthesized PDB data with both little and big endian formats.

use byteorder::{BigEndian, LittleEndian, WriteBytesExt};
use rusilo::pdb::{Endianness, PdbReader};
use std::io::Cursor;

/// Helper to create a synthetic PDB blob for demonstration
fn create_sample_pdb(endianness: Endianness) -> Vec<u8> {
    let mut buffer = Vec::new();

    // Sample objects to include
    let objects = vec![
        ("hello_world", 1u32, b"Hello, World!".to_vec()),
        ("numbers", 2u32, vec![0x01, 0x02, 0x03, 0x04]),
        (
            "description",
            3u32,
            b"A sample PDB file created for demonstration".to_vec(),
        ),
    ];

    // Calculate layout
    let header_size = 48;
    let symbol_table_offset = header_size as u64;

    let mut symbol_table_size = 0u64;
    for (name, _, _) in &objects {
        symbol_table_size += 4; // name length
        symbol_table_size += name.len() as u64; // name bytes
        symbol_table_size += 4 + 8 + 8 + 4 + 4; // type_id, data_size, data_offset, checksum, flags
    }

    let data_offset = symbol_table_offset + symbol_table_size;

    let mut data_size = 0u64;
    for (_, _, data) in &objects {
        data_size += data.len() as u64;
    }
    let file_size = data_offset + data_size;

    // Write header
    match endianness {
        Endianness::Little => {
            buffer.write_u32::<LittleEndian>(0x21424450).unwrap(); // "PDB!" magic
            buffer.write_u32::<LittleEndian>(1).unwrap(); // version
            buffer.write_u32::<LittleEndian>(0).unwrap(); // little endian flag
            buffer
                .write_u32::<LittleEndian>(objects.len() as u32)
                .unwrap();
            buffer
                .write_u64::<LittleEndian>(symbol_table_offset)
                .unwrap();
            buffer.write_u64::<LittleEndian>(symbol_table_size).unwrap();
            buffer.write_u64::<LittleEndian>(data_offset).unwrap();
            buffer.write_u64::<LittleEndian>(file_size).unwrap();
        }
        Endianness::Big => {
            buffer.write_u32::<BigEndian>(0x21424450).unwrap(); // "PDB!" magic
            buffer.write_u32::<BigEndian>(1).unwrap(); // version
            buffer.write_u32::<BigEndian>(1).unwrap(); // big endian flag
            buffer.write_u32::<BigEndian>(objects.len() as u32).unwrap();
            buffer.write_u64::<BigEndian>(symbol_table_offset).unwrap();
            buffer.write_u64::<BigEndian>(symbol_table_size).unwrap();
            buffer.write_u64::<BigEndian>(data_offset).unwrap();
            buffer.write_u64::<BigEndian>(file_size).unwrap();
        }
    }

    // Write symbol table
    let mut current_data_offset = 0u64;
    for (name, type_id, data) in &objects {
        let checksum = data.iter().map(|&b| b as u32).sum::<u32>(); // Simple checksum

        match endianness {
            Endianness::Little => {
                buffer.write_u32::<LittleEndian>(name.len() as u32).unwrap();
                buffer.extend_from_slice(name.as_bytes());
                buffer.write_u32::<LittleEndian>(*type_id).unwrap();
                buffer.write_u64::<LittleEndian>(data.len() as u64).unwrap();
                buffer
                    .write_u64::<LittleEndian>(current_data_offset)
                    .unwrap();
                buffer.write_u32::<LittleEndian>(checksum).unwrap();
                buffer.write_u32::<LittleEndian>(0).unwrap(); // flags
            }
            Endianness::Big => {
                buffer.write_u32::<BigEndian>(name.len() as u32).unwrap();
                buffer.extend_from_slice(name.as_bytes());
                buffer.write_u32::<BigEndian>(*type_id).unwrap();
                buffer.write_u64::<BigEndian>(data.len() as u64).unwrap();
                buffer.write_u64::<BigEndian>(current_data_offset).unwrap();
                buffer.write_u32::<BigEndian>(checksum).unwrap();
                buffer.write_u32::<BigEndian>(0).unwrap(); // flags
            }
        }

        current_data_offset += data.len() as u64;
    }

    // Write data section
    for (_, _, data) in &objects {
        buffer.extend_from_slice(data);
    }

    buffer
}

fn analyze_pdb(data: Vec<u8>, label: &str) {
    println!("=== Analyzing {} PDB ===", label);

    let cursor = Cursor::new(data);
    let mut reader = match PdbReader::new(cursor) {
        Ok(reader) => reader,
        Err(e) => {
            println!("Error creating PDB reader: {}", e);
            return;
        }
    };

    let header = reader.header();
    println!("Header information:");
    println!("  Magic: 0x{:08X}", header.magic);
    println!("  Version: {}", header.version);
    println!("  Endianness: {:?}", reader.endianness());
    println!("  Object count: {}", header.object_count);
    println!("  Symbol table offset: 0x{:X}", header.symbol_table_offset);
    println!("  Data offset: 0x{:X}", header.data_offset);
    println!("  File size: {} bytes", header.file_size);

    println!("\nSymbols:");
    for (i, symbol) in reader.symbols().iter().enumerate() {
        println!(
            "  [{}] {} (type: {}, size: {} bytes)",
            i, symbol.name, symbol.type_id, symbol.data_size
        );
    }

    println!("\nReading object data:");
    let symbols = reader.symbols().to_vec(); // Clone the symbols to avoid borrowing conflicts
    for symbol in &symbols {
        match reader.read_symbol_data(symbol) {
            Ok(data) => {
                let data_preview = if data.len() > 20 {
                    format!("{:?}... ({} bytes total)", &data[..20], data.len())
                } else {
                    format!("{:?}", data)
                };
                println!("  {}: {}", symbol.name, data_preview);

                // Try to interpret as string if it looks like text
                if data.iter().all(|&b| b >= 0x20 && b <= 0x7E || b == 0) {
                    if let Ok(text) = String::from_utf8(data.clone()) {
                        println!("    → \"{}\"", text);
                    }
                }
            }
            Err(e) => {
                println!("  {}: Error reading data: {}", symbol.name, e);
            }
        }
    }

    println!();
}

fn main() {
    println!("PDB Reader Example");
    println!("==================");
    println!();

    // Demonstrate little endian PDB
    let le_pdb = create_sample_pdb(Endianness::Little);
    analyze_pdb(le_pdb, "Little Endian");

    // Demonstrate big endian PDB
    let be_pdb = create_sample_pdb(Endianness::Big);
    analyze_pdb(be_pdb, "Big Endian");

    // Demonstrate utility functions
    println!("=== Testing Endian Utility Functions ===");
    let le_data = create_sample_pdb(Endianness::Little);
    let le_cursor = Cursor::new(le_data);
    let mut le_reader = PdbReader::new(le_cursor).unwrap();

    // Seek to start and read the magic number
    le_reader.seek(std::io::SeekFrom::Start(0)).unwrap();
    match le_reader.read_u32() {
        Ok(magic) => println!("LE Magic via utility: 0x{:08X}", magic),
        Err(e) => println!("Error reading LE magic: {}", e),
    }

    let be_data = create_sample_pdb(Endianness::Big);
    let be_cursor = Cursor::new(be_data);
    let mut be_reader = PdbReader::new(be_cursor).unwrap();

    // Seek to start and read the magic number
    be_reader.seek(std::io::SeekFrom::Start(0)).unwrap();
    match be_reader.read_u32() {
        Ok(magic) => println!("BE Magic via utility: 0x{:08X}", magic),
        Err(e) => println!("Error reading BE magic: {}", e),
    }

    println!("\nPDB Reader example completed successfully!");
}
