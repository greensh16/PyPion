//! Main Silo file handling and high-level API.

use crate::error::{SiloError, SiloResult};
use crate::objects::{Material, Mesh, Metadata, ReadableObject, Variable};
use crate::pdb::PdbFile;
use crate::real_silo::RealSiloReader;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::OnceLock;

/// File format detection
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileFormat {
    /// Synthetic PDB format (our custom format)
    Synthetic,
    /// Real LLNL Silo file format
    RealSilo,
}

/// Internal file handle enum supporting both file formats
enum SiloFileBackend {
    /// Synthetic PDB format
    Synthetic(PdbFile),
    /// Real LLNL Silo format
    Real(RealSiloReader),
}

/// The main entry point for working with Silo files.
///
/// `SiloFile` provides a high-level interface for reading Silo files,
/// accessing their metadata, and retrieving objects like meshes and variables.
/// It automatically detects and supports both synthetic PDB files and real LLNL Silo files.
pub struct SiloFile {
    /// The underlying file backend (synthetic or real)
    backend: SiloFileBackend,
    /// Cached metadata
    metadata: OnceLock<Metadata>,
    /// Path to the file
    file_path: String,
    /// Detected file format
    format: FileFormat,
}

impl SiloFile {
    /// Opens a Silo file for reading.
    ///
    /// This method automatically detects the file format and uses the appropriate parser.
    /// It supports both synthetic PDB files and real Silo files.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the Silo file
    ///
    /// # Returns
    ///
    /// A `SiloResult` containing the opened `SiloFile` or an error.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::SiloFile;
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn open<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        let path_str = path.as_ref().to_string_lossy().to_string();

        // First, try to detect the file format by reading the magic signature
        let format = Self::detect_file_format(path.as_ref())?;

