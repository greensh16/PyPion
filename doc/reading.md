# Reading snapshots

A PION snapshot is one output time. A snapshot can contain multiple
refinement levels, and a level can be split into processor domains. PyPion
assembles the domains within each level and returns the levels in
coarse-to-fine order.

## File layouts

| Layout | Input to `ReadData` | Where the other data live |
| --- | --- | --- |
| Format 1 | A list of primary level files, ordered from `level00` upwards | Each level has its own primary file. Companion domain files stay next to it. |
| Format 2 | The primary filename, typically ending in `_0000.<step>.silo` | The primary file references all levels, with companion files such as `_0001` beside it when the output is split. |

From the root of a [PyPion checkout](https://github.com/greensh16/PyPion/tree/v2.2.0),
read the two level files of the older 2D fixture.

~~~python
from pathlib import Path

from pypion.ReadData import ReadData

folder = Path("tests/data/2d/old")
files = [
    folder / "snap_level00_0000.00000000.silo",
    folder / "snap_level01_0000.00000000.silo",
]
reader = ReadData(files, backend="rusilo")
try:
    density = reader.get_2Darray("Density")
finally:
    reader.close()
~~~

Use filenames from the same timestep. Read all level files when plotting
a complete format 1 snapshot. If you supply only some levels,
`nlevels()` still reports the simulation's level count.
`nlevels_to_read()` reports how many levels will actually be read. The
array result reserves entries for omitted levels.

## Fields, axes, and units

Pass the case-sensitive field name written by PION, such as `Density`,
`Pressure`, or `VelocityX`. Fields such as `Temperature` and tracer arrays
depend on the run and the output settings.

| Method | Array axes |
| --- | --- |
| `get_1Darray(field)` | `(x,)` |
| `get_2Darray(field)` | `(y, x)` |
| `get_3Darray(field)` | `(z, y, x)` |

The result dictionary has four entries.

- `data` holds one writable `float64` NumPy array per read level. PyPion
  returns field values in the file's units.
- `min_extents` and `max_extents` hold the physical bounds for each
  level in coordinate order `(x, y, z)`. PION lengths are in centimetres.
  Only the active dimensions are relevant in 1D or 2D. In cylindrical
  outputs, interpret the coordinate slots according to the run geometry.
- `sim_time` is the snapshot time in seconds, as a float, for every
  array rank. Call `reader.sim_time()` to get it as an Astropy quantity.

`ngrid()` reports the grid sizes in coordinate order, which is the
reverse of the active axes in a 2D or 3D NumPy array. Grid reads visit the
levels internally. Call `open(level)` before inspecting a particular
level's bounds with `level_min()` and `level_max()`.

## Catalog a time series

`batch_silos` reads headers, groups files by timestep, and skips companion
filenames. Select `backend="rusilo"` for PDB II files without C Silo.

~~~python
from pypion import batch_silos
from pypion.ReadData import ReadData

snapshots = batch_silos(
    "outputs", "snap", start_time=0, finish_time=20, time_unit="kyr",
    out_frequency=5, backend="rusilo",
)
for files in snapshots:
    reader = ReadData(files, backend="rusilo")
    try:
        print(reader.cycle(), reader.sim_time())
    finally:
        reader.close()
~~~

Time bounds are inclusive. Use `sec`, `yr`, or `kyr` as `time_unit`.
`out_frequency` selects every nth snapshot after filtering. Nested
series also include the last selected snapshot. Incomplete snapshots in
the selected range raise an error.

## Read stellar-wind Zarr stores

PyPion also reads the Zarr v3 stores written by the stellar-wind 3D MHD
code. Install the optional reader with `python -m pip install 'pypion[zarr]'`.

A store holds every snapshot of a run, so `StellarWindData` takes the
store path and a snapshot index (default `-1`, the last complete one).
`stellar_wind_snapshots` lists the complete snapshots and accepts the
same time bounds as `batch_silos`, plus `Myr`.

~~~python
from pypion import StellarWindData, stellar_wind_snapshots

for index in stellar_wind_snapshots("run.zarr", start_time=10, time_unit="kyr"):
    with StellarWindData("run.zarr", snapshot=index) as reader:
        density = reader.get_3Darray("density")
        print(reader.sim_time(), density["data"][0].shape)
~~~

`get_3Darray` returns the dictionary described above. Level 0 is the full
grid. In a statically refined run, level 1 is the finest-level box stored
under `refined/`. Extents are in centimetres and `sim_time` is in seconds,
as for PION.

Pass stellar-wind's field names (`density`, `velocity_x`, `pressure`,
`temperature`, `mach`, `mag_x`, `wind_fraction`, `ionized_fraction`, and so
on) to get values in the store's units: g cm<sup>-3</sup>, km s<sup>-1</sup>,
dyne cm<sup>-2</sup>, K, and code units for the magnetic field. The PION
names `Density`, `Pressure`, `Temperature`, and `VelocityX`/`Y`/`Z` are also
accepted and return PION's CGS units, so velocities come back in cm s<sup>-1</sup>.
`reader.units(field)` reports the unit and `reader.fields()` lists the
stored fields.

`reader.plot_slices(field, y=0.0, z=0.0, log=True)` draws XZ and XY planes
at native resolution on every level, like `Plotting3d.plot_slices`.
`reader.read_refined_slice(field, axis="z", coordinate=0.0)` returns the
planes with their cell edges in centimetres.

## Diagnose a read failure

- A missing companion file can cause a format 2 read to fail even if the
  primary file opens. Check that all matching files from the same output
  are together.
- A missing field can mean that PION did not write that quantity. Check
  the exact field name and the simulation's output settings.
- If a file is HDF5-backed, open it with the
  [HDF5-enabled C Silo reader](installation.md#install-the-default-c-silo-backend).
