//! LLNL Silo bindings generated from the installed header.

use crate::error::{SiloError, SiloResult};
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::NonNull;
use std::sync::{Mutex, MutexGuard};

#[allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
mod bindings {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

pub use bindings::*;

static SILO_CALLS: Mutex<()> = Mutex::new(());

pub(crate) fn silo_lock() -> MutexGuard<'static, ()> {
    SILO_CALLS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct FfiSiloFile {
    handle: NonNull<DBfile>,
    file_path: String,
}

impl FfiSiloFile {
    pub fn open<P: AsRef<str>>(path: P) -> SiloResult<Self> {
        let path = path.as_ref();
        let c_path = c_name(path)?;
        let _lock = silo_lock();
        let handle =
            NonNull::new(unsafe { DBOpenReal(c_path.as_ptr(), DB_UNKNOWN as i32, DB_READ as i32) })
                .ok_or_else(|| SiloError::Ffi(format!("Failed to open Silo file {path}")))?;
        Ok(Self {
            handle,
            file_path: path.to_owned(),
        })
    }

    /// The table of contents is owned by libsilo.
    pub fn get_toc(&self) -> SiloResult<*const DBtoc> {
        let _lock = silo_lock();
        let toc = unsafe { DBGetToc(self.handle.as_ptr()) };
        if toc.is_null() {
            Err(SiloError::Ffi(
                "Failed to obtain Silo table of contents".into(),
            ))
        } else {
            Ok(toc)
        }
    }

    fn list(
        &self,
        select: impl FnOnce(&DBtoc) -> Vec<(*mut *mut c_char, i32)>,
    ) -> SiloResult<Vec<String>> {
        // This handle stays on its creating thread, so its table remains valid here.
        let toc = unsafe { &*self.get_toc()? };
        let mut names = Vec::new();
        for (entries, count) in select(toc) {
            names.extend(unsafe { c_string_array_to_vec(entries.cast(), count.max(0) as usize) });
        }
        names.sort_unstable();
        Ok(names)
    }

    pub fn list_meshes(&self) -> SiloResult<Vec<String>> {
        self.list(|toc| {
            vec![
                (toc.qmesh_names, toc.nqmesh),
                (toc.ucdmesh_names, toc.nucdmesh),
                (toc.ptmesh_names, toc.nptmesh),
                (toc.csgmesh_names, toc.ncsgmesh),
                (toc.multimesh_names, toc.nmultimesh),
            ]
        })
    }

    pub fn list_variables(&self) -> SiloResult<Vec<String>> {
        self.list(|toc| {
            vec![
                (toc.var_names, toc.nvar),
                (toc.qvar_names, toc.nqvar),
                (toc.ucdvar_names, toc.nucdvar),
                (toc.ptvar_names, toc.nptvar),
                (toc.csgvar_names, toc.ncsgvar),
                (toc.multivar_names, toc.nmultivar),
            ]
        })
    }

    pub fn list_materials(&self) -> SiloResult<Vec<String>> {
        self.list(|toc| {
            vec![
                (toc.mat_names, toc.nmat),
                (toc.multimat_names, toc.nmultimat),
            ]
        })
    }

    /// The caller owns the returned mesh and must release it with `DBFreeQuadmesh`.
    pub fn get_quad_mesh(&self, name: &str) -> SiloResult<*const DBquadmesh> {
        Ok(self.get_named(name, DBGetQuadmesh)?.as_ptr())
    }

    /// The caller owns the returned mesh and must release it with `DBFreeUcdmesh`.
    pub fn get_ucd_mesh(&self, name: &str) -> SiloResult<*const DBucdmesh> {
        Ok(self.get_named(name, DBGetUcdmesh)?.as_ptr())
    }

    /// The caller owns the returned data and must release it with C's `free`.
    pub fn get_variable_raw(&self, name: &str) -> SiloResult<*const c_void> {
        Ok(self.get_named(name, DBGetVar)?.as_ptr())
    }

    pub fn inquire_variable(&self, name: &str) -> SiloResult<(i32, i32)> {
        let c_name = c_name(name)?;
        let _lock = silo_lock();
        let (kind, len) = unsafe {
            (
                DBGetVarType(self.handle.as_ptr(), c_name.as_ptr()),
                DBGetVarLength(self.handle.as_ptr(), c_name.as_ptr()),
            )
        };
        if kind < 0 || len < 0 {
            Err(SiloError::ObjectNotFound(name.to_owned()))
        } else {
            Ok((kind, len))
        }
    }

    /// The caller owns the returned material and must release it with `DBFreeMaterial`.
    pub fn get_material(&self, name: &str) -> SiloResult<*const DBmaterial> {
        Ok(self.get_named(name, DBGetMaterial)?.as_ptr())
    }

    pub(crate) fn object_type(&self, name: &str) -> SiloResult<i32> {
        let c_name = c_name(name)?;
        let _lock = silo_lock();
        let kind = unsafe { DBInqVarType(self.handle.as_ptr(), c_name.as_ptr()) };
        if kind == DB_INVALID_OBJECT {
            Err(SiloError::ObjectNotFound(name.to_owned()))
        } else {
            Ok(kind)
        }
    }

    pub(crate) fn get_named<T>(
        &self,
        name: &str,
        get: unsafe extern "C" fn(*mut DBfile, *const c_char) -> *mut T,
    ) -> SiloResult<NonNull<T>> {
        let c_name = c_name(name)?;
        let _lock = silo_lock();
        NonNull::new(unsafe { get(self.handle.as_ptr(), c_name.as_ptr()) })
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))
    }

    pub(crate) fn version(&self) -> String {
        let _lock = silo_lock();
        let version = unsafe { DBFileVersion(self.handle.as_ptr()) };
        if version.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(version) }
                .to_string_lossy()
                .into_owned()
        }
    }

    pub fn file_path(&self) -> &str {
        &self.file_path
    }
}

impl Drop for FfiSiloFile {
    fn drop(&mut self) {
        let _lock = silo_lock();
        unsafe { DBClose(self.handle.as_ptr()) };
    }
}

fn c_name(name: &str) -> SiloResult<CString> {
    CString::new(name).map_err(|_| SiloError::InvalidName(name.to_owned()))
}

pub fn convert_silo_datatype(silo_type: i32) -> SiloResult<String> {
    match silo_type as u32 {
        DB_INT => Ok("i32".into()),
        DB_FLOAT => Ok("f32".into()),
        DB_DOUBLE => Ok("f64".into()),
        DB_CHAR => Ok("char".into()),
        DB_SHORT => Ok("i16".into()),
        DB_LONG_LONG => Ok("i64".into()),
        DB_LONG => Ok(if size_of::<std::ffi::c_long>() == 8 {
            "i64"
        } else {
            "i32"
        }
        .into()),
        _ => Err(SiloError::Unsupported(format!(
            "Unknown data type {silo_type}"
        ))),
    }
}

/// Copy a C string array.
///
/// # Safety
///
/// A non-null array must contain `count` readable pointers, and each non-null
/// entry must point to a null-terminated string.
pub unsafe fn c_string_array_to_vec(array: *const *const c_char, count: usize) -> Vec<String> {
    if array.is_null() {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(array, count) }
        .iter()
        .filter(|entry| !entry.is_null())
        .map(|&entry| {
            unsafe { CStr::from_ptr(entry) }
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}
