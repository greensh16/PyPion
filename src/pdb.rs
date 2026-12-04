//! Low-level PDB (Portable DataBase) interface.
//!
//! This module provides the low-level interface to PDB files, which are used
//! internally by Silo files to store data objects. It includes endian-aware
//! binary data parsing and structured access to PDB contents.

use crate::error::{SiloError, SiloResult};
use byteorder::{BigEndian, ByteOrder, LittleEndian, ReadBytesExt};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Magic signature for PDB files ("PDB!" in ASCII)
const PDB_MAGIC: u32 = 0x21424450; // "PDB!" in little endian

/// Alternative magic signature for real Silo files ("!<<PDB:II>>!" start)
/// Current PDB format version
const PDB_VERSION: u32 = 1;

/// Maximum size for object names (safety limit)
const MAX_OBJECT_NAME_LENGTH: usize = 256;

/// Maximum number of objects (safety limit)
const MAX_OBJECTS: u32 = 1000000;

/// Endianness of the data
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Endianness {
    Little,
    Big,
}

/// PDB file header structure
#[derive(Debug, Clone)]
pub struct PdbHeader {
    /// Magic signature
    pub magic: u32,
    /// Format version
    pub version: u32,
    /// Endianness flag (0 = little endian, 1 = big endian)
    pub endian_flag: u32,
    /// Number of objects in the file
    pub object_count: u32,
    /// Offset to symbol table
    pub symbol_table_offset: u64,
    /// Size of symbol table in bytes
    pub symbol_table_size: u64,
    /// Offset to data section
    pub data_offset: u64,
    /// Total file size
    pub file_size: u64,
}

/// Symbol table entry
#[derive(Debug, Clone)]
pub struct SymbolEntry {
    /// Object name
    pub name: String,
    /// Object type identifier
    pub type_id: u32,
    /// Size of object data in bytes
    pub data_size: u64,
    /// Offset to object data (relative to data section start)
    pub data_offset: u64,
    /// Checksum of object data (CRC32)
    pub checksum: u32,
    /// Additional metadata flags
    pub flags: u32,
}

/// Generic PDB entry containing parsed data
#[derive(Debug, Clone)]
pub struct PdbEntry {
    /// Symbol information
    pub symbol: SymbolEntry,
    /// Raw data block
    pub data: Vec<u8>,
}

/// Information about an object stored in the PDB (legacy compatibility)
#[derive(Clone, Debug)]
pub struct ObjectInfo {
    /// Object name
    pub name: String,
    /// Object type
    pub object_type: String,
    /// Size in bytes
    pub size: usize,
    /// Offset in file
    pub offset: u64,
    /// Additional metadata
    pub metadata: HashMap<String, String>,
}

/// Low-level PDB stream reader with endian awareness
/// We can't implement Debug automatically because R might not implement Debug
pub struct PdbReader<R: Read + Seek> {
    /// The underlying reader
    reader: R,
    /// File endianness
    endianness: Endianness,
    /// Parsed header
    header: PdbHeader,
    /// Symbol table entries
    symbols: Vec<SymbolEntry>,
}

// Manual Debug implementation that doesn't require R to be Debug
impl<R: Read + Seek> std::fmt::Debug for PdbReader<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdbReader")
            .field("endianness", &self.endianness)
            .field("header", &self.header)
            .field("symbols", &self.symbols)
            .field("reader", &"<reader>")
            .finish()
    }
}

impl<R: Read + Seek> PdbReader<R> {
    /// Create a new PDB reader from any Read + Seek source
    pub fn new(mut reader: R) -> SiloResult<Self> {
        // Read and parse header
        let header = Self::read_header(&mut reader)?;

        // Determine endianness from header
        let endianness = match header.endian_flag {
            0 => Endianness::Little,
            1 => Endianness::Big,
            _ => {
                return Err(SiloError::InvalidFormat(
                    "Invalid endianness flag".to_string(),
                ));
            }
        };

        // Read symbol table
        let symbols = Self::read_symbol_table(&mut reader, &header, endianness)?;

        Ok(PdbReader {
            reader,
            endianness,
            header,
            symbols,
        })
    }

    /// Get the file header
    pub fn header(&self) -> &PdbHeader {
        &self.header
    }

    /// Get the symbol table
    pub fn symbols(&self) -> &[SymbolEntry] {
        &self.symbols
    }

