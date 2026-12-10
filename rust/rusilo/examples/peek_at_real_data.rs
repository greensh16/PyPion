use rusilo::SiloFile;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use byteorder::{LittleEndian, ReadBytesExt};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let silo_path = "BN_grad/BN_grad_level00_0000.00474000.silo";
    
    println!("=== Peeking at Real Data in Silo File ===");
    println!("File: {}", silo_path);
    
    // Open the Silo file with our high-level API to get symbol information
    match SiloFile::open(silo_path) {
        Ok(silo_file) => {
            // Get some basic info
            let meshes = silo_file.list_meshes();
            let variables = silo_file.list_variables();
            
            println!("Detected {} meshes and {} variables", meshes.len(), variables.len());
            
            // Now let's try to peek at the actual binary data at the estimated offsets
            if let Ok(file) = File::open(silo_path) {
                let mut reader = BufReader::new(file);
                
                println!("\n--- Peeking at Mesh Data Offset ---");
                peek_at_offset(&mut reader, 0x1000, "mesh")?;
                
                println!("\n--- Peeking at Variable Data Offsets ---");
                let variable_offsets = [
                    (0x10000, "pressure"),
                    (0x10000 + 182281768, "density"),
                    (0x10000 + 364563536, "temperature"),
                ];
                
                for (offset, name) in &variable_offsets {
                    peek_at_offset(&mut reader, *offset, name)?;
                }
            }
        },
        Err(e) => println!("Failed to open Silo file: {}", e),
    }
    
    Ok(())
}

fn peek_at_offset(reader: &mut BufReader<File>, offset: u64, name: &str) -> Result<(), Box<dyn std::error::Error>> {
    println!("\n=== Offset 0x{:x} ({}) ===", offset, name);
    
    reader.seek(SeekFrom::Start(offset))?;
    
    // Read the first 64 bytes as raw data
    let mut raw_data = [0u8; 64];
    reader.read_exact(&mut raw_data)?;
    
    println!("Raw bytes: {:02x?}", &raw_data[..16]);
    
    // Try to interpret as ASCII strings
    let mut ascii_parts = Vec::new();
    let mut current_string = Vec::new();
    
    for &byte in &raw_data {
        if byte.is_ascii() && (byte.is_ascii_graphic() || byte == b' ') {
            current_string.push(byte);
        } else {
            if current_string.len() >= 3 {
                if let Ok(s) = String::from_utf8(current_string.clone()) {
                    ascii_parts.push(s);
                }
            }
            current_string.clear();
        }
    }
    
    if !ascii_parts.is_empty() {
        println!("ASCII strings: {:?}", ascii_parts);
    }
    
    // Try to read as little-endian integers
    reader.seek(SeekFrom::Start(offset))?;
    let mut int_values = Vec::new();
    for _ in 0..8 {
        match reader.read_i32::<LittleEndian>() {
            Ok(val) => int_values.push(val),
            Err(_) => break,
        }
    }
    println!("As i32 values: {:?}", &int_values[..4.min(int_values.len())]);
    
    // Try to read as little-endian floats
    reader.seek(SeekFrom::Start(offset))?;
    let mut float_values = Vec::new();
    for _ in 0..8 {
        match reader.read_f64::<LittleEndian>() {
            Ok(val) if val.is_finite() && val.abs() < 1e10 => float_values.push(val),
            _ => break,
        }
    }
    if !float_values.is_empty() {
        println!("As f64 values: {:?}", &float_values[..4.min(float_values.len())]);
    }
    
    // Try to read as structure-like data
    reader.seek(SeekFrom::Start(offset))?;
    if let Ok(possible_header) = try_read_structure_header(reader) {
        println!("Possible header: {:?}", possible_header);
    }
    
    Ok(())
}

#[derive(Debug)]
struct PossibleHeader {
    field1: i32,
    field2: i32,
    field3: i32,
    field4: i32,
}

fn try_read_structure_header(reader: &mut BufReader<File>) -> Result<PossibleHeader, Box<dyn std::error::Error>> {
    Ok(PossibleHeader {
        field1: reader.read_i32::<LittleEndian>()?,
        field2: reader.read_i32::<LittleEndian>()?,
        field3: reader.read_i32::<LittleEndian>()?,
        field4: reader.read_i32::<LittleEndian>()?,
    })
}
