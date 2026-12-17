//! Python bindings for the Rusilo library using PyO3.
//!
//! This module exposes the core Rusilo functionality to Python,
//! including SiloFile, Mesh, and Variable classes.

use crate::error::SiloError;
use crate::objects::var::{DataType, VariableCentering, VariableData, VariableType};
use crate::objects::{Mesh as RustMesh, Metadata, ReadableObject, Variable as RustVariable};
use crate::{FileFormat, GridSelection, PlanePosition, SiloFile as RustSiloFile};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyKeyError, PyOSError, PyRuntimeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};
use std::collections::HashMap;
use std::path::PathBuf;

pyo3::create_exception!(rusilo, SliceOutsideGridError, PyValueError);

fn io_error(err: std::io::Error, filename: Option<Py<PyAny>>) -> PyErr {
    let Some(code) = err.raw_os_error() else {
        return err.into();
    };
    #[cfg(windows)]
    {
        PyOSError::new_err((0, err.to_string(), filename, code))
    }
    #[cfg(not(windows))]
    match filename {
        Some(filename) => PyOSError::new_err((code, err.to_string(), filename)),
        None => PyOSError::new_err((code, err.to_string())),
    }
}

/// Convert SiloError to Python exception
impl From<SiloError> for PyErr {
    fn from(err: SiloError) -> PyErr {
        match err {
            SiloError::Io(err) => io_error(err, None),
            SiloError::InvalidFormat(msg) => {
                PyValueError::new_err(format!("Invalid format: {}", msg))
            }
            SiloError::Unsupported(msg) => {
                PyRuntimeError::new_err(format!("Unsupported feature: {}", msg))
            }
            SiloError::ObjectNotFound(name) => PyKeyError::new_err(name),
            SiloError::InvalidName(name) => {
                PyValueError::new_err(format!("Invalid name: {}", name))
            }
            SiloError::SliceOutsideGrid(_) => SliceOutsideGridError::new_err(err.to_string()),
            SiloError::Memory(msg) => PyRuntimeError::new_err(format!("Memory error: {}", msg)),
            SiloError::Pdb(msg) => PyRuntimeError::new_err(format!("PDB error: {}", msg)),
            #[cfg(feature = "ffi")]
            SiloError::Ffi(msg) => PyRuntimeError::new_err(format!("FFI error: {}", msg)),
        }
    }
}

/// Python wrapper for FileFormat
#[pyclass(name = "FileFormat", skip_from_py_object)]
#[derive(Clone, Copy)]
pub struct PyFileFormat {
    inner: FileFormat,
}

#[pymethods]
impl PyFileFormat {
    fn __str__(&self) -> String {
        match self.inner {
            FileFormat::Synthetic => "Synthetic".to_string(),
            FileFormat::RealSilo => "RealSilo".to_string(),
        }
    }

    fn __repr__(&self) -> String {
        format!("FileFormat.{}", self.__str__())
    }
}

/// Python wrapper for SiloFile
#[pyclass(name = "SiloFile")]
pub struct PySiloFile {
    inner: RustSiloFile,
    path: PathBuf,
}

#[pymethods]
impl PySiloFile {
    /// Create a new SiloFile by opening a file
    #[new]
    fn new(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        let inner = match py.detach(|| RustSiloFile::open(&path)) {
            Ok(inner) => inner,
            Err(SiloError::Io(err)) => {
                return Err(io_error(err, Some(path.as_os_str().into_py_any(py)?)));
            }
            Err(err) => return Err(err.into()),
        };
        Ok(PySiloFile { inner, path })
    }

    /// Get the file path
    #[getter]
    fn file_path(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.path.as_os_str().into_py_any(py)
    }

    /// List all available mesh names
    fn list_meshes(&self) -> Vec<String> {
        self.inner.list_meshes()
    }

    /// List all available variable names
    fn list_variables(&self) -> Vec<String> {
        self.inner.list_variables()
    }

    /// List all available material names
    fn list_materials(&self) -> Vec<String> {
        self.inner.list_materials()
    }