    /// Get file endianness
    pub fn endianness(&self) -> Endianness {
        self.endianness
    }

    /// Find a symbol by name
    pub fn find_symbol(&self, name: &str) -> Option<&SymbolEntry> {
        self.symbols.iter().find(|s| s.name == name)
    }

    /// Read data for a specific symbol
    pub fn read_symbol_data(&mut self, symbol: &SymbolEntry) -> SiloResult<Vec<u8>> {
        // Calculate absolute offset (data section start + symbol offset)
        let absolute_offset = self
            .header
            .data_offset
            .checked_add(symbol.data_offset)
            .ok_or_else(|| SiloError::InvalidFormat("PDB data offset overflow".into()))?;
        let actual_size = self.reader.seek(SeekFrom::End(0))?;
        if absolute_offset
            .checked_add(symbol.data_size)
            .is_none_or(|end| end > actual_size)
        {
            return Err(SiloError::InvalidFormat(format!(
                "PDB object '{}' extends past the file",
                symbol.name
            )));
        }

        // Seek to data location
        self.reader.seek(SeekFrom::Start(absolute_offset))?;

        // Read data
        let size =
            usize::try_from(symbol.data_size).map_err(|err| SiloError::Memory(err.to_string()))?;
        let mut data = Vec::new();
        data.try_reserve_exact(size)
            .map_err(|err| SiloError::Memory(err.to_string()))?;
        data.resize(size, 0);
        self.reader.read_exact(&mut data)?;

        // Verify checksum if needed (simplified CRC32 check omitted for brevity)

        Ok(data)
    }

    /// Read all entries (symbols + data)
    pub fn read_all_entries(&mut self) -> SiloResult<Vec<PdbEntry>> {
        let mut entries = Vec::new();

        for symbol in self.symbols.clone() {
            let data = self.read_symbol_data(&symbol)?;
            entries.push(PdbEntry { symbol, data });
        }

        Ok(entries)
    }

    /// Read the PDB header from the stream
    fn read_header(reader: &mut R) -> SiloResult<PdbHeader> {
        reader.seek(SeekFrom::Start(0))?;

        // Read magic number first to determine endianness
        let magic_le = reader.read_u32::<LittleEndian>()?;

        // Determine if this is little endian or big endian data
        let is_little_endian = if magic_le == PDB_MAGIC {
            true
        } else if magic_le.swap_bytes() == PDB_MAGIC {
            false
        } else {
            return Err(SiloError::InvalidFormat(format!(
                "Invalid PDB magic: 0x{:08X}, expected 0x{:08X} or 0x{:08X}",
                magic_le,
                PDB_MAGIC,
                PDB_MAGIC.swap_bytes()
            )));
        };

        let magic = PDB_MAGIC; // Always store the canonical magic value

        // Read remaining header fields with the correct endianness
        let (
            version,
            endian_flag,
            object_count,
            symbol_table_offset,
            symbol_table_size,
            data_offset,
            file_size,
        ) = if is_little_endian {
            (
                reader.read_u32::<LittleEndian>()?,
                reader.read_u32::<LittleEndian>()?,
                reader.read_u32::<LittleEndian>()?,
                reader.read_u64::<LittleEndian>()?,
                reader.read_u64::<LittleEndian>()?,
                reader.read_u64::<LittleEndian>()?,
                reader.read_u64::<LittleEndian>()?,
            )
        } else {
            (
                reader.read_u32::<BigEndian>()?,
                reader.read_u32::<BigEndian>()?,
                reader.read_u32::<BigEndian>()?,
                reader.read_u64::<BigEndian>()?,
                reader.read_u64::<BigEndian>()?,
                reader.read_u64::<BigEndian>()?,
                reader.read_u64::<BigEndian>()?,
            )
        };

        // Validate header
        if version != PDB_VERSION {
            return Err(SiloError::Unsupported(format!(
                "PDB version {} not supported",
                version
            )));
        }

        if object_count > MAX_OBJECTS {
            return Err(SiloError::InvalidFormat(format!(
                "Too many objects: {}",
                object_count
            )));
        }

        Ok(PdbHeader {
            magic,
            version,
            endian_flag,
            object_count,
            symbol_table_offset,
            symbol_table_size,
            data_offset,
            file_size,
        })
    }

