//! High-level readers backed by the installed LLNL Silo library.

use crate::error::{SiloError, SiloResult};
use crate::ffi::*;
use crate::objects::mesh::MeshType;
use crate::objects::var::VariableData;
use crate::objects::{Material, Mesh, Metadata, Variable};
use crate::real_silo::{decode_centering, dim_product, normalize_order};
use crate::silo_types::Centering;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_long, c_void};
use std::path::Path;
use std::ptr::NonNull;

pub struct FfiBackedSiloFile {
    ffi_handle: FfiSiloFile,
    metadata: Metadata,
}

impl FfiBackedSiloFile {
    pub fn open<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        let path = path
            .as_ref()
            .to_str()
            .ok_or_else(|| SiloError::InvalidName("libsilo requires a UTF-8 file path".into()))?;
        let ffi_handle = FfiSiloFile::open(path)?;
        let metadata = Metadata::with_fields(ffi_handle.version(), path.to_owned(), HashMap::new());
        Ok(Self {
            ffi_handle,
            metadata,
        })
    }

    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    pub fn file_path(&self) -> &str {
        self.ffi_handle.file_path()
    }

    pub fn list_meshes(&self) -> Vec<String> {
        self.ffi_handle.list_meshes().unwrap_or_default()
    }
    pub fn list_variables(&self) -> Vec<String> {
        self.ffi_handle.list_variables().unwrap_or_default()
    }
    pub fn list_materials(&self) -> Vec<String> {
        self.ffi_handle.list_materials().unwrap_or_default()
    }

    pub fn list_all_objects(&self) -> SiloResult<HashMap<String, String>> {
        let mut objects = HashMap::new();
        for (kind, names) in [
            ("mesh", self.ffi_handle.list_meshes()?),
            ("variable", self.ffi_handle.list_variables()?),
            ("material", self.ffi_handle.list_materials()?),
        ] {
            objects.extend(names.into_iter().map(|name| (name, kind.to_owned())));
        }
        Ok(objects)
    }

    pub fn contains_object(&self, name: &str) -> bool {
        self.ffi_handle.object_type(name).is_ok()
    }

    pub fn get_mesh(&self, name: &str) -> SiloResult<Mesh> {
        match self.ffi_handle.object_type(name)? {
            kind if kind == DB_QUADMESH
                || kind == DB_QUAD_RECT as i32
                || kind == DB_QUAD_CURV as i32 =>
            {
                let owned = Owned(
                    self.ffi_handle.get_named(name, DBGetQuadmesh)?,
                    DBFreeQuadmesh,
                );
                let mesh = owned.as_ref();
                let ndims = rank(mesh.ndims)?;
                let dims = dimensions(mesh.dims, ndims)?;
                let nspace = if mesh.nspace == 0 {
                    ndims
                } else {
                    rank(mesh.nspace)?
                };
                let nnodes = dim_product(dims)?;
                let mesh_type = match mesh.coordtype as u32 {
                    DB_COLLINEAR => MeshType::Rectilinear,
                    DB_NONCOLLINEAR => MeshType::Curvilinear,
                    _ => return Err(invalid("Unsupported mesh coordinate layout")),
                };
                if mesh_type == MeshType::Rectilinear && nspace != ndims {
                    return Err(invalid(
                        "Rectilinear mesh rank and coordinate count disagree",
                    ));
                }
                let mut coordinates = Vec::with_capacity(nspace);
                for axis in 0..nspace {
                    let len = if mesh_type == MeshType::Rectilinear {
                        dims[axis]
                    } else {
                        nnodes
                    };
                    let mut coords = unsafe { copy_coords(mesh.coords[axis], mesh.datatype, len)? };
                    if mesh_type == MeshType::Curvilinear {
                        normalize_order(&mut coords, dims, mesh.major_order)?;
                    }
                    coordinates.push(coords);
                }
                let mut result = Mesh::new(name.to_owned(), mesh_type, nspace as u32);
                result.set_coordinates(coordinates);
                result.set_mesh_dims(dims);
                Ok(result)
            }
            DB_UCDMESH => {
                let owned = Owned(
                    self.ffi_handle.get_named(name, DBGetUcdmesh)?,
                    DBFreeUcdmesh,
                );
                let mesh = owned.as_ref();
                let nnodes = nonnegative(mesh.nnodes)?;
                let zones = unsafe { mesh.zones.as_ref() }.ok_or_else(|| {
                    SiloError::Unsupported(format!("Mesh '{name}' has no standard zonelist"))
                })?;
                let nzones = nonnegative(zones.nzones)?;
                let connectivity =
                    unsafe { copy_slice(zones.nodelist, nonnegative(zones.lnodelist)?)?.to_vec() };
                let coords = mesh.coords[..rank(mesh.ndims)?]
                    .iter()
                    .map(|&coord| unsafe { copy_coords(coord, mesh.datatype, nnodes) })
                    .collect::<SiloResult<_>>()?;
                Ok(Mesh::new_ucd_mesh(
                    name.to_owned(),
                    coords,
                    connectivity,
                    nnodes,
                    nzones,
                ))
            }
            _ => Err(unsupported("mesh", name)),
        }
    }

    pub fn get_variable(&self, name: &str) -> SiloResult<Variable> {
        match self.ffi_handle.object_type(name)? {
            DB_QUADVAR => {
                let owned = Owned(
                    self.ffi_handle.get_named(name, DBGetQuadvar)?,
                    DBFreeQuadvar,
                );
                let var = owned.as_ref();
                if var.mixlen != 0 {
                    return Err(unsupported("mixed variable", name));
                }
                let rank = rank(var.ndims)?;
                let dims = dimensions(var.dims, rank)?;
                let len = nonnegative(var.nels)?;
                if dim_product(dims)? != len {
                    return Err(invalid("Variable dimensions and sample count disagree"));
                }
                let arrays = unsafe { copy_slice(var.vals, nonnegative(var.nvals)?)? };
                let values =
                    unsafe { copy_data(arrays, var.datatype, len, Some((dims, var.major_order)))? };
                let mut variable = Variable::from_components(
                    name.to_owned(),
                    mesh_reference(name, unsafe { copy_string(var.meshname) }),
                    decode_centering(var.centering)?,
                    arrays.len(),
                    values,
                    unsafe { copy_string(var.units) },
                );
                let mut active = dims.map(|size| 0..size);
                for (axis, bounds) in active.iter_mut().enumerate().take(rank) {
                    let start = nonnegative(var.min_index[axis])?;
                    let end = nonnegative(var.max_index[axis])? + 1;
                    if start >= end || end > bounds.end {
                        return Err(invalid("Invalid active variable bounds"));
                    }
                    *bounds = start..end;
                }
                variable.set_structured_layout(dims, active);
                Ok(variable)
            }
            DB_UCDVAR => {
                let owned = Owned(self.ffi_handle.get_named(name, DBGetUcdvar)?, DBFreeUcdvar);
                let var = owned.as_ref();
                if var.mixlen != 0 {
                    return Err(unsupported("mixed variable", name));
                }
                let arrays = unsafe { copy_slice(var.vals, nonnegative(var.nvals)?)? };
                let values =
                    unsafe { copy_data(arrays, var.datatype, nonnegative(var.nels)?, None)? };
                Ok(Variable::from_components(
                    name.to_owned(),
                    mesh_reference(name, unsafe { copy_string(var.meshname) }),
                    decode_centering(var.centering)?,
                    arrays.len(),
                    values,
                    unsafe { copy_string(var.units) },
                ))
            }
            DB_VARIABLE => {
                let (datatype, len) = self.ffi_handle.inquire_variable(name)?;
                let values = Owned(self.ffi_handle.get_named(name, DBGetVar)?, free);
                let data =
                    unsafe { copy_data(&[values.0.as_ptr()], datatype, nonnegative(len)?, None)? };
                Ok(Variable::new_with_data(
                    name.to_owned(),
                    data,
                    Centering::Unknown,
                ))
            }
            _ => Err(unsupported("variable", name)),
        }
    }

    pub fn get_material(&self, name: &str) -> SiloResult<Material> {
        if self.ffi_handle.object_type(name)? != DB_MATERIAL {
            return Err(unsupported("material", name));
        }
        let owned = Owned(
            self.ffi_handle.get_named(name, DBGetMaterial)?,
            DBFreeMaterial,
        );
        let material = owned.as_ref();
        if material.mixlen != 0 {
            return Err(unsupported("mixed material", name));
        }
        let dims = dimensions(material.dims, rank(material.ndims)?)?;
        let count = nonnegative(material.nmat)?;
        let numbers = unsafe { copy_slice(material.matnos, count)? }.to_vec();
        let names = unsafe { c_string_array_to_vec(material.matnames.cast(), count) };
        let mut zones = unsafe { copy_slice(material.matlist, dim_product(dims)?)? }.to_vec();
        normalize_order(&mut zones, dims, material.major_order)?;
        Material::from_zone_materials(
            name.to_owned(),
            mesh_reference(name, unsafe { copy_string(material.meshname) }),
            numbers,
            names,
            zones,
        )
    }
}

