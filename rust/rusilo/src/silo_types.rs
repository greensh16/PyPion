//! Silo object type definitions and PDB symbol mapping.
//!
//! This module provides typed Rust structs for Silo high-level objects
//! (QuadMesh, UcdMesh, QuadVar, etc.) and implements conversion helpers
//! from PDB symbols with validation against specification fields.

use crate::error::{SiloError, SiloResult};
use crate::pdb::{Endianness, PdbEntry};
use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use std::io::Cursor;

/// Silo object type identifiers as they appear in PDB files
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SiloObjectType {
    /// Point mesh (gridless)
    DBPointMesh = 100,
    /// Structured quad mesh
    DBQuadMesh = 101,
    /// Unstructured cell data mesh
    DBUcdMesh = 102,
    /// Constructive solid geometry mesh
    DBCsgMesh = 103,
    /// Point variable
    DBPointVar = 200,
    /// Quad variable
    DBQuadVar = 201,
    /// Unstructured variable
    DBUcdVar = 202,
    /// CSG variable
    DBCsgVar = 203,
    /// Zone connectivity list
    DBZoneList = 300,
    /// Polyhedral zone list
    DBPhZoneList = 301,
    /// Face connectivity list
    DBFaceList = 302,
    /// Material definition
    DBMaterial = 400,
    /// Material species
    DBMatSpecies = 401,
    /// Multi-block mesh
    DBMultiMesh = 500,
    /// Multi-block variable
    DBMultiVar = 501,
    /// Multi-block material
    DBMultiMat = 502,
    /// Generic data array
    DBArray = 600,
    /// String data
    DBString = 601,
    /// Curve data
    DBCurve = 602,
}

impl SiloObjectType {
    /// Convert from a PDB type ID to a Silo object type
    pub fn from_type_id(type_id: u32) -> Option<Self> {
        match type_id {
            100 => Some(Self::DBPointMesh),
            101 => Some(Self::DBQuadMesh),
            102 => Some(Self::DBUcdMesh),
            103 => Some(Self::DBCsgMesh),
            200 => Some(Self::DBPointVar),
            201 => Some(Self::DBQuadVar),
            202 => Some(Self::DBUcdVar),
            203 => Some(Self::DBCsgVar),
            300 => Some(Self::DBZoneList),
            301 => Some(Self::DBPhZoneList),
            302 => Some(Self::DBFaceList),
            400 => Some(Self::DBMaterial),
            401 => Some(Self::DBMatSpecies),
            500 => Some(Self::DBMultiMesh),
            501 => Some(Self::DBMultiVar),
            502 => Some(Self::DBMultiMat),
            600 => Some(Self::DBArray),
            601 => Some(Self::DBString),
            602 => Some(Self::DBCurve),
            _ => None,
        }
    }

    /// Get the object type name as a string
    pub fn name(&self) -> &'static str {
        match self {
            Self::DBPointMesh => "DBpointmesh",
            Self::DBQuadMesh => "DBquadmesh",
            Self::DBUcdMesh => "DBucdmesh",
            Self::DBCsgMesh => "DBcsgmesh",
            Self::DBPointVar => "DBpointvar",
            Self::DBQuadVar => "DBquadvar",
            Self::DBUcdVar => "DBucdvar",
            Self::DBCsgVar => "DBcsgvar",
            Self::DBZoneList => "DBzonelist",
            Self::DBPhZoneList => "DBphzonelist",
            Self::DBFaceList => "DBfacelist",
            Self::DBMaterial => "DBmaterial",
            Self::DBMatSpecies => "DBmatspecies",
            Self::DBMultiMesh => "DBmultimesh",
            Self::DBMultiVar => "DBmultivar",
            Self::DBMultiMat => "DBmultimat",
            Self::DBArray => "DBarray",
            Self::DBString => "DBstring",
            Self::DBCurve => "DBcurve",
        }
    }
}

