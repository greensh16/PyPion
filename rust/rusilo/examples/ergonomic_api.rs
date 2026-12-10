#!/usr/bin/env cargo run --example ergonomic_api
//! Ergonomic SiloFile API demonstration
//!
//! This example demonstrates the new ergonomic API for the SiloFile struct,
//! showcasing the improved method names and comprehensive documentation.
//!
//! Usage: cargo run --example ergonomic_api -- [FILE_PATH]

use rusilo::{ReadableObject, SiloError, SiloFile};
use std::env;

fn main() -> Result<(), SiloError> {
    let args: Vec<String> = env::args().collect();

    // Use command-line argument or default test file
    let file_path = if args.len() > 1 {
        &args[1]
    } else {
        "tests/fixtures/rectilinear.silo"
    };

    println!("=== Rusilo Ergonomic API Demonstration ===");
    println!("File: {}", file_path);
    println!();

    // Open a Silo file using the new ergonomic API
    println!("Opening Silo file...");
    let silo_file = match SiloFile::open(file_path) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("Failed to open file '{}': {}", file_path, e);
            eprintln!();
            eprintln!("Note: This example uses placeholder implementations.");
            eprintln!("The actual file may not exist or be in the expected format.");
            return Err(e);
        }
    };

    println!("✓ Successfully opened Silo file");
    println!();

    // Access file metadata
    println!("=== File Metadata ===");
    let metadata = silo_file.metadata();
    println!("Version: {}", metadata.version());
    println!("Title: {}", metadata.title());
    println!("Dimensions: {}", metadata.dimensions());
    println!("Number of domains: {}", metadata.num_domains());

    if let Some(created) = metadata.created() {
        println!("Created: {}", created);
    }

    if let Some(creator) = metadata.creator() {
        println!("Creator: {}", creator);
    }
    println!();

    // List available objects
    println!("=== Available Objects ===");

    let mesh_names = silo_file.list_meshes();
    println!("Meshes ({}): {:?}", mesh_names.len(), mesh_names);

    let variable_names = silo_file.list_variables();
    println!("Variables ({}): {:?}", variable_names.len(), variable_names);

    let material_names = silo_file.list_materials();
    println!("Materials ({}): {:?}", material_names.len(), material_names);
    println!();

    // Demonstrate mesh access
    if let Some(mesh_name) = mesh_names.first() {
        println!("=== Mesh Analysis: '{}' ===", mesh_name);

        match silo_file.get_mesh(mesh_name) {
            Ok(mesh) => {
                println!("✓ Successfully loaded mesh");
                println!("  Name: {}", mesh.name());
                println!("  Type: {:?}", mesh.mesh_type());
                println!("  Dimensions: {}", mesh.dimensions());
                println!("  Nodes: {}", mesh.num_nodes());
                println!("  Elements: {}", mesh.num_elements());
                println!("  Zones: {}", mesh.num_zones());

                if let Some(dims) = mesh.mesh_dims() {
                    println!("  Mesh dimensions: {:?}", dims);
                }

                let coords = mesh.coordinates();
                if !coords.is_empty() {
                    println!(
                        "  Coordinate arrays: {} (with {} points each)",
                        coords.len(),
                        coords[0].len()
                    );
                }

                // Validate mesh consistency
                match mesh.validate() {
                    Ok(()) => println!("  ✓ Mesh data is valid"),
                    Err(e) => println!("  ⚠ Mesh validation warning: {}", e),
                }
            }
            Err(e) => println!("✗ Failed to load mesh: {}", e),
        }
        println!();
    }

    // Demonstrate variable access
    if let Some(variable_name) = variable_names.first() {
        println!("=== Variable Analysis: '{}' ===", variable_name);

        match silo_file.get_variable(variable_name) {
            Ok(variable) => {
                println!("✓ Successfully loaded variable");
                println!("  Name: {}", variable.name());
                println!("  Type: {:?}", variable.var_type());
                println!("  Centering: {:?}", variable.centering());
                println!("  Data type: {:?}", variable.data_type());
                println!("  Mesh: {}", variable.mesh_name());
                println!("  Components: {}", variable.num_components());
                println!("  Data points: {}", variable.len());

                if let Some(units) = variable.units() {
                    println!("  Units: {}", units);
                }

                if let Some(min_val) = variable.min_value() {
                    println!("  Min value: {:.6}", min_val);
                }

                if let Some(max_val) = variable.max_value() {
                    println!("  Max value: {:.6}", max_val);
                }

                // Demonstrate data access
                if let Some(data) = variable.as_f64_slice() {
                    println!("  ✓ Direct f64 access available");
                    let sample_size = data.len().min(5);
                    if sample_size > 0 {
                        println!("  First {} values: {:?}", sample_size, &data[..sample_size]);
                    }
                } else {
                    println!("  Data requires type conversion (use as_f64() method)");
                    let converted_data = variable.as_f64();
                    let sample_size = converted_data.len().min(5);
                    if sample_size > 0 {
                        println!(
                            "  First {} values: {:?}",
                            sample_size,
                            &converted_data[..sample_size]
                        );
                    }
                }

                // Validate variable consistency
                match variable.validate() {
                    Ok(()) => println!("  ✓ Variable data is valid"),
                    Err(e) => println!("  ⚠ Variable validation warning: {}", e),
                }
            }
            Err(e) => println!("✗ Failed to load variable: {}", e),
        }
        println!();
    }

    // Demonstrate material access
    if let Some(material_name) = material_names.first() {
        println!("=== Material Analysis: '{}' ===", material_name);

        match silo_file.get_material(material_name) {
            Ok(material) => {
                println!("✓ Successfully loaded material");
                println!("  Name: {}", material.name());
                println!("  Mesh: {}", material.mesh_name());
                println!("  Species: {}", material.num_species());
                println!("  Materials: {}", material.num_materials());
                println!("  Zones: {}", material.num_zones());
                println!("  Mixed materials: {}", material.mixed_materials());

                let species = material.species_names();
                if !species.is_empty() {
                    println!("  Species names: {:?}", species);
                }

                let properties = material.properties();
                if !properties.is_empty() {
                    println!(
                        "  Available properties: {:?}",
                        properties.keys().collect::<Vec<_>>()
                    );
                }

                // Show volume fractions summary
                let fractions = material.volume_fractions();
                if !fractions.is_empty() {
                    println!(
                        "  Volume fraction arrays: {} species × {} zones",
                        fractions.len(),
                        fractions.get(0).map(|v| v.len()).unwrap_or(0)
                    );
                }

                // Validate material consistency
                match material.validate() {
                    Ok(()) => println!("  ✓ Material data is valid"),
                    Err(e) => println!("  ⚠ Material validation warning: {}", e),
                }
            }
            Err(e) => println!("✗ Failed to load material: {}", e),
        }
        println!();
    }

    // Demonstrate object existence checking
    println!("=== Object Queries ===");
    let test_names = ["nonexistent_mesh", "missing_var", "fake_material"];
    for name in &test_names {
        if silo_file.contains_object(name) {
            println!("✓ Object '{}' exists", name);
        } else {
            println!("✗ Object '{}' not found", name);
        }
    }
    println!();

    // Show all objects summary
    match silo_file.list_all_objects() {
        Ok(all_objects) => {
            println!("=== All Objects Summary ===");
            println!("Total objects in file: {}", all_objects.len());

            let mut type_counts = std::collections::HashMap::new();
            for object_type in all_objects.values() {
                *type_counts.entry(object_type).or_insert(0) += 1;
            }

            for (obj_type, count) in &type_counts {
                println!("  {}: {}", obj_type, count);
            }
        }
        Err(e) => println!("Failed to list all objects: {}", e),
    }

    println!();
    println!("=== API Demonstration Complete ===");
    println!();
    println!("This example demonstrates the ergonomic API with methods:");
    println!("  • SiloFile::open() - Opens files with clear error handling");
    println!("  • get_mesh()/get_variable()/get_material() - Intuitive object access");
    println!("  • Comprehensive documentation with rustdoc examples");
    println!("  • Type-safe error handling with SiloError");
    println!("  • Rich metadata and validation methods");

    Ok(())
}
