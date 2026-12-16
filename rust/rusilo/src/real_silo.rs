//! Reader for the LLNL Silo PDB II driver.
//!
//! Object names, components, and data locations come from the PDB structure
//! chart, symbol table, and Silo Group records.

use crate::error::{SiloError, SiloResult};
use crate::multiblock::{self, Block, GridSelection, RectilinearGrid};
use crate::objects::mesh::{Mesh, MeshType};
use crate::objects::var::{DataType, Variable, VariableCentering, VariableData};
use crate::objects::{Material, Metadata, ReadableObject};
use byteorder::{BigEndian, LittleEndian, ReadBytesExt};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAGIC: &[u8] = b"!<<PDB:II>>!\n";
const FIELD: char = '\x01';
const MAX_RECORD: u64 = 64 * 1024;

pub struct RealSiloReader {
    path: Option<PathBuf>,
    reader: Mutex<BufReader<File>>,
    file_size: u64,
    symbols: Vec<SiloSymbolInfo>,
    entries: HashMap<String, PdbEntry>,
    chart_offset: u64,
    group_size: u64,
    endianness: Endianness,
    /// Size of the PDB type "long" in this file (4 or 8 bytes).
    long_bytes: u8,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ObjectReference {
    file: Option<PathBuf>,
    name: String,
}

impl std::fmt::Display for ObjectReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}:", file.display())?;
        }
        f.write_str(&self.name)
    }
}

struct BlockFiles<'a> {
    root: &'a RealSiloReader,
    external: HashMap<PathBuf, RealSiloReader>,
    paths: HashMap<PathBuf, PathBuf>,
}

impl<'a> BlockFiles<'a> {
    fn new(root: &'a RealSiloReader) -> Self {
        Self {
            root,
            external: HashMap::new(),
            paths: HashMap::new(),
        }
    }

    fn resolve(&mut self, owner: &ObjectReference, reference: &str) -> SiloResult<ObjectReference> {
        let (file, name) = if let Some((file, object)) = reference.split_once(':') {
            if file.is_empty() || object.contains(':') {
                return Err(invalid(format!(
                    "Invalid external object reference '{reference}'"
                )));
            }
            let file = Path::new(file);
            let path = if file.is_absolute() {
                file.to_owned()
            } else {
                owner
                    .file
                    .as_deref()
                    .or(self.root.path.as_deref())
                    .and_then(Path::parent)
                    .ok_or_else(|| invalid("Relative companion file needs a source file path"))?
                    .join(file)
            };
            let canonical = if let Some(canonical) = self.paths.get(&path) {
                canonical.clone()
            } else {
                let canonical = path.canonicalize().map_err(|err| {
                    std::io::Error::new(err.kind(), format!("{}: {err}", path.display()))
                })?;
                self.paths.insert(path, canonical.clone());
                canonical
            };
            let file = (self.root.path.as_ref() != Some(&canonical)).then_some(canonical);
            (file, relative_name("", object))
        } else {
            (owner.file.clone(), relative_name(&owner.name, reference))
        };
        if name.is_empty() {
            return Err(invalid(format!(
                "Missing object name in reference '{reference}'"
            )));
        }
        Ok(ObjectReference { file, name })
    }

    fn open(&mut self, reference: &ObjectReference) -> SiloResult<&RealSiloReader> {
        if let Some(file) = &reference.file {
            if !self.external.contains_key(file) {
                let reader = RealSiloReader::open(file).map_err(|err| match err {
                    SiloError::Io(err) => {
                        std::io::Error::new(err.kind(), format!("{}: {err}", file.display())).into()
                    }
                    other => other,
                })?;
                self.external.insert(file.clone(), reader);
            }
        }
        Ok(self.reader(reference))
    }

    fn reader(&self, reference: &ObjectReference) -> &RealSiloReader {
        match &reference.file {
            Some(file) => &self.external[file],
            None => self.root,
        }
    }

