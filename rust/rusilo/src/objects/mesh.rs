//! Mesh objects for representing computational grids and geometry.

use crate::error::{SiloError, SiloResult};
use crate::objects::ReadableObject;
use crate::pdb::PdbFile;
use crate::silo_types::{QuadMesh as SiloQuadMesh, UcdMesh as SiloUcdMesh};

/// Types of meshes supported by Silo.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshType {
    /// Quadrilateral mesh (2D structured)
    Quad,
    /// Rectilinear mesh (structured with non-uniform spacing)
    Rectilinear,
    /// Curvilinear mesh (structured with arbitrary coordinate mapping)
    Curvilinear,
    /// Unstructured mesh with arbitrary connectivity
    Unstructured,
    /// Point mesh (collection of points)
    Point,
}

/// A computational mesh representing geometry and topology.
///
/// Meshes in Silo files define the spatial discretization used for
/// scientific simulations, including coordinate information and
/// connectivity data.
#[derive(Debug, Clone)]
pub struct Mesh {
    /// Name of the mesh
    name: String,
    /// Type of mesh
    mesh_type: MeshType,
    /// Spatial dimensions (2D or 3D)
    dimensions: u32,
    /// Node coordinates (organized as [x_coords, y_coords, z_coords] or interleaved)
    coordinates: Vec<Vec<f64>>,
    /// Connectivity information (for unstructured meshes)
    connectivity: Option<Vec<i32>>,
    /// Zone/cell type information (for mixed unstructured meshes)
    zone_types: Option<Vec<i32>>,
    /// Number of nodes
    num_nodes: usize,
    /// Number of zones/cells
    num_zones: usize,
    /// Mesh dimensions for structured meshes (nx, ny, nz)
    mesh_dims: Option<[usize; 3]>,
}

impl Mesh {
    /// Creates a new mesh with the given name and type.
    pub fn new(name: String, mesh_type: MeshType, dimensions: u32) -> Self {
        Mesh {
            name,
            mesh_type,
            dimensions,
            coordinates: Vec::new(),
            connectivity: None,
            zone_types: None,
            num_nodes: 0,
            num_zones: 0,
            mesh_dims: None,
        }
    }

    /// Gets the mesh type.
    pub fn mesh_type(&self) -> &MeshType {
        &self.mesh_type
    }

    /// Gets the spatial dimensions.
    pub fn dimensions(&self) -> u32 {
        self.dimensions
    }

    /// Checks if the mesh has coordinate data.
    pub fn has_coordinates(&self) -> bool {
        !self.coordinates.is_empty()
    }

    /// Gets the node coordinates.
    ///
    /// For structured meshes, coordinates are typically organized as
    /// separate arrays for each dimension. For unstructured meshes,
    /// they may be interleaved.
    pub fn coordinates(&self) -> &Vec<Vec<f64>> {
        &self.coordinates
    }

    /// Gets the connectivity information for unstructured meshes.
    pub fn connectivity(&self) -> Option<&Vec<i32>> {
        self.connectivity.as_ref()
    }

    /// Gets the zone type information.
    pub fn zone_types(&self) -> Option<&Vec<i32>> {
        self.zone_types.as_ref()
    }

    /// Gets the number of nodes.
    pub fn num_nodes(&self) -> usize {
        self.num_nodes
    }

    /// Gets the number of zones/cells.
    pub fn num_zones(&self) -> usize {
        self.num_zones
    }

    /// Gets the number of elements (alias for num_zones).
    ///
    /// This provides a more intuitive name for the number of mesh elements.
    pub fn num_elements(&self) -> usize {
        self.num_zones
    }

    /// Gets the mesh dimensions for structured meshes.
    pub fn mesh_dims(&self) -> Option<[usize; 3]> {
        self.mesh_dims
    }

    /// Sets the coordinates for the mesh.
    pub fn set_coordinates(&mut self, coordinates: Vec<Vec<f64>>) {
        // Calculate number of nodes based on coordinate arrays
        self.num_nodes = if !coordinates.is_empty() {
            coordinates[0].len()
        } else {
            0
        };
        self.coordinates = coordinates;
    }

    /// Sets the connectivity for unstructured meshes.
    pub fn set_connectivity(&mut self, connectivity: Vec<i32>) {
        self.connectivity = Some(connectivity);
    }

    /// Sets the zone types for mixed unstructured meshes.
    pub fn set_zone_types(&mut self, zone_types: Vec<i32>) {
        self.num_zones = zone_types.len();
        self.zone_types = Some(zone_types);
    }

    /// Sets the mesh dimensions for structured meshes.
    pub fn set_mesh_dims(&mut self, dims: [usize; 3]) {
        self.mesh_dims = Some(dims);
        // Calculate number of nodes and zones for structured meshes
        match self.mesh_type {
            MeshType::Quad | MeshType::Rectilinear | MeshType::Curvilinear => {
                self.num_nodes = dims[0] * dims[1] * dims[2];
                self.num_zones = if dims[0] > 1 { dims[0] - 1 } else { 1 }
                    * if dims[1] > 1 { dims[1] - 1 } else { 1 }
                    * if dims[2] > 1 { dims[2] - 1 } else { 1 };
            }
            _ => {}
        }
    }

