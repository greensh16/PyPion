//! Core data objects and structures for Silo files.
//!
//! This module contains the main data structures used to represent objects
//! stored in Silo files, including meshes, variables, materials, and metadata.

pub mod material;
pub mod mesh;
pub mod var;

use crate::error::SiloResult;
use crate::pdb::PdbFile;
use std::collections::HashMap;

/// Core trait for objects that can be read from a Silo file.
///
/// This trait provides a common interface for reading different types of
/// objects from the underlying PDB file format.
pub trait ReadableObject: Sized {
    /// Reads an object from a PDB file by name.
    ///
    /// # Arguments
    ///
    /// * `pdb` - The PDB file to read from
    /// * `name` - The name of the object to read
    ///
    /// # Returns
    ///
    /// A `SiloResult` containing the object or an error.
    fn read_from_pdb(pdb: &PdbFile, name: &str) -> SiloResult<Self>;

    /// Gets the name of this object.
    fn name(&self) -> &str;

    /// Gets the type of this object as a string.
    fn object_type(&self) -> &str;
}

/// Metadata information about a Silo file.
///
/// Contains general information about the file format, version,
/// creation time, and other file-level metadata.
#[derive(Clone, Debug)]
pub struct Metadata {
    /// File version. An empty string indicates an unavailable version.
    pub version: String,
    /// Title or description of the file. May be empty if unavailable.
    pub title: String,
    /// Creation timestamp
    pub created: Option<String>,
    /// Software that created the file
    pub creator: Option<String>,
    /// Number of spatial dimensions, or zero if unavailable or ambiguous.
    pub dimensions: u32,
    /// Number of domains/blocks, or zero if unavailable or ambiguous.
    pub num_domains: u32,
    /// Additional custom metadata
    pub custom_fields: HashMap<String, String>,
}

impl Metadata {
    /// Creates a new metadata structure with default values.
    pub fn new() -> Self {
        Metadata {
            version: "1.0".to_string(),
            title: "Untitled Silo File".to_string(),
            created: None,
            creator: None,
            dimensions: 3,
            num_domains: 1,
            custom_fields: HashMap::new(),
        }
    }

    /// Creates a new metadata structure with specified values.
    pub fn with_fields(
        version: String,
        title: String,
        custom_fields: HashMap<String, String>,
    ) -> Self {
        Metadata {
            version,
            title,
            created: None,
            creator: None,
            dimensions: 3,
            num_domains: 1,
            custom_fields,
        }
    }

    /// Creates metadata from a PDB file.
    pub fn from_pdb(pdb: &PdbFile) -> SiloResult<Self> {
        // In a real implementation, this would read actual metadata from the PDB
        let mut metadata = Self::new();

        // Try to read standard metadata fields
        if pdb.contains_object("file_title") {
            metadata.title = pdb.read_string("file_title").unwrap_or_default();
        }

        if pdb.contains_object("file_version") {
            metadata.version = pdb.read_string("file_version").unwrap_or_default();
        }

        if pdb.contains_object("creation_time") {
            metadata.created = Some(pdb.read_string("creation_time").unwrap_or_default());
        }

        if pdb.contains_object("creator") {
            metadata.creator = Some(pdb.read_string("creator").unwrap_or_default());
        }

        if pdb.contains_object("dimensions") {
            metadata.dimensions = pdb.read_integer("dimensions").unwrap_or(3) as u32;
        }

        if pdb.contains_object("num_domains") {
            metadata.num_domains = pdb.read_integer("num_domains").unwrap_or(1) as u32;
        }

        Ok(metadata)
    }

    /// Gets the file format version.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Gets the file title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Gets the creation timestamp, if available.
    pub fn created(&self) -> Option<&str> {
        self.created.as_deref()
    }

    /// Gets the creator software name, if available.
    pub fn creator(&self) -> Option<&str> {
        self.creator.as_deref()
    }

    /// Gets the number of spatial dimensions.
    pub fn dimensions(&self) -> u32 {
        self.dimensions
    }

    /// Gets the number of domains/blocks in the file.
    pub fn num_domains(&self) -> u32 {
        self.num_domains
    }

    /// Gets a custom metadata field by name.
    pub fn get_custom_field(&self, name: &str) -> Option<&str> {
        self.custom_fields.get(name).map(|s| s.as_str())
    }

    /// Sets a custom metadata field.
    pub fn set_custom_field(&mut self, name: String, value: String) {
        self.custom_fields.insert(name, value);
    }
}

impl Default for Metadata {
    fn default() -> Self {
        Self::new()
    }
}

// Re-export public types from submodules
pub use material::Material;
pub use mesh::Mesh;
pub use var::Variable;
