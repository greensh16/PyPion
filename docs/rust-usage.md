# Rust library and CLI

Use a Rust toolchain that supports edition 2024. The default `SiloFile`
reader supports LLNL Silo PDB II files with IEEE numeric data and the
project's synthetic PDB format.

## Inspect a file from the command line

From a Rusilo checkout, pass the file path after `--`. The CLI prints file
metadata and lists meshes and variables.

```bash
cargo run --locked --bin rusilo-cli -- tests/fixtures/multiblock.silo
```

## Read a field in a Rust project

Add Rusilo as a Git dependency in your project's `Cargo.toml`. This example
pins the release used by the tutorial.

```toml
[dependencies]
rusilo = { git = "https://github.com/greensh16/rusilo", tag = "v0.1.1" }
```

Place the `multiblock.silo` sample in your project's working directory using
the [quickstart download command](quickstart.md#install-and-get-the-sample).
Save the following as `src/main.rs` and run `cargo run`.

```rust
use rusilo::{GridSelection, PlanePosition, SiloFile, SiloResult};

fn main() -> SiloResult<()> {
    let silo = SiloFile::open("multiblock.silo")?;
    println!("Multiblock fields: {:?}", silo.list_multiblock_variables());

    let grid = silo.get_multiblock_grid("Temperature")?;
    println!("Grid shape: {:?}", grid.shape); // [1, 2, 4]

    let selection = GridSelection::Plane {
        axis: 0,
        position: PlanePosition::Coordinate(5.0),
    };
    let plane = silo.read_grid("Temperature", selection)?;
    println!("Values at x=5: {:?}", plane.values); // [14.0, 24.0]
    Ok(())
}
```

`GridSelection` uses axis numbers 0, 1, and 2 for X, Y, and Z. A
`RectilinearGrid` has shape `[z, y, x]`, coordinates in `[x, y, z]` order,
and flattened `f64` values with X varying fastest. To read a region, use
`GridSelection::Region([Some(1..3), None, None])` for active X indices 1 and 2
across the full Y and Z extents.

To inspect an individual block, list variables with `list_variables()` and
pass the returned name, such as `left/zone`, to `get_variable()`. Use
`Variable::data()` for the typed values and `active_bounds()` to locate
active samples in a stored structured array that includes ghost cells.

## HDF5 and API documentation

For HDF5 Silo files, enable the `ffi` Cargo feature and use
`FfiBackedSiloFile::open` with an HDF5-enabled LLNL libsilo installation.
The [native build notes](python-usage.md#hdf5-silo-files) describe how to locate
libsilo headers and libraries.

From a checkout, run `cargo doc --locked --no-deps` to generate the Rust API
reference at `target/doc/rusilo/index.html`.
