//! Variable objects for representing scientific data fields.

use crate::error::{SiloError, SiloResult};
use crate::objects::ReadableObject;
use crate::pdb::PdbFile;
use crate::silo_types::{
    Centering as SiloCentering, QuadVar as SiloQuadVar, SiloDataType, UcdVar as SiloUcdVar,
};

/// Types of variables supported by Silo.
#[derive(Debug, Clone, PartialEq)]
pub enum VariableType {
    /// Scalar variable (single value per mesh point)
    Scalar,
    /// Vector variable (multiple components per mesh point)
    Vector,
    /// Tensor variable (matrix/tensor data)
    Tensor,
}

/// Centering of variable data on the mesh.
#[derive(Debug, Clone, PartialEq)]
pub enum VariableCentering {
    /// Data centered at mesh nodes/vertices
    Node,
    /// Data centered at mesh zones/cells
    Zone,
    /// Data centered at mesh edges
    Edge,
    /// Data centered at mesh faces
    Face,
}

/// Data types for variable values.
#[derive(Debug, Clone, PartialEq)]
pub enum DataType {
    /// 32-bit floating point
    Float32,
    /// 64-bit floating point
    Float64,
    /// 16-bit signed integer
    Int16,
    /// 32-bit signed integer
    Int32,
    /// 64-bit signed integer
    Int64,
    /// 8-bit unsigned integer
    UInt8,
}

/// A variable representing scientific data on a mesh.
///
/// Variables in Silo files contain numerical data associated with
/// meshes, such as temperature, pressure, velocity, etc.
#[derive(Debug, Clone)]
pub struct Variable {
    /// Name of the variable
    name: String,
    /// Type of variable (scalar, vector, tensor)
    var_type: VariableType,
    /// How the data is centered on the mesh
    centering: VariableCentering,
    /// Data type of the values
    data_type: DataType,
    /// Name of the associated mesh
    mesh_name: String,
    /// Number of components (1 for scalar, 3 for 3D vector, etc.)
    num_components: usize,
    /// The actual data values
    data: VariableData,
    /// Units of the variable (optional)
    units: Option<String>,
    /// Minimum value in the dataset
    min_value: Option<f64>,
    /// Maximum value in the dataset
    max_value: Option<f64>,
    layout: Option<StructuredLayout>,
}

#[derive(Debug, Clone, Copy)]
struct StructuredLayout {
    shape: [usize; 3],
    active_bounds: [(usize, usize); 3],
}

/// Container for variable data of different types.
#[derive(Debug, Clone)]
pub enum VariableData {
    /// 32-bit floating point data
    Float32(Vec<f32>),
    /// 64-bit floating point data
    Float64(Vec<f64>),
    /// 16-bit signed integer data
    Int16(Vec<i16>),
    /// 32-bit signed integer data
    Int32(Vec<i32>),
    /// 64-bit signed integer data
    Int64(Vec<i64>),
    /// 8-bit unsigned integer data
    UInt8(Vec<u8>),
}

impl Variable {
    /// Creates a new variable with the given parameters.
    pub fn new(
        name: String,
        var_type: VariableType,
        centering: VariableCentering,
        data_type: DataType,
        mesh_name: String,
    ) -> Self {
        let num_components = match var_type {
            VariableType::Scalar => 1,
            VariableType::Vector => 3, // Default to 3D
            VariableType::Tensor => 9, // Default to 3x3 tensor
        };

        Variable {
            name,
            var_type,
            centering,
            data_type: data_type.clone(),
            mesh_name,
            num_components,
            data: Self::create_empty_data(&data_type),
            units: None,
            min_value: None,
            max_value: None,
            layout: None,
        }
    }

    /// Creates a new variable with data and centering (simplified constructor for FFI).
    pub fn new_with_data(
        name: String,
        data: VariableData,
        centering: crate::silo_types::Centering,
    ) -> Self {
        Self::from_components(
            name,
            String::new(),
            Self::convert_silo_centering(centering),
            1,
            data,
            None,
        )
    }

    pub(crate) fn from_components(
        name: String,
        mesh_name: String,
        centering: VariableCentering,
        num_components: usize,
        data: VariableData,
        units: Option<String>,
    ) -> Self {
        let var_type = match num_components {
            1 => VariableType::Scalar,
            2..=4 => VariableType::Vector,
            _ => VariableType::Tensor,
        };
        let data_type = match &data {
            VariableData::Float32(_) => DataType::Float32,
            VariableData::Float64(_) => DataType::Float64,
            VariableData::Int16(_) => DataType::Int16,
            VariableData::Int32(_) => DataType::Int32,
            VariableData::Int64(_) => DataType::Int64,
            VariableData::UInt8(_) => DataType::UInt8,
        };
        let mut variable = Self::new(name, var_type, centering, data_type, mesh_name);
        variable.num_components = num_components;
        variable.units = units;
        variable.set_data(data);
        variable
    }

