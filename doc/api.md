# API reference

## Snapshot readers

Import `ReadData` from `pypion.ReadData` and `OpenData` from `pypion`.
Both take `(files, *, backend="silo")`. `files` is a primary filename,
a path-like object, or a sequence of level filenames as described in
[Reading snapshots](reading.md). Use `backend="rusilo"` to select the
bundled Rust reader for PDB II snapshots.

`ReadData` inherits the header and file operations from `OpenData`.

| Method or attribute | Result or effect |
| --- | --- |
| `format` | PION snapshot layout number. |
| `get_1Darray(param)`, `get_2Darray(param)`, `get_3Darray(param)` | Read a case-sensitive field and return a dictionary of per-level NumPy arrays, extents, and time. |
| `read_refined_slice(param, *, axis="z", coordinate=0.0)` | Read a physical plane in cm across a 3D snapshot with the Rusilo backend. Returns a `RefinedSlice` with `tiles` and a `plot(ax, ...)` method. |
| `open(level)` | Select a zero-based refinement level for header reads. |
| `close()` | Close the snapshot. Arrays already returned remain usable. |
| `sim_time()` | Simulation time as an Astropy quantity in seconds. |
| `cycle()` | Simulation cycle stored in the header. |
| `ndim()`, `ngrid()` | Grid rank and grid sizes in coordinate order. |
| `nlevels()`, `nlevels_to_read()` | Number of levels declared by the snapshot and number available from the supplied inputs. |
| `nproc()`, `dom_size()` | Simulation MPI process count and grid decomposition as `DomSize` and `Ndom`. |
| `xmin()`, `xmax()` | Bounds of the simulation domain. |
| `level_min()`, `level_max()` | Bounds of the current refinement level. |
| `xmin_all()`, `xmax_all()` | Bounds across the refinement levels. Supply all level files for format 1. |
| `level_dir()` | Data directory for the selected level within the Silo file. |
| `header_info()` | Table of contents. With C Silo, Silo's `DBtoc` for the current directory; with `backend="rusilo"`, the `var_names`, `dir_names`, `nvar` and `ndir` of `/header`. |
| `variable(par)`, `parameter(data)` | Low-level C Silo operations for values in the current directory and per-domain arrays with minimum extents. |