/// Data types supported in Silo files
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SiloDataType {
    /// 32-bit integer
    Int = 1,
    /// 32-bit floating point
    Float = 2,
    /// 64-bit floating point (double)
    Double = 3,
    /// Character/string
    Char = 4,
    /// 16-bit integer
    Short = 5,
    /// 64-bit integer (long)
    Long = 6,
    /// No data type (void)
    NType = 7,
}

impl SiloDataType {
    /// Get the size in bytes for this data type
    pub fn size(&self) -> usize {
        match self {
            Self::Int => 4,
            Self::Float => 4,
            Self::Double => 8,
            Self::Char => 1,
            Self::Short => 2,
            Self::Long => 8,
            Self::NType => 0,
        }
    }

    /// Convert from a type code
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Int),
            2 => Some(Self::Float),
            3 => Some(Self::Double),
            4 => Some(Self::Char),
            5 => Some(Self::Short),
            6 => Some(Self::Long),
            7 => Some(Self::NType),
            _ => None,
        }
    }
}

/// Coordinate system types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordSystem {
    Cartesian = 0,
    Cylindrical = 1,
    Spherical = 2,
}

/// Variable centering types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Centering {
    NodeCentered = 0,
    ZoneCentered = 1,
    EdgeCentered = 2,
    FaceCentered = 3,
    Unknown = 999,
}

/// Structured quadrilateral mesh (DBquadmesh)
#[derive(Debug, Clone)]
pub struct QuadMesh {
    /// Object name
    pub name: String,
    /// Number of dimensions (2 or 3)
    pub ndims: i32,
    /// Number of nodes in each dimension
    pub dims: Vec<i32>,
    /// Coordinate system
    pub coord_sys: CoordSystem,
    /// Coordinate arrays (one per dimension)
    pub coords: Vec<Vec<f64>>,
    /// Data type of coordinates
    pub datatype: SiloDataType,
    /// Node labels (optional)
    pub labels: Option<Vec<String>>,
    /// Units for each coordinate (optional)
    pub units: Option<Vec<String>>,
}

/// Unstructured mesh (DBucdmesh)  
#[derive(Debug, Clone)]
pub struct UcdMesh {
    /// Object name
    pub name: String,
    /// Number of dimensions
    pub ndims: i32,
    /// Number of nodes
    pub nnodes: i32,
    /// Number of zones
    pub nzones: i32,
    /// Coordinate arrays
    pub coords: Vec<Vec<f64>>,
    /// Zone connectivity list name
    pub zonelist: Option<String>,
    /// Face connectivity list name (optional)
    pub facelist: Option<String>,
    /// Data type of coordinates
    pub datatype: SiloDataType,
    /// Coordinate system
    pub coord_sys: CoordSystem,
}

/// Variable on structured mesh (DBquadvar)
#[derive(Debug, Clone)]
pub struct QuadVar {
    /// Object name
    pub name: String,
    /// Associated mesh name
    pub meshname: String,
    /// Variable data arrays
    pub vals: Vec<Vec<f64>>,
    /// Number of dimensions
    pub ndims: i32,
    /// Dimensions of the variable
    pub dims: Vec<i32>,
    /// Number of components (1 for scalar, >1 for vector)
    pub nvals: i32,
    /// Data type
    pub datatype: SiloDataType,
    /// Variable centering
    pub centering: Centering,
    /// Units (optional)
    pub units: Option<String>,
}

/// Variable on unstructured mesh (DBucdvar)
#[derive(Debug, Clone)]
pub struct UcdVar {
    /// Object name
    pub name: String,
    /// Associated mesh name
    pub meshname: String,
    /// Variable data
    pub vals: Vec<f64>,
    /// Number of values
    pub nvals: i32,
    /// Number of elements
    pub nels: i32,
    /// Variable centering
    pub centering: Centering,
    /// Data type
    pub datatype: SiloDataType,
    /// Units (optional)
    pub units: Option<String>,
}

