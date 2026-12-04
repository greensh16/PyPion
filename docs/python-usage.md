# Rusilo Python Bindings

## Installation

Use CPython 3.8 through 3.14. [Rusilo on PyPI](https://pypi.org/project/rusilo/)

```bash
pip install rusilo
```

PyPI provides wheels for Apple Silicon macOS, Linux x86-64, and Linux ARM64.
If no wheel is compatible, pip attempts a source build, which requires a Rust
toolchain.
For HDF5 support, see [HDF5 Silo files](#hdf5-silo-files).

## Building the Python Extension

Use these steps to build from a repository checkout.

### Method 1: Using Maturin (Recommended)

1. Install maturin:
   ```bash
   pip install maturin
   ```

2. Build and install in development mode:
   ```bash
   maturin develop --features rusilo-py
   ```

3. Or build a wheel:
   ```bash
   maturin build --features rusilo-py --release
   ```

### Method 2: Using setup.py

1. Install required dependencies:
   ```bash
   pip install setuptools-rust
   ```

2. Build in development mode:
   ```bash
   python setup.py develop
   ```

3. Or build a wheel:
   ```bash
   python setup.py bdist_wheel
   ```

## Usage

The [Python quickstart](quickstart.md) walks through a complete read and plot
with a downloadable sample.

### Basic Example

```python
import rusilo

# Replace data.silo with the path to your Silo file.
silo_file = rusilo.SiloFile("data.silo")

# Get file information
print(f"File: {silo_file.file_path}")
metadata = silo_file.metadata()
print(f"Silo version: {metadata['version']}")

# List available objects
meshes = silo_file.list_meshes()
variables = silo_file.list_variables()
materials = silo_file.list_materials()

print(f"Found {len(meshes)} meshes, {len(variables)} variables, {len(materials)} materials")

# Work with meshes
if meshes:
    mesh = silo_file.get_mesh(meshes[0])
    print(f"Mesh '{mesh.name}':")
    print(f"  Type: {mesh.mesh_type}")
    print(f"  Dimensions: {mesh.dimensions}D")
    print(f"  Nodes: {mesh.num_nodes}")
    print(f"  Elements: {mesh.num_elements}")
    
    # Get coordinates
    coords = mesh.coordinates()
    print(f"  Coordinate arrays: {len(coords)}")
    
# Work with variables
if variables:
    var = silo_file.get_variable(variables[0])
    print(f"Variable '{var.name}':")
    print(f"  Type: {var.var_type}")
    print(f"  Centering: {var.centering}")
    print(f"  Data type: {var.data_type}")
    print(f"  Length: {len(var)}")
    
    # Get data
    data = var.data()
    if data:
        print(f"  Data range: {min(data)} to {max(data)}")
        print(f"  First few values: {data[:5]}")
```

### Working with Mesh Data

```python
# Get a mesh
mesh = silo_file.get_mesh("mesh_name")

# Access mesh properties
print(f"Mesh type: {mesh.mesh_type}")  # "quad", "unstructured", etc.
print(f"Dimensions: {mesh.dimensions}")  # 2 or 3
print(f"Nodes: {mesh.num_nodes}")
print(f"Elements: {mesh.num_zones}")

# Get coordinates
coords = mesh.coordinates()
x_coords = coords[0]  # X coordinates
y_coords = coords[1]  # Y coordinates
if mesh.dimensions == 3:
    z_coords = coords[2]  # Z coordinates

# For structured meshes, get dimensions
if mesh.mesh_dims:
    nx, ny, nz = mesh.mesh_dims
    print(f"Mesh dimensions: {nx} x {ny} x {nz}")

# For unstructured meshes, get connectivity
if mesh.mesh_type == "unstructured":
    connectivity = mesh.connectivity()
    if connectivity:
        print(f"Connectivity array length: {len(connectivity)}")
```

### Working with Variable Data

```python
# Get a variable
var = silo_file.get_variable("variable_name")

# Access variable properties
print(f"Variable type: {var.var_type}")  # "scalar", "vector", "tensor"
print(f"Centering: {var.centering}")     # "node", "zone", "edge", "face"
print(f"Data type: {var.data_type}")     # "float32", "float64", "int32", etc.
print(f"Components: {var.num_components}")
print(f"Associated mesh: {var.mesh_name}")

# Get data as floats (with automatic type conversion)
data = var.data()
print(f"Data length: {len(data)}")
print(f"Data range: {min(data)} to {max(data)}")

# Get raw data in original type
raw_data = var.raw_data()

# Check for units and computed statistics
if var.units:
    print(f"Units: {var.units}")
if var.min_value is not None:
    print(f"Precomputed range: {var.min_value} to {var.max_value}")
```

### Multiblock grids

Install the NumPy extra with `pip install 'rusilo[grid]'`.

```python
silo = rusilo.SiloFile("BN_grad/BN_grad_level00_0000.00474000.silo")
print(silo.list_multiblock_variables())

grid = silo.get_multiblock_grid("Temperature")
all_temperature = grid.asarray()
plane = silo.read_slice("Temperature", axis="z", coordinate=0.0)
x, y, z = plane.coordinates()
xy_temperature = plane.asarray()[0]
subvolume = silo.read_region("Temperature", x=(64, 96), y=(80, 120), z=(110, 138))
```

- `read_slice` selects by zero-based active index or physical coordinate.
  A physical coordinate selects the containing zone or the nearest node.
  At an interior zone edge the higher index wins, and the last edge selects
  the last zone. A nodal tie selects the lower index. Omitting the position
  selects the middle index.
- `read_region` takes half-open active index bounds in the named axes.
  Omitted axes keep their full extent. Both selection methods work with
  single-block and multiblock rectilinear scalar fields in PDB II files.
- Both methods keep the `(z, y, x)` array layout. A sliced or inactive axis has
  length one. `coordinates()` returns nodal axes in `(x, y, z)` order, with
  empty lists for inactive axes. Coordinate-based slicing requires an active
  axis with physical coordinates.
- `Variable.asarray()` and `RectilinearGrid.asarray()` return read-only NumPy
  arrays in the stored dtype. Structured variables include ghost samples and
  prepend a component axis for multicomponent fields. Unstructured arrays
  have one sample axis and the same component convention. Assembled grids
  remove ghost samples and promote mixed block types to float64.
  `RectilinearGrid.data()` returns a float64 array.
- Explicit `file:object` references in multiblock lists resolve companion PDB II
  paths relative to the file containing the reference. The reader supports
  conforming rectilinear blocks and explicit block lists.

### PION snapshots

Install the PION extra with `pip install 'rusilo[pion]'` for NumPy,
Matplotlib, and the legacy Astropy time quantity. Snapshot discovery and
header access work with the base installation.

```python
from rusilo.pion import ReadData, discover_snapshots, plot_slices_3d

snapshot = discover_snapshots("BN_grad", series="BN_grad")[0]
print(snapshot.timestep, snapshot.header.cycle, snapshot.header.time_myr)
print(snapshot.header.grid_shape, snapshot.header.num_domains)

density = snapshot.read_level("Density", level=0).asarray()
legacy = ReadData(snapshot).get_3Darray("Density")
assert legacy["data"][0].shape == density.shape
figure = plot_slices_3d(snapshot, "Density", log=True, limits=(1e-27, 1e-22))
figure.savefig("density.png")
```

`discover_snapshots()` groups primary files by simulation name and the
numeric filename timestep. It supports serial names such as
`Wind.00000010.silo` and parallel or nested names such as
`Wind_level00_0000.00000010.silo`. Companion groups are resolved by
the PDB II reader when loading a field. You can also pass a coarse-to-fine
list of paths directly to the plotting functions or `ReadData`.

`snapshot.header` or `read_header(path)` returns the cycle, time in seconds
and Myr, grid dimensions, level and domain counts, and simulation and level
extents in file coordinates. The header layout uses the simulation's
`(x, y, z)` order. These APIs read PDB II without libsilo.

Use `from rusilo.pion import ReadData` in place of the old import for
`get_1Darray()`, `get_2Darray()`, and `get_3Darray()`. Each returns the
`data`, `min_extents`, `max_extents`, and `sim_time` entries. There is one
writable float64 array per level in `(x,)`, `(y, x)`, or `(z, y, x)`
order. The 1D and 2D time values are seconds, and 3D uses an Astropy
quantity. `snapshot.read_level()` gives access to the stored dtype and mesh
coordinates.

For plotting, `plot_2d()` overlays the native 2D grids, `plot_reflected_2d()`
places two fields on opposite sides of a nonnegative Y half-domain, and
`plot_slices_3d()` draws XZ and XY with a shared color scale. The plots use
parsecs on the axes and Myr in the title. The 3D slice positions are supplied
in the file's centimetres. See the [batch plotting example](plotting.md#batch-plot-pion-snapshots).

### HDF5 Silo files

Install HDF5-enabled LLNL libsilo and libclang before building the native
extension. If pkg-config cannot locate libsilo, provide `SILO_LIB_DIR` and
`SILO_INCLUDE_DIR`. Use `SILO_LIB_NAME` for a custom library name.

```bash
maturin develop --features rusilo-py,ffi
```

```python
from rusilo import NativeSiloFile

silo = NativeSiloFile("tests/fixtures/native-hdf5.silo")
temperature = silo.get_variable("temperature").asarray()
mesh = silo.get_mesh("grid")
```

`NativeSiloFile` exposes the native backend's mesh and variable readers,
object inventory, and metadata. The selective and multiblock assembly methods
use the PDB II reader. See the [slice plotting guide](plotting.md) for
single-plane and refinement examples.

### Error Handling

```python
from pathlib import Path
import rusilo

try:
    rusilo.SiloFile(Path("nonexistent.silo"))
except FileNotFoundError as exc:
    print(f"Failed to open {exc.filename}: {exc.strerror}")

silo_file = rusilo.SiloFile(Path("tests/fixtures/rectilinear.silo"))
try:
    silo_file.get_variable("nonexistent_variable")
except KeyError as exc:
    print(f"Variable not found: {exc.args[0]}")
```

## API Reference

### SiloFile

| Method | Description |
|--------|-------------|
| `SiloFile(path)` | Open a Silo file using a filename or a path-like object |
| `file_path` | Get the file path (property) |
| `list_meshes()` | List all mesh names |
| `list_variables()` | List all variable names |
| `list_multiblock_variables()` | List multiblock field names for grid reads |
| `list_materials()` | List all material names |
| `get_mesh(name)` | Get a mesh by name |
| `get_variable(name)` | Get a variable by name |
| `read_numeric(name)` | Read a standalone PDB II short, integer, float, or double as a list |
| `get_multiblock_grid(name)` | Assemble the complete active scalar field |
| `read_slice(name, axis="z", *, index=None, coordinate=None)` | Read a plane on the active scalar grid |
| `read_region(name, *, x=None, y=None, z=None)` | Read half-open active index ranges |
| `contains_object(name)` | Check if object exists |
| `metadata()` | Get file metadata. Unknown dimensions, domain count, version, or title are `None`. |
| `list_all_objects()` | Get all objects with types |

### Mesh

| Property/Method | Description |
|-----------------|-------------|
| `name` | Mesh name (property) |
| `mesh_type` | Mesh type string (property) |
| `dimensions` | Spatial dimensions (property) |
| `num_nodes` | Number of nodes (property) |
| `num_zones` | Number of zones/elements (property) |
| `num_elements` | Alias for num_zones (property) |
| `mesh_dims` | Mesh dimensions for structured meshes (property) |
| `coordinates()` | Get coordinate arrays |
| `connectivity()` | Get connectivity (unstructured meshes) |
| `validate()` | Validate mesh data |

### Variable

| Property/Method | Description |
|-----------------|-------------|
| `name` | Variable name (property) |
| `var_type` | Variable type string (property) |
| `centering` | Data centering string (property) |
| `data_type` | Data type string (property) |
| `mesh_name` | Associated mesh name (property) |
| `num_components` | Number of components (property) |
| `grid_shape` | Stored structured shape in `(z, y, x)` order, including ghost samples, when available |
| `active_bounds` | Half-open active sample bounds in `(z, y, x)` order, when available |
| `units` | Units string (property) |
| `min_value` | Minimum value (property) |
| `max_value` | Maximum value (property) |
| `__len__()` | Number of data points |
| `data()` | Get data as floats |
| `asarray()` | Get a read-only NumPy array in the stored dtype |
| `raw_data()` | Get data in original type |
| `is_empty()` | Check if variable has no data |
| `validate()` | Validate variable data |

### RectilinearGrid

`get_multiblock_grid()`, `read_slice()`, and `read_region()` return a
`RectilinearGrid`.

| Property or method | Description |
|---|---|
| `shape` | Active sample counts in `(z, y, x)` order |
| `centering` | Field centering, typically `"node"` or `"zone"` |
| `units` | Field units if recorded in the file |
| `data_type` | Result dtype, promoted to float64 when block types differ |
| `coordinates()` | Nodal coordinates in `(x, y, z)` order |
| `asarray()` | Read-only NumPy array in the result dtype |
| `data()` | Read-only float64 NumPy array |

## Testing

Run tests with pytest:

```bash
# Basic tests (no real Silo files needed)
pytest python/tests/

# Tests with actual Silo file
RUSILO_TEST_FILE=path/to/test.silo pytest python/tests/
```

## Development

To work on the Python bindings:

1. Install development dependencies:
   ```bash
   pip install -e ".[dev]"
   ```

2. Build in development mode:
   ```bash
   maturin develop --features rusilo-py
   ```

3. Run tests:
   ```bash
   pytest python/tests/
   ```

4. Format code:
   ```bash
   black python/
   isort python/
   ```

5. Check types:
   ```bash
   mypy python/rusilo/
   ```

## Troubleshooting

### Common Issues

1. **ImportError: No module named 'rusilo'**
   - Run `python -m pip install rusilo` with the interpreter that runs your script.

2. **Build errors**
   - Ensure you have Rust installed: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
   - Update your Rust toolchain: `rustup update`

3. **Missing dependencies**
   - Install build dependencies: `pip install maturin setuptools-rust`

4. **PyO3 version issues**
   - Use CPython 3.8 through 3.14.
   - Try rebuilding: `maturin develop --features rusilo-py --force`

### Platform-Specific Notes

**macOS:**
- You may need to set `MACOSX_DEPLOYMENT_TARGET` for compatibility
- Use `maturin build --universal2` for universal binaries

**Windows:**
- Ensure you have Visual Studio Build Tools installed
- Use `maturin build --interpreter python` to specify Python

**Linux:**
- Install development packages: `sudo apt-get install python3-dev`
- For older systems, you may need to build with `--target` flag