    /// Gets the variable type.
    pub fn var_type(&self) -> &VariableType {
        &self.var_type
    }

    /// Gets the centering.
    pub fn centering(&self) -> &VariableCentering {
        &self.centering
    }

    /// Gets the data type.
    pub fn data_type(&self) -> &DataType {
        &self.data_type
    }

    /// Gets the associated mesh name.
    pub fn mesh_name(&self) -> &str {
        &self.mesh_name
    }

    /// Returns the stored grid shape in (z, y, x) order when available.
    pub fn grid_shape(&self) -> Option<[usize; 3]> {
        self.layout.map(|layout| layout.shape)
    }

    /// Returns half-open active sample bounds along each (z, y, x) axis.
    pub fn active_bounds(&self) -> Option<[(usize, usize); 3]> {
        self.layout.map(|layout| layout.active_bounds)
    }

    pub(crate) fn set_structured_layout(
        &mut self,
        [x, y, z]: [usize; 3],
        [xr, yr, zr]: [std::ops::Range<usize>; 3],
    ) {
        self.layout = Some(StructuredLayout {
            shape: [z, y, x],
            active_bounds: [(zr.start, zr.end), (yr.start, yr.end), (xr.start, xr.end)],
        });
    }

    /// Gets the number of components.
    pub fn num_components(&self) -> usize {
        self.num_components
    }

    /// Gets the variable data.
    pub fn data(&self) -> &VariableData {
        &self.data
    }

    /// Gets the units, if specified.
    pub fn units(&self) -> Option<&str> {
        self.units.as_deref()
    }

    /// Gets the minimum value, if computed.
    pub fn min_value(&self) -> Option<f64> {
        self.min_value
    }

    /// Gets the maximum value, if computed.
    pub fn max_value(&self) -> Option<f64> {
        self.max_value
    }

    /// Sets the variable data.
    pub fn set_data(&mut self, data: VariableData) {
        self.data = data;
        self.compute_min_max();
    }

    /// Sets the units.
    pub fn set_units(&mut self, units: String) {
        self.units = Some(units);
    }

    /// Sets the number of components (for vector/tensor variables).
    pub fn set_num_components(&mut self, num_components: usize) {
        self.num_components = num_components;
    }

    /// Gets the number of data points.
    pub fn len(&self) -> usize {
        match &self.data {
            VariableData::Float32(v) => v.len(),
            VariableData::Float64(v) => v.len(),
            VariableData::Int16(v) => v.len(),
            VariableData::Int32(v) => v.len(),
            VariableData::Int64(v) => v.len(),
            VariableData::UInt8(v) => v.len(),
        }
    }

    /// Checks if the variable has no data.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Gets the data as f64 values (with type conversion if necessary).
    pub fn as_f64(&self) -> Vec<f64> {
        match &self.data {
            VariableData::Float32(v) => v.iter().map(|&x| x as f64).collect(),
            VariableData::Float64(v) => v.clone(),
            VariableData::Int16(v) => v.iter().copied().map(f64::from).collect(),
            VariableData::Int32(v) => v.iter().map(|&x| x as f64).collect(),
            VariableData::Int64(v) => v.iter().map(|&x| x as f64).collect(),
            VariableData::UInt8(v) => v.iter().map(|&x| x as f64).collect(),
        }
    }