/// Endian-aware binary data reader for PDB entries
pub struct BinaryReader<'a> {
    _data: &'a [u8],
    cursor: Cursor<&'a [u8]>,
    endianness: Endianness,
}

impl<'a> BinaryReader<'a> {
    /// Create a new binary reader for PDB entry data
    pub fn new(data: &'a [u8], endianness: Endianness) -> Self {
        Self {
            _data: data,
            cursor: Cursor::new(data),
            endianness,
        }
    }

    /// Read a 32-bit integer with correct endianness
    pub fn read_i32(&mut self) -> SiloResult<i32> {
        match self.endianness {
            Endianness::Little => Ok(self.cursor.read_i32::<LittleEndian>()?),
            Endianness::Big => Ok(self.cursor.read_i32::<BigEndian>()?),
        }
    }

    /// Read a 64-bit floating point with correct endianness
    pub fn read_f64(&mut self) -> SiloResult<f64> {
        match self.endianness {
            Endianness::Little => Ok(self.cursor.read_f64::<LittleEndian>()?),
            Endianness::Big => Ok(self.cursor.read_f64::<BigEndian>()?),
        }
    }

    /// Read a null-terminated string
    pub fn read_string(&mut self, max_len: usize) -> SiloResult<String> {
        if max_len > self.remaining() {
            return Err(SiloError::InvalidFormat("Truncated PDB string".into()));
        }
        let mut bytes = Vec::new();
        let mut count = 0;

        while count < max_len {
            let byte = self.cursor.read_u8()?;
            if byte == 0 {
                break;
            }
            bytes.push(byte);
            count += 1;
        }

        String::from_utf8(bytes)
            .map_err(|e| SiloError::InvalidFormat(format!("Invalid UTF-8 string: {}", e)))
    }

    /// Read an array of f64 values
    pub fn read_f64_array(&mut self, count: usize) -> SiloResult<Vec<f64>> {
        if count > self.remaining() / size_of::<f64>() {
            return Err(SiloError::InvalidFormat(
                "Truncated PDB floating-point array".into(),
            ));
        }
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(self.read_f64()?);
        }
        Ok(values)
    }

    /// Read an array of i32 values
    pub fn read_i32_array(&mut self, count: usize) -> SiloResult<Vec<i32>> {
        if count > self.remaining() / size_of::<i32>() {
            return Err(SiloError::InvalidFormat(
                "Truncated PDB integer array".into(),
            ));
        }
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(self.read_i32()?);
        }
        Ok(values)
    }

    fn remaining(&self) -> usize {
        self._data.len() - self.cursor.position() as usize
    }
}

fn synthetic_grid_size(dims: &[i32]) -> SiloResult<usize> {
    dims.iter().try_fold(1usize, |product, &dim| {
        usize::try_from(dim)
            .ok()
            .and_then(|dim| product.checked_mul(dim))
            .filter(|&size| size != 0)
            .ok_or_else(|| SiloError::InvalidFormat("Invalid synthetic grid dimensions".into()))
    })
}

/// Trait for converting PDB entries to typed Silo objects
pub trait FromPdbEntry: Sized {
    /// Convert a PDB entry to a typed Silo object
    fn from_pdb_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<Self>;

    /// Validate that the PDB entry contains the expected object type
    fn validate_type(entry: &PdbEntry) -> SiloResult<()>;
}

