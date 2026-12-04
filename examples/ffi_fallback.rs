//! Example demonstrating FFI fallback to libsilo.
//!
//! This example shows how to use the FFI backend to access libsilo functionality
//! when the pure Rust parser doesn't support certain features.
//!
//! # Building
//!
//! This example requires the 'ffi' feature to be enabled:
//! ```bash
//! cargo run --example ffi_fallback --features ffi
//! ```
//!
//! # Requirements
//!
//! - libsilo development libraries must be installed
//! - Set SILO_LIB_DIR and SILO_INCLUDE_DIR environment variables if libsilo
//!   is not in standard locations

#[cfg(feature = "ffi")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use rusilo::{FfiBackedSiloFile, ReadableObject};

    println!("FFI Fallback Example");
    println!("====================");

    // Try to open a Silo file using the FFI backend
    let path = std::env::args_os()
        .nth(1)
        .unwrap_or_else(|| "tests/fixtures/rectilinear.silo".into());
    match FfiBackedSiloFile::open(path) {
        Ok(silo_file) => {
            println!("Successfully opened Silo file using libsilo FFI");
            println!("File path: {}", silo_file.file_path());

            // Display metadata
            let metadata = silo_file.metadata();
            println!("Silo version: {}", metadata.version());
            println!("File title: {}", metadata.title());

            // List available objects
            let meshes = silo_file.list_meshes();
            let variables = silo_file.list_variables();
            let materials = silo_file.list_materials();

            println!("\nAvailable objects:");
            println!("- Meshes ({}): {:?}", meshes.len(), meshes);
            println!("- Variables ({}): {:?}", variables.len(), variables);
            println!("- Materials ({}): {:?}", materials.len(), materials);

            // Try to read a mesh
            if let Some(mesh_name) = meshes.first() {
                match silo_file.get_mesh(mesh_name) {
                    Ok(mesh) => {
                        println!("\nSuccessfully read mesh '{}':", mesh.name());
                        println!("- Type: {:?}", mesh.mesh_type());
                        println!("- Dimensions: {}", mesh.dimensions());
                        println!("- Nodes: {}", mesh.num_nodes());
                        println!("- Elements: {}", mesh.num_elements());
                    }
                    Err(e) => {
                        println!("Failed to read mesh '{}': {}", mesh_name, e);
                    }
                }
            }

            // Try to read a variable
            if let Some(var_name) = variables.first() {
                match silo_file.get_variable(var_name) {
                    Ok(variable) => {
                        println!("\nSuccessfully read variable '{}':", variable.name());
                        println!("- Type: {:?}", variable.var_type());
                        println!("- Data type: {:?}", variable.data_type());
                        println!("- Length: {}", variable.len());
                        println!("- Components: {}", variable.num_components());
                        if let (Some(min), Some(max)) = (variable.min_value(), variable.max_value())
                        {
                            println!("- Range: [{}, {}]", min, max);
                        }
                    }
                    Err(e) => {
                        println!("Failed to read variable '{}': {}", var_name, e);
                    }
                }
            }

            // Try to read a material
            if let Some(mat_name) = materials.first() {
                match silo_file.get_material(mat_name) {
                    Ok(material) => {
                        println!("\nSuccessfully read material '{}':", material.name());
                        println!("- Species: {}", material.num_species());
                        println!("- Zones: {}", material.num_zones());
                        println!("- Mixed materials: {}", material.mixed_materials());
                    }
                    Err(e) => {
                        println!("Failed to read material '{}': {}", mat_name, e);
                    }
                }
            }
        }
        Err(e) => {
            println!("Failed to open Silo file with FFI backend: {}", e);
            println!("\nThis could be due to:");
            println!("- libsilo not being installed");
            println!("- Missing development headers");
            println!("- File not existing");
            println!("\nTo install libsilo on Ubuntu/Debian: sudo apt-get install libsilo-dev");
            println!("To install libsilo on macOS: brew install silo");
            println!("Or set SILO_LIB_DIR and SILO_INCLUDE_DIR environment variables");
        }
    }

    Ok(())
}

#[cfg(not(feature = "ffi"))]
fn main() {
    println!("FFI Fallback Example");
    println!("====================");
    println!("This example requires the 'ffi' feature to be enabled.");
    println!("Run with: cargo run --example ffi_fallback --features ffi");
}