struct Owned<T>(NonNull<T>, unsafe extern "C" fn(*mut T));

impl<T> Owned<T> {
    fn as_ref(&self) -> &T {
        unsafe { self.0.as_ref() }
    }
}

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        let _lock = silo_lock();
        unsafe { (self.1)(self.0.as_ptr()) };
    }
}

unsafe extern "C" {
    fn free(ptr: *mut c_void);
}

fn invalid(message: &str) -> SiloError {
    SiloError::InvalidFormat(message.to_owned())
}

fn unsupported(kind: &str, name: &str) -> SiloError {
    SiloError::Unsupported(format!("Reading {kind} '{name}' with libsilo"))
}

fn rank(rank: i32) -> SiloResult<usize> {
    if (1..=3).contains(&rank) {
        Ok(rank as usize)
    } else {
        Err(invalid("Invalid Silo rank"))
    }
}

fn nonnegative(count: i32) -> SiloResult<usize> {
    usize::try_from(count).map_err(|_| invalid("Negative Silo count"))
}

fn dimensions(dims: [i32; 3], rank: usize) -> SiloResult<[usize; 3]> {
    let mut result = [1; 3];
    for axis in 0..rank {
        result[axis] = nonnegative(dims[axis])?;
    }
    Ok(result)
}

fn mesh_reference(name: &str, mesh: Option<String>) -> String {
    let mesh = mesh.unwrap_or_default();
    if !mesh.is_empty() && !mesh.starts_with('/') {
        if let Some((dir, _)) = name.rsplit_once('/') {
            return format!("{dir}/{mesh}");
        }
    }
    mesh
}