impl FromPdbEntry for QuadMesh {
    fn from_pdb_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<Self> {
        Self::validate_type(entry)?;

        let mut reader = BinaryReader::new(&entry.data, endianness);

        // Read quad mesh header
        let ndims = reader.read_i32()?;
        if !(2..=3).contains(&ndims) {
            return Err(SiloError::InvalidFormat(format!(
                "Invalid ndims for QuadMesh: {}",
                ndims
            )));
        }

        // Read dimensions array
        let mut dims = Vec::with_capacity(ndims as usize);
        for _ in 0..ndims {
            dims.push(reader.read_i32()?);
        }

        // Read coordinate system
        let coord_sys_code = reader.read_i32()?;
        let coord_sys = match coord_sys_code {
            0 => CoordSystem::Cartesian,
            1 => CoordSystem::Cylindrical,
            2 => CoordSystem::Spherical,
            _ => CoordSystem::Cartesian, // Default fallback
        };

        // Read datatype
        let datatype_code = reader.read_i32()?;
        let datatype =
            SiloDataType::from_code(datatype_code as u32).unwrap_or(SiloDataType::Double);

        // Read coordinate arrays
        let coord_count = synthetic_grid_size(&dims)?;
        let mut coords = Vec::with_capacity(ndims as usize);
        for _i in 0..ndims as usize {
            let coord_array = reader.read_f64_array(coord_count)?;
            coords.push(coord_array);
        }

        Ok(QuadMesh {
            name: entry.symbol.name.clone(),
            ndims,
            dims,
            coord_sys,
            coords,
            datatype,
            labels: None, // TODO: Read labels if present
            units: None,  // TODO: Read units if present
        })
    }

    fn validate_type(entry: &PdbEntry) -> SiloResult<()> {
        if entry.symbol.type_id != SiloObjectType::DBQuadMesh as u32 {
            return Err(SiloError::InvalidFormat(format!(
                "Expected DBQuadMesh (type {}), got type {}",
                SiloObjectType::DBQuadMesh as u32,
                entry.symbol.type_id
            )));
        }
        Ok(())
    }
}

impl FromPdbEntry for UcdMesh {
    fn from_pdb_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<Self> {
        Self::validate_type(entry)?;

        let mut reader = BinaryReader::new(&entry.data, endianness);

        // Read UCD mesh header
        let ndims = reader.read_i32()?;
        let nnodes = reader.read_i32()?;
        let nzones = reader.read_i32()?;

        if !(2..=3).contains(&ndims) {
            return Err(SiloError::InvalidFormat(format!(
                "Invalid ndims for UcdMesh: {}",
                ndims
            )));
        }

        // Read coordinate system
        let coord_sys_code = reader.read_i32()?;
        let coord_sys = match coord_sys_code {
            0 => CoordSystem::Cartesian,
            1 => CoordSystem::Cylindrical,
            2 => CoordSystem::Spherical,
            _ => CoordSystem::Cartesian,
        };

        // Read datatype
        let datatype_code = reader.read_i32()?;
        let datatype =
            SiloDataType::from_code(datatype_code as u32).unwrap_or(SiloDataType::Double);

        // Read coordinate arrays
        let mut coords = Vec::with_capacity(ndims as usize);
        for _ in 0..ndims {
            let coord_array = reader.read_f64_array(nnodes as usize)?;
            coords.push(coord_array);
        }

        Ok(UcdMesh {
            name: entry.symbol.name.clone(),
            ndims,
            nnodes,
            nzones,
            coords,
            zonelist: None, // TODO: Read zonelist name if present
            facelist: None, // TODO: Read facelist name if present
            datatype,
            coord_sys,
        })
    }

    fn validate_type(entry: &PdbEntry) -> SiloResult<()> {
        if entry.symbol.type_id != SiloObjectType::DBUcdMesh as u32 {
            return Err(SiloError::InvalidFormat(format!(
                "Expected DBUcdMesh (type {}), got type {}",
                SiloObjectType::DBUcdMesh as u32,
                entry.symbol.type_id
            )));
        }
        Ok(())
    }
}