    /// Get a mesh by name
    fn get_mesh(&self, name: &str) -> PyResult<PyMesh> {
        let mesh = self.inner.get_mesh(name)?;
        Ok(PyMesh { inner: mesh })
    }

    /// Get a variable by name
    fn get_variable(&self, name: &str) -> PyResult<PyVariable> {
        let variable = self.inner.get_variable(name)?;
        Ok(PyVariable { inner: variable })
    }

    /// Read a standalone PDB II numeric symbol as a flat list of ints or floats.
    fn read_numeric<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyList>> {
        let values = py.detach(|| self.inner.read_numeric(name))?;
        numeric_list(py, &values)
    }

    /// Read a standalone PDB II char symbol as a string (up to the first null).
    fn read_string(&self, py: Python<'_>, name: &str) -> PyResult<String> {
        Ok(py.detach(|| self.inner.read_string(name))?)
    }

    /// Dict of every PDB II symbol name and its PDB type ("double", "char", ...).
    fn list_entries(&self) -> PyResult<HashMap<String, String>> {
        Ok(self.inner.list_entries()?)
    }

    /// Names of multiblock variables available for assembly.
    fn list_multiblock_variables(&self) -> Vec<String> {
        self.inner.list_multiblock_variables()
    }

    /// Read a scalar multivariable on one rectilinear grid.
    fn get_multiblock_grid(&self, py: Python<'_>, name: &str) -> PyResult<PyRectilinearGrid> {
        PyRectilinearGrid::from_grid(py, py.detach(|| self.inner.get_multiblock_grid(name))?)
    }

    /// Read half-open index ranges on the active rectilinear grid.
    #[pyo3(signature = (name, *, x=None, y=None, z=None))]
    fn read_region(
        &self,
        py: Python<'_>,
        name: &str,
        x: Option<(usize, usize)>,
        y: Option<(usize, usize)>,
        z: Option<(usize, usize)>,
    ) -> PyResult<PyRectilinearGrid> {
        let ranges = [x, y, z].map(|bounds| bounds.map(|(start, end)| start..end));
        let grid = py.detach(|| self.inner.read_grid(name, GridSelection::Region(ranges)))?;
        PyRectilinearGrid::from_grid(py, grid)
    }

    /// Read a plane by index or by physical coordinate.
    #[pyo3(signature = (name, axis="z", *, index=None, coordinate=None))]
    fn read_slice(
        &self,
        py: Python<'_>,
        name: &str,
        axis: &str,
        index: Option<usize>,
        coordinate: Option<f64>,
    ) -> PyResult<PyRectilinearGrid> {
        let axis = match axis {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            _ => return Err(PyValueError::new_err("Slice axis must be x, y, or z")),
        };
        let position = match (index, coordinate) {
            (None, None) => PlanePosition::Middle,
            (Some(index), None) => PlanePosition::Index(index),
            (None, Some(coordinate)) => PlanePosition::Coordinate(coordinate),
            (Some(_), Some(_)) => {
                return Err(PyValueError::new_err("Choose one of index or coordinate"));
            }
        };
        let grid = py.detach(|| {
            self.inner
                .read_grid(name, GridSelection::Plane { axis, position })
        })?;
        PyRectilinearGrid::from_grid(py, grid)
    }

    /// Check if the file contains a specific object
    fn contains_object(&self, name: &str) -> bool {
        self.inner.contains_object(name)
    }

    /// List all objects with their types
    fn list_all_objects(&self) -> PyResult<Py<PyAny>> {
        Python::attach(|py| {
            let objects = self.inner.list_all_objects()?;
            let dict = PyDict::new(py);
            for (name, obj_type) in objects {
                dict.set_item(name, obj_type)?;
            }
            Ok(dict.into_any().unbind())
        })
    }

    /// Get the detected file format
    fn format(&self) -> PyFileFormat {
        PyFileFormat {
            inner: self.inner.format(),
        }
    }

