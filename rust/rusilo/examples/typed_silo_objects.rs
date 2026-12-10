#!/usr/bin/env cargo run --example typed_silo_objects
//! Example demonstrating typed Silo object conversion from PDB entries
//!
//! This example shows how to use the new typed Silo objects (QuadMesh, UcdMesh,
//! QuadVar, UcdVar) to convert PDB symbols to structured Rust data with
//! validation against Silo specification fields.

use byteorder::{LittleEndian, WriteBytesExt};
use rusilo::error::SiloResult;
use rusilo::pdb::{Endianness, PdbEntry, SymbolEntry};
use rusilo::silo_types::{
    FromPdbEntry, QuadMesh, QuadVar, SiloObject, SiloObjectConverter, SiloObjectType, UcdMesh,
    UcdVar,
};

/// Create a synthetic PDB entry for a QuadMesh
fn create_quad_mesh_entry() -> PdbEntry {
    let mut data = Vec::new();

    // Write QuadMesh structure:
    // ndims (i32), dims array, coord_sys (i32), datatype (i32), coordinate arrays
    data.write_i32::<LittleEndian>(3).unwrap(); // ndims = 3
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[0] = 4 nodes in x
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[1] = 4 nodes in y  
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[2] = 4 nodes in z
    data.write_i32::<LittleEndian>(0).unwrap(); // coord_sys = Cartesian
    data.write_i32::<LittleEndian>(3).unwrap(); // datatype = Double

    // Write coordinate arrays (64 nodes total = 4*4*4)
    // X coordinates
    for i in 0..64 {
        data.write_f64::<LittleEndian>((i % 4) as f64).unwrap();
    }
    // Y coordinates
    for i in 0..64 {
        data.write_f64::<LittleEndian>((i / 4 % 4) as f64).unwrap();
    }
    // Z coordinates
    for i in 0..64 {
        data.write_f64::<LittleEndian>((i / 16) as f64).unwrap();
    }

    PdbEntry {
        symbol: SymbolEntry {
            name: "test_quad_mesh".to_string(),
            type_id: SiloObjectType::DBQuadMesh as u32,
            data_size: data.len() as u64,
            data_offset: 0,
            checksum: 0,
            flags: 0,
        },
        data,
    }
}