        match format {
            FileFormat::Synthetic => {
                // Use the synthetic PDB parser
                let pdb = PdbFile::open(&path)?;
                let metadata = Self::read_synthetic_metadata(&pdb)?;

                Ok(SiloFile {
                    backend: SiloFileBackend::Synthetic(pdb),
                    metadata: OnceLock::from(metadata),
                    file_path: path_str,
                    format,
                })
            }
            FileFormat::RealSilo => {
                // Use the real Silo parser
                let reader = RealSiloReader::open(&path)?;
                Ok(SiloFile {
                    backend: SiloFileBackend::Real(reader),
                    metadata: OnceLock::new(),
                    file_path: path_str,
                    format,
                })
            }
        }
    }

    /// Opens a Silo file for reading.
    ///
    /// **Deprecated**: Use `SiloFile::open` instead.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::SiloFile;
    ///
    /// // Old API (deprecated)
    /// let silo_file = SiloFile::new("example.silo")?;
    ///
    /// // New API (preferred)
    /// let silo_file = SiloFile::open("example.silo")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[deprecated(
        since = "0.1.0",
        note = "Use `SiloFile::open` instead for better ergonomics"
    )]
    pub fn new<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        Self::open(path)
    }

    /// Gets the file metadata.
    pub fn metadata(&self) -> &Metadata {
        self.metadata.get_or_init(|| match &self.backend {
            SiloFileBackend::Real(reader) => reader.read_metadata(),
            SiloFileBackend::Synthetic(_) => {
                unreachable!("synthetic metadata is initialized at open")
            }
        })
    }

    /// Gets the file path.
    pub fn file_path(&self) -> &str {
        &self.file_path
    }

    /// Gets the detected file format.
    pub fn format(&self) -> FileFormat {
        self.format
    }

    /// Lists all available mesh names in the file.
    pub fn list_meshes(&self) -> Vec<String> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => pdb.list_objects_by_type("mesh").unwrap_or_default(),
            SiloFileBackend::Real(reader) => reader.list_meshes(),
        }
    }

    /// Lists all available variable names in the file.
    pub fn list_variables(&self) -> Vec<String> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => {
                pdb.list_objects_by_type("variable").unwrap_or_default()
            }
            SiloFileBackend::Real(reader) => reader.list_variables(),
        }
    }

    /// Lists all available material names in the file.
    pub fn list_materials(&self) -> Vec<String> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => {
                pdb.list_objects_by_type("material").unwrap_or_default()
            }
            SiloFileBackend::Real(reader) => reader.list_materials(),
        }
    }

    /// Gets a mesh by name.
    ///
    /// This is the preferred method for retrieving meshes from the file.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the mesh to retrieve
    ///
    /// # Returns
    ///
    /// A `SiloResult` containing the `Mesh` or an error if the mesh doesn't exist.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::{SiloFile, ReadableObject};
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // List available meshes
    /// let mesh_names = silo_file.list_meshes();
    /// println!("Available meshes: {:?}", mesh_names);
    ///
    /// // Get a specific mesh
    /// if let Some(mesh_name) = mesh_names.first() {
    ///     let mesh = silo_file.get_mesh(mesh_name)?;
    ///     println!("Loaded mesh '{}' with {} nodes", mesh.name(), mesh.num_nodes());
    /// }
    ///
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn get_mesh(&self, name: &str) -> SiloResult<Mesh> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => Mesh::read_from_pdb(pdb, name),
            SiloFileBackend::Real(reader) => reader.get_mesh(name),
        }
    }

    /// Gets a variable by name.
    ///
    /// This is the preferred method for retrieving variables from the file.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the variable to retrieve
    ///
    /// # Returns
    ///
    /// A `SiloResult` containing the `Variable` or an error if the variable doesn't exist.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::{SiloFile, ReadableObject};
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // List available variables
    /// let variable_names = silo_file.list_variables();
    /// println!("Available variables: {:?}", variable_names);
    ///
    /// // Get a specific variable
    /// if let Some(var_name) = variable_names.first() {
    ///     let variable = silo_file.get_variable(var_name)?;
    ///     println!("Loaded variable '{}' with {} data points",
    ///              variable.name(), variable.len());
    ///              
    ///     // Access the data if it's float64
    ///     if let Some(data) = variable.as_f64_slice() {
    ///         println!("First few values: {:?}", &data[..data.len().min(5)]);
    ///     }
    /// }
    ///
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn get_variable(&self, name: &str) -> SiloResult<Variable> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => Variable::read_from_pdb(pdb, name),
            SiloFileBackend::Real(reader) => reader.get_variable(name),
        }
    }

    /// Read a standalone PDB II short, integer, long (8-byte), float, or double symbol.
    pub fn read_numeric(&self, name: &str) -> SiloResult<crate::objects::var::VariableData> {
        match &self.backend {
            SiloFileBackend::Real(reader) => reader.read_numeric(name),
            SiloFileBackend::Synthetic(_) => Err(SiloError::Unsupported(
                "Standalone numeric symbols in synthetic PDB files".into(),
            )),
        }
    }

    /// Read a standalone PDB II char symbol as a string, up to the first
    /// null character, like a C string (e.g. PION's `pion_version`, or a
    /// multivar's `<name>_varnames`, the block names separated by ';').
    pub fn read_string(&self, name: &str) -> SiloResult<String> {
        match &self.backend {
            SiloFileBackend::Real(reader) => {
                let bytes = reader.read_chars(name)?;
                let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
            }
            SiloFileBackend::Synthetic(_) => Err(SiloError::Unsupported(
                "Standalone char symbols in synthetic PDB files".into(),
            )),
        }
    }

    /// List every PDB II symbol (plain arrays as well as Silo objects) with
    /// its PDB type, e.g. "double", "char" or "Group *".
    pub fn list_entries(&self) -> SiloResult<HashMap<String, String>> {
        match &self.backend {
            SiloFileBackend::Real(reader) => Ok(reader.list_entries()),
            SiloFileBackend::Synthetic(_) => Err(SiloError::Unsupported(
                "Listing symbols of synthetic PDB files".into(),
            )),
        }
    }

    /// List multiblock variable names.
    pub fn list_multiblock_variables(&self) -> Vec<String> {
        match &self.backend {
            SiloFileBackend::Real(reader) => reader.list_multiblock_variables(),
            SiloFileBackend::Synthetic(_) => Vec::new(),
        }
    }

    /// Assemble a scalar multivariable on a conforming rectilinear grid.
    pub fn get_multiblock_grid(&self, name: &str) -> SiloResult<crate::RectilinearGrid> {
        match &self.backend {
            SiloFileBackend::Real(reader) => reader.get_multiblock_grid(name),
            SiloFileBackend::Synthetic(_) => Err(SiloError::Unsupported(
                "Synthetic PDB multiblock grids".into(),
            )),
        }
    }

    /// Read an active rectilinear grid or a selection from a scalar field.
    pub fn read_grid(
        &self,
        name: &str,
        selection: crate::GridSelection,
    ) -> SiloResult<crate::RectilinearGrid> {
        match &self.backend {
            SiloFileBackend::Real(reader) => reader.read_grid(name, selection),
            SiloFileBackend::Synthetic(_) => Err(SiloError::Unsupported(
                "Synthetic PDB grid selections".into(),
            )),
        }
    }

    /// Gets a material by name.
    ///
    /// This is the preferred method for retrieving materials from the file.
    ///
    /// # Arguments
    ///
    /// * `name` - The name of the material to retrieve
    ///
    /// # Returns
    ///
    /// A `SiloResult` containing the `Material` or an error if the material doesn't exist.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::{SiloFile, ReadableObject};
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // List available materials
    /// let material_names = silo_file.list_materials();
    /// println!("Available materials: {:?}", material_names);
    ///
    /// // Get a specific material
    /// if let Some(mat_name) = material_names.first() {
    ///     let material = silo_file.get_material(mat_name)?;
    ///     println!("Loaded material '{}' with {} species",
    ///              material.name(), material.num_species());
    /// }
    ///
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn get_material(&self, name: &str) -> SiloResult<Material> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => Material::read_from_pdb(pdb, name),
            SiloFileBackend::Real(reader) => reader.get_material(name),
        }
    }

    /// Reads a mesh by name.
    ///
    /// **Deprecated**: Use `get_mesh` instead.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::SiloFile;
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // Old API (deprecated)
    /// let mesh = silo_file.read_mesh("mesh_name")?;
    ///
    /// // New API (preferred)
    /// let mesh = silo_file.get_mesh("mesh_name")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[deprecated(since = "0.1.0", note = "Use `get_mesh` instead for better ergonomics")]
    pub fn read_mesh(&self, name: &str) -> SiloResult<Mesh> {
        self.get_mesh(name)
    }

    /// Reads a variable by name.
    ///
    /// **Deprecated**: Use `get_variable` instead.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::SiloFile;
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // Old API (deprecated)
    /// let variable = silo_file.read_variable("var_name")?;
    ///
    /// // New API (preferred)
    /// let variable = silo_file.get_variable("var_name")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[deprecated(
        since = "0.1.0",
        note = "Use `get_variable` instead for better ergonomics"
    )]
    pub fn read_variable(&self, name: &str) -> SiloResult<Variable> {
        self.get_variable(name)
    }

    /// Reads a material by name.
    ///
    /// **Deprecated**: Use `get_material` instead.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use rusilo::SiloFile;
    ///
    /// let silo_file = SiloFile::open("example.silo")?;
    ///
    /// // Old API (deprecated)
    /// let material = silo_file.read_material("mat_name")?;
    ///
    /// // New API (preferred)
    /// let material = silo_file.get_material("mat_name")?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[deprecated(
        since = "0.1.0",
        note = "Use `get_material` instead for better ergonomics"
    )]
    pub fn read_material(&self, name: &str) -> SiloResult<Material> {
        self.get_material(name)
    }

    /// Lists all objects in the file with their types.
    pub fn list_all_objects(&self) -> SiloResult<HashMap<String, String>> {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => pdb.list_all_objects(),
            SiloFileBackend::Real(reader) => Ok(reader.list_all_objects()),
        }
    }

    /// Checks if the file contains a specific object.
    pub fn contains_object(&self, name: &str) -> bool {
        match &self.backend {
            SiloFileBackend::Synthetic(pdb) => pdb.contains_object(name),
            SiloFileBackend::Real(reader) => reader.contains_object(name),
        }
    }

    /// Gets a detailed summary of the file contents (for real Silo files).
    ///
    /// This method is primarily useful for real Silo files to get comprehensive
    /// information about the file structure and contents.
    pub fn get_summary(&self) -> SiloResult<String> {
        match &self.backend {
            SiloFileBackend::Synthetic(_pdb) => Ok(format!(
                "Synthetic Silo file: {}\nUse list_meshes(), list_variables(), etc. for object information.",
                self.file_path
            )),
            SiloFileBackend::Real(reader) => {
                let summary = reader.generate_summary(self.file_path.clone());
                Ok(format!(
                    "Real Silo file: {}\nFile size: {:.2} GB\nEndianness: {:?}\nTotal objects: {}\nMeshes: {}\nVariables: {}\nMaterials: {}\nOther objects: {}",
                    summary.file_path,
                    summary.file_size as f64 / (1024.0 * 1024.0 * 1024.0),
                    summary.endianness,
                    summary.total_objects,
                    summary.mesh_names.len(),
                    summary.variable_names.len(),
                    summary.material_names.len(),
                    summary
                        .other_objects
                        .values()
                        .map(|v| v.len())
                        .sum::<usize>()
                ))
            }
        }
    }

    /// Reads the file metadata from synthetic PDB files.
    fn read_synthetic_metadata(pdb: &PdbFile) -> SiloResult<Metadata> {
        // Read metadata from synthetic PDB file format
        Metadata::from_pdb(pdb)
    }

    /// Detect the file format by reading the magic signature.
    fn detect_file_format(path: &Path) -> SiloResult<FileFormat> {
        let mut file = File::open(path)?;
        let mut magic_buf = [0u8; 12];
        file.read_exact(&mut magic_buf)?;

        // Check for real Silo magic signatures
        const SILO_MAGIC: &[u8] = b"!<<PDB:II>>!";
        const SILO_MAGIC_BE: &[u8] = b"!<<PDB:IE>>!";

        if magic_buf == SILO_MAGIC || magic_buf == SILO_MAGIC_BE {
            return Ok(FileFormat::RealSilo);
        }

        // Check for synthetic PDB magic signature
        // Reset to beginning and read as u32
        file.seek(SeekFrom::Start(0))?;
        let mut magic_u32_buf = [0u8; 4];
        file.read_exact(&mut magic_u32_buf)?;
        let magic_u32 = u32::from_le_bytes(magic_u32_buf);

        // Synthetic PDB magic: "PDB!" (0x21424450) or "!BDP" (0x50444221)
        if magic_u32 == 0x21424450 || magic_u32 == 0x50444221 {
            return Ok(FileFormat::Synthetic);
        }

        // Unknown format
        Err(SiloError::InvalidFormat(format!(
            "Unknown file format. Magic signature: {:02x?} (first 12 bytes) or 0x{:08x} (first 4 bytes)",
            &magic_buf, magic_u32
        )))
    }
}