    /// Get a detailed file summary
    fn get_summary(&self) -> PyResult<String> {
        Ok(self.inner.get_summary()?)
    }

    /// Get metadata information
    fn metadata(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let metadata = py.detach(|| self.inner.metadata());
        metadata_dict(py, metadata)
    }

    fn __repr__(&self) -> String {
        format!("SiloFile('{}')", self.inner.file_path())
    }

    fn __str__(&self) -> String {
        format!("SiloFile at '{}'", self.inner.file_path())
    }
}

fn metadata_dict(py: Python<'_>, metadata: &Metadata) -> PyResult<Py<PyAny>> {
    let dict = PyDict::new(py);
    dict.set_item(
        "version",
        (!metadata.version().is_empty()).then_some(metadata.version()),
    )?;
    dict.set_item(
        "title",
        (!metadata.title().is_empty()).then_some(metadata.title()),
    )?;
    dict.set_item(
        "dimensions",
        (metadata.dimensions() != 0).then_some(metadata.dimensions()),
    )?;
    dict.set_item(
        "num_domains",
        (metadata.num_domains() != 0).then_some(metadata.num_domains()),
    )?;
    if let Some(created) = metadata.created() {
        dict.set_item("created", created)?;
    }
    if let Some(creator) = metadata.creator() {
        dict.set_item("creator", creator)?;
    }
    Ok(dict.into_any().unbind())
}

#[cfg(feature = "ffi")]
#[pyclass(name = "NativeSiloFile", unsendable)]
pub struct PyNativeSiloFile {
    inner: crate::FfiBackedSiloFile,
    path: PathBuf,
}

#[cfg(feature = "ffi")]
#[pymethods]
impl PyNativeSiloFile {
    /// Open a Silo file using LLNL libsilo, including its HDF5 driver.
    #[new]
    fn new(path: PathBuf) -> PyResult<Self> {
        let inner = crate::FfiBackedSiloFile::open(&path)?;
        Ok(Self { inner, path })
    }

    #[getter]
    fn file_path(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        self.path.as_os_str().into_py_any(py)
    }

    fn list_meshes(&self) -> Vec<String> {
        self.inner.list_meshes()
    }

    fn list_variables(&self) -> Vec<String> {
        self.inner.list_variables()
    }

    fn list_materials(&self) -> Vec<String> {
        self.inner.list_materials()
    }

    fn contains_object(&self, name: &str) -> bool {
        self.inner.contains_object(name)
    }

    fn list_all_objects(&self) -> PyResult<HashMap<String, String>> {
        Ok(self.inner.list_all_objects()?)
    }

    fn get_mesh(&self, name: &str) -> PyResult<PyMesh> {
        Ok(PyMesh {
            inner: self.inner.get_mesh(name)?,
        })
    }

    fn get_variable(&self, name: &str) -> PyResult<PyVariable> {
        Ok(PyVariable {
            inner: self.inner.get_variable(name)?,
        })
    }

    fn metadata(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        metadata_dict(py, self.inner.metadata())
    }

    fn __repr__(&self) -> String {
        format!("NativeSiloFile({:?})", self.path)
    }
}

/// Python wrapper for Mesh
#[pyclass(name = "Mesh")]
pub struct PyMesh {
    inner: RustMesh,
}

#[pymethods]
impl PyMesh {
    /// Get the mesh name
    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    /// Get the mesh type as a string
    #[getter]
    fn mesh_type(&self) -> &str {
        match self.inner.mesh_type() {
            crate::objects::mesh::MeshType::Quad => "quad",
            crate::objects::mesh::MeshType::Rectilinear => "rectilinear",
            crate::objects::mesh::MeshType::Curvilinear => "curvilinear",
            crate::objects::mesh::MeshType::Unstructured => "unstructured",
            crate::objects::mesh::MeshType::Point => "point",
        }
    }

    /// Get the spatial dimensions
    #[getter]
    fn dimensions(&self) -> u32 {
        self.inner.dimensions()
    }

