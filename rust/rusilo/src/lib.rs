//! # Rusilo
//!
//! A Rust library for reading and manipulating Silo files.
//!
//! Silo is a library for reading and writing a wide variety of scientific data to binary,
//! disk files. This crate provides a Rust interface for working with Silo files.
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use rusilo::{SiloFile, SiloError, ReadableObject};
//!
//! fn main() -> Result<(), SiloError> {
//!     // Open a Silo file
//!     let silo_file = SiloFile::open("example.silo")?;
//!
//!     // Access metadata
//!     let metadata = silo_file.metadata();
//!     println!("Silo file version: {}", metadata.version());
//!
//!     // List available objects
//!     let meshes = silo_file.list_meshes();
//!     let variables = silo_file.list_variables();
//!
//!     // Get specific objects by name
//!     if let Some(mesh_name) = meshes.first() {
//!         let mesh = silo_file.get_mesh(mesh_name)?;
//!         println!("Mesh '{}' has {} nodes", mesh.name(), mesh.num_nodes());
//!     }
//!
//!     if let Some(var_name) = variables.first() {
//!         let variable = silo_file.get_variable(var_name)?;
//!         println!("Variable '{}' has {} values", variable.name(), variable.len());
//!     }
//!
//!     Ok(())
//! }
//! ```

pub mod error;
pub mod file;
pub mod multiblock;
pub mod objects;
pub mod pdb;
pub mod pdb_parser;
pub mod real_silo;
pub mod silo_types;
pub mod streaming;
pub mod utils;

#[cfg(feature = "ffi")]
pub mod ffi;
#[cfg(feature = "ffi")]
pub mod ffi_file;

#[cfg(feature = "rusilo-py")]
pub mod python;

// Re-export main types for convenience
pub use error::{SiloError, SiloResult};
pub use file::{FileFormat, SiloFile};
pub use multiblock::{GridSelection, PlanePosition, RectilinearGrid};
pub use objects::{Metadata, ReadableObject, material::Material, mesh::Mesh, var::Variable};
pub use silo_types::{
    BinaryReader, Centering, CoordSystem, FromPdbEntry, QuadMesh, QuadVar, SiloDataType,
    SiloObject, SiloObjectConverter, SiloObjectType, UcdMesh, UcdVar,
};
pub use streaming::{ObjectInfo, SiloFileSummary, StreamingSiloParser};

// Re-export FFI types when feature is enabled
#[cfg(feature = "ffi")]
pub use ffi_file::FfiBackedSiloFile;

// Re-export Python module when feature is enabled
#[cfg(feature = "rusilo-py")]
pub use python::*;

#[cfg(test)]
mod tests {

    #[test]
    fn it_works() {
        // Basic smoke test
        assert_eq!(2 + 2, 4);
    }
}
