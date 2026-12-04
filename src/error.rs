//! Error types and handling for the Rusilo library.

use std::error::Error;
use std::fmt;
use std::io;

/// The main error type for Rusilo operations.
#[derive(Debug)]
pub enum SiloError {
    /// I/O error when reading or writing files
    Io(io::Error),
    /// Invalid file format or corrupted data
    InvalidFormat(String),
    /// Unsupported Silo file version or feature
    Unsupported(String),
    /// Object not found in the Silo file
    ObjectNotFound(String),
    /// Invalid object name or path
    InvalidName(String),
    /// Physical slice coordinate is outside the active grid
    SliceOutsideGrid(f64),
    /// Memory allocation or buffer size errors
    Memory(String),
    /// PDB (Portable DataBase) related errors
    Pdb(String),
    /// FFI (Foreign Function Interface) related errors when calling libsilo
    #[cfg(feature = "ffi")]
    Ffi(String),
}

impl fmt::Display for SiloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SiloError::Io(err) => write!(f, "I/O error: {}", err),
            SiloError::InvalidFormat(msg) => write!(f, "Invalid file format: {}", msg),
            SiloError::Unsupported(msg) => write!(f, "Unsupported feature: {}", msg),
            SiloError::ObjectNotFound(name) => write!(f, "Object not found: {}", name),
            SiloError::InvalidName(name) => write!(f, "Invalid name: {}", name),
            SiloError::SliceOutsideGrid(value) => {
                write!(f, "Slice coordinate {value} is outside the active grid")
            }
            SiloError::Memory(msg) => write!(f, "Memory error: {}", msg),
            SiloError::Pdb(msg) => write!(f, "PDB error: {}", msg),
            #[cfg(feature = "ffi")]
            SiloError::Ffi(msg) => write!(f, "FFI error: {}", msg),
        }
    }
}

impl Error for SiloError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            SiloError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for SiloError {
    fn from(err: io::Error) -> Self {
        SiloError::Io(err)
    }
}

/// A specialized Result type for Rusilo operations.
pub type SiloResult<T> = Result<T, SiloError>;
