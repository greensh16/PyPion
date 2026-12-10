//! Streaming parser for large Silo files.
//!
//! This module provides efficient streaming access to Silo files, particularly
//! useful for large files (like the 1.7 GB test data) where loading everything
//! into memory would be impractical.

use crate::error::SiloResult;
use crate::pdb::{PdbReader, SymbolEntry};
use crate::silo_types::SiloObjectType;
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

/// Summary information about a Silo file
#[derive(Debug, Clone)]
pub struct SiloFileSummary {
    /// File path
    pub file_path: String,
    /// Total number of objects
    pub total_objects: u32,
    /// File size in bytes
    pub file_size: u64,
    /// Objects grouped by type
    pub object_counts: HashMap<String, u32>,
    /// Names of all mesh objects
    pub mesh_names: Vec<String>,
    /// Names of all variable objects
    pub variable_names: Vec<String>,
    /// Names of all material objects
    pub material_names: Vec<String>,
    /// Names of other object types
    pub other_objects: HashMap<String, Vec<String>>,
}

impl SiloFileSummary {
    /// Create a new empty summary
    pub fn new(file_path: String, file_size: u64) -> Self {
        Self {
            file_path,
            total_objects: 0,
            file_size,
            object_counts: HashMap::new(),
            mesh_names: Vec::new(),
            variable_names: Vec::new(),
            material_names: Vec::new(),
            other_objects: HashMap::new(),
        }
    }

    /// Add an object to the summary
    fn add_object(&mut self, symbol: &SymbolEntry) {
        self.total_objects += 1;

        // Determine object type
        let type_name = if let Some(obj_type) = SiloObjectType::from_type_id(symbol.type_id) {
            obj_type.name().to_string()
        } else {
            format!("Unknown({})", symbol.type_id)
        };

        // Update object counts
        *self.object_counts.entry(type_name.clone()).or_insert(0) += 1;

        // Categorize objects
        match SiloObjectType::from_type_id(symbol.type_id) {
            Some(SiloObjectType::DBQuadMesh)
            | Some(SiloObjectType::DBUcdMesh)
            | Some(SiloObjectType::DBPointMesh)
            | Some(SiloObjectType::DBCsgMesh) => {
                self.mesh_names.push(symbol.name.clone());
            }
            Some(SiloObjectType::DBQuadVar)
            | Some(SiloObjectType::DBUcdVar)
            | Some(SiloObjectType::DBPointVar)
            | Some(SiloObjectType::DBCsgVar) => {
                self.variable_names.push(symbol.name.clone());
            }
            Some(SiloObjectType::DBMaterial) | Some(SiloObjectType::DBMatSpecies) => {
                self.material_names.push(symbol.name.clone());
            }
            _ => {
                self.other_objects
                    .entry(type_name)
                    .or_default()
                    .push(symbol.name.clone());
            }
        }
    }

    /// Print a comprehensive summary to stdout
    pub fn print(&self) {
        println!("=== Silo File Summary ===");
        println!("File: {}", self.file_path);
        println!(
            "File size: {} bytes ({:.2} MB)",
            self.file_size,
            self.file_size as f64 / 1_024_000.0
        );
        println!("Total objects: {}", self.total_objects);
        println!();

        println!("=== Object Counts by Type ===");
        let mut type_counts: Vec<_> = self.object_counts.iter().collect();
        type_counts.sort_by(|a, b| b.1.cmp(a.1)); // Sort by count descending

        for (type_name, count) in type_counts {
            println!("{:20}: {}", type_name, count);
        }
        println!();

        if !self.mesh_names.is_empty() {
            println!("=== Mesh Objects ({}) ===", self.mesh_names.len());
            for (i, name) in self.mesh_names.iter().enumerate() {
                match i.cmp(&10) {
                    std::cmp::Ordering::Less => println!("  {}", name),
                    std::cmp::Ordering::Equal => {
                        println!("  ... and {} more", self.mesh_names.len() - 10);
                        break;
                    }
                    std::cmp::Ordering::Greater => break,
                }
            }
            println!();
        }

        if !self.variable_names.is_empty() {
            println!("=== Variable Objects ({}) ===", self.variable_names.len());
            for (i, name) in self.variable_names.iter().enumerate() {
                match i.cmp(&10) {
                    std::cmp::Ordering::Less => println!("  {}", name),
                    std::cmp::Ordering::Equal => {
                        println!("  ... and {} more", self.variable_names.len() - 10);
                        break;
                    }
                    std::cmp::Ordering::Greater => break,
                }
            }
            println!();
        }

        if !self.material_names.is_empty() {
            println!("=== Material Objects ({}) ===", self.material_names.len());
            for (i, name) in self.material_names.iter().enumerate() {
                match i.cmp(&10) {
                    std::cmp::Ordering::Less => println!("  {}", name),
                    std::cmp::Ordering::Equal => {
                        println!("  ... and {} more", self.material_names.len() - 10);
                        break;
                    }
                    std::cmp::Ordering::Greater => break,
                }
            }
            println!();
        }

        for (type_name, names) in &self.other_objects {
            if !names.is_empty() {
                println!("=== {} Objects ({}) ===", type_name, names.len());
                for (i, name) in names.iter().enumerate() {
                    match i.cmp(&5) {
                        std::cmp::Ordering::Less => println!("  {}", name),
                        std::cmp::Ordering::Equal => {
                            println!("  ... and {} more", names.len() - 5);
                            break;
                        }
                        std::cmp::Ordering::Greater => break,
                    }
                }
                println!();
            }
        }
    }
}

/// Streaming Silo file parser
pub struct StreamingSiloParser {
    reader: PdbReader<File>,
    file_path: String,
}