    fn block_references(
        &mut self,
        owner: &ObjectReference,
        kind: ObjectKind,
        type_id: u32,
        list: &str,
        length: &str,
    ) -> SiloResult<Vec<ObjectReference>> {
        let reader = self.open(owner)?;
        let symbol = reader.get(&owner.name, kind)?;
        if symbol.type_id != type_id {
            return Err(unsupported_object(symbol));
        }
        let fields = reader.components(symbol)?;
        let names = reader.block_names(symbol, &fields, list, length)?;
        let mut seen = HashSet::new();
        names
            .into_iter()
            .map(|name| {
                let reference = self.resolve(owner, &name)?;
                if !seen.insert(reference.clone()) {
                    return Err(invalid(format!(
                        "Duplicate block '{reference}' in '{owner}'"
                    )));
                }
                Ok(reference)
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endianness {
    Little,
    Big,
}

#[derive(Debug, Clone)]
pub struct SiloSymbolInfo {
    pub name: String,
    pub type_name: String,
    pub offset: u64,
    pub size: u64,
    pub type_id: u32,
}

#[derive(Debug, Clone)]
pub struct RealSiloSummary {
    pub file_path: String,
    pub file_size: u64,
    pub endianness: Endianness,
    pub total_objects: usize,
    pub object_counts: HashMap<String, usize>,
    pub mesh_names: Vec<String>,
    pub variable_names: Vec<String>,
    pub material_names: Vec<String>,
    pub other_objects: HashMap<String, Vec<String>>,
}

struct PdbEntry {
    kind: String,
    count: usize,
    offset: u64,
}

trait PdbNumber: Copy + Default {
    const KIND: &'static str;

    fn read_into(
        reader: &mut impl Read,
        order: Endianness,
        values: &mut [Self],
    ) -> std::io::Result<()>;
}

macro_rules! pdb_number {
    ($type:ty, $kind:literal, $read:ident) => {
        impl PdbNumber for $type {
            const KIND: &'static str = $kind;

            fn read_into(
                reader: &mut impl Read,
                order: Endianness,
                values: &mut [Self],
            ) -> std::io::Result<()> {
                match order {
                    Endianness::Little => reader.$read::<LittleEndian>(values),
                    Endianness::Big => reader.$read::<BigEndian>(values),
                }
            }
        }
    };
}

pdb_number!(i16, "short", read_i16_into);
pdb_number!(i32, "integer", read_i32_into);
pdb_number!(i64, "long", read_i64_into);
pdb_number!(f32, "float", read_f32_into);
pdb_number!(f64, "double", read_f64_into);

impl PdbNumber for u8 {
    const KIND: &'static str = "char";

    fn read_into(
        reader: &mut impl Read,
        _: Endianness,
        values: &mut [Self],
    ) -> std::io::Result<()> {
        reader.read_exact(values)
    }
}

#[derive(PartialEq, Eq)]
enum ObjectKind {
    Mesh,
    Variable,
    Material,
    Other,
}

fn group_type(kind: &str) -> (&str, u32) {
    match kind {
        "quadmesh" | "quadmesh-rect" | "quadmesh-curv" => ("DBQuadMesh", 500),
        "quadvar" => ("DBQuadVar", 501),
        "ucdmesh" => ("DBUcdMesh", 510),
        "ucdvar" => ("DBUcdVar", 511),
        "multiblockmesh" | "multimesh" => ("DBMultiMesh", 520),
        "multiblockvar" | "multivar" => ("DBMultiVar", 521),
        "material" => ("DBMaterial", 530),
        "matspecies" => ("DBMatSpecies", 531),
        "csgmesh" => ("DBCsgMesh", 555),
        "csgvar" => ("DBCsgVar", 556),
        "pointmesh" => ("DBPointMesh", 570),
        "pointvar" => ("DBPointVar", 571),
        _ => (kind, 0),
    }
}

fn object_kind(type_id: u32) -> ObjectKind {
    match type_id {
        500 | 510 | 520 | 555 | 570 => ObjectKind::Mesh,
        501 | 511 | 521 | 556 | 571 => ObjectKind::Variable,
        530 => ObjectKind::Material,
        _ => ObjectKind::Other,
    }
}

fn invalid(message: impl Into<String>) -> SiloError {
    SiloError::InvalidFormat(message.into())
}

fn read_record(reader: &mut impl BufRead, line: &mut Vec<u8>) -> SiloResult<()> {
    line.clear();
    reader.take(MAX_RECORD).read_until(b'\n', line)?;
    match line.pop() {
        Some(b'\n') => Ok(()),
        _ => Err(invalid("Missing or oversized PDB record")),
    }
}

fn read_fields<'a>(
    reader: &mut impl BufRead,
    line: &'a mut Vec<u8>,
) -> SiloResult<std::str::Split<'a, char>> {
    read_record(reader, line)?;
    let line = std::str::from_utf8(line).map_err(|_| invalid("PDB record is not UTF-8"))?;
    Ok(line.trim_end_matches(FIELD).split(FIELD))
}

fn number<T: std::str::FromStr>(value: Option<&str>) -> SiloResult<T> {
    value
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| invalid(format!("Invalid PDB numeric field {value:?}")))
}

impl RealSiloReader {
    pub fn open<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        let path = path.as_ref().canonicalize()?;
        let mut reader = Self::from_file(File::open(&path)?)?;
        reader.path = Some(path);
        Ok(reader)
    }

    pub(crate) fn from_file(file: File) -> SiloResult<Self> {
        let file_size = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        reader.seek(SeekFrom::Start(0))?;
        let mut magic = [0; MAGIC.len()];
        reader.read_exact(&mut magic).map_err(|err| {
            if err.kind() == std::io::ErrorKind::UnexpectedEof {
                invalid("Incomplete PDB II header")
            } else {
                err.into()
            }
        })?;
        if magic != MAGIC {
            return Err(invalid("Expected the LLNL PDB II file signature"));
        }

        // The lengths and byte permutations are independent of the magic.
        let format_len = usize::from(reader.read_u8()?).saturating_sub(1);
        let mut format = vec![0; format_len];
        reader.read_exact(&mut format)?;
        let [
            pointer @ (4 | 8),
            2,
            4,
            long_bytes @ (4 | 8),
            4,
            8,
            byte_order_and_format @ ..,
        ] = format.as_slice()
        else {
            return Err(SiloError::Unsupported("PDB numeric representation".into()));
        };
        let (endianness, float_format) = match byte_order_and_format {
            [2, 2, 2, 4, 3, 2, 1, 8, 7, 6, 5, 4, 3, 2, 1, tail @ ..] => (Endianness::Little, tail),
            [1, 1, 1, 1, 2, 3, 4, 1, 2, 3, 4, 5, 6, 7, 8, tail @ ..] => (Endianness::Big, tail),
            _ => return Err(SiloError::Unsupported("PDB numeric representation".into())),
        };
        let ieee_single_and_double = [32, 8, 23, 0, 1, 9, 0, 64, 11, 52, 0, 1, 12, 0];
        if float_format != ieee_single_and_double {
            return Err(SiloError::Unsupported("PDB numeric representation".into()));
        }
        let pointer_bytes = u64::from(*pointer);
        let mut line = Vec::new();
        if !read_fields(&mut reader, &mut line)?.eq(["127", "1023"]) {
            return Err(SiloError::Unsupported("PDB floating-point bias".into()));
        }
        let mut offsets = read_fields(&mut reader, &mut line)?;
        let chart_offset: u64 = number(offsets.next())?;
        let table_offset: u64 = number(offsets.next())?;
        if offsets.next().is_some()
            || !(reader.stream_position()? <= chart_offset
                && chart_offset < table_offset
                && table_offset < file_size)
        {
            return Err(invalid("Invalid PDB chart or symbol table offset"));
        }

        reader.seek(SeekFrom::Start(chart_offset))?;
        let mut chart = (&mut reader).take(table_offset - chart_offset);
        let mut group_size = None;
        loop {
            let mut fields = read_fields(&mut chart, &mut line)?;
            match fields.next() {
                Some("\x02") => break,
                Some("Group") => {
                    let size = number(fields.next())?;
                    if !fields
                        .map(|member| member.split_whitespace().collect::<String>())
                        .eq([
                            "char*name",
                            "char*type",
                            "char**comp_names",
                            "char**pdb_names",
                            "integerncomponents",
                        ])
                        || !(pointer_bytes * 4 + 4..=pointer_bytes * 5).contains(&size)
                    {
                        return Err(SiloError::Unsupported("PDB Silo Group layout".into()));
                    }
                    group_size = Some(size);
                }
                _ => (),
            }
        }

        reader.seek(SeekFrom::Start(table_offset))?;
        let mut entries = HashMap::new();
        loop {
            let mut fields = read_fields(&mut reader, &mut line)?;
            let (name, kind) = match (fields.next(), fields.next()) {
                (Some(""), None) => break,
                (Some(name), Some(kind)) => (name, kind),
                _ => return Err(invalid("Incomplete PDB symbol")),
            };
            let count = number(fields.next())?;
            let offset = number(fields.next())?;
            if name.is_empty() || offset > chart_offset || fields.count() % 2 != 0 {
                return Err(invalid(format!("Invalid PDB symbol {name}")));
            }
            let name = name.trim_start_matches('/');
            if entries
                .insert(
                    name.to_owned(),
                    PdbEntry {
                        kind: kind.to_owned(),
                        count,
                        offset,
                    },
                )
                .is_some()
            {
                return Err(invalid(format!("Duplicate PDB symbol {name}")));
            }
        }
        // A segmented symbol needs its block map to locate every element.
        while read_record(&mut reader, &mut line).is_ok() {
            if line == b"Blocks:" {
                read_record(&mut reader, &mut line)?;
                if line != b"\x02" {
                    return Err(SiloError::Unsupported("Segmented PDB arrays".into()));
                }
                break;
            }
        }

        let mut groups: Vec<_> = entries
            .iter()
            .filter(|(_, entry)| entry.kind == "Group *")
            .collect();
        groups.sort_unstable_by_key(|(_, entry)| entry.offset);
        let group_size = match (group_size, groups.is_empty()) {
            (Some(size), _) => size,
            (None, true) => 0,
            (None, false) => return Err(invalid("PDB chart is missing the Group type")),
        };
        let mut symbols = Vec::with_capacity(groups.len());
        for (name, entry) in groups {
            if entry.count != 1 {
                return Err(invalid(format!("Invalid Group count for {name}")));
            }
            let mut group = Self::open_group(
                &mut reader,
                entry.offset,
                chart_offset,
                group_size,
                &mut line,
            )?;
            Self::group_string(&mut group, &mut line)?;
            let (kind, type_id) = group_type(Self::group_string(&mut group, &mut line)?);
            symbols.push(SiloSymbolInfo {
                name: name.clone(),
                type_name: kind.to_owned(),
                offset: entry.offset,
                size: group_size,
                type_id,
            });
        }
        symbols.sort_unstable_by(|left, right| left.name.cmp(&right.name));
        Ok(Self {
            path: None,
            reader: Mutex::new(reader),
            file_size,
            symbols,
            entries,
            chart_offset,
            group_size,
            endianness,
            long_bytes: *long_bytes,
        })
    }