/// Create a synthetic PDB entry for an UcdMesh
fn create_ucd_mesh_entry() -> PdbEntry {
    let mut data = Vec::new();

    // Write UcdMesh structure:
    // ndims (i32), nnodes (i32), nzones (i32), coord_sys (i32), datatype (i32), coordinate arrays
    data.write_i32::<LittleEndian>(3).unwrap(); // ndims = 3
    data.write_i32::<LittleEndian>(8).unwrap(); // nnodes = 8
    data.write_i32::<LittleEndian>(6).unwrap(); // nzones = 6 (example)
    data.write_i32::<LittleEndian>(0).unwrap(); // coord_sys = Cartesian
    data.write_i32::<LittleEndian>(3).unwrap(); // datatype = Double

    // Write coordinate arrays (8 nodes)
    let coords = [
        // X coordinates
        [0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        // Y coordinates
        [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0],
        // Z coordinates
        [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
    ];

    for dim_coords in &coords {
        for &coord in dim_coords {
            data.write_f64::<LittleEndian>(coord).unwrap();
        }
    }

    PdbEntry {
        symbol: SymbolEntry {
            name: "test_ucd_mesh".to_string(),
            type_id: SiloObjectType::DBUcdMesh as u32,
            data_size: data.len() as u64,
            data_offset: 0,
            checksum: 0,
            flags: 0,
        },
        data,
    }
}

/// Create a synthetic PDB entry for a QuadVar
fn create_quad_var_entry() -> PdbEntry {
    let mut data = Vec::new();

    // Write QuadVar structure:
    // ndims (i32), nvals (i32), dims array, centering (i32), datatype (i32),
    // meshname_len (i32), meshname, variable data arrays
    data.write_i32::<LittleEndian>(3).unwrap(); // ndims = 3
    data.write_i32::<LittleEndian>(1).unwrap(); // nvals = 1 (scalar)
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[0] = 4
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[1] = 4
    data.write_i32::<LittleEndian>(4).unwrap(); // dims[2] = 4
    data.write_i32::<LittleEndian>(0).unwrap(); // centering = NodeCentered
    data.write_i32::<LittleEndian>(3).unwrap(); // datatype = Double

    let meshname = "test_quad_mesh";
    data.write_i32::<LittleEndian>(meshname.len() as i32)
        .unwrap();
    data.extend_from_slice(meshname.as_bytes());

    // Write variable data (64 values for scalar field)
    for i in 0..64 {
        data.write_f64::<LittleEndian>(i as f64 * 0.1).unwrap(); // Some test data
    }

    PdbEntry {
        symbol: SymbolEntry {
            name: "test_quad_var".to_string(),
            type_id: SiloObjectType::DBQuadVar as u32,
            data_size: data.len() as u64,
            data_offset: 0,
            checksum: 0,
            flags: 0,
        },
        data,
    }
}

/// Create a synthetic PDB entry for an UcdVar
fn create_ucd_var_entry() -> PdbEntry {
    let mut data = Vec::new();

    // Write UcdVar structure:
    // nvals (i32), nels (i32), centering (i32), datatype (i32),
    // meshname_len (i32), meshname, variable data
    data.write_i32::<LittleEndian>(8).unwrap(); // nvals = 8 (one per node)
    data.write_i32::<LittleEndian>(8).unwrap(); // nels = 8
    data.write_i32::<LittleEndian>(0).unwrap(); // centering = NodeCentered
    data.write_i32::<LittleEndian>(3).unwrap(); // datatype = Double

    let meshname = "test_ucd_mesh";
    data.write_i32::<LittleEndian>(meshname.len() as i32)
        .unwrap();
    data.extend_from_slice(meshname.as_bytes());

    // Write variable data (8 values)
    for i in 0..8 {
        data.write_f64::<LittleEndian>(100.0 + i as f64 * 10.0)
            .unwrap();
    }

    PdbEntry {
        symbol: SymbolEntry {
            name: "test_ucd_var".to_string(),
            type_id: SiloObjectType::DBUcdVar as u32,
            data_size: data.len() as u64,
            data_offset: 0,
            checksum: 0,
            flags: 0,
        },
        data,
    }
}

/// Demonstrate conversion and validation of a QuadMesh
fn demo_quad_mesh_conversion() -> SiloResult<()> {
    println!("=== QuadMesh Conversion Demo ===");

    let entry = create_quad_mesh_entry();
    let endianness = Endianness::Little;

    println!("PDB Entry:");
    println!("  Name: {}", entry.symbol.name);
    println!(
        "  Type ID: {} ({})",
        entry.symbol.type_id,
        SiloObjectType::from_type_id(entry.symbol.type_id)
            .map(|t| t.name())
            .unwrap_or("Unknown")
    );
    println!("  Data size: {} bytes", entry.data.len());

    // Convert to typed QuadMesh
    let quad_mesh = QuadMesh::from_pdb_entry(&entry, endianness)?;

    println!("\nConverted QuadMesh:");
    println!("  Name: {}", quad_mesh.name);
    println!("  Dimensions: {}", quad_mesh.ndims);
    println!("  Dims: {:?}", quad_mesh.dims);
    println!("  Coordinate System: {:?}", quad_mesh.coord_sys);
    println!("  Data Type: {:?}", quad_mesh.datatype);
    println!("  Number of coordinate arrays: {}", quad_mesh.coords.len());

    for (i, coords) in quad_mesh.coords.iter().enumerate() {
        println!(
            "  Coord[{}] length: {} (first 5: {:?})",
            i,
            coords.len(),
            &coords[..5.min(coords.len())]
        );
    }

    // Validate dimensions
    let expected_nodes = quad_mesh.dims.iter().product::<i32>() as usize;
    assert_eq!(
        quad_mesh.coords[0].len(),
        expected_nodes,
        "Coordinate array length mismatch"
    );

    println!("  ✓ Validation passed");
    println!();
    Ok(())
}

/// Demonstrate conversion and validation of an UcdMesh  
fn demo_ucd_mesh_conversion() -> SiloResult<()> {
    println!("=== UcdMesh Conversion Demo ===");

    let entry = create_ucd_mesh_entry();
    let endianness = Endianness::Little;

    println!("PDB Entry:");
    println!("  Name: {}", entry.symbol.name);
    println!(
        "  Type ID: {} ({})",
        entry.symbol.type_id,
        SiloObjectType::from_type_id(entry.symbol.type_id)
            .map(|t| t.name())
            .unwrap_or("Unknown")
    );
    println!("  Data size: {} bytes", entry.data.len());

    // Convert to typed UcdMesh
    let ucd_mesh = UcdMesh::from_pdb_entry(&entry, endianness)?;

    println!("\nConverted UcdMesh:");
    println!("  Name: {}", ucd_mesh.name);
    println!("  Dimensions: {}", ucd_mesh.ndims);
    println!("  Nodes: {}", ucd_mesh.nnodes);
    println!("  Zones: {}", ucd_mesh.nzones);
    println!("  Coordinate System: {:?}", ucd_mesh.coord_sys);
    println!("  Data Type: {:?}", ucd_mesh.datatype);

    for (i, coords) in ucd_mesh.coords.iter().enumerate() {
        println!("  Coord[{}]: {:?}", i, coords);
    }

    // Validate node count
    assert_eq!(
        ucd_mesh.coords[0].len(),
        ucd_mesh.nnodes as usize,
        "Node count mismatch"
    );

    println!("  ✓ Validation passed");
    println!();
    Ok(())
}

/// Demonstrate conversion and validation of a QuadVar
fn demo_quad_var_conversion() -> SiloResult<()> {
    println!("=== QuadVar Conversion Demo ===");

    let entry = create_quad_var_entry();
    let endianness = Endianness::Little;

    println!("PDB Entry:");
    println!("  Name: {}", entry.symbol.name);
    println!(
        "  Type ID: {} ({})",
        entry.symbol.type_id,
        SiloObjectType::from_type_id(entry.symbol.type_id)
            .map(|t| t.name())
            .unwrap_or("Unknown")
    );
    println!("  Data size: {} bytes", entry.data.len());

    // Convert to typed QuadVar
    let quad_var = QuadVar::from_pdb_entry(&entry, endianness)?;

    println!("\nConverted QuadVar:");
    println!("  Name: {}", quad_var.name);
    println!("  Mesh: {}", quad_var.meshname);
    println!("  Dimensions: {}", quad_var.ndims);
    println!("  Dims: {:?}", quad_var.dims);
    println!("  Components: {}", quad_var.nvals);
    println!("  Centering: {:?}", quad_var.centering);
    println!("  Data Type: {:?}", quad_var.datatype);

    let total_elements = quad_var.dims.iter().product::<i32>() as usize;
    println!("  Expected elements per component: {}", total_elements);

    for (i, vals) in quad_var.vals.iter().enumerate() {
        println!(
            "  Component[{}] length: {} (first 5: {:?})",
            i,
            vals.len(),
            &vals[..5.min(vals.len())]
        );
    }

    // Validate data dimensions
    for vals in &quad_var.vals {
        assert_eq!(vals.len(), total_elements, "Variable data size mismatch");
    }

    println!("  ✓ Validation passed");
    println!();
    Ok(())
}

/// Demonstrate conversion and validation of an UcdVar
fn demo_ucd_var_conversion() -> SiloResult<()> {
    println!("=== UcdVar Conversion Demo ===");

    let entry = create_ucd_var_entry();
    let endianness = Endianness::Little;

    println!("PDB Entry:");
    println!("  Name: {}", entry.symbol.name);
    println!(
        "  Type ID: {} ({})",
        entry.symbol.type_id,
        SiloObjectType::from_type_id(entry.symbol.type_id)
            .map(|t| t.name())
            .unwrap_or("Unknown")
    );
    println!("  Data size: {} bytes", entry.data.len());

    // Convert to typed UcdVar
    let ucd_var = UcdVar::from_pdb_entry(&entry, endianness)?;

    println!("\nConverted UcdVar:");
    println!("  Name: {}", ucd_var.name);
    println!("  Mesh: {}", ucd_var.meshname);
    println!("  Values: {}", ucd_var.nvals);
    println!("  Elements: {}", ucd_var.nels);
    println!("  Centering: {:?}", ucd_var.centering);
    println!("  Data Type: {:?}", ucd_var.datatype);
    println!("  Data: {:?}", ucd_var.vals);

    // Validate data size
    assert_eq!(
        ucd_var.vals.len(),
        ucd_var.nvals as usize,
        "Value count mismatch"
    );

    println!("  ✓ Validation passed");
    println!();
    Ok(())
}

/// Demonstrate the high-level converter
fn demo_object_converter() -> SiloResult<()> {
    println!("=== SiloObjectConverter Demo ===");

    let entries = vec![
        create_quad_mesh_entry(),
        create_ucd_mesh_entry(),
        create_quad_var_entry(),
        create_ucd_var_entry(),
    ];

    let endianness = Endianness::Little;

    for entry in entries {
        println!(
            "Converting entry: {} (type {})",
            entry.symbol.name, entry.symbol.type_id
        );

        match SiloObjectConverter::convert_entry(&entry, endianness) {
            Ok(silo_obj) => {
                println!(
                    "  ✓ Converted to: {} ({})",
                    silo_obj.name(),
                    silo_obj.type_name()
                );

                // Demonstrate type-specific access
                match silo_obj {
                    SiloObject::QuadMesh(mesh) => {
                        println!(
                            "    QuadMesh: {} dims, {} coord arrays",
                            mesh.ndims,
                            mesh.coords.len()
                        );
                    }
                    SiloObject::UcdMesh(mesh) => {
                        println!("    UcdMesh: {} nodes, {} zones", mesh.nnodes, mesh.nzones);
                    }
                    SiloObject::QuadVar(var) => {
                        println!(
                            "    QuadVar: {} components on mesh '{}'",
                            var.nvals, var.meshname
                        );
                    }
                    SiloObject::UcdVar(var) => {
                        println!(
                            "    UcdVar: {} values on mesh '{}'",
                            var.nvals, var.meshname
                        );
                    }
                }
            }
            Err(e) => {
                println!("  ✗ Conversion failed: {}", e);
            }
        }
        println!();
    }

    Ok(())
}

/// Test validation and error handling
fn demo_validation_and_errors() -> SiloResult<()> {
    println!("=== Validation and Error Handling Demo ===");

    // Test invalid type_id
    let invalid_entry = PdbEntry {
        symbol: SymbolEntry {
            name: "invalid_object".to_string(),
            type_id: 999, // Invalid type
            data_size: 0,
            data_offset: 0,
            checksum: 0,
            flags: 0,
        },
        data: Vec::new(),
    };

    match SiloObjectConverter::convert_entry(&invalid_entry, Endianness::Little) {
        Err(e) => println!("✓ Correctly rejected invalid type: {}", e),
        Ok(_) => println!("✗ Should have rejected invalid type"),
    }

    // Test truncated data
    let mut truncated_entry = create_quad_mesh_entry();
    truncated_entry.data.truncate(10); // Not enough data

    match QuadMesh::from_pdb_entry(&truncated_entry, Endianness::Little) {
        Err(e) => println!("✓ Correctly rejected truncated data: {}", e),
        Ok(_) => println!("✗ Should have rejected truncated data"),
    }

    // Test wrong object type for conversion
    let quad_entry = create_quad_mesh_entry();
    match UcdMesh::from_pdb_entry(&quad_entry, Endianness::Little) {
        Err(e) => println!("✓ Correctly rejected type mismatch: {}", e),
        Ok(_) => println!("✗ Should have rejected type mismatch"),
    }

    println!();
    Ok(())
}

fn main() -> SiloResult<()> {
    println!("Typed Silo Objects Demo");
    println!("=======================");
    println!();

    demo_quad_mesh_conversion()?;
    demo_ucd_mesh_conversion()?;
    demo_quad_var_conversion()?;
    demo_ucd_var_conversion()?;
    demo_object_converter()?;
    demo_validation_and_errors()?;

    println!("All demonstrations completed successfully!");
    println!("\nKey Features Demonstrated:");
    println!("• PDB symbol to typed Silo object conversion");
    println!("• Endian-aware binary data reading");
    println!("• Specification field validation (dims, coords, dtype)");
    println!("• Type safety and error handling");
    println!("• High-level converter for automatic type detection");

    Ok(())
}