    /// Get the number of nodes
    #[getter]
    fn num_nodes(&self) -> usize {
        self.inner.num_nodes()
    }

    /// Get the number of zones/elements
    #[getter]
    fn num_zones(&self) -> usize {
        self.inner.num_zones()
    }

    /// Get the number of elements (alias for num_zones)
    #[getter]
    fn num_elements(&self) -> usize {
        self.inner.num_elements()
    }

    /// Get the mesh coordinates as a list of arrays
    fn coordinates(&self) -> PyResult<Py<PyAny>> {
        Python::attach(|py| {
            let coords = self.inner.coordinates();
            let coord_list = PyList::empty(py);

            for coord_array in coords {
                let py_array = PyList::new(py, coord_array)?;
                coord_list.append(py_array)?;
            }

            Ok(coord_list.into_any().unbind())
        })
    }

    /// Get the mesh dimensions (for structured meshes)
    #[getter]
    fn mesh_dims(&self) -> Option<(usize, usize, usize)> {
        self.inner
            .mesh_dims()
            .map(|dims| (dims[0], dims[1], dims[2]))
    }

    /// Get connectivity information (for unstructured meshes)
    fn connectivity(&self) -> Option<Vec<i32>> {
        self.inner.connectivity().map(|conn| conn.clone())
    }

    /// Validate the mesh data
    fn validate(&self) -> PyResult<()> {
        self.inner.validate()?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "Mesh('{}', type='{}', nodes={}, zones={})",
            self.inner.name(),
            self.mesh_type(),
            self.inner.num_nodes(),
            self.inner.num_zones()
        )
    }

    fn __str__(&self) -> String {
        format!(
            "Mesh '{}' ({} type) with {} nodes and {} zones",
            self.inner.name(),
            self.mesh_type(),
            self.inner.num_nodes(),
            self.inner.num_zones()
        )
    }
}

/// Python wrapper for Variable
#[pyclass(name = "Variable")]
pub struct PyVariable {
    inner: RustVariable,
}

#[pymethods]
impl PyVariable {
    /// Get the variable name
    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    /// Get the variable type as a string
    #[getter]
    fn var_type(&self) -> &str {
        match self.inner.var_type() {
            VariableType::Scalar => "scalar",
            VariableType::Vector => "vector",
            VariableType::Tensor => "tensor",
        }
    }

    /// Get the centering as a string
    #[getter]
    fn centering(&self) -> &str {
        centering_name(self.inner.centering())
    }

    /// Get the data type as a string
    #[getter]
    fn data_type(&self) -> &str {
        dtype_name(self.inner.data_type())
    }

    /// Get the associated mesh name
    #[getter]
    fn mesh_name(&self) -> &str {
        self.inner.mesh_name()
    }

    /// Stored grid shape in (z, y, x) order, including any ghost samples.
    #[getter]
    fn grid_shape(&self) -> Option<(usize, usize, usize)> {
        self.inner.grid_shape().map(|[z, y, x]| (z, y, x))
    }

    /// Half-open active sample bounds in (z, y, x) order.
    #[getter]
    fn active_bounds(&self) -> Option<((usize, usize), (usize, usize), (usize, usize))> {
        self.inner.active_bounds().map(|[z, y, x]| (z, y, x))
    }

    /// Get the number of components
    #[getter]
    fn num_components(&self) -> usize {
        self.inner.num_components()
    }

    /// Get the number of data points
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Check if the variable has no data
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Get the units, if specified
    #[getter]
    fn units(&self) -> Option<&str> {
        self.inner.units()
    }

    /// Get the minimum value, if computed
    #[getter]
    fn min_value(&self) -> Option<f64> {
        self.inner.min_value()
    }

    /// Get the maximum value, if computed
    #[getter]
    fn max_value(&self) -> Option<f64> {
        self.inner.max_value()
    }

    /// Get the data as a list of floats (converted to f64)
    fn data(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let list = match self.inner.as_f64_slice() {
            Some(values) => PyList::new(py, values)?,
            None => PyList::new(py, self.inner.as_f64())?,
        };
        Ok(list.into_any().unbind())
    }