// The caller holds the native object containing the array until the copy ends.
unsafe fn copy_slice<'a, T>(ptr: *const T, len: usize) -> SiloResult<&'a [T]> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() || len > isize::MAX as usize / size_of::<T>() {
        return Err(invalid("Invalid array returned by libsilo"));
    }
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

unsafe fn copy_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        Some(
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned(),
        )
    }
}

unsafe fn copy_coords(ptr: *const c_void, datatype: i32, len: usize) -> SiloResult<Vec<f64>> {
    match datatype as u32 {
        DB_DOUBLE => Ok(unsafe { copy_slice::<f64>(ptr.cast(), len)? }.to_vec()),
        DB_FLOAT => Ok(unsafe { copy_slice::<f32>(ptr.cast(), len)? }
            .iter()
            .map(|&value| f64::from(value))
            .collect()),
        _ => Err(invalid(
            "Unsupported coordinate datatype returned by libsilo",
        )),
    }
}

unsafe fn copy_data(
    arrays: &[*mut c_void],
    datatype: i32,
    len: usize,
    layout: Option<([usize; 3], i32)>,
) -> SiloResult<VariableData> {
    if arrays.is_empty() {
        return Err(invalid("Silo variable has no components"));
    }
    macro_rules! values {
        ($source:ty, $variant:ident, $cast:expr) => {{
            let mut data = Vec::new();
            for &ptr in arrays {
                let mut values = unsafe { copy_slice::<$source>(ptr.cast(), len)? }.to_vec();
                if let Some((dims, order)) = layout {
                    normalize_order(&mut values, dims, order)?;
                }
                data.extend(values.into_iter().map($cast));
            }
            VariableData::$variant(data)
        }};
    }
    Ok(match datatype as u32 {
        DB_DOUBLE => values!(f64, Float64, |value| value),
        DB_FLOAT => values!(f32, Float32, |value| value),
        DB_INT => values!(i32, Int32, |value| value),
        DB_SHORT => values!(i16, Int16, |value| value),
        DB_LONG => values!(c_long, Int64, |value| value as i64),
        DB_LONG_LONG => values!(i64, Int64, |value| value),
        DB_CHAR => values!(u8, UInt8, |value| value),
        _ => return Err(SiloError::Unsupported(format!("Silo datatype {datatype}"))),
    })
}

// Implement the same deprecated methods for compatibility
impl FfiBackedSiloFile {
    /// **Deprecated**: Use `open` instead.
    #[deprecated(since = "0.1.0", note = "Use `FfiBackedSiloFile::open` instead")]
    pub fn new<P: AsRef<Path>>(path: P) -> SiloResult<Self> {
        Self::open(path)
    }

    /// **Deprecated**: Use `get_mesh` instead.
    #[deprecated(since = "0.1.0", note = "Use `get_mesh` instead")]
    pub fn read_mesh(&self, name: &str) -> SiloResult<Mesh> {
        self.get_mesh(name)
    }

    /// **Deprecated**: Use `get_variable` instead.
    #[deprecated(since = "0.1.0", note = "Use `get_variable` instead")]
    pub fn read_variable(&self, name: &str) -> SiloResult<Variable> {
        self.get_variable(name)
    }

    /// **Deprecated**: Use `get_material` instead.
    #[deprecated(since = "0.1.0", note = "Use `get_material` instead")]
    pub fn read_material(&self, name: &str) -> SiloResult<Material> {
        self.get_material(name)
    }
}