    fn open_group<'a>(
        reader: &'a mut BufReader<File>,
        offset: u64,
        boundary: u64,
        size: u64,
        line: &mut Vec<u8>,
    ) -> SiloResult<std::io::Take<&'a mut BufReader<File>>> {
        reader.seek(SeekFrom::Start(offset))?;
        let mut record = reader.take(
            boundary
                .checked_sub(offset)
                .ok_or_else(|| invalid("Group offset outside data section"))?,
        );
        Self::pointer(&mut record, line, "Group", Some(1))?;
        let mut storage = [0; 40];
        record.read_exact(&mut storage[..size as usize])?;
        Ok(record)
    }

    fn pointer(
        reader: &mut impl BufRead,
        line: &mut Vec<u8>,
        kind: &str,
        count: Option<usize>,
    ) -> SiloResult<usize> {
        let mut fields = read_fields(reader, line)?;
        let length: usize = number(fields.next())?;
        let stored_kind = fields.next().unwrap_or_default();
        let address: u64 = number(fields.next())?;
        let location: u32 = number(fields.next())?;
        if fields.next().is_some()
            || !stored_kind
                .chars()
                .filter(|ch| !ch.is_whitespace())
                .eq(kind.chars())
            || count.is_some_and(|count| length != count)
            || address == u64::MAX
        {
            return Err(invalid(format!("Invalid {kind} pointer in PDB Group")));
        }
        if location != 1 {
            return Err(SiloError::Unsupported(
                "Non-inline PDB Group pointer".into(),
            ));
        }
        Ok(length)
    }

    fn group_string<'a>(reader: &mut impl BufRead, line: &'a mut Vec<u8>) -> SiloResult<&'a str> {
        let length = Self::pointer(reader, line, "char", None)?;
        if length == 0 || length > MAX_RECORD as usize {
            return Err(invalid("Invalid PDB Group string length"));
        }
        line.resize(length, 0);
        reader.read_exact(line)?;
        line.pop()
            .filter(|byte| *byte == 0)
            .ok_or_else(|| invalid("Unterminated PDB Group string"))?;
        std::str::from_utf8(line).map_err(|_| invalid("PDB Group string is not UTF-8"))
    }

    fn components(&self, symbol: &SiloSymbolInfo) -> SiloResult<HashMap<String, String>> {
        let mut line = Vec::new();
        let mut reader = self
            .reader
            .lock()
            .map_err(|_| SiloError::Pdb("PDB reader lock poisoned".into()))?;
        let mut group = Self::open_group(
            &mut reader,
            symbol.offset,
            self.chart_offset,
            self.group_size,
            &mut line,
        )?;
        Self::group_string(&mut group, &mut line)?;
        Self::group_string(&mut group, &mut line)?;
        let count = Self::pointer(&mut group, &mut line, "char*", None)?;
        if count > MAX_RECORD as usize {
            return Err(invalid("Too many Silo object components"));
        }
        let names = (0..count)
            .map(|_| Self::group_string(&mut group, &mut line).map(str::to_owned))
            .collect::<SiloResult<Vec<_>>>()?;
        Self::pointer(&mut group, &mut line, "char*", Some(count))?;
        let mut components = HashMap::with_capacity(count);
        for name in names {
            if components
                .insert(name, Self::group_string(&mut group, &mut line)?.to_owned())
                .is_some()
            {
                return Err(invalid("Duplicate Silo object component"));
            }
        }
        Ok(components)
    }

    pub fn file_size(&self) -> u64 {
        self.file_size
    }
    pub fn endianness(&self) -> Endianness {
        self.endianness
    }
    pub fn symbols(&self) -> &[SiloSymbolInfo] {
        &self.symbols
    }

    pub(crate) fn read_metadata(&self) -> Metadata {
        let meshes = self
            .symbols
            .iter()
            .filter(|symbol| object_kind(symbol.type_id) == ObjectKind::Mesh);
        let leaf_meshes = meshes.clone().filter(|symbol| symbol.type_id != 520);
        let multimeshes = meshes.filter(|symbol| symbol.type_id == 520);
        let field = |symbol, name| {
            let components = self.components(symbol).ok()?;
            u32::try_from(integer(&components, name).ok()?)
                .ok()
                .filter(|&value| value > 0)
        };
        let dimensions =
            common_positive_value(leaf_meshes.clone().map(|symbol| field(symbol, "ndims")));
        let num_domains = if multimeshes.clone().next().is_some() {
            common_positive_value(multimeshes.map(|symbol| field(symbol, "nblocks")))
        } else {
            u32::from(leaf_meshes.take(2).count() == 1)
        };
        Metadata {
            version: self.metadata_text("_silolibinfo").unwrap_or_default(),
            title: self.metadata_text("_fileinfo").unwrap_or_default(),
            dimensions,
            num_domains,
            ..Metadata::default()
        }
    }

    fn metadata_text(&self, name: &str) -> Option<String> {
        let entry = self.entries.get(name)?;
        if entry.count as u64 > MAX_RECORD {
            return None;
        }
        let mut bytes = self.read_array::<u8>(entry).ok()?;
        if let Some(end) = bytes.iter().position(|&byte| byte == 0) {
            bytes.truncate(end);
        }
        String::from_utf8(bytes)
            .ok()
            .filter(|text| !text.is_empty())
    }

    pub fn contains_object(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    fn find(&self, name: &str) -> Option<&SiloSymbolInfo> {
        self.symbols
            .binary_search_by(|symbol| symbol.name.as_str().cmp(name.trim_start_matches('/')))
            .ok()
            .map(|index| &self.symbols[index])
    }

    fn get(&self, name: &str, kind: ObjectKind) -> SiloResult<&SiloSymbolInfo> {
        self.find(name)
            .filter(|symbol| object_kind(symbol.type_id) == kind)
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))
    }

    fn list(&self, kind: ObjectKind) -> Vec<String> {
        self.symbols
            .iter()
            .filter(|symbol| object_kind(symbol.type_id) == kind)
            .map(|symbol| symbol.name.clone())
            .collect()
    }

    pub fn list_meshes(&self) -> Vec<String> {
        self.list(ObjectKind::Mesh)
    }
    pub fn list_variables(&self) -> Vec<String> {
        self.list(ObjectKind::Variable)
    }
    pub fn list_multiblock_variables(&self) -> Vec<String> {
        self.symbols
            .iter()
            .filter(|symbol| symbol.type_id == 521)
            .map(|symbol| symbol.name.clone())
            .collect()
    }
    pub fn list_materials(&self) -> Vec<String> {
        self.list(ObjectKind::Material)
    }

    pub(crate) fn list_all_objects(&self) -> HashMap<String, String> {
        self.symbols
            .iter()
            .map(|symbol| {
                let category = match object_kind(symbol.type_id) {
                    ObjectKind::Mesh => "mesh",
                    ObjectKind::Variable => "variable",
                    ObjectKind::Material => "material",
                    ObjectKind::Other => &symbol.type_name,
                };
                (symbol.name.clone(), category.to_owned())
            })
            .collect()
    }

    pub fn generate_summary(&self, file_path: String) -> RealSiloSummary {
        let mut summary = RealSiloSummary {
            file_path,
            file_size: self.file_size,
            endianness: self.endianness,
            total_objects: self.symbols.len(),
            object_counts: HashMap::new(),
            mesh_names: Vec::new(),
            variable_names: Vec::new(),
            material_names: Vec::new(),
            other_objects: HashMap::new(),
        };
        for symbol in &self.symbols {
            *summary
                .object_counts
                .entry(symbol.type_name.clone())
                .or_default() += 1;
            match object_kind(symbol.type_id) {
                ObjectKind::Mesh => &mut summary.mesh_names,
                ObjectKind::Variable => &mut summary.variable_names,
                ObjectKind::Material => &mut summary.material_names,
                ObjectKind::Other => summary
                    .other_objects
                    .entry(symbol.type_name.clone())
                    .or_default(),
            }
            .push(symbol.name.clone());
        }
        summary
    }

    pub fn get_mesh(&self, name: &str) -> SiloResult<Mesh> {
        let symbol = self.get(name, ObjectKind::Mesh)?;
        if symbol.type_id != 500 && symbol.type_id != 510 {
            return Err(unsupported_object(symbol));
        }
        let components = self.components(symbol)?;
        let ndims = integer(&components, "ndims")?;
        if !(1..=3).contains(&ndims) {
            return Err(invalid(format!("Invalid dimensions for mesh {name}")));
        }
        let ndims = ndims as usize;
        if symbol.type_id == 510 {
            let nnodes = count(&components, "nnodes")?;
            let nzones = count(&components, "nzones")?;
            let coords = (0..ndims)
                .map(|axis| self.coordinate(symbol, &components, axis, nnodes))
                .collect::<SiloResult<_>>()?;
            let zone_name = string_component(&components, "zonelist")?;
            let zone_symbol = self
                .find(&relative_name(&symbol.name, zone_name))
                .ok_or_else(|| invalid(format!("Missing zonelist {zone_name} for mesh {name}")))?;
            let zones = self.components(zone_symbol)?;
            let connectivity = self.integers(zone_symbol, component(&zones, "nodelist")?)?;
            return Ok(Mesh::new_ucd_mesh(
                symbol.name.clone(),
                coords,
                connectivity,
                nnodes,
                nzones,
            ));
        }

        let dims = self.dimensions(symbol, &components, ndims)?;
        let nnodes = dim_product(dims)?;
        let mesh_type = match integer(&components, "coordtype")? {
            130 => MeshType::Rectilinear,
            131 => MeshType::Curvilinear,
            _ => {
                return Err(SiloError::Unsupported(format!(
                    "Coordinate layout for mesh {name}"
                )));
            }
        };
        let mut coords = (0..ndims)
            .map(|axis| {
                let len = if mesh_type == MeshType::Rectilinear {
                    dims[axis]
                } else {
                    nnodes
                };
                self.coordinate(symbol, &components, axis, len)
            })
            .collect::<SiloResult<Vec<_>>>()?;
        if mesh_type == MeshType::Curvilinear {
            let order = integer(&components, "major_order")?;
            for axis in &mut coords {
                normalize_order(axis, dims, order)?;
            }
        }
        let mut mesh = Mesh::new(symbol.name.clone(), mesh_type, ndims as u32);
        mesh.set_coordinates(coords);
        mesh.set_mesh_dims(dims);
        Ok(mesh)
    }

    pub fn get_variable(&self, name: &str) -> SiloResult<Variable> {
        self.read_variable(name, true)
    }

    /// Read the values of a standalone numeric symbol, such as a PION header field.
    pub fn read_numeric(&self, name: &str) -> SiloResult<VariableData> {
        let entry = self
            .entries
            .get(name.trim_start_matches('/'))
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))?;
        match entry.kind.as_str() {
            "short" => self.read_array(entry).map(VariableData::Int16),
            "integer" | "int" => self.read_array(entry).map(VariableData::Int32),
            "float" => self.read_array(entry).map(VariableData::Float32),
            "double" => self.read_array(entry).map(VariableData::Float64),
            "long" if self.long_bytes == 8 => self.read_array(entry).map(VariableData::Int64),
            kind => Err(SiloError::Unsupported(format!(
                "Reading numeric symbol '{name}' of PDB type {kind}"
            ))),
        }
    }

    /// Read a standalone PDB II char symbol, such as a Silo string variable
    /// or a multivar's list of block names, as raw bytes.
    pub fn read_chars(&self, name: &str) -> SiloResult<Vec<u8>> {
        let entry = self
            .entries
            .get(name.trim_start_matches('/'))
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))?;
        if entry.kind != "char" {
            return Err(SiloError::Unsupported(format!(
                "Reading char symbol '{name}' of PDB type {}",
                entry.kind
            )));
        }
        if entry
            .offset
            .checked_add(entry.count as u64)
            .is_none_or(|end| end > self.chart_offset)
        {
            return Err(invalid("Invalid PDB char array"));
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(entry.count)
            .map_err(|err| SiloError::Memory(err.to_string()))?;
        bytes.resize(entry.count, 0);
        let mut reader = self
            .reader
            .lock()
            .map_err(|_| SiloError::Pdb("PDB reader lock poisoned".into()))?;
        reader.seek(SeekFrom::Start(entry.offset))?;
        reader.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    /// All PDB II symbols (plain arrays as well as Silo objects), with their
    /// PDB types, e.g. "double", "char" or "Group *".
    pub fn list_entries(&self) -> HashMap<String, String> {
        self.entries
            .iter()
            .map(|(name, entry)| (name.clone(), entry.kind.clone()))
            .collect()
    }

    fn read_variable(&self, name: &str, include_layout: bool) -> SiloResult<Variable> {
        let symbol = self.get(name, ObjectKind::Variable)?;
        if symbol.type_id != 501 && symbol.type_id != 511 {
            return Err(unsupported_object(symbol));
        }
        let components = self.components(symbol)?;
        if components.contains_key("mixlen") && integer(&components, "mixlen")? != 0 {
            return Err(SiloError::Unsupported(format!(
                "Mixed values for variable {name}"
            )));
        }
        let len = count(&components, "nels")?;
        let ncomps = count(&components, "nvals")?;
        if ncomps == 0 || ncomps > components.len() {
            return Err(invalid(format!(
                "Invalid component count for variable {name}"
            )));
        }
        let mesh_reference = string_component(&components, "meshid")?;
        let mesh_name = if mesh_reference.contains(':') {
            mesh_reference.to_owned()
        } else {
            relative_name(&symbol.name, mesh_reference)
        };
        let centering = decode_centering(integer(&components, "centering")?)?;
        let datatype = integer(&components, "datatype")?;
        let rank = (symbol.type_id == 501)
            .then(|| count(&components, "ndims"))
            .transpose()?;
        let dimensions = if let Some(rank) = rank {
            let dims = self.dimensions(symbol, &components, rank)?;
            if dim_product(dims)? != len {
                return Err(invalid(format!(
                    "Dimensions and sample count disagree for variable {name}"
                )));
            }
            Some((dims, integer(&components, "major_order")?))
        } else {
            None
        };
        let entries = (0..ncomps).map(|index| {
            let entry = self.array(symbol, component(&components, &format!("value{index}"))?)?;
            if entry.count != len {
                return Err(invalid(format!(
                    "Incorrect sample count for variable {name}"
                )));
            }
            Ok(entry)
        });
        let data = match variable_datatype(datatype, name)? {
            DataType::Int32 => VariableData::Int32(self.read_components(entries, dimensions)?),
            DataType::Int16 => VariableData::Int16(self.read_components(entries, dimensions)?),
            DataType::Float32 => VariableData::Float32(self.read_components(entries, dimensions)?),
            DataType::Float64 => VariableData::Float64(self.read_components(entries, dimensions)?),
            DataType::UInt8 => VariableData::UInt8(self.read_components(entries, dimensions)?),
            DataType::Int64 => unreachable!("PDB II long variables are not decoded"),
        };
        let units = components
            .get("units")
            .map(|_| string_component(&components, "units").map(str::to_owned))
            .transpose()?;
        let mut variable = Variable::from_components(
            symbol.name.clone(),
            mesh_name,
            centering,
            ncomps,
            data,
            units,
        );
        if let (true, Some(rank), Some((dims, _))) = (include_layout, rank, dimensions) {
            let mut files = BlockFiles::new(self);
            let needs_mesh = ["min_index", "max_index"]
                .into_iter()
                .any(|key| components.get(key).is_some_and(|value| value.contains(':')));
            let external_mesh = needs_mesh
                .then(|| {
                    let owner = ObjectReference {
                        file: None,
                        name: symbol.name.clone(),
                    };
                    files.resolve(&owner, mesh_reference)
                })
                .transpose()?;
            let mesh_source = if let Some(reference) = &external_mesh {
                Some((files.open(reference)?, reference))
            } else {
                None
            };
            let active = self.active_ranges(symbol, &components, rank, dims, mesh_source)?;
            variable.set_structured_layout(dims, active);
        }
        Ok(variable)
    }

    pub fn get_multiblock_grid(&self, name: &str) -> SiloResult<RectilinearGrid> {
        let symbol = self.get(name, ObjectKind::Variable)?;
        if symbol.type_id != 521 {
            return Err(invalid(format!("'{name}' is not a multiblock variable")));
        }
        self.read_grid(name, GridSelection::All)
    }

    pub fn read_grid(&self, name: &str, selection: GridSelection) -> SiloResult<RectilinearGrid> {
        let symbol = self.get(name, ObjectKind::Variable)?;
        let owner = ObjectReference {
            file: None,
            name: symbol.name.clone(),
        };
        let mut files = BlockFiles::new(self);
        let fields = self.components(symbol)?;
        let (names, mesh, mut mesh_names) = if symbol.type_id == 521 {
            let names =
                files.block_references(&owner, ObjectKind::Variable, 521, "varnames", "nvars")?;
            let mesh = fields
                .contains_key("mmesh_name")
                .then(|| files.resolve(&owner, string_component(&fields, "mmesh_name")?))
                .transpose()?;
            let mesh_names = mesh
                .as_ref()
                .map(|mesh| {
                    files
                        .block_references(mesh, ObjectKind::Mesh, 520, "meshnames", "nblocks")
                        .map(|names| names.into_iter().collect::<HashSet<_>>())
                })
                .transpose()?;
            (names, mesh, mesh_names)
        } else if symbol.type_id == 501 {
            let mesh = files.resolve(&owner, string_component(&fields, "meshid")?)?;
            (vec![owner], Some(mesh), None)
        } else {
            return Err(unsupported_object(symbol));
        };
        let mut blocks = Vec::with_capacity(names.len());
        for name in &names {
            let reader = files.open(name)?;
            let symbol = reader.get(&name.name, ObjectKind::Variable)?;
            if symbol.type_id != 501 {
                return Err(unsupported_object(symbol));
            }
            let fields = reader.components(symbol)?;
            let mesh_name = files.resolve(name, string_component(&fields, "meshid")?)?;
            if mesh_names
                .as_mut()
                .is_some_and(|meshes| !meshes.remove(&mesh_name))
            {
                return Err(invalid(format!(
                    "Unexpected or duplicate mesh '{mesh_name}' in block '{name}'"
                )));
            }
            let mesh = files.open(&mesh_name)?.get_mesh(&mesh_name.name)?;
            let mesh_source = (files.reader(&mesh_name), &mesh_name);
            blocks.push(
                files
                    .reader(name)
                    .rectilinear_block(name, &fields, &mesh, mesh_source)?,
            );
        }
        if mesh_names.is_some_and(|names| !names.is_empty()) {
            return Err(invalid(format!(
                "Multiblock variable '{name}' does not cover its multimesh"
            )));
        }
        multiblock::assemble(
            symbol.name.clone(),
            mesh.map(|mesh| mesh.to_string()),
            blocks,
            selection,
            |index| {
                let name = &names[index];
                files.reader(name).read_variable(&name.name, false)
            },
        )
    }

    fn block_names(
        &self,
        symbol: &SiloSymbolInfo,
        fields: &HashMap<String, String>,
        list: &str,
        length: &str,
    ) -> SiloResult<Vec<String>> {
        let count = count(fields, length)?;
        if !fields.contains_key(list) {
            return Err(SiloError::Unsupported(format!(
                "'{}' requires an explicit {list} array",
                symbol.name
            )));
        }
        let entry = self.array(symbol, component(fields, list)?)?;
        let bytes = self.read_array::<u8>(entry)?;
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| invalid(format!("Invalid block name text in '{}'", symbol.name)))?
            .trim_end_matches('\0');
        // Silo string lists may include an initial and a final delimiter.
        let text = text.strip_prefix(';').unwrap_or(text);
        let text = text.strip_suffix(';').unwrap_or(text);
        let mut names = Vec::new();
        for reference in text.split(';') {
            if reference.is_empty() || reference == "EMPTY" {
                return Err(SiloError::Unsupported(format!(
                    "'{}' contains an empty block reference",
                    symbol.name
                )));
            }
            names.push(reference.to_owned());
        }
        if count == 0 || names.len() != count {
            return Err(invalid(format!(
                "Incorrect block count in '{}'",
                symbol.name
            )));
        }
        Ok(names)
    }

    fn rectilinear_block(
        &self,
        name: &ObjectReference,
        fields: &HashMap<String, String>,
        mesh: &Mesh,
        mesh_source: (&RealSiloReader, &ObjectReference),
    ) -> SiloResult<Block> {
        let symbol = self.get(&name.name, ObjectKind::Variable)?;
        let centering = decode_centering(integer(fields, "centering")?)?;
        if count(fields, "nvals")? != 1
            || !matches!(centering, VariableCentering::Node | VariableCentering::Zone)
        {
            return Err(SiloError::Unsupported(format!(
                "Rectilinear grid requires a node- or zone-centered scalar in '{name}'"
            )));
        }
        if mesh.mesh_type() != &MeshType::Rectilinear {
            return Err(SiloError::Unsupported(format!(
                "Non-rectilinear mesh '{}'",
                mesh.name()
            )));
        }
        mesh.validate()?;
        let rank = count(fields, "ndims")?;
        let dims = self.dimensions(symbol, fields, rank)?;
        if mesh.dimensions() as usize != rank
            || mesh.coordinates().iter().zip(dims).any(|(nodes, size)| {
                nodes.len() != size + usize::from(centering == VariableCentering::Zone)
            })
        {
            return Err(invalid(format!(
                "Mesh and variable dimensions disagree in block '{name}'"
            )));
        }
        let active = self.active_ranges(symbol, fields, rank, dims, Some(mesh_source))?;
        let mut coordinates: [Vec<f64>; 3] = Default::default();
        for (axis, nodes) in mesh.coordinates().iter().enumerate() {
            coordinates[axis] = nodes.clone();
        }
        let units = fields
            .contains_key("units")
            .then(|| string_component(fields, "units").map(str::to_owned))
            .transpose()?;
        let data_type = variable_datatype(integer(fields, "datatype")?, &name.name)?;
        Block::new(
            name.to_string(),
            dims,
            active,
            coordinates,
            centering,
            units,
            data_type,
        )
    }

    fn active_ranges(
        &self,
        symbol: &SiloSymbolInfo,
        fields: &HashMap<String, String>,
        rank: usize,
        dims: [usize; 3],
        mesh_source: Option<(&RealSiloReader, &ObjectReference)>,
    ) -> SiloResult<[std::ops::Range<usize>; 3]> {
        let name = &symbol.name;
        let mut active = dims.map(|size| 0..size);
        for (key, lower) in [("min_index", true), ("max_index", false)] {
            if let Some(reference) = fields.get(key) {
                let bounds = if let Some((_, target)) = reference.rsplit_once(':') {
                    // PDB may prepend the variable's group to external mesh array references.
                    let target = target.trim_start_matches('/');
                    let (reader, mesh) = mesh_source.ok_or_else(|| {
                        invalid(format!("Missing mesh for external {key} in '{name}'"))
                    })?;
                    let suffix = target.strip_prefix(&mesh.name);
                    if (lower && suffix != Some("_min_index"))
                        || (!lower && !matches!(suffix, Some("_max_index_n" | "_max_index_z")))
                    {
                        return Err(invalid(format!("Invalid external {key} in '{name}'")));
                    }
                    let entry = reader.entries.get(target).ok_or_else(|| {
                        invalid(format!("Missing PDB array {target} in '{mesh}'"))
                    })?;
                    reader.read_array(entry)?
                } else {
                    self.integers(symbol, reference)?
                };
                if bounds.len() != rank {
                    return Err(invalid(format!("Incorrect {key} length in block '{name}'")));
                }
                for (axis, bound) in bounds.into_iter().enumerate() {
                    let bound = usize::try_from(bound)
                        .map_err(|_| invalid(format!("Negative {key} in block '{name}'")))?;
                    if lower {
                        active[axis].start = bound;
                    } else {
                        active[axis].end = bound + 1;
                    }
                }
            }
        }
        if active
            .iter()
            .zip(dims)
            .any(|(range, size)| range.is_empty() || range.end > size)
        {
            return Err(invalid(format!(
                "Invalid active sample bounds in block '{name}'"
            )));
        }
        Ok(active)
    }

    pub fn get_material(&self, name: &str) -> SiloResult<Material> {
        let symbol = self.get(name, ObjectKind::Material)?;
        let components = self.components(symbol)?;
        if components.contains_key("mixlen") && integer(&components, "mixlen")? != 0 {
            return Err(SiloError::Unsupported(format!("Mixed material {name}")));
        }
        let dims = self.dimensions(symbol, &components, count(&components, "ndims")?)?;
        let numbers = self.integers(symbol, component(&components, "matnos")?)?;
        if numbers.len() != count(&components, "nmat")? {
            return Err(invalid(format!("Incorrect material count for {name}")));
        }
        let mut zones = self.integers(symbol, component(&components, "matlist")?)?;
        if zones.len() != dim_product(dims)? {
            return Err(invalid(format!("Incorrect material zone count for {name}")));
        }
        normalize_order(&mut zones, dims, integer(&components, "major_order")?)?;
        let mesh = relative_name(&symbol.name, string_component(&components, "meshid")?);
        Material::from_zone_materials(symbol.name.clone(), mesh, numbers, Vec::new(), zones)
    }

    fn dimensions(
        &self,
        symbol: &SiloSymbolInfo,
        components: &HashMap<String, String>,
        ndims: usize,
    ) -> SiloResult<[usize; 3]> {
        if !(1..=3).contains(&ndims) {
            return Err(invalid("Invalid structured grid dimension count"));
        }
        let sizes = self.integers(symbol, component(components, "dims")?)?;
        if sizes.len() != ndims {
            return Err(invalid(
                "Structured grid dimensions have an incorrect length",
            ));
        }
        let mut dims = [1; 3];
        for (axis, size) in sizes.into_iter().enumerate() {
            dims[axis] = usize::try_from(size).map_err(|_| invalid("Negative grid dimension"))?;
        }
        Ok(dims)
    }

    fn coordinate(
        &self,
        symbol: &SiloSymbolInfo,
        components: &HashMap<String, String>,
        axis: usize,
        len: usize,
    ) -> SiloResult<Vec<f64>> {
        let entry = self.array(symbol, component(components, &format!("coord{axis}"))?)?;
        if entry.count != len {
            return Err(invalid(format!(
                "Incorrect coordinate count for {}",
                symbol.name
            )));
        }
        match entry.kind.as_str() {
            "float" => Ok(self
                .read_array::<f32>(entry)?
                .into_iter()
                .map(f64::from)
                .collect()),
            "double" => self.read_array(entry),
            other => Err(SiloError::Unsupported(format!(
                "Coordinate datatype {other}"
            ))),
        }
    }

    fn array(&self, symbol: &SiloSymbolInfo, reference: &str) -> SiloResult<&PdbEntry> {
        let entry = match reference.strip_prefix('/') {
            Some(absolute) => self.entries.get(absolute),
            None => self.entries.get(&relative_name(&symbol.name, reference)),
        };
        entry.ok_or_else(|| {
            invalid(format!(
                "{} refers to missing PDB array {reference}",
                symbol.name
            ))
        })
    }

    fn integers(&self, symbol: &SiloSymbolInfo, reference: &str) -> SiloResult<Vec<i32>> {
        self.read_array(self.array(symbol, reference)?)
    }

    fn read_components<'a, T: PdbNumber>(
        &self,
        entries: impl Iterator<Item = SiloResult<&'a PdbEntry>>,
        dimensions: Option<([usize; 3], i32)>,
    ) -> SiloResult<Vec<T>> {
        let mut components = entries.map(|entry| {
            let mut values = self.read_array(entry?)?;
            if let Some((dims, order)) = dimensions {
                normalize_order(&mut values, dims, order)?;
            }
            Ok::<_, SiloError>(values)
        });
        let mut values = components.next().transpose()?.unwrap_or_default();
        for component in components {
            let component = component?;
            values
                .try_reserve(component.len())
                .map_err(|err| SiloError::Memory(err.to_string()))?;
            values.extend(component);
        }
        Ok(values)
    }

    fn read_array<T: PdbNumber>(&self, entry: &PdbEntry) -> SiloResult<Vec<T>> {
        let kind = T::KIND;
        let len = entry
            .count
            .checked_mul(size_of::<T>())
            .ok_or_else(|| invalid("PDB array length overflow"))? as u64;
        if (entry.kind != kind && !(kind == "integer" && entry.kind == "int"))
            || entry
                .offset
                .checked_add(len)
                .is_none_or(|end| end > self.chart_offset)
        {
            return Err(invalid(format!("Invalid PDB {kind} array")));
        }
        let mut values = Vec::new();
        values
            .try_reserve_exact(entry.count)
            .map_err(|err| SiloError::Memory(err.to_string()))?;
        values.resize(entry.count, T::default());
        let mut reader = self
            .reader
            .lock()
            .map_err(|_| SiloError::Pdb("PDB reader lock poisoned".into()))?;
        reader.seek(SeekFrom::Start(entry.offset))?;
        T::read_into(&mut *reader, self.endianness, &mut values)?;
        Ok(values)
    }
}