impl StreamingSiloParser {
    /// Open a Silo file for streaming parsing
    pub fn open<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        let path_str = path.as_ref().to_string_lossy().to_string();
        let file = File::open(&path)?;
        let reader = PdbReader::new(file)?;

        Ok(Self {
            reader,
            file_path: path_str,
        })
    }

    /// Generate a summary of the file without loading all data
    pub fn generate_summary(&mut self) -> SiloResult<SiloFileSummary> {
        let header = self.reader.header();
        let mut summary = SiloFileSummary::new(self.file_path.clone(), header.file_size);

        // Process all symbols to build the summary
        for symbol in self.reader.symbols() {
            summary.add_object(symbol);
        }

        Ok(summary)
    }

    /// Get basic information about a specific object without loading its data
    pub fn get_object_info(&self, name: &str) -> Option<ObjectInfo> {
        if let Some(symbol) = self.reader.find_symbol(name) {
            let type_name = SiloObjectType::from_type_id(symbol.type_id)
                .map(|t| t.name().to_string())
                .unwrap_or_else(|| format!("Unknown({})", symbol.type_id));

            Some(ObjectInfo {
                name: symbol.name.clone(),
                type_name,
                type_id: symbol.type_id,
                data_size: symbol.data_size,
                data_offset: symbol.data_offset,
            })
        } else {
            None
        }
    }

    /// Stream through objects of a specific type
    pub fn stream_objects_by_type(
        &mut self,
        target_type: SiloObjectType,
    ) -> SiloResult<Vec<String>> {
        let mut matching_names = Vec::new();

        for symbol in self.reader.symbols() {
            if symbol.type_id == target_type as u32 {
                matching_names.push(symbol.name.clone());
            }
        }

        Ok(matching_names)
    }

    /// Get the endianness of the file
    pub fn endianness(&self) -> crate::pdb::Endianness {
        self.reader.endianness()
    }

    /// Get file header information
    pub fn header(&self) -> &crate::pdb::PdbHeader {
        self.reader.header()
    }
}

/// Basic information about an object in the file
#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub name: String,
    pub type_name: String,
    pub type_id: u32,
    pub data_size: u64,
    pub data_offset: u64,
}

impl ObjectInfo {
    /// Check if this object is a mesh
    pub fn is_mesh(&self) -> bool {
        matches!(
            SiloObjectType::from_type_id(self.type_id),
            Some(SiloObjectType::DBQuadMesh)
                | Some(SiloObjectType::DBUcdMesh)
                | Some(SiloObjectType::DBPointMesh)
                | Some(SiloObjectType::DBCsgMesh)
        )
    }

    /// Check if this object is a variable
    pub fn is_variable(&self) -> bool {
        matches!(
            SiloObjectType::from_type_id(self.type_id),
            Some(SiloObjectType::DBQuadVar)
                | Some(SiloObjectType::DBUcdVar)
                | Some(SiloObjectType::DBPointVar)
                | Some(SiloObjectType::DBCsgVar)
        )
    }

    /// Check if this object is a material
    pub fn is_material(&self) -> bool {
        matches!(
            SiloObjectType::from_type_id(self.type_id),
            Some(SiloObjectType::DBMaterial) | Some(SiloObjectType::DBMatSpecies)
        )
    }

    /// Get human-readable size
    pub fn size_human(&self) -> String {
        let size = self.data_size as f64;
        if size < 1024.0 {
            format!("{} B", size)
        } else if size < 1024.0 * 1024.0 {
            format!("{:.1} KB", size / 1024.0)
        } else if size < 1024.0 * 1024.0 * 1024.0 {
            format!("{:.1} MB", size / (1024.0 * 1024.0))
        } else {
            format!("{:.1} GB", size / (1024.0 * 1024.0 * 1024.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_silo_file_summary_creation() {
        let summary = SiloFileSummary::new("test.silo".to_string(), 1000);
        assert_eq!(summary.file_path, "test.silo");
        assert_eq!(summary.file_size, 1000);
        assert_eq!(summary.total_objects, 0);
        assert!(summary.mesh_names.is_empty());
        assert!(summary.variable_names.is_empty());
        assert!(summary.material_names.is_empty());
    }

    #[test]
    fn test_object_info_classification() {
        let mesh_info = ObjectInfo {
            name: "mesh1".to_string(),
            type_name: "DBquadmesh".to_string(),
            type_id: SiloObjectType::DBQuadMesh as u32,
            data_size: 1024,
            data_offset: 0,
        };

        assert!(mesh_info.is_mesh());
        assert!(!mesh_info.is_variable());
        assert!(!mesh_info.is_material());

        let var_info = ObjectInfo {
            name: "var1".to_string(),
            type_name: "DBquadvar".to_string(),
            type_id: SiloObjectType::DBQuadVar as u32,
            data_size: 2048,
            data_offset: 1024,
        };

        assert!(!var_info.is_mesh());
        assert!(var_info.is_variable());
        assert!(!var_info.is_material());
    }

    #[test]
    fn test_object_info_size_human() {
        let info = ObjectInfo {
            name: "test".to_string(),
            type_name: "DBquadmesh".to_string(),
            type_id: 101,
            data_size: 1536, // 1.5 KB
            data_offset: 0,
        };

        assert_eq!(info.size_human(), "1.5 KB");

        let info2 = ObjectInfo {
            name: "test2".to_string(),
            type_name: "DBquadmesh".to_string(),
            type_id: 101,
            data_size: 1024 * 1024 + 512 * 1024, // 1.5 MB
            data_offset: 0,
        };

        assert_eq!(info2.size_human(), "1.5 MB");
    }
}
