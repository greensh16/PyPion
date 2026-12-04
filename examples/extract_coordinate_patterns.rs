use rusilo::SiloFile;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use byteorder::{LittleEndian, ReadBytesExt};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let silo_path = "BN_grad/BN_grad_level00_0000.00474000.silo";
    
    println!("=== Extracting Coordinate Patterns from Real Silo File ===");
    println!("File: {}", silo_path);
    
    // Open the file and try to extract coordinate-like data
    if let Ok(file) = File::open(silo_path) {
        let mut reader = BufReader::new(file);
        
        // Based on our analysis, mesh data starts around 0x1000
        // Let's try to find coordinate array patterns
        
        let mesh_offset = 0x1000u64;
        println!("\nScanning mesh region starting at offset 0x{:x}", mesh_offset);
        
        // Try different offsets within the mesh region to find coordinate arrays
        let scan_offsets = [
            mesh_offset,
            mesh_offset + 0x100,   // Skip potential header
            mesh_offset + 0x1000,  // Skip larger header
            mesh_offset + 0x2000,  // Different section
            mesh_offset + 0x4000,  // Even further
        ];
        
        for &offset in &scan_offsets {
            println!("\n--- Scanning at offset 0x{:x} ---", offset);
            
            // Try to extract what looks like coordinate data
            if let Some(coords) = extract_coordinate_candidates(&mut reader, offset, 100)? {
                println!("Found {} potential coordinate values:", coords.len());
                
                // Analyze the coordinate candidates
                let (min_val, max_val) = coords.iter().fold((f64::MAX, f64::MIN), |(min, max), &val| {
                    (min.min(val), max.max(val))
                });
                
                println!("  Range: {:.6} to {:.6}", min_val, max_val);
                
                // Show some sample values
                let sample_size = coords.len().min(10);
                println!("  Sample: {:?}", &coords[..sample_size]);
                
                // Check if this looks like spatial coordinates
                if looks_like_coordinates(&coords) {
                    println!("  *** This looks like coordinate data! ***");
                    
                    // Try to identify if it's X, Y, or Z coordinates
                    analyze_coordinate_axis(&coords);
                }
            }
        }
        
        // Also try some larger jumps to find different coordinate arrays
        println!("\n--- Looking for separate coordinate arrays ---");
        for i in 0..5 {
            let offset = mesh_offset + i * 100000; // Jump by 100KB chunks
            
            if let Some(coords) = extract_coordinate_candidates(&mut reader, offset, 50)? {
                if looks_like_coordinates(&coords) {
                    let (min_val, max_val) = coords.iter().fold((f64::MAX, f64::MIN), |(min, max), &val| {
                        (min.min(val), max.max(val))
                    });
                    println!("Offset 0x{:x}: {} coords, range {:.3} to {:.3}", 
                             offset, coords.len(), min_val, max_val);
                }
            }
        }
    }
    
    Ok(())
}

fn extract_coordinate_candidates(
    reader: &mut BufReader<File>, 
    offset: u64, 
    count: usize
) -> Result<Option<Vec<f64>>, Box<dyn std::error::Error>> {
    reader.seek(SeekFrom::Start(offset))?;
    
    let mut candidates = Vec::new();
    let mut consecutive_failures = 0;
    
    for _ in 0..count {
        match reader.read_f64::<LittleEndian>() {
            Ok(val) => {
                // Filter for values that could be coordinates
                if val.is_finite() && val.abs() < 1e6 && val.abs() > 1e-10 {
                    candidates.push(val);
                    consecutive_failures = 0;
                } else {
                    consecutive_failures += 1;
                    if consecutive_failures > 10 {
                        break; // Too many bad values, probably not coordinate data
                    }
                }
            },
            Err(_) => {
                consecutive_failures += 1;
                if consecutive_failures > 5 {
                    break;
                }
            }
        }
    }
    
    if candidates.len() >= 10 {
        Ok(Some(candidates))
    } else {
        Ok(None)
    }
}

fn looks_like_coordinates(coords: &[f64]) -> bool {
    if coords.len() < 10 {
        return false;
    }
    
    // Calculate some statistics
    let mean = coords.iter().sum::<f64>() / coords.len() as f64;
    let variance = coords.iter()
        .map(|&x| (x - mean).powi(2))
        .sum::<f64>() / coords.len() as f64;
    let std_dev = variance.sqrt();
    
    // Check if values are in reasonable ranges for coordinates
    let (min_val, max_val) = coords.iter().fold((f64::MAX, f64::MIN), |(min, max), &val| {
        (min.min(val), max.max(val))
    });
    
    // Coordinates should:
    // 1. Be in a reasonable range (not too huge, not too tiny)
    // 2. Have reasonable variation (not all the same)
    // 3. Be well-behaved (finite, not mostly zeros)
    
    let range = max_val - min_val;
    let reasonable_range = range > 1e-6 && range < 1e6;
    let reasonable_magnitude = min_val.abs() < 1e6 && max_val.abs() < 1e6;
    let has_variation = std_dev > 1e-8;
    let mostly_finite = coords.iter().all(|&x| x.is_finite());
    
    reasonable_range && reasonable_magnitude && has_variation && mostly_finite
}

fn analyze_coordinate_axis(coords: &[f64]) {
    let (min_val, max_val) = coords.iter().fold((f64::MAX, f64::MIN), |(min, max), &val| {
        (min.min(val), max.max(val))
    });
    
    let range = max_val - min_val;
    
    // Make some guesses about which axis this might be
    if min_val >= -0.1 && max_val <= 10.0 && range > 1.0 {
        println!("  -> Looks like X or Y coordinates (spatial extent ~{:.2})", range);
    } else if min_val >= -0.1 && max_val <= 2.0 && range > 0.1 {
        println!("  -> Looks like Z coordinates (vertical extent ~{:.2})", range);
    } else if range > 0.01 && range < 100.0 {
        println!("  -> Generic spatial coordinates (extent ~{:.2})", range);
    }
    
    // Check for monotonic patterns (like structured grid coordinates)
    let is_increasing = coords.windows(2).all(|w| w[1] >= w[0]);
    let is_decreasing = coords.windows(2).all(|w| w[1] <= w[0]);
    
    if is_increasing {
        println!("  -> Values are monotonically increasing (structured grid?)");
    } else if is_decreasing {
        println!("  -> Values are monotonically decreasing");
    } else {
        println!("  -> Values have mixed ordering (unstructured or complex grid)");
    }
}