fn unsupported_object(symbol: &SiloSymbolInfo) -> SiloError {
    SiloError::Unsupported(format!(
        "Reading {} '{}' with the PDB reader",
        symbol.type_name, symbol.name
    ))
}

fn common_positive_value(mut values: impl Iterator<Item = Option<u32>>) -> u32 {
    match values.next() {
        Some(Some(value)) if values.all(|other| other == Some(value)) => value,
        _ => 0,
    }
}

fn component<'a>(values: &'a HashMap<String, String>, name: &str) -> SiloResult<&'a str> {
    values
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| invalid(format!("Missing Silo component {name}")))
}

fn integer(values: &HashMap<String, String>, name: &str) -> SiloResult<i32> {
    component(values, name)?
        .strip_prefix("'<i>")
        .and_then(|value| value.strip_suffix('\''))
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| invalid(format!("Invalid Silo integer component {name}")))
}

fn count(values: &HashMap<String, String>, name: &str) -> SiloResult<usize> {
    usize::try_from(integer(values, name)?)
        .map_err(|_| invalid(format!("Negative Silo count {name}")))
}

fn string_component<'a>(values: &'a HashMap<String, String>, name: &str) -> SiloResult<&'a str> {
    component(values, name)?
        .strip_prefix("'<s>")
        .and_then(|value| value.strip_suffix('\''))
        .ok_or_else(|| invalid(format!("Invalid Silo string component {name}")))
}

