# Rusilo

[![Documentation](https://img.shields.io/badge/docs-live-blue)](https://www.sgreen.au/rusilo/)
[![PyPI version](https://img.shields.io/pypi/v/rusilo?logo=pypi&label=PyPI&pypiBaseUrl=https%3A%2F%2Fpypi.org)](https://pypi.org/project/rusilo/)
[![Zenodo DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.24813036.svg)](https://doi.org/10.5281/zenodo.24813036)
[![Python wheels](https://github.com/greensh16/rusilo/actions/workflows/wheels.yml/badge.svg?branch=main&event=push)](https://github.com/greensh16/rusilo/actions/workflows/wheels.yml)
[![Python 3.8 to 3.14](https://img.shields.io/badge/Python-3.8%20to%203.14-3776AB?logo=python&logoColor=white)](https://www.sgreen.au/rusilo/python-usage.html)

A Rust library for reading and manipulating Silo files.

Silo is a library for reading and writing a wide variety of scientific data to binary, disk files. This crate provides a Rust interface for working with Silo files.

## Install for Python

```bash
pip install rusilo
```

See the [Python installation guide](docs/python-usage.md#installation) for
optional dependencies and source builds.

## Project layout

- [src/](src/) contains the Rust reader, CLI, and Python bindings. [python/rusilo/](python/rusilo/) contains the Python package.
- [tests/](tests/) and [python/tests/](python/tests/) contain the test suites. The small Silo fixtures live in [tests/fixtures/](tests/fixtures/).
- [examples/](examples/) contains Rust and Python examples and [earlier experiments](examples/legacy/).
- [Python usage](docs/python-usage.md) and the [plotting guide](docs/plotting.md) cover the current workflow. Earlier notes live in [docs/archive/](docs/archive/).
- [slices/](slices/) holds rendered plots, including the [verified BN_grad slices](slices/bn_grad_level00_z_validation/). The local simulation files are in `BN_grad/`.

## Features

- **Library crate**: Core functionality exposed as a library
- **CLI tool**: Demo application for exploring Silo files
- **Modular design**: Well-organized module structure
- **Type-safe**: Rust's type system prevents common errors
- **Extensible**: Trait-based design for adding new object types

## Library Structure

### Modules

- **`file`**: Main Silo file handling and high-level API
- **`pdb`**: Low-level PDB (Portable DataBase) interface
- **`objects`**: Core data objects and structures
  - **`mesh`**: Computational mesh representations
  - **`var`**: Scientific variable data
  - **`material`**: Material properties and species information
- **`error`**: Error types and handling
- **`utils`**: Utility functions and helpers

### Core Types

#### `SiloFile`
The main entry point for working with Silo files. Provides methods to:
- Open Silo files
- List available objects (meshes, variables, materials)
- Read objects by name
- Access file metadata

#### `ReadableObject` trait
Common interface for objects that can be read from Silo files:
- `read_from_pdb()`: Read object from PDB file
- `name()`: Get object name
- `object_type()`: Get object type string

#### Core Structs
- **`Mesh`**: Represents computational grids and geometry
- **`Variable`**: Contains scientific data fields on meshes
- **`Material`**: Defines material properties and composition
- **`Metadata`**: File-level information and metadata

## Usage

### Quick Start

The Rusilo library provides an ergonomic API for reading Silo files:

```rust,no_run
use rusilo::SiloFile;

// Open a Silo file
let file = SiloFile::open("data.silo")?;

// List available objects
let meshes = file.list_meshes();
let variables = file.list_variables();

// Get specific objects
let mesh = file.get_mesh(&meshes[0])?;
let var = file.get_variable(&variables[0])?;
```

### Complete Example

```rust,no_run
use rusilo::{ReadableObject, SiloError, SiloFile};

fn main() -> Result<(), SiloError> {
    // Open a Silo file
    let silo_file = SiloFile::open("example.silo")?;

    // Get file metadata
    let metadata = silo_file.metadata();
    println!("Silo file version: {}", metadata.version());

    // List available meshes and variables
    let mesh_names = silo_file.list_meshes();
    println!("Available meshes: {:?}", mesh_names);

    let variable_names = silo_file.list_variables();
    println!("Available variables: {:?}", variable_names);

    // Get a specific mesh by name
    if let Some(mesh_name) = mesh_names.first() {
        let mesh = silo_file.get_mesh(mesh_name)?;
        println!("Successfully loaded mesh '{}' with {} nodes and {} elements", 
                 mesh.name(), mesh.num_nodes(), mesh.num_elements());
    }

    // Get a specific variable by name
    if let Some(variable_name) = variable_names.first() {
        let variable = silo_file.get_variable(variable_name)?;
        println!("Successfully loaded variable '{}' with {} data points", 
                 variable.name(), variable.len());
        
        // Example of accessing variable data
        if let Some(data) = variable.as_f64_slice() {
            let min = data.iter().copied().fold(f64::NAN, f64::min);
            let max = data.iter().copied().fold(f64::NAN, f64::max);
            println!("  - Min/Max values: [{:.3}, {:.3}]", min, max);
        }
    }

    Ok(())
}
```

### CLI Usage

```bash
# Build the CLI tool
cargo build --bin rusilo-cli

# Run it on a Silo file
./target/debug/rusilo-cli example.silo
```

## Development

### Building

```bash
# Build library
cargo build

# Build CLI
cargo build --bin rusilo-cli

# Run tests
cargo test

# Check code
cargo check
```

### Testing

```bash
# Run all tests
cargo test

# Run specific tests
cargo test utils::tests::test_sanitize_object_name
```

### Documentation

Build the [documentation](docs/index.md) locally with Sphinx.

```bash
python -m pip install -r docs/requirements.txt
python -m sphinx -b html -W --keep-going -d target/doctrees docs target/docs
```

GitHub Actions checks the build and uploads the HTML as the
`documentation-html` artifact. To publish builds from the default branch,
set **Settings → Pages → Source** to **GitHub Actions**. The
`github-pages` environment shows the published URL.
[GitHub Pages setup guide](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site)

For Read the Docs hosting and pull request previews, connect the repository
through the Read the Docs GitHub App.
[Read the Docs setup guide](https://docs.readthedocs.com/platform/stable/reference/git-integration.html)

### Publishing releases

The [release workflow](.github/workflows/release.yml) builds a source
distribution and CPython wheels for Linux x86-64, Linux ARM64, and macOS Apple
Silicon. The wheels use the PDB II reader. Build from source with the `ffi`
feature for HDF5.

Set up a [PyPI Trusted Publisher](https://pypi.org/manage/account/publishing/)
for project `rusilo`, GitHub owner `greensh16`, repository `rusilo`, workflow
`release.yml`, and environment `pypi`. For the first release, register it as a
pending publisher.

Update the version in `Cargo.toml` and refresh `Cargo.lock` before committing.
Push a matching tag such as `v0.2.0` to build, test, and publish to PyPI.
After the upload succeeds, the workflow creates a GitHub release for the same
tag with generated release notes and attaches the same wheels and source
archive. Run the workflow manually from the Actions tab for a build and test
dry run.

## File support

The default Rust and Python APIs read LLNL Silo PDB II files with IEEE numeric
data and the project's synthetic PDB format. They report errors when an object
cannot be decoded. Structured fields and coordinates are returned with the first
mesh axis varying fastest.

### Read a multiblock field from Python

Install the NumPy extra with `pip install 'rusilo[grid]'`.

```python
import rusilo

silo = rusilo.SiloFile("BN_grad/BN_grad_level00_0000.00474000.silo")
print(silo.list_multiblock_variables())
plane = silo.read_slice("Temperature", "z", index=128)
xy_slice = plane.asarray()[0]             # Read-only NumPy array in the file's dtype
x_nodes, y_nodes, z_nodes = plane.coordinates()
region = silo.read_region("Temperature", x=(64, 96), y=(96, 128), z=(120, 136))
volume = silo.get_multiblock_grid("Temperature").asarray()
```

The reader assembles scalar fields on conforming rectilinear meshes, removes
ghost samples using the field's active indices, and checks coverage and shared
nodes in the selection. It resolves explicit `file:object` references to
companion PDB II files. Slice and region reads load field payloads from the
intersecting blocks. Use `get_variable().asarray()` to access a single block
with its stored layout.

Use `read_refined_slice()` to plot one plane across nested zone-centered levels.
See the [temperature plotting guide](docs/plotting.md) for the four-level
`BN_grad` example.

`rusilo.pion` discovers PION snapshots by timestep, reads simulation headers
directly from PDB II, and plots 2D or 3D outputs in batches. Existing analyses
can use its `ReadData` class for the legacy array dictionaries. See the
[PION Python workflow](docs/python-usage.md#pion-snapshots).

The optional `ffi` feature enables `FfiBackedSiloFile` in Rust and
`NativeSiloFile` in Python. Both can open HDF5 Silo files with an HDF5-enabled
LLNL libsilo installation. Building requires the libsilo development files
and libclang. See the [Python build and file support guide](docs/python-usage.md).

Run `cargo test --features ffi --test debug_variable_extraction -- --ignored`
with the supplied `BN_grad` data to compare a domain against the native reader.

## Citation

Use this BibTeX entry to cite Rusilo across releases. [Zenodo DOI](https://doi.org/10.5281/zenodo.24813036)

```bibtex
@software{green_rusilo,
  author = {Green, Sam},
  title = {{Rusilo}},
  doi = {10.5281/zenodo.24813036},
  url = {https://doi.org/10.5281/zenodo.24813036}
}
```

## License

Copyright © Rusilo Contributors. Licensed under the [Apache License 2.0](LICENSE).