    /// Get the raw data as a Python object
    fn raw_data<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        numeric_list(py, self.inner.data())
    }

    /// Return a read-only NumPy array with the stored dtype and component-first layout.
    fn asarray(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (buffer, data_type) = match self.inner.data() {
            VariableData::Float32(values) => (
                numeric_buffer(py, values.iter().copied().map(f32::to_ne_bytes))?,
                DataType::Float32,
            ),
            VariableData::Float64(values) => (
                numeric_buffer(py, values.iter().copied().map(f64::to_ne_bytes))?,
                DataType::Float64,
            ),
            VariableData::Int16(values) => (
                numeric_buffer(py, values.iter().copied().map(i16::to_ne_bytes))?,
                DataType::Int16,
            ),
            VariableData::Int32(values) => (
                numeric_buffer(py, values.iter().copied().map(i32::to_ne_bytes))?,
                DataType::Int32,
            ),
            VariableData::Int64(values) => (
                numeric_buffer(py, values.iter().copied().map(i64::to_ne_bytes))?,
                DataType::Int64,
            ),
            VariableData::UInt8(values) => (PyBytes::new(py, values), DataType::UInt8),
        };
        let components = self.inner.num_components();
        let mut shape = self
            .inner
            .grid_shape()
            .map(Vec::from)
            .unwrap_or_else(|| vec![self.inner.len() / components]);
        if components > 1 {
            shape.insert(0, components);
        }
        Ok(numpy_array(py, &buffer, dtype_name(&data_type), &shape)?.unbind())
    }

    /// Validate the variable data
    fn validate(&self) -> PyResult<()> {
        self.inner.validate()?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!(
            "Variable('{}', type='{}', centering='{}', length={})",
            self.inner.name(),
            self.var_type(),
            self.centering(),
            self.inner.len()
        )
    }

    fn __str__(&self) -> String {
        format!(
            "Variable '{}' ({} {}) with {} data points",
            self.inner.name(),
            self.var_type(),
            self.centering(),
            self.inner.len()
        )
    }
}

/// A scalar multivariable assembled on one rectilinear grid.
#[pyclass(name = "RectilinearGrid")]
pub struct PyRectilinearGrid {
    #[pyo3(get)]
    name: String,
    #[pyo3(get)]
    mesh_name: Option<String>,
    centering: VariableCentering,
    #[pyo3(get)]
    units: Option<String>,
    shape: [usize; 3],
    coordinates: [Vec<f64>; 3],
    data_type: DataType,
    buffer: Py<PyBytes>,
}

impl PyRectilinearGrid {
    fn from_grid(py: Python<'_>, grid: crate::RectilinearGrid) -> PyResult<Self> {
        let values = grid.values.into_iter();
        let buffer = match grid.data_type {
            DataType::Float32 => numeric_buffer(py, values.map(|v| (v as f32).to_ne_bytes()))?,
            DataType::Float64 => numeric_buffer(py, values.map(f64::to_ne_bytes))?,
            DataType::Int16 => numeric_buffer(py, values.map(|v| (v as i16).to_ne_bytes()))?,
            DataType::Int32 => numeric_buffer(py, values.map(|v| (v as i32).to_ne_bytes()))?,
            DataType::Int64 => numeric_buffer(py, values.map(|v| (v as i64).to_ne_bytes()))?,
            DataType::UInt8 => numeric_buffer(py, values.map(|v| [v as u8]))?,
        }
        .unbind();
        Ok(Self {
            name: grid.name,
            mesh_name: grid.mesh_name,
            centering: grid.centering,
            units: grid.units,
            shape: grid.shape,
            coordinates: grid.coordinates,
            data_type: grid.data_type,
            buffer,
        })
    }
}

#[pymethods]
impl PyRectilinearGrid {
    /// Values are indexed in (z, y, x) order.
    #[getter]
    fn shape(&self) -> (usize, usize, usize) {
        let [z, y, x] = self.shape;
        (z, y, x)
    }