See [array axes and units](reading.md#fields-axes-and-units) for the
dictionary keys, axis order, and time units.

## stellar-wind Zarr stores

Import `StellarWindData` and `stellar_wind_snapshots` from `pypion`. Both
need the `zarr` extra. See [Read stellar-wind Zarr stores](reading.md#read-stellar-wind-zarr-stores).

| Method or attribute | Result or effect |
| --- | --- |
| `StellarWindData(store, snapshot=-1)` | Open one complete snapshot. Negative indices count back from the last complete snapshot. Usable as a context manager. |
| `get_3Darray(param)` | Per-level `(z, y, x)` float64 arrays, extents in cm, and time in seconds, as for `ReadData`. |
| `read_refined_slice(param, *, axis="z", coordinate=0.0)`, `plot_slices(param, *, y=0.0, z=0.0, cmap="viridis", log=False, limits=None)` | A plane through every level that contains it, or a figure of XZ and XY planes. Coordinates in cm. |
| `fields()`, `units(param)` | Stored field names, and the unit of the values `get_3Darray(param)` returns. |
| `read_field(param, *, snapshot=None, level=0)`, `coordinates(level=0)`, `times_myr()` | One level of a field in the store's float32, for any complete snapshot; cell-centre coordinates in pc; every slot of the time axis in Myr. |
| `sim_time()`, `ndim()`, `ngrid()`, `nlevels()`, `open(level)`, `level_min()`, `level_max()`, `xmin()`, `xmax()`, `xmin_all()`, `xmax_all()` | As for `ReadData`. Bounds in cm. |
| `snapshot`, `snapshots`, `attrs`, `config`, `derived` | Selected index, complete indices, and the store's provenance attributes. |
| `stellar_wind_snapshots(store, start_time=None, finish_time=None, time_unit=None, out_frequency=None)` | Indices of complete snapshots. `time_unit` is `sec`, `yr`, `kyr`, or `Myr`. |

## Low-level Silo reads with Rusilo

Import `SiloFile` from `pypion.rusilo` to use the embedded reader directly.
For the [quickstart files](quickstart.md), this reads the coarse pressure
grid with its coordinates.

```python
from pypion.rusilo import SiloFile

silo = SiloFile("snap_0000.00000000.silo")
grid = silo.get_multiblock_grid("level_00/Pressure")
pressure = grid.asarray()
```

`list_multiblock_variables()` lists fields available for assembly.
`read_numeric(name)` reads a plain numeric variable (e.g.
`/header/NGrid`, or the 8-byte `long` `/header/Ncell`) and
`read_string(name)` a `char` variable, up to its first null character
(e.g. `/header/pion_version`, or a multivar's block list
`/level_00/Density_varnames`, whose entries are separated by `;`).
`list_entries()` returns a dict of every PDB symbol and its type.
`read_region()` reads index ranges and `read_slice()` selects a plane by
index or physical coordinate. Use `ReadData` for PION snapshot layout,
refinement levels, and simulation metadata.

## Snapshot catalog

Import `batch_silos` from `pypion`. Select `backend="rusilo"` for PDB II files or use the default C Silo backend.

~~~python
batch_silos(dir, filebase, start_time=None, finish_time=None,
            time_unit=None, out_frequency=None, *, backend="silo")
~~~

Returns a list of snapshots, each represented by its list of primary
files. `filebase` is the filename prefix, such as `snap` for
`snap_0000.00000000.silo`. See [time range selection](reading.md#catalog-a-time-series).

## Plotting

Import the classes from `pypion.Plotting_Classes` and construct them
with the same inputs as `ReadData`. The legacy methods accept a Matplotlib figure. `plot_slices()` creates and returns its figure.

| Method | Inputs and output |
| --- | --- |
| `Plotting2d.plotsilo_2d(lim_min, lim_max, fig, var1, var2)` | Two reflected panels. Give the view bounds as Astropy quantities in parsecs and each field as `[field, vmax, vmin, cmap, scale]`. Use `"log"` for base-10 values and give the limits on the log scale. |
| `Plotting2d.plot2d_1(param, Fig, var1)` | One log-scale field from `param`, with the helper's preset colour limits. |
| `Plotting3d.plot_slices(param, *, y=0.0, z=0.0, cmap="viridis", log=False, limits=None)` | Physical XZ and XY cuts at y and z in cm, with a common colour scale and native resolution per level. Requires the bundled Rusilo backend. |
| `Plotting3d.XZXYslice(param, Fig, var1)` | XZ and XY cuts of `param` using the integer at `var1[5]`. The XY panel uses `var1[1:4]` for maximum, minimum, and colormap. Both panels log-transform the data. |

## yt and chemistry

These interfaces use C Silo, except `SyntheticMaps`, which reads stellar-wind stores and either Silo backend. The yt adapter also requires the `yt`
extra, as described in [Analysis with yt and chemistry metadata](analysis.md).

| Import | Method | Result |
| --- | --- | --- |
| `from pypion.pion2yt import pion2yt` | `make_snapshots(data_path, file_base)` | Catalog of primary filenames in timestep order. Iterate it one snapshot at a time. |
| `from pypion.pion2yt import pion2yt` | `get_ds(filename, quantities=["density"], **kwargs)` | A yt dataset for one 2D or 3D snapshot. |
| `from pypion.synthetic import SyntheticMaps` | `compute_all(inclination_deg=0.0, pa_deg=0.0, beam_fwhm_arcsec=None, projection_axis=None)` | Synthetic X-ray, H&alpha;, radio, IR and emission-measure maps of a stellar-wind snapshot. Build it with `SyntheticMaps.from_pion(snapshots, snap_idx=-1, *, level=0, backend="silo", ...)` for 3D PION snapshots. See [synthetic maps](analysis.md#synthetic-maps-from-stellar-wind-and-pion-snapshots). |
| `from pypion import microphysics` | `load_chemistry()` | Populates the reader's `chemistry_container` from the supplied snapshot. |
| `from pypion import microphysics` | `get_elements()`, `get_chemical_tracers()` | Elements and grouped tracer names from loaded chemistry metadata. |