    /// Read the symbol table
    fn read_symbol_table(
        reader: &mut R,
        header: &PdbHeader,
        endianness: Endianness,
    ) -> SiloResult<Vec<SymbolEntry>> {
        reader.seek(SeekFrom::Start(header.symbol_table_offset))?;

        let mut symbols = Vec::with_capacity(header.object_count as usize);

        for _ in 0..header.object_count {
            let symbol = match endianness {
                Endianness::Little => Self::read_symbol_entry::<LittleEndian>(reader)?,
                Endianness::Big => Self::read_symbol_entry::<BigEndian>(reader)?,
            };
            symbols.push(symbol);
        }

        Ok(symbols)
    }

    /// Read a single symbol entry
    fn read_symbol_entry<B: ByteOrder>(reader: &mut R) -> SiloResult<SymbolEntry> {
        // Read name length
        let name_length = reader.read_u32::<B>()? as usize;

        if name_length > MAX_OBJECT_NAME_LENGTH {
            return Err(SiloError::InvalidFormat(format!(
                "Object name too long: {}",
                name_length
            )));
        }

        // Read name string
        let mut name_bytes = vec![0u8; name_length];
        reader.read_exact(&mut name_bytes)?;
        let name = String::from_utf8(name_bytes).map_err(|e| {
            SiloError::InvalidFormat(format!("Invalid UTF-8 in object name: {}", e))
        })?;

        // Read remaining fields
        let type_id = reader.read_u32::<B>()?;
        let data_size = reader.read_u64::<B>()?;
        let data_offset = reader.read_u64::<B>()?;
        let checksum = reader.read_u32::<B>()?;
        let flags = reader.read_u32::<B>()?;

        Ok(SymbolEntry {
            name,
            type_id,
            data_size,
            data_offset,
            checksum,
            flags,
        })
    }

    /// Utility to read primitive values with correct endianness
    pub fn read_u32(&mut self) -> SiloResult<u32> {
        match self.endianness {
            Endianness::Little => Ok(self.reader.read_u32::<LittleEndian>()?),
            Endianness::Big => Ok(self.reader.read_u32::<BigEndian>()?),
        }
    }

    /// Utility to read primitive values with correct endianness
    pub fn read_u64(&mut self) -> SiloResult<u64> {
        match self.endianness {
            Endianness::Little => Ok(self.reader.read_u64::<LittleEndian>()?),
            Endianness::Big => Ok(self.reader.read_u64::<BigEndian>()?),
        }
    }

    /// Utility to read primitive values with correct endianness
    pub fn read_f64(&mut self) -> SiloResult<f64> {
        match self.endianness {
            Endianness::Little => Ok(self.reader.read_f64::<LittleEndian>()?),
            Endianness::Big => Ok(self.reader.read_f64::<BigEndian>()?),
        }
    }

    /// Seek to a position in the underlying reader
    pub fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.reader.seek(pos)
    }
}

/// High-level PDB file interface (updated to use the new reader)
pub struct PdbFile {
    file_path: String,
    entries: HashMap<String, PdbEntry>,
    endianness: Endianness,
}

impl PdbFile {
    /// Opens a PDB file for reading
    pub fn open<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        let path_str = path.as_ref().to_string_lossy().to_string();
        let file = File::open(&path)?;

        let mut reader = PdbReader::new(file)?;
        let all_entries = reader.read_all_entries()?;

        let mut entries = HashMap::new();
        for entry in all_entries {
            entries.insert(entry.symbol.name.clone(), entry);
        }

        Ok(PdbFile {
            file_path: path_str,
            entries,
            endianness: reader.endianness(),
        })
    }

    /// Gets the file path
    pub fn file_path(&self) -> &str {
        &self.file_path
    }

    /// Get an entry by name
    pub fn get_entry(&self, name: &str) -> Option<&PdbEntry> {
        self.entries.get(name)
    }

    /// List all entry names
    pub fn list_entries(&self) -> Vec<&String> {
        self.entries.keys().collect()
    }

    /// Check if an entry exists
    pub fn contains_entry(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }
}

