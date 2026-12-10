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

| Method | Array axes | `sim_time` in the result |
| --- | --- | --- |
| `get_1Darray(field)` | `(x,)` | Numeric seconds |
| `get_2Darray(field)` | `(y, x)` | Numeric seconds |
| `get_3Darray(field)` | `(z, y, x)` | Astropy quantity in seconds |

The result dictionary has four entries.

- `data` holds one writable `float64` NumPy array per read level. PyPion
  returns field values in the file's units.
- `min_extents` and `max_extents` hold the physical bounds for each
  level in coordinate order `(x, y, z)`. PION lengths are in centimetres.
  Only the active dimensions are relevant in 1D or 2D. In cylindrical
  outputs, interpret the coordinate slots according to the run geometry.
- `sim_time` reports the snapshot time. Call `reader.sim_time()` to get
  an Astropy quantity regardless of the array rank.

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

## Diagnose a read failure

- A missing companion file can cause a format 2 read to fail even if the
  primary file opens. Check that all matching files from the same output
  are together.
- A missing field can mean that PION did not write that quantity. Check
  the exact field name and the simulation's output settings.
- If a file is HDF5-backed, open it with the
  [HDF5-enabled C Silo reader](installation.md#install-the-default-c-silo-backend).
