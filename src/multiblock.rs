//! Assemble compatible rectilinear blocks by their mesh coordinates.

use crate::error::{SiloError, SiloResult};
use crate::objects::var::{DataType, Variable, VariableCentering};
use crate::real_silo::dim_product;
use std::ops::Range;

/// A scalar field assembled on one rectilinear grid.
#[derive(Debug)]
pub struct RectilinearGrid {
    pub name: String,
    pub mesh_name: Option<String>,
    pub centering: VariableCentering,
    pub units: Option<String>,
    /// Native data type for homogeneous blocks, or Float64 for mixed block types.
    pub data_type: DataType,
    /// Array shape in (z, y, x) order. Inactive axes have length one.
    pub shape: [usize; 3],
    /// Nodal coordinates in (x, y, z) order. Inactive axes are empty.
    pub coordinates: [Vec<f64>; 3],
    /// Flattened values in C order, with x varying fastest.
    pub values: Vec<f64>,
}

pub(crate) struct Block {
    pub name: String,
    pub dims: [usize; 3],
    pub active: [Range<usize>; 3],
    pub coordinates: [Vec<f64>; 3],
    pub reversed: [bool; 3],
    pub centering: VariableCentering,
    pub units: Option<String>,
    pub data_type: DataType,
}

/// A selection on a rectilinear grid. Axes are ordered x, y, z.
#[derive(Debug, Clone, Default)]
pub enum GridSelection {
    #[default]
    All,
    Region([Option<Range<usize>>; 3]),
    Plane {
        axis: usize,
        position: PlanePosition,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum PlanePosition {
    Middle,
    Index(usize),
    Coordinate(f64),
}

fn invalid(message: impl Into<String>) -> SiloError {
    SiloError::InvalidFormat(message.into())
}

fn grids_match(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

impl Block {
    pub(crate) fn new(
        name: String,
        dims: [usize; 3],
        active: [Range<usize>; 3],
        mut coordinates: [Vec<f64>; 3],
        centering: VariableCentering,
        units: Option<String>,
        data_type: DataType,
    ) -> SiloResult<Self> {
        let mut reversed = [false; 3];
        for (axis, nodes) in coordinates.iter_mut().enumerate() {
            if nodes.is_empty() {
                continue;
            }
            let start = active[axis].start;
            let end = active[axis].end + usize::from(centering == VariableCentering::Zone);
            let slice = nodes
                .get(start..end)
                .ok_or_else(|| invalid(format!("Invalid active mesh bounds for {name}")))?;
            if !slice.iter().all(|value| value.is_finite()) {
                return Err(invalid(format!("Non-finite mesh coordinates for {name}")));
            }
            let descending = slice.windows(2).all(|pair| pair[0] > pair[1]);
            if !descending && !slice.windows(2).all(|pair| pair[0] < pair[1]) {
                return Err(invalid(format!(
                    "Non-monotonic mesh coordinates for {name}"
                )));
            }
            *nodes = slice.to_vec();
            if descending {
                nodes.reverse();
                reversed[axis] = true;
            }
        }
        Ok(Self {
            name,
            dims,
            active,
            coordinates,
            reversed,
            centering,
            units,
            data_type,
        })
    }
}

pub(crate) fn assemble(
    name: String,
    mesh_name: Option<String>,
    blocks: Vec<Block>,
    selection: GridSelection,
    read: impl Fn(usize) -> SiloResult<Variable>,
) -> SiloResult<RectilinearGrid> {
    let first = blocks
        .first()
        .ok_or_else(|| invalid("Multiblock field has no blocks"))?;
    let centering = first.centering.clone();
    let units = first.units.clone();
    let data_type = if blocks
        .iter()
        .all(|block| block.data_type == first.data_type)
    {
        first.data_type.clone()
    } else {
        DataType::Float64
    };
    for block in &blocks {
        if block.centering != centering
            || block.units != units
            || (0..3).any(|axis| {
                block.coordinates[axis].is_empty() != first.coordinates[axis].is_empty()
            })
        {
            return Err(invalid(format!(
                "Incompatible centering, units, or rank in block {}",
                block.name
            )));
        }
    }

    let mut coordinates: [Vec<f64>; 3] = Default::default();
    let mut tolerances = [0.0; 3];
    let mut dims = [1; 3];
    for axis in 0..3 {
        let nodes = &mut coordinates[axis];
        let mut min_spacing = f64::INFINITY;
        for block in &blocks {
            let local = &block.coordinates[axis];
            nodes.extend(local);
            for pair in local.windows(2) {
                min_spacing = min_spacing.min(pair[1] - pair[0]);
            }
        }
        if nodes.is_empty() {
            continue;
        }
        // Bound roundoff tolerance by the smallest spacing to keep distinct nodes distinct.
        let magnitude = nodes
            .iter()
            .fold(0.0_f64, |max, value| max.max(value.abs()));
        tolerances[axis] = (32.0 * f64::EPSILON * magnitude).min(min_spacing / 4.0);
        nodes.sort_unstable_by(f64::total_cmp);
        nodes.dedup_by(|a, b| grids_match(*a, *b, tolerances[axis]));
        dims[axis] = nodes.len() - usize::from(centering == VariableCentering::Zone);
    }

    let size = dim_product(dims)?;
    let provided = blocks.iter().try_fold(0usize, |total, block| {
        let count = dim_product(block.active.clone().map(|range| range.len()))?;
        total
            .checked_add(count)
            .ok_or_else(|| invalid("Multiblock sample count overflow"))
    })?;
    if provided < size || (centering == VariableCentering::Zone && provided != size) {
        return Err(invalid(
            "Multiblock field does not tile a complete rectilinear grid",
        ));
    }

    let ranges = selected_ranges(selection, &coordinates, dims, &centering)?;
    let shape = ranges.clone().map(|range| range.len());
    let selected_size = dim_product(shape)?;
    let mut values = allocate(selected_size, 0.0)?;
    let mut covered = allocate(selected_size, false)?;
    for (index, mut block) in blocks.into_iter().enumerate() {
        let mut start = [0; 3];
        for axis in 0..3 {
            let local = &block.coordinates[axis];
            if local.is_empty() {
                continue;
            }
            let nodes = &coordinates[axis];
            let tolerance = tolerances[axis];
            let offset = nodes.partition_point(|&value| value < local[0] - tolerance);
            if !nodes
                .get(offset..offset + local.len())
                .is_some_and(|global| {
                    global
                        .iter()
                        .zip(local)
                        .all(|(&a, &b)| grids_match(a, b, tolerance))
                })
            {
                return Err(invalid(format!(
                    "Nonconforming grid coordinates in block {}",
                    block.name
                )));
            }
            start[axis] = offset;
        }
        if !intersect_block(&mut block, &mut start, &ranges) {
            continue;
        }
        let variable = read(index)?;
        let data = match variable.as_f64_slice() {
            Some(data) => std::borrow::Cow::Borrowed(data),
            None => std::borrow::Cow::Owned(variable.as_f64()),
        };
        if data.len() != dim_product(block.dims)? {
            return Err(invalid(format!(
                "Incorrect sample count in block {}",
                block.name
            )));
        }
        copy_block(&block, &data, start, shape, &mut values, &mut covered)?;
    }
    if covered.contains(&false) {
        return Err(invalid("Multiblock grid contains gaps"));
    }

    for (nodes, range) in coordinates.iter_mut().zip(ranges) {
        if !nodes.is_empty() {
            *nodes = nodes
                [range.start..range.end + usize::from(centering == VariableCentering::Zone)]
                .to_vec();
        }
    }
    Ok(RectilinearGrid {
        name,
        mesh_name,
        centering,
        units,
        data_type,
        shape: [shape[2], shape[1], shape[0]],
        coordinates,
        values,
    })
}

fn selected_ranges(
    selection: GridSelection,
    coordinates: &[Vec<f64>; 3],
    dims: [usize; 3],
    centering: &VariableCentering,
) -> SiloResult<[Range<usize>; 3]> {
    let mut ranges = dims.map(|dim| 0..dim);
    match selection {
        GridSelection::All => {}
        GridSelection::Region(region) => {
            for (axis, range) in region.into_iter().enumerate() {
                if let Some(range) = range {
                    ranges[axis] = range;
                }
            }
        }
        GridSelection::Plane { axis, position } => {
            let Some(nodes) = coordinates.get(axis) else {
                return Err(invalid("Slice axis must be x, y, or z"));
            };
            let size = dims[axis];
            let index = match position {
                PlanePosition::Middle => size / 2,
                PlanePosition::Index(index) => index,
                PlanePosition::Coordinate(value) => {
                    if !value.is_finite() {
                        return Err(invalid("Slice coordinate must be finite"));
                    }
                    if nodes.is_empty() {
                        return Err(invalid("The selected axis has no physical coordinates"));
                    }
                    if value < nodes[0] || value > nodes[nodes.len() - 1] {
                        return Err(SiloError::SliceOutsideGrid(value));
                    }
                    let right = nodes.partition_point(|&node| node <= value);
                    let left = right.saturating_sub(1);
                    if *centering == VariableCentering::Zone {
                        left.min(size - 1)
                    } else if right < size && nodes[right] - value < value - nodes[left] {
                        right
                    } else {
                        left
                    }
                }
            };
            if index >= size {
                return Err(invalid(format!("Slice index {index} is outside 0..{size}")));
            }
            ranges[axis] = index..index + 1;
        }
    }
    if ranges
        .iter()
        .zip(dims)
        .any(|(range, dim)| range.is_empty() || range.end > dim)
    {
        return Err(invalid(
            "Region must be nonempty and inside the active grid",
        ));
    }
    Ok(ranges)
}

fn intersect_block(block: &mut Block, start: &mut [usize; 3], ranges: &[Range<usize>; 3]) -> bool {
    for axis in 0..3 {
        let range = &ranges[axis];
        let origin = start[axis];
        let active = &mut block.active[axis];
        let lo = origin.max(range.start);
        let hi = (origin + active.len()).min(range.end);
        if hi <= lo {
            return false;
        }
        let (lo_offset, hi_offset) = (lo - origin, hi - origin);
        *active = if block.reversed[axis] {
            active.end - hi_offset..active.end - lo_offset
        } else {
            active.start + lo_offset..active.start + hi_offset
        };
        start[axis] = lo - range.start;
    }
    true
}

fn allocate<T: Clone>(len: usize, value: T) -> SiloResult<Vec<T>> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(len)
        .map_err(|err| SiloError::Memory(err.to_string()))?;
    result.resize(len, value);
    Ok(result)
}

fn copy_block(
    block: &Block,
    data: &[f64],
    start: [usize; 3],
    dims: [usize; 3],
    values: &mut [f64],
    covered: &mut [bool],
) -> SiloResult<()> {
    let [x, y, z] = &block.active;
    let width = x.len();
    let from_index = |axis: usize, offset: usize| {
        let range = &block.active[axis];
        if block.reversed[axis] {
            range.end - 1 - offset
        } else {
            range.start + offset
        }
    };
    for k in 0..z.len() {
        for j in 0..y.len() {
            let base = (from_index(2, k) * block.dims[1] + from_index(1, j)) * block.dims[0];
            let from = &data[base + x.start..base + x.end];
            let offset = ((start[2] + k) * dims[1] + start[1] + j) * dims[0] + start[0];
            let to = &mut values[offset..offset + width];
            let used = &mut covered[offset..offset + width];
            if !used.contains(&true) {
                if block.reversed[0] {
                    to.iter_mut()
                        .zip(from.iter().rev())
                        .for_each(|(output, &value)| *output = value);
                } else {
                    to.copy_from_slice(from);
                }
                used.fill(true);
            } else if block.centering == VariableCentering::Node {
                for i in 0..width {
                    let value = from[if block.reversed[0] { width - 1 - i } else { i }];
                    if used[i] && to[i] != value && to[i].to_bits() != value.to_bits() {
                        return Err(invalid(format!(
                            "Conflicting shared node in block {}",
                            block.name
                        )));
                    }
                    to[i] = value;
                    used[i] = true;
                }
            } else {
                return Err(invalid(format!(
                    "Overlapping zones in block {}",
                    block.name
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::var::VariableData;

    #[test]
    fn selection_skips_disjoint_payloads_and_clips_descending_blocks() -> SiloResult<()> {
        let block = |name: &str, nodes| {
            Block::new(
                name.into(),
                [2, 1, 1],
                [0..2, 0..1, 0..1],
                [nodes, vec![], vec![]],
                VariableCentering::Zone,
                None,
                DataType::Float32,
            )
        };
        let grids = vec![
            block("left", vec![0., 1., 3.])?,
            block("right", vec![6., 4., 3.])?,
        ];
        let grid = assemble(
            "temperature".into(),
            None,
            grids,
            GridSelection::Region([Some(3..4), None, None]),
            |index| {
                assert_eq!(index, 1, "selection read a disjoint block payload");
                Ok(Variable::from_components(
                    "right".into(),
                    "mesh".into(),
                    VariableCentering::Zone,
                    1,
                    VariableData::Float32(vec![14., 13.]),
                    None,
                ))
            },
        )?;
        assert_eq!(grid.shape, [1, 1, 1]);
        assert_eq!(grid.coordinates[0], [4., 6.]);
        assert_eq!(grid.values, [14.]);
        assert_eq!(grid.data_type, DataType::Float32);
        Ok(())
    }
}
