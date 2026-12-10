//! Material objects for representing material properties and species information.

use crate::error::{SiloError, SiloResult};
use crate::objects::ReadableObject;
use crate::pdb::PdbFile;
use std::collections::HashMap;

/// A material definition containing properties and species information.
///
/// Materials in Silo files define the composition and properties of
/// different regions in a simulation, including material names,
/// volume fractions, and associated properties.
#[derive(Debug, Clone)]
pub struct Material {
    /// Name of the material
    name: String,
    /// Names of the material species/components
    species_names: Vec<String>,
    /// Volume fractions for each species (sum should equal 1.0)
    volume_fractions: Vec<Vec<f64>>,
    /// Material numbers/IDs
    material_numbers: Vec<i32>,
    /// Name of the associated mesh
    mesh_name: String,
    /// Number of materials
    num_materials: usize,
    /// Number of spatial zones/elements
    num_zones: usize,
    /// Additional material properties
    properties: HashMap<String, Vec<f64>>,
    /// Mixed material flag (true if materials can be mixed in zones)
    mixed_materials: bool,
}

impl Material {
    /// Creates a new material with the given name and mesh.
    pub fn new(name: String, mesh_name: String) -> Self {
        Material {
            name,
            species_names: Vec::new(),
            volume_fractions: Vec::new(),
            material_numbers: Vec::new(),
            mesh_name,
            num_materials: 0,
            num_zones: 0,
            properties: HashMap::new(),
            mixed_materials: false,
        }
    }

    /// Creates a new material with basic data (simplified constructor for FFI).
    pub fn new_with_data(
        name: String,
        material_numbers: Vec<i32>,
        material_list: Vec<i32>,
        dimensions: [usize; 3],
    ) -> Self {
        let material = Material {
            name,
            species_names: Vec::new(),
            volume_fractions: Vec::new(),
            material_numbers,
            mesh_name: String::new(),
            num_materials: 0,
            num_zones: dimensions[0] * dimensions[1] * dimensions[2],
            properties: HashMap::new(),
            mixed_materials: false,
        };

        // Convert material list to basic volume fractions if needed
        if !material_list.is_empty() {
            // This is a simplified conversion - in practice you'd need more
            // sophisticated logic to handle mixed materials
        }

        material
    }

    pub(crate) fn from_zone_materials(
        name: String,
        mesh: String,
        numbers: Vec<i32>,
        names: Vec<String>,
        zones: Vec<i32>,
    ) -> SiloResult<Self> {
        let indices: HashMap<_, _> = numbers
            .iter()
            .enumerate()
            .map(|(index, &number)| (number, index))
            .collect();
        if indices.len() != numbers.len() || (!names.is_empty() && names.len() != numbers.len()) {
            return Err(SiloError::InvalidFormat(
                "Invalid material definitions".into(),
            ));
        }
        let mut fractions = vec![vec![0.0; zones.len()]; numbers.len()];
        for (zone, number) in zones.into_iter().enumerate() {
            let index = indices.get(&number).ok_or_else(|| {
                SiloError::InvalidFormat(format!("Zone {zone} refers to unknown material {number}"))
            })?;
            fractions[*index][zone] = 1.0;
        }
        let mut material = Self::new(name, mesh);
        material.set_species_names(names);
        material.num_materials = numbers.len();
        material.set_material_numbers(numbers);
        material.set_volume_fractions(fractions);
        Ok(material)
    }

    /// Gets the species names.
    pub fn species_names(&self) -> &Vec<String> {
        &self.species_names
    }

    /// Gets the volume fractions.
    ///
    /// Returns a 2D array where `volume_fractions[i][j]` is the fraction
    /// of material i in zone j.
    pub fn volume_fractions(&self) -> &Vec<Vec<f64>> {
        &self.volume_fractions
    }

    /// Gets the material numbers/IDs.
    pub fn material_numbers(&self) -> &Vec<i32> {
        &self.material_numbers
    }

    /// Gets the associated mesh name.
    pub fn mesh_name(&self) -> &str {
        &self.mesh_name
    }

    /// Gets the number of materials.
    pub fn num_materials(&self) -> usize {
        self.num_materials
    }

    /// Gets the number of species (alias for num_materials).
    ///
    /// This provides a more intuitive name for the number of material species.
    pub fn num_species(&self) -> usize {
        self.num_materials
    }

    /// Gets the number of zones.
    pub fn num_zones(&self) -> usize {
        self.num_zones
    }

    /// Gets the material properties.
    pub fn properties(&self) -> &HashMap<String, Vec<f64>> {
        &self.properties
    }