    #[getter]
    fn centering(&self) -> &str {
        centering_name(&self.centering)
    }

    /// Return nodal coordinates (x, y, z). Inactive axes have empty lists.
    fn coordinates<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<(Bound<'py, PyList>, Bound<'py, PyList>, Bound<'py, PyList>)> {
        let [x, y, z] = &self.coordinates;
        Ok((
            PyList::new(py, x)?,
            PyList::new(py, y)?,
            PyList::new(py, z)?,
        ))
    }

    #[getter]
    fn data_type(&self) -> &str {
        dtype_name(&self.data_type)
    }

    /// Return a read-only NumPy array with the stored dtype in (z, y, x) order.
    fn asarray(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(numpy_array(py, self.buffer.bind(py), self.data_type(), &self.shape)?.unbind())
    }

    /// Return a read-only NumPy float64 array in (z, y, x) order.
    fn data(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = self.asarray(py)?;
        if self.data_type == DataType::Float64 {
            return Ok(values);
        }
        let result = values.bind(py).call_method1("astype", ("float64",))?;
        result.call_method1("setflags", (false,))?;
        Ok(result.unbind())
    }
}

fn numeric_list<'py>(py: Python<'py>, values: &VariableData) -> PyResult<Bound<'py, PyList>> {
    match values {
        VariableData::Float32(data) => PyList::new(py, data),
        VariableData::Float64(data) => PyList::new(py, data),
        VariableData::Int16(data) => PyList::new(py, data),
        VariableData::Int32(data) => PyList::new(py, data),
        VariableData::Int64(data) => PyList::new(py, data),
        VariableData::UInt8(data) => PyList::new(py, data),
    }
}

fn dtype_name(data_type: &DataType) -> &'static str {
    match data_type {
        DataType::Float32 => "float32",
        DataType::Float64 => "float64",
        DataType::Int16 => "int16",
        DataType::Int32 => "int32",
        DataType::Int64 => "int64",
        DataType::UInt8 => "uint8",
    }
}

fn numeric_buffer<'py, const WIDTH: usize>(
    py: Python<'py>,
    values: impl ExactSizeIterator<Item = [u8; WIDTH]>,
) -> PyResult<Bound<'py, PyBytes>> {
    let len = values
        .len()
        .checked_mul(WIDTH)
        .filter(|&len| len <= isize::MAX as usize)
        .ok_or_else(|| {
            pyo3::exceptions::PyOverflowError::new_err("Array is too large for Python")
        })?;
    PyBytes::new_with(py, len, |bytes| {
        for (out, value) in bytes.chunks_exact_mut(WIDTH).zip(values) {
            out.copy_from_slice(&value);
        }
        Ok(())
    })
}

fn numpy_array<'py>(
    py: Python<'py>,
    buffer: &Bound<'py, PyBytes>,
    dtype: &str,
    shape: &[usize],
) -> PyResult<Bound<'py, PyAny>> {
    py.import("numpy")?
        .call_method1("frombuffer", (buffer, dtype))?
        .call_method1("reshape", (shape.to_vec(),))
}

fn centering_name(centering: &VariableCentering) -> &'static str {
    match centering {
        VariableCentering::Node => "node",
        VariableCentering::Zone => "zone",
        VariableCentering::Edge => "edge",
        VariableCentering::Face => "face",
    }
}

/// Python module definition
#[pymodule(gil_used = true)]
pub fn rusilo(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySiloFile>()?;
    m.add_class::<PyMesh>()?;
    m.add_class::<PyVariable>()?;
    m.add_class::<PyRectilinearGrid>()?;
    m.add_class::<PyFileFormat>()?;
    m.add(
        "SliceOutsideGridError",
        m.py().get_type::<SliceOutsideGridError>(),
    )?;
    #[cfg(feature = "ffi")]
    m.add_class::<PyNativeSiloFile>()?;

    // Add version information
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("__author__", "Rusilo Contributors")?;

    Ok(())
}