    /// Gets the data as a slice of f64 values, if the underlying data is f64.
    ///
    /// This method provides zero-copy access to f64 data. For other data types,
    /// use `as_f64()` instead which performs type conversion.
    ///
    /// # Returns
    ///
    /// `Some(&[f64])` if the underlying data is f64, `None` otherwise.
    pub fn as_f64_slice(&self) -> Option<&[f64]> {
        match &self.data {
            VariableData::Float64(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// Validates the variable data for consistency.
    pub fn validate(&self) -> SiloResult<()> {
        // Check that we have data
        if self.is_empty() {
            return Err(SiloError::InvalidFormat(
                "Variable must have data".to_string(),
            ));
        }

        // Check that data length is compatible with number of components
        if self.len() % self.num_components != 0 {
            return Err(SiloError::InvalidFormat(format!(
                "Data length ({}) is not divisible by number of components ({})",
                self.len(),
                self.num_components
            )));
        }

        Ok(())
    }

    /// Creates empty data of the specified type.
    fn create_empty_data(data_type: &DataType) -> VariableData {
        match data_type {
            DataType::Float32 => VariableData::Float32(Vec::new()),
            DataType::Float64 => VariableData::Float64(Vec::new()),
            DataType::Int16 => VariableData::Int16(Vec::new()),
            DataType::Int32 => VariableData::Int32(Vec::new()),
            DataType::Int64 => VariableData::Int64(Vec::new()),
            DataType::UInt8 => VariableData::UInt8(Vec::new()),
        }
    }

    /// Computes min/max values from the current data.
    fn compute_min_max(&mut self) {
        fn extrema(mut values: impl Iterator<Item = f64>) -> (Option<f64>, Option<f64>) {
            let Some(first) = values.next() else {
                return (None, None);
            };
            let (min, max) = values.fold((first, first), |(min, max), value| {
                (min.min(value), max.max(value))
            });
            (Some(min), Some(max))
        }

        (self.min_value, self.max_value) = match &self.data {
            VariableData::Float32(values) => extrema(values.iter().copied().map(f64::from)),
            VariableData::Float64(values) => extrema(values.iter().copied()),
            VariableData::Int16(values) => extrema(values.iter().copied().map(f64::from)),
            VariableData::Int32(values) => extrema(values.iter().copied().map(f64::from)),
            VariableData::Int64(values) => extrema(values.iter().map(|&value| value as f64)),
            VariableData::UInt8(values) => extrema(values.iter().copied().map(f64::from)),
        };
    }
}

impl Variable {
    /// Creates a Variable from a typed Silo QuadVar object
    pub fn from_silo_quad_var(silo_var: SiloQuadVar) -> Self {
        let var_type = if silo_var.nvals == 1 {
            VariableType::Scalar
        } else if silo_var.nvals <= 4 {
            VariableType::Vector
        } else {
            VariableType::Tensor
        };

        let centering = Self::convert_silo_centering(silo_var.centering);
        let data_type = Self::convert_silo_data_type(silo_var.datatype);

        let mut variable = Variable::new(
            silo_var.name,
            var_type,
            centering,
            data_type,
            silo_var.meshname,
        );

        // Convert multi-component data to flat vector
        let mut flat_data = Vec::new();
        for component_data in silo_var.vals {
            flat_data.extend(component_data);
        }

        variable.set_data(VariableData::Float64(flat_data));
        variable.set_num_components(silo_var.nvals as usize);
        if (1..=3).contains(&silo_var.dims.len()) && silo_var.dims.iter().all(|&dim| dim > 0) {
            let mut dims = [1; 3];
            for (size, dim) in dims.iter_mut().zip(silo_var.dims) {
                *size = dim as usize;
            }
            variable.set_structured_layout(dims, dims.map(|size| 0..size));
        }

        if let Some(units) = silo_var.units {
            variable.set_units(units);
        }

        variable
    }

    /// Creates a Variable from a typed Silo UcdVar object
    pub fn from_silo_ucd_var(silo_var: SiloUcdVar) -> Self {
        let var_type = if silo_var.nvals == 1 {
            VariableType::Scalar
        } else if silo_var.nvals <= 4 {
            VariableType::Vector
        } else {
            VariableType::Tensor
        };

        let centering = Self::convert_silo_centering(silo_var.centering);
        let data_type = Self::convert_silo_data_type(silo_var.datatype);

        let mut variable = Variable::new(
            silo_var.name,
            var_type,
            centering,
            data_type,
            silo_var.meshname,
        );

        variable.set_data(VariableData::Float64(silo_var.vals));
        variable.set_num_components(1); // UcdVar typically has flat data

        if let Some(units) = silo_var.units {
            variable.set_units(units);
        }

        variable
    }

    /// Convert Silo centering to Variable centering
    fn convert_silo_centering(silo_centering: SiloCentering) -> VariableCentering {
        match silo_centering {
            SiloCentering::NodeCentered => VariableCentering::Node,
            SiloCentering::ZoneCentered => VariableCentering::Zone,
            SiloCentering::EdgeCentered => VariableCentering::Edge,
            SiloCentering::FaceCentered => VariableCentering::Face,
            SiloCentering::Unknown => VariableCentering::Node, // Default fallback
        }
    }

    /// Convert Silo data type to Variable data type
    fn convert_silo_data_type(silo_data_type: SiloDataType) -> DataType {
        match silo_data_type {
            SiloDataType::Int => DataType::Int32,
            SiloDataType::Float => DataType::Float32,
            SiloDataType::Double => DataType::Float64,
            SiloDataType::Long => DataType::Int64,
            SiloDataType::Short => DataType::Int16,
            SiloDataType::Char => DataType::UInt8,
            SiloDataType::NType => DataType::Float64, // Default fallback
        }
    }
}

impl ReadableObject for Variable {
    fn read_from_pdb(pdb: &PdbFile, name: &str) -> SiloResult<Self> {
        use crate::silo_types::SiloObject;
        match pdb.typed_object(name)? {
            SiloObject::QuadVar(variable) => Ok(Self::from_silo_quad_var(variable)),
            SiloObject::UcdVar(variable) => Ok(Self::from_silo_ucd_var(variable)),
            _ => Err(SiloError::InvalidFormat(format!(
                "Object '{name}' is not a variable"
            ))),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn object_type(&self) -> &str {
        "variable"
    }
}