impl FromPdbEntry for QuadVar {
    fn from_pdb_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<Self> {
        Self::validate_type(entry)?;

        let mut reader = BinaryReader::new(&entry.data, endianness);

        // Read quad variable header
        let ndims = reader.read_i32()?;
        let nvals = reader.read_i32()?;
        if !(1..=3).contains(&ndims) || nvals <= 0 {
            return Err(SiloError::InvalidFormat(
                "Invalid synthetic quad variable shape".into(),
            ));
        }

        // Read dimensions
        let mut dims = Vec::with_capacity(ndims as usize);
        for _ in 0..ndims {
            dims.push(reader.read_i32()?);
        }

        // Read centering
        let centering_code = reader.read_i32()?;
        let centering = match centering_code {
            0 => Centering::NodeCentered,
            1 => Centering::ZoneCentered,
            2 => Centering::EdgeCentered,
            3 => Centering::FaceCentered,
            _ => Centering::NodeCentered, // Default fallback
        };

        // Read datatype
        let datatype_code = reader.read_i32()?;
        let datatype =
            SiloDataType::from_code(datatype_code as u32).unwrap_or(SiloDataType::Double);

        // Read mesh name length and name
        let meshname_len = reader.read_i32()? as usize;
        let meshname = reader.read_string(meshname_len)?;

        // Read variable data arrays
        let total_elements = synthetic_grid_size(&dims)?;
        if nvals as usize > reader.remaining() / size_of::<f64>() / total_elements {
            return Err(SiloError::InvalidFormat(
                "Truncated synthetic quad variable".into(),
            ));
        }
        let mut vals = Vec::with_capacity(nvals as usize);

        for _ in 0..nvals {
            let data_array = reader.read_f64_array(total_elements)?;
            vals.push(data_array);
        }

        Ok(QuadVar {
            name: entry.symbol.name.clone(),
            meshname,
            vals,
            ndims,
            dims,
            nvals,
            datatype,
            centering,
            units: None, // TODO: Read units if present
        })
    }

    fn validate_type(entry: &PdbEntry) -> SiloResult<()> {
        if entry.symbol.type_id != SiloObjectType::DBQuadVar as u32 {
            return Err(SiloError::InvalidFormat(format!(
                "Expected DBQuadVar (type {}), got type {}",
                SiloObjectType::DBQuadVar as u32,
                entry.symbol.type_id
            )));
        }
        Ok(())
    }
}

impl FromPdbEntry for UcdVar {
    fn from_pdb_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<Self> {
        Self::validate_type(entry)?;

        let mut reader = BinaryReader::new(&entry.data, endianness);

        // Read UCD variable header
        let nvals = reader.read_i32()?;
        let nels = reader.read_i32()?;

        // Read centering
        let centering_code = reader.read_i32()?;
        let centering = match centering_code {
            0 => Centering::NodeCentered,
            1 => Centering::ZoneCentered,
            2 => Centering::EdgeCentered,
            3 => Centering::FaceCentered,
            _ => Centering::NodeCentered,
        };

        // Read datatype
        let datatype_code = reader.read_i32()?;
        let datatype =
            SiloDataType::from_code(datatype_code as u32).unwrap_or(SiloDataType::Double);

        // Read mesh name
        let meshname_len = reader.read_i32()? as usize;
        let meshname = reader.read_string(meshname_len)?;

        // Read variable data
        let vals = reader.read_f64_array(nvals as usize)?;

        Ok(UcdVar {
            name: entry.symbol.name.clone(),
            meshname,
            vals,
            nvals,
            nels,
            centering,
            datatype,
            units: None,
        })
    }

    fn validate_type(entry: &PdbEntry) -> SiloResult<()> {
        if entry.symbol.type_id != SiloObjectType::DBUcdVar as u32 {
            return Err(SiloError::InvalidFormat(format!(
                "Expected DBUcdVar (type {}), got type {}",
                SiloObjectType::DBUcdVar as u32,
                entry.symbol.type_id
            )));
        }
        Ok(())
    }
}

/// High-level conversion functions for PDB entries
pub struct SiloObjectConverter;