fn relative_name(group: &str, reference: &str) -> String {
    if let Some(absolute) = reference.strip_prefix('/') {
        absolute.to_owned()
    } else if let Some((directory, _)) = group.rsplit_once('/') {
        format!("{directory}/{reference}")
    } else {
        reference.to_owned()
    }
}

pub(crate) fn dim_product(dims: [usize; 3]) -> SiloResult<usize> {
    dims.into_iter().try_fold(1usize, |product, dim| {
        product
            .checked_mul(dim)
            .filter(|size| *size > 0)
            .ok_or_else(|| invalid("Invalid structured grid size"))
    })
}

pub(crate) fn decode_centering(code: i32) -> SiloResult<VariableCentering> {
    match code {
        110 => Ok(VariableCentering::Node),
        111 => Ok(VariableCentering::Zone),
        112 => Ok(VariableCentering::Face),
        114 => Ok(VariableCentering::Edge),
        _ => Err(SiloError::Unsupported(format!("Silo centering {code}"))),
    }
}

fn variable_datatype(code: i32, name: &str) -> SiloResult<DataType> {
    match code {
        16 => Ok(DataType::Int32),
        17 => Ok(DataType::Int16),
        19 => Ok(DataType::Float32),
        20 => Ok(DataType::Float64),
        21 => Ok(DataType::UInt8),
        _ => Err(SiloError::Unsupported(format!(
            "Silo datatype {code} for variable {name}"
        ))),
    }
}

/// Normalize Silo column-major arrays to the API's x-fastest order.
pub(crate) fn normalize_order<T: Copy>(
    values: &mut Vec<T>,
    dims: [usize; 3],
    order: i32,
) -> SiloResult<()> {
    if dim_product(dims)? != values.len() {
        return Err(invalid("Data length does not match grid dimensions"));
    }
    match order {
        0 => Ok(()),
        1 => {
            let [nx, ny, nz] = dims;
            let mut row_major = Vec::with_capacity(values.len());
            for z in 0..nz {
                for y in 0..ny {
                    for x in 0..nx {
                        row_major.push(values[z + nz * (y + ny * x)]);
                    }
                }
            }
            *values = row_major;
            Ok(())
        }
        _ => Err(SiloError::Unsupported(format!("Silo major order {order}"))),
    }
}

impl RealSiloSummary {
    pub fn print(&self) {
        println!("File: {}", self.file_path);
        println!("File size: {} bytes", self.file_size);
        println!("Endianness: {:?}", self.endianness);
        println!("Total objects: {}", self.total_objects);
        let mut counts: Vec<_> = self.object_counts.iter().collect();
        counts.sort_unstable();
        for (kind, count) in counts {
            println!("  {kind}: {count}");
        }
    }
}