    /// Validates the mesh data for consistency.
    pub fn validate(&self) -> SiloResult<()> {
        // Check that we have coordinates
        if self.coordinates.is_empty() {
            return Err(SiloError::InvalidFormat(
                "Mesh must have coordinate data".to_string(),
            ));
        }

        // Check dimension consistency
        if self.coordinates.len() != self.dimensions as usize {
            return Err(SiloError::InvalidFormat(format!(
                "Coordinate arrays ({}) don't match dimensions ({})",
                self.coordinates.len(),
                self.dimensions
            )));
        }

        let dims = self.mesh_dims;
        for (i, coords) in self.coordinates.iter().enumerate() {
            let expected = match self.mesh_type {
                MeshType::Rectilinear => dims.and_then(|dims| dims.get(i).copied()),
                MeshType::Quad | MeshType::Curvilinear => dims.map(|_| self.num_nodes),
                _ => Some(self.num_nodes),
            };
            if let Some(expected) = expected.filter(|&size| coords.len() != size) {
                return Err(SiloError::InvalidFormat(format!(
                    "Coordinate array {} has length {} but expected {}",
                    i,
                    coords.len(),
                    expected
                )));
            }
        }

        // Additional validation based on mesh type
        match self.mesh_type {
            MeshType::Unstructured => {
                if self.connectivity.is_none() {
                    return Err(SiloError::InvalidFormat(
                        "Unstructured mesh must have connectivity data".to_string(),
                    ));
                }
            }
            MeshType::Quad | MeshType::Rectilinear | MeshType::Curvilinear => {
                if self.mesh_dims.is_none() {
                    return Err(SiloError::InvalidFormat(
                        "Structured mesh must have mesh dimensions".to_string(),
                    ));
                }
            }
            _ => {}
        }

        Ok(())
    }
}

impl Mesh {
    /// Creates a new quadrilateral mesh.
    pub fn new_quad_mesh(name: String, coordinates: Vec<Vec<f64>>, dims: [usize; 3]) -> Self {
        let mut mesh = Mesh::new(name, MeshType::Quad, coordinates.len() as u32);
        mesh.set_coordinates(coordinates);
        mesh.set_mesh_dims(dims);
        mesh
    }

    /// Creates a new unstructured (UCD) mesh.
    pub fn new_ucd_mesh(
        name: String,
        coordinates: Vec<Vec<f64>>,
        connectivity: Vec<i32>,
        num_nodes: usize,
        num_zones: usize,
    ) -> Self {
        let mut mesh = Mesh::new(name, MeshType::Unstructured, coordinates.len() as u32);
        mesh.set_coordinates(coordinates);
        mesh.set_connectivity(connectivity);
        mesh.num_nodes = num_nodes;
        mesh.num_zones = num_zones;
        mesh
    }

    /// Creates a Mesh from a typed Silo QuadMesh object
    pub fn from_silo_quad_mesh(silo_mesh: SiloQuadMesh) -> Self {
        let mesh_type = MeshType::Quad;
        let dimensions = silo_mesh.ndims as u32;

        let mut mesh = Mesh::new(silo_mesh.name, mesh_type, dimensions);
        mesh.set_coordinates(silo_mesh.coords);

        // Convert dims from i32 Vec to usize array
        let mut dims_array = [1usize; 3];
        for (i, &dim) in silo_mesh.dims.iter().enumerate().take(3) {
            dims_array[i] = dim as usize;
        }
        mesh.set_mesh_dims(dims_array);

        mesh
    }

    /// Creates a Mesh from a typed Silo UcdMesh object
    pub fn from_silo_ucd_mesh(silo_mesh: SiloUcdMesh) -> Self {
        let mesh_type = MeshType::Unstructured;
        let dimensions = silo_mesh.ndims as u32;

        let mut mesh = Mesh::new(silo_mesh.name, mesh_type, dimensions);
        mesh.set_coordinates(silo_mesh.coords);
        mesh.num_nodes = silo_mesh.nnodes as usize;
        mesh.num_zones = silo_mesh.nzones as usize;

        mesh
    }
}

impl ReadableObject for Mesh {
    fn read_from_pdb(pdb: &PdbFile, name: &str) -> SiloResult<Self> {
        use crate::silo_types::SiloObject;
        match pdb.typed_object(name)? {
            SiloObject::QuadMesh(mesh) => Ok(Self::from_silo_quad_mesh(mesh)),
            SiloObject::UcdMesh(mesh) => Ok(Self::from_silo_ucd_mesh(mesh)),
            _ => Err(SiloError::InvalidFormat(format!(
                "Object '{name}' is not a mesh"
            ))),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn object_type(&self) -> &str {
        "mesh"
    }
}
