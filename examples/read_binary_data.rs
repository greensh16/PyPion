use rusilo::{SiloFile, objects::var::VariableData};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let silo_path = "BN_grad/BN_grad_level00_0000.00474000.silo";
    
    println!("=== Binary Data Reading Demo ===");
    println!("Opening Silo file: {}", silo_path);
    
    // First, let's use the high-level API to get basic info
    match SiloFile::open(silo_path) {
        Ok(silo_file) => {
            println!("\n--- High-level file info ---");
            println!("File format detected: {:?}", silo_file.format());
            
            let meshes = silo_file.list_meshes();
            let variables = silo_file.list_variables();
            
            println!("Found {} meshes: {:?}", meshes.len(), meshes);
            println!("Found {} variables: {:?}", variables.len(), variables);
            
            // Try to get a mesh and variable
            if !meshes.is_empty() {
                match silo_file.get_mesh(&meshes[0]) {
                    Ok(mesh) => {
                        println!("\n--- Mesh '{}' info ---", meshes[0]);
                        println!("Type: {:?}", mesh.mesh_type());
                        println!("Dimensions: {}", mesh.dimensions());
                        println!("Has coordinates: {}", mesh.has_coordinates());
                        if mesh.has_coordinates() {
                            let coords = mesh.coordinates();
                            println!("Coordinate arrays: {}", coords.len());
                            for (i, coord_array) in coords.iter().enumerate() {
                                println!("  Coord[{}]: {} points (sample: {:.3}...{:.3})", 
                                    i, coord_array.len(), 
                                    coord_array.get(0).unwrap_or(&0.0),
                                    coord_array.get(coord_array.len()-1).unwrap_or(&0.0));
                            }
                        }
                    },
                    Err(e) => println!("Failed to read mesh '{}': {}", meshes[0], e),
                }
            }
            
            if !variables.is_empty() {
                match silo_file.get_variable(&variables[0]) {
                    Ok(variable) => {
                        println!("\n--- Variable '{}' info ---", variables[0]);
                        println!("Type: {:?}", variable.var_type());
                        println!("Centering: {:?}", variable.centering());
                        println!("Data type: {:?}", variable.data_type());
                        println!("Components: {}", variable.num_components());
                        println!("Units: {:?}", variable.units());
                        
                        let data = variable.data();
                        match data {
                            VariableData::Float64(values) => {
                                println!("Data points: {}", values.len());
                                if !values.is_empty() {
                                    println!("Range: {:.3} to {:.3}", 
                                        values.iter().copied().fold(f64::INFINITY, f64::min),
                                        values.iter().copied().fold(f64::NEG_INFINITY, f64::max));
                                    println!("Sample values: {:?}", &values[..values.len().min(5)]);
                                }
                            },
                            _ => println!("Data type: {:?}", data),
                        }
                    },
                    Err(e) => println!("Failed to read variable '{}': {}", variables[0], e),
                }
            }
        },
        Err(e) => {
            println!("Failed to open Silo file: {}", e);
        }
    }
    
    // Now let's try some low-level binary reading
    println!("\n=== Low-level Binary Reading ===");
    
    match File::open(silo_path) {
        Ok(file) => {
            let mut reader = BufReader::new(file);
            
            // Read and display the magic signature
            let mut magic = [0u8; 12];
            reader.read_exact(&mut magic)?;
            println!("Magic signature: {:?}", std::str::from_utf8(&magic).unwrap_or("(binary)"));
            
            // Try to read some header information
            let mut header_bytes = [0u8; 64];
            reader.read_exact(&mut header_bytes)?;
            
            println!("Header bytes (first 16): {:02x?}", &header_bytes[..16]);
            
            // Try to find interesting patterns in the first few KB
            reader.seek(SeekFrom::Start(0))?;
            let mut sample_data = vec![0u8; 1024];
            reader.read_exact(&mut sample_data)?;
            
            println!("\nSearching for patterns in first 1KB...");
            
            // Look for ASCII strings (potential object names)
            let mut strings = Vec::new();
            let mut current_string = Vec::new();
            
            for &byte in &sample_data {
                if byte.is_ascii() && (byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' || byte == b'/') {
                    current_string.push(byte);
                } else {
                    if current_string.len() >= 3 {
                        if let Ok(s) = String::from_utf8(current_string.clone()) {
                            strings.push(s);
                        }
                    }
                    current_string.clear();
                }
            }
            
            if !strings.is_empty() {
                println!("Found potential object names:");
                for s in &strings[..strings.len().min(10)] {
                    println!("  '{}'", s);
                }
            }
            
            // Look for floating point patterns (coordinates, variables)
            reader.seek(SeekFrom::Start(256))?; // Skip header
            let mut float_samples = Vec::new();
            
            for _ in 0..20 {
                let mut bytes = [0u8; 8];
                if reader.read_exact(&mut bytes).is_ok() {
                    let value = f64::from_le_bytes(bytes);
                    if value.is_finite() && value.abs() < 1e10 && value.abs() > 1e-10 {
                        float_samples.push(value);
                    }
                }
            }
            
            if !float_samples.is_empty() {
                println!("\nFound potential floating point values:");
                for (i, value) in float_samples.iter().enumerate() {
                    println!("  {}: {:.6}", i, value);
                }
            }
            
        },
        Err(e) => println!("Failed to open file for low-level reading: {}", e),
    }
    
    Ok(())
}