    /// Checks if this material supports mixing.
    pub fn mixed_materials(&self) -> bool {
        self.mixed_materials
    }

    /// Sets the species names.
    pub fn set_species_names(&mut self, names: Vec<String>) {
        self.num_materials = names.len();
        self.species_names = names;
    }

    /// Sets the volume fractions.
    pub fn set_volume_fractions(&mut self, fractions: Vec<Vec<f64>>) {
        if !fractions.is_empty() {
            self.num_zones = fractions[0].len();
        }
        self.volume_fractions = fractions;
    }

    /// Sets the material numbers.
    pub fn set_material_numbers(&mut self, numbers: Vec<i32>) {
        self.material_numbers = numbers;
    }

    /// Sets whether materials can be mixed.
    pub fn set_mixed_materials(&mut self, mixed: bool) {
        self.mixed_materials = mixed;
    }

    /// Adds a material property.
    pub fn add_property(&mut self, name: String, values: Vec<f64>) {
        self.properties.insert(name, values);
    }

    /// Gets a specific material property.
    pub fn get_property(&self, name: &str) -> Option<&Vec<f64>> {
        self.properties.get(name)
    }

    /// Gets the dominant material in each zone.
    ///
    /// For mixed materials, returns the material with the highest
    /// volume fraction in each zone.
    pub fn dominant_materials(&self) -> Vec<i32> {
        let mut dominant = Vec::with_capacity(self.num_zones);

        for zone in 0..self.num_zones {
            let mut max_fraction = 0.0;
            let mut dominant_material = 0;

            for (mat_idx, fractions) in self.volume_fractions.iter().enumerate() {
                if zone < fractions.len() && fractions[zone] > max_fraction {
                    max_fraction = fractions[zone];
                    dominant_material = mat_idx as i32;
                }
            }

            dominant.push(dominant_material);
        }

        dominant
    }

    /// Gets the total volume fraction for each zone (should be ~1.0).
    pub fn total_fractions(&self) -> Vec<f64> {
        let mut totals = vec![0.0; self.num_zones];

        for fractions in &self.volume_fractions {
            for (zone, &fraction) in fractions.iter().enumerate() {
                if zone < totals.len() {
                    totals[zone] += fraction;
                }
            }
        }

        totals
    }

    /// Validates the material data for consistency.
    pub fn validate(&self) -> SiloResult<()> {
        // Check that we have materials defined
        if self.species_names.is_empty() {
            return Err(SiloError::InvalidFormat(
                "Material must have at least one species".to_string(),
            ));
        }

        // Check consistency between species names and volume fractions
        if !self.volume_fractions.is_empty()
            && self.volume_fractions.len() != self.species_names.len()
        {
            return Err(SiloError::InvalidFormat(format!(
                "Number of volume fraction arrays ({}) doesn't match number of species ({})",
                self.volume_fractions.len(),
                self.species_names.len()
            )));
        }

        // Check that all volume fraction arrays have the same length
        if !self.volume_fractions.is_empty() {
            let expected_len = self.volume_fractions[0].len();
            for (i, fractions) in self.volume_fractions.iter().enumerate() {
                if fractions.len() != expected_len {
                    return Err(SiloError::InvalidFormat(format!(
                        "Volume fraction array {} has length {} but expected {}",
                        i,
                        fractions.len(),
                        expected_len
                    )));
                }
            }
        }

        // For mixed materials, check that volume fractions sum to ~1.0
        if self.mixed_materials && !self.volume_fractions.is_empty() {
            let totals = self.total_fractions();
            for (zone, &total) in totals.iter().enumerate() {
                if (total - 1.0).abs() > 1e-10 {
                    return Err(SiloError::InvalidFormat(format!(
                        "Volume fractions in zone {} sum to {} instead of 1.0",
                        zone, total
                    )));
                }
            }
        }

        Ok(())
    }
}

impl ReadableObject for Material {
    fn read_from_pdb(pdb: &PdbFile, name: &str) -> SiloResult<Self> {
        let entry = pdb
            .get_entry(name)
            .ok_or_else(|| SiloError::ObjectNotFound(name.to_owned()))?;
        use crate::silo_types::SiloObjectType::{self, DBMatSpecies, DBMaterial, DBMultiMat};
        match SiloObjectType::from_type_id(entry.symbol.type_id) {
            Some(DBMaterial | DBMatSpecies | DBMultiMat) => Err(SiloError::Unsupported(format!(
                "Reading synthetic material '{name}'"
            ))),
            _ => Err(SiloError::InvalidFormat(format!(
                "Object '{name}' is not a material"
            ))),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn object_type(&self) -> &str {
        "material"
    }
}