// Legacy compatibility functions (simplified)
impl PdbFile {
    pub fn list_objects_by_type(&self, object_type: &str) -> SiloResult<Vec<String>> {
        use crate::silo_types::SiloObjectType::*;
        let mut names = Vec::new();
        for entry in self.entries.values() {
            let kind = crate::silo_types::SiloObjectType::from_type_id(entry.symbol.type_id);
            let category = match kind {
                Some(DBPointMesh | DBQuadMesh | DBUcdMesh | DBCsgMesh | DBMultiMesh) => "mesh",
                Some(DBPointVar | DBQuadVar | DBUcdVar | DBCsgVar | DBMultiVar) => "variable",
                Some(DBMaterial | DBMatSpecies | DBMultiMat) => "material",
                _ => "",
            };
            if !object_type.is_empty()
                && (object_type == category || kind.is_some_and(|kind| kind.name() == object_type))
            {
                names.push(entry.symbol.name.clone());
            }
        }
        names.sort_unstable();
        Ok(names)
    }

    pub(crate) fn typed_object(&self, name: &str) -> SiloResult<crate::silo_types::SiloObject> {
        let entry = self
            .get_entry(name)
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))?;
        crate::silo_types::SiloObjectConverter::convert_entry(entry, self.endianness)
    }

    pub fn list_all_objects(&self) -> SiloResult<HashMap<String, String>> {
        let mut objects = HashMap::new();
        for (name, entry) in &self.entries {
            objects.insert(name.clone(), entry.symbol.type_id.to_string());
        }
        Ok(objects)
    }

    pub fn contains_object(&self, name: &str) -> bool {
        self.contains_entry(name)
    }

    pub fn read_object_data(&self, name: &str) -> SiloResult<Vec<u8>> {
        self.get_entry(name)
            .map(|e| e.data.clone())
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_string()))
    }

    /// Gets information about a specific object (legacy compatibility)
    pub fn get_object_info(&self, name: &str) -> SiloResult<ObjectInfo> {
        let entry = self
            .get_entry(name)
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_string()))?;

        Ok(ObjectInfo {
            name: entry.symbol.name.clone(),
            object_type: entry.symbol.type_id.to_string(),
            size: entry.data.len(),
            offset: entry.symbol.data_offset,
            metadata: HashMap::new(),
        })
    }

    /// Reads a string value for an object (legacy compatibility)
    pub fn read_string(&self, name: &str) -> SiloResult<String> {
        let data = self.read_object_data(name)?;
        // Try to interpret as UTF-8 string, removing null terminators
        let string_data = data
            .iter()
            .take_while(|&&b| b != 0)
            .copied()
            .collect::<Vec<_>>();
        String::from_utf8(string_data)
            .map_err(|e| SiloError::InvalidFormat(format!("Invalid UTF-8 string: {}", e)))
    }

    /// Reads an integer value for an object (legacy compatibility)
    pub fn read_integer(&self, name: &str) -> SiloResult<i32> {
        let data = self.read_object_data(name)?;
        if data.len() < 4 {
            return Err(SiloError::InvalidFormat(
                "Data too short for integer".to_string(),
            ));
        }
        crate::silo_types::BinaryReader::new(&data, self.endianness).read_i32()
    }

    /// Reads a floating-point value for an object (legacy compatibility)
    pub fn read_float(&self, name: &str) -> SiloResult<f64> {
        let data = self.read_object_data(name)?;
        if data.len() < 8 {
            return Err(SiloError::InvalidFormat(
                "Data too short for float".to_string(),
            ));
        }
        crate::silo_types::BinaryReader::new(&data, self.endianness).read_f64()
    }

    /// Reads an array of floating-point values (legacy compatibility)
    pub fn read_float_array(&self, name: &str) -> SiloResult<Vec<f64>> {
        let data = self.read_object_data(name)?;
        if data.len() % 8 != 0 {
            return Err(SiloError::InvalidFormat(
                "Data length not multiple of 8 for float array".to_string(),
            ));
        }

        crate::silo_types::BinaryReader::new(&data, self.endianness).read_f64_array(data.len() / 8)
    }

    /// Reads an array of integer values (legacy compatibility)
    pub fn read_integer_array(&self, name: &str) -> SiloResult<Vec<i32>> {
        let data = self.read_object_data(name)?;
        if data.len() % 4 != 0 {
            return Err(SiloError::InvalidFormat(
                "Data length not multiple of 4 for integer array".to_string(),
            ));
        }

        crate::silo_types::BinaryReader::new(&data, self.endianness).read_i32_array(data.len() / 4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use byteorder::{BigEndian, LittleEndian, WriteBytesExt};
    use std::io::Cursor;

    /// Helper to create a synthetic PDB blob for testing
    struct PdbBuilder {
        endianness: Endianness,
        objects: Vec<(String, u32, Vec<u8>)>, // (name, type_id, data)
    }

    impl PdbBuilder {
        fn new(endianness: Endianness) -> Self {
            Self {
                endianness,
                objects: Vec::new(),
            }
        }

        fn add_object(mut self, name: &str, type_id: u32, data: Vec<u8>) -> Self {
            self.objects.push((name.to_string(), type_id, data));
            self
        }

        fn build(self) -> Vec<u8> {
            let mut buffer = Vec::new();

            // Calculate sizes and offsets
            let header_size = 48; // Fixed header size
            let symbol_table_offset = header_size;

            // Calculate symbol table size
            let mut symbol_table_size = 0u64;
            for (name, _, _) in &self.objects {
                symbol_table_size += 4; // name length
                symbol_table_size += name.len() as u64; // name bytes
                symbol_table_size += 4 + 8 + 8 + 4 + 4; // type_id, data_size, data_offset, checksum, flags
            }

            let data_offset = symbol_table_offset as u64 + symbol_table_size;

            // Calculate total file size
            let mut data_size = 0u64;
            for (_, _, data) in &self.objects {
                data_size += data.len() as u64;
            }
            let file_size = data_offset + data_size;

            // Write header
            match self.endianness {
                Endianness::Little => {
                    buffer.write_u32::<LittleEndian>(PDB_MAGIC).unwrap();
                    buffer.write_u32::<LittleEndian>(PDB_VERSION).unwrap();
                    buffer.write_u32::<LittleEndian>(0).unwrap(); // little endian flag
                    buffer
                        .write_u32::<LittleEndian>(self.objects.len() as u32)
                        .unwrap();
                    buffer
                        .write_u64::<LittleEndian>(symbol_table_offset as u64)
                        .unwrap();
                    buffer.write_u64::<LittleEndian>(symbol_table_size).unwrap();
                    buffer.write_u64::<LittleEndian>(data_offset).unwrap();
                    buffer.write_u64::<LittleEndian>(file_size).unwrap();
                }
                Endianness::Big => {
                    buffer.write_u32::<BigEndian>(PDB_MAGIC).unwrap();
                    buffer.write_u32::<BigEndian>(PDB_VERSION).unwrap();
                    buffer.write_u32::<BigEndian>(1).unwrap(); // big endian flag
                    buffer
                        .write_u32::<BigEndian>(self.objects.len() as u32)
                        .unwrap();
                    buffer
                        .write_u64::<BigEndian>(symbol_table_offset as u64)
                        .unwrap();
                    buffer.write_u64::<BigEndian>(symbol_table_size).unwrap();
                    buffer.write_u64::<BigEndian>(data_offset).unwrap();
                    buffer.write_u64::<BigEndian>(file_size).unwrap();
                }
            }

            // Write symbol table
            let mut current_data_offset = 0u64;
            for (name, type_id, data) in &self.objects {
                let checksum = simple_checksum(data); // Simple checksum for testing

                match self.endianness {
                    Endianness::Little => {
                        buffer.write_u32::<LittleEndian>(name.len() as u32).unwrap();
                        buffer.extend_from_slice(name.as_bytes());
                        buffer.write_u32::<LittleEndian>(*type_id).unwrap();
                        buffer.write_u64::<LittleEndian>(data.len() as u64).unwrap();
                        buffer
                            .write_u64::<LittleEndian>(current_data_offset)
                            .unwrap();
                        buffer.write_u32::<LittleEndian>(checksum).unwrap();
                        buffer.write_u32::<LittleEndian>(0).unwrap(); // flags
                    }
                    Endianness::Big => {
                        buffer.write_u32::<BigEndian>(name.len() as u32).unwrap();
                        buffer.extend_from_slice(name.as_bytes());
                        buffer.write_u32::<BigEndian>(*type_id).unwrap();
                        buffer.write_u64::<BigEndian>(data.len() as u64).unwrap();
                        buffer.write_u64::<BigEndian>(current_data_offset).unwrap();
                        buffer.write_u32::<BigEndian>(checksum).unwrap();
                        buffer.write_u32::<BigEndian>(0).unwrap(); // flags
                    }
                }

                current_data_offset += data.len() as u64;
            }

            // Write data section
            for (_, _, data) in &self.objects {
                buffer.extend_from_slice(data);
            }

            buffer
        }
    }

    // Simple checksum for testing (not a real CRC32)
    fn simple_checksum(data: &[u8]) -> u32 {
        data.iter().map(|&b| b as u32).sum()
    }

    #[test]
    fn test_empty_pdb_little_endian() {
        let pdb_data = PdbBuilder::new(Endianness::Little).build();
        let cursor = Cursor::new(pdb_data);

        let reader = PdbReader::new(cursor).unwrap();
        assert_eq!(reader.endianness(), Endianness::Little);
        assert_eq!(reader.header().object_count, 0);
        assert_eq!(reader.symbols().len(), 0);
    }

    #[test]
    fn test_empty_pdb_big_endian() {
        let pdb_data = PdbBuilder::new(Endianness::Big).build();
        let cursor = Cursor::new(pdb_data);

        let reader = PdbReader::new(cursor).unwrap();
        assert_eq!(reader.endianness(), Endianness::Big);
        assert_eq!(reader.header().object_count, 0);
        assert_eq!(reader.symbols().len(), 0);
    }

    #[test]
    fn test_single_object_pdb() {
        let test_data = b"Hello, PDB!".to_vec();
        let pdb_data = PdbBuilder::new(Endianness::Little)
            .add_object("test_string", 1, test_data.clone())
            .build();

        let cursor = Cursor::new(pdb_data);
        let mut reader = PdbReader::new(cursor).unwrap();

        assert_eq!(reader.header().object_count, 1);
        assert_eq!(reader.symbols().len(), 1);

        let symbol = reader.symbols()[0].clone();
        assert_eq!(symbol.name, "test_string");
        assert_eq!(symbol.type_id, 1);
        assert_eq!(symbol.data_size, test_data.len() as u64);

        let data = reader.read_symbol_data(&symbol).unwrap();
        assert_eq!(data, test_data);
    }

    #[test]
    fn test_multiple_objects_pdb() {
        let string_data = b"Test String".to_vec();
        let binary_data = vec![0x42, 0xFF, 0x00, 0x12, 0x34];
        let numeric_data = vec![1, 2, 3, 4, 5, 6, 7, 8];

        let pdb_data = PdbBuilder::new(Endianness::Little)
            .add_object("string_obj", 1, string_data.clone())
            .add_object("binary_obj", 2, binary_data.clone())
            .add_object("numeric_obj", 3, numeric_data.clone())
            .build();

        let cursor = Cursor::new(pdb_data);
        let mut reader = PdbReader::new(cursor).unwrap();

        assert_eq!(reader.header().object_count, 3);
        assert_eq!(reader.symbols().len(), 3);

        // Test finding symbols by name and clone them for later use
        let string_symbol = reader.find_symbol("string_obj").unwrap().clone();
        let binary_symbol = reader.find_symbol("binary_obj").unwrap().clone();
        let numeric_symbol = reader.find_symbol("numeric_obj").unwrap().clone();

        assert_eq!(string_symbol.name, "string_obj");
        assert_eq!(string_symbol.type_id, 1);
        assert_eq!(binary_symbol.name, "binary_obj");
        assert_eq!(binary_symbol.type_id, 2);
        assert_eq!(numeric_symbol.name, "numeric_obj");
        assert_eq!(numeric_symbol.type_id, 3);

        // Test reading data
        let read_string = reader.read_symbol_data(&string_symbol).unwrap();
        let read_binary = reader.read_symbol_data(&binary_symbol).unwrap();
        let read_numeric = reader.read_symbol_data(&numeric_symbol).unwrap();

        assert_eq!(read_string, string_data);
        assert_eq!(read_binary, binary_data);
        assert_eq!(read_numeric, numeric_data);
    }

    #[test]
    fn test_big_endian_pdb() {
        let test_data = b"Big Endian Test".to_vec();
        let pdb_data = PdbBuilder::new(Endianness::Big)
            .add_object("be_test", 42, test_data.clone())
            .build();

        let cursor = Cursor::new(pdb_data);
        let mut reader = PdbReader::new(cursor).unwrap();

        assert_eq!(reader.endianness(), Endianness::Big);
        assert_eq!(reader.header().object_count, 1);

        let symbol = reader.symbols()[0].clone();
        assert_eq!(symbol.name, "be_test");
        assert_eq!(symbol.type_id, 42);

        let data = reader.read_symbol_data(&symbol).unwrap();
        assert_eq!(data, test_data);
    }

    #[test]
    fn test_read_all_entries() {
        let obj1_data = b"Object 1".to_vec();
        let obj2_data = b"Object 2".to_vec();

        let pdb_data = PdbBuilder::new(Endianness::Little)
            .add_object("obj1", 10, obj1_data.clone())
            .add_object("obj2", 20, obj2_data.clone())
            .build();

        let cursor = Cursor::new(pdb_data);
        let mut reader = PdbReader::new(cursor).unwrap();

        let entries = reader.read_all_entries().unwrap();
        assert_eq!(entries.len(), 2);

        let entry1 = entries.iter().find(|e| e.symbol.name == "obj1").unwrap();
        let entry2 = entries.iter().find(|e| e.symbol.name == "obj2").unwrap();

        assert_eq!(entry1.data, obj1_data);
        assert_eq!(entry1.symbol.type_id, 10);
        assert_eq!(entry2.data, obj2_data);
        assert_eq!(entry2.symbol.type_id, 20);
    }

    #[test]
    fn test_endian_utility_functions() {
        // Test little endian utilities
        let le_data = PdbBuilder::new(Endianness::Little)
            .add_object("test", 1, vec![0x12, 0x34, 0x56, 0x78])
            .build();
        let le_cursor = Cursor::new(le_data);
        let mut le_reader = PdbReader::new(le_cursor).unwrap();

        // Skip to a known position and test reading
        le_reader.reader.seek(SeekFrom::Start(0)).unwrap();
        let magic = le_reader.read_u32().unwrap();
        assert_eq!(magic, PDB_MAGIC);

        // Test big endian utilities
        let be_data = PdbBuilder::new(Endianness::Big)
            .add_object("test", 1, vec![0x12, 0x34, 0x56, 0x78])
            .build();
        let be_cursor = Cursor::new(be_data);
        let mut be_reader = PdbReader::new(be_cursor).unwrap();

        be_reader.reader.seek(SeekFrom::Start(0)).unwrap();
        let magic = be_reader.read_u32().unwrap();
        assert_eq!(magic, PDB_MAGIC);
    }

    #[test]
    fn test_invalid_magic() {
        let mut buffer = vec![0u8; 48]; // Header size
        // Write invalid magic
        buffer[0..4].copy_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);

        let cursor = Cursor::new(buffer);
        let result = PdbReader::new(cursor);

        assert!(result.is_err());
        match result.unwrap_err() {
            SiloError::InvalidFormat(msg) => {
                assert!(msg.contains("Invalid PDB magic"));
            }
            _ => panic!("Expected InvalidFormat error"),
        }
    }

    #[test]
    fn test_unsupported_version() {
        let mut pdb_data = PdbBuilder::new(Endianness::Little).build();

        // Modify version to unsupported value
        pdb_data[4..8].copy_from_slice(&999u32.to_le_bytes());

        let cursor = Cursor::new(pdb_data);
        let result = PdbReader::new(cursor);

        assert!(result.is_err());
        match result.unwrap_err() {
            SiloError::Unsupported(msg) => {
                assert!(msg.contains("PDB version 999 not supported"));
            }
            _ => panic!("Expected Unsupported error"),
        }
    }

    #[test]
    fn test_too_many_objects() {
        let mut buffer = vec![0u8; 48];

        // Write header with too many objects
        buffer[0..4].copy_from_slice(&PDB_MAGIC.to_le_bytes());
        buffer[4..8].copy_from_slice(&PDB_VERSION.to_le_bytes());
        buffer[8..12].copy_from_slice(&0u32.to_le_bytes()); // little endian
        buffer[12..16].copy_from_slice(&(MAX_OBJECTS + 1).to_le_bytes());

        let cursor = Cursor::new(buffer);
        let result = PdbReader::new(cursor);

        assert!(result.is_err());
        match result.unwrap_err() {
            SiloError::InvalidFormat(msg) => {
                assert!(msg.contains("Too many objects"));
            }
            _ => panic!("Expected InvalidFormat error"),
        }
    }
}