impl SiloObjectConverter {
    /// Convert a PDB entry to the appropriate Silo object based on its type
    pub fn convert_entry(entry: &PdbEntry, endianness: Endianness) -> SiloResult<SiloObject> {
        let obj_type = SiloObjectType::from_type_id(entry.symbol.type_id).ok_or_else(|| {
            SiloError::Unsupported(format!(
                "Unknown Silo object type: {}",
                entry.symbol.type_id
            ))
        })?;

        match obj_type {
            SiloObjectType::DBQuadMesh => {
                let quad_mesh = QuadMesh::from_pdb_entry(entry, endianness)?;
                Ok(SiloObject::QuadMesh(quad_mesh))
            }
            SiloObjectType::DBUcdMesh => {
                let ucd_mesh = UcdMesh::from_pdb_entry(entry, endianness)?;
                Ok(SiloObject::UcdMesh(ucd_mesh))
            }
            SiloObjectType::DBQuadVar => {
                let quad_var = QuadVar::from_pdb_entry(entry, endianness)?;
                Ok(SiloObject::QuadVar(quad_var))
            }
            SiloObjectType::DBUcdVar => {
                let ucd_var = UcdVar::from_pdb_entry(entry, endianness)?;
                Ok(SiloObject::UcdVar(ucd_var))
            }
            _ => Err(SiloError::Unsupported(format!(
                "Conversion not implemented for {}",
                obj_type.name()
            ))),
        }
    }
}

/// Union type for all supported Silo objects
#[derive(Debug, Clone)]
pub enum SiloObject {
    QuadMesh(QuadMesh),
    UcdMesh(UcdMesh),
    QuadVar(QuadVar),
    UcdVar(UcdVar),
}

impl SiloObject {
    /// Get the name of this object
    pub fn name(&self) -> &str {
        match self {
            Self::QuadMesh(obj) => &obj.name,
            Self::UcdMesh(obj) => &obj.name,
            Self::QuadVar(obj) => &obj.name,
            Self::UcdVar(obj) => &obj.name,
        }
    }

    /// Get the type name of this object
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::QuadMesh(_) => "DBquadmesh",
            Self::UcdMesh(_) => "DBucdmesh",
            Self::QuadVar(_) => "DBquadvar",
            Self::UcdVar(_) => "DBucdvar",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_silo_object_type_conversion() {
        assert_eq!(
            SiloObjectType::from_type_id(101),
            Some(SiloObjectType::DBQuadMesh)
        );
        assert_eq!(
            SiloObjectType::from_type_id(102),
            Some(SiloObjectType::DBUcdMesh)
        );
        assert_eq!(
            SiloObjectType::from_type_id(201),
            Some(SiloObjectType::DBQuadVar)
        );
        assert_eq!(
            SiloObjectType::from_type_id(202),
            Some(SiloObjectType::DBUcdVar)
        );
        assert_eq!(SiloObjectType::from_type_id(999), None);
    }

    #[test]
    fn test_silo_data_type_sizes() {
        assert_eq!(SiloDataType::Int.size(), 4);
        assert_eq!(SiloDataType::Float.size(), 4);
        assert_eq!(SiloDataType::Double.size(), 8);
        assert_eq!(SiloDataType::Char.size(), 1);
        assert_eq!(SiloDataType::Short.size(), 2);
        assert_eq!(SiloDataType::Long.size(), 8);
        assert_eq!(SiloDataType::NType.size(), 0);
    }

    #[test]
    fn test_object_type_names() {
        assert_eq!(SiloObjectType::DBQuadMesh.name(), "DBquadmesh");
        assert_eq!(SiloObjectType::DBUcdMesh.name(), "DBucdmesh");
        assert_eq!(SiloObjectType::DBQuadVar.name(), "DBquadvar");
        assert_eq!(SiloObjectType::DBUcdVar.name(), "DBucdvar");
    }
}
