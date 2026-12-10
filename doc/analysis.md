# Analysis with yt and chemistry metadata

## Load an AMR dataset with yt

Install the optional `yt` extra and set up the
[C Silo Python module](installation.md#install-the-default-c-silo-backend).
The `pion2yt` adapter calls PyPion's default C Silo reader internally.

~~~bash
python -m pip install 'pypion[yt]'
~~~

Use `get_ds` with a single snapshot's files. This example works with
the 2D files from the [quickstart](quickstart.md).

~~~python
from pypion.pion2yt import pion2yt

adapter = pion2yt()
ds = adapter.get_ds(["snap_0000.00000000.silo"], quantities=["density"])
density = ds.all_data()[("gas", "density")]
print(density.units)
~~~

The adapter builds a yt AMR dataset with cgs units. It treats 2D outputs
as cylindrical, with axis order `(r, z, theta)`, and 3D outputs as
Cartesian, with axis order `(z, y, x)`. Use `ReadData.get_1Darray` for
1D output.

The adapter's quantity names are distinct from PION's Silo field names.
For example, request `"density"`, `"pressure"`, or `"temperature"` for
fields stored as `Density`, `Pressure`, and `Temperature`. Request only
fields present in your files.

## Step through multiple outputs

`make_snapshots` catalogs primaries in timestep order. Iterate the result
and load each output separately to control memory usage.

~~~python
from pypion.pion2yt import pion2yt

adapter = pion2yt()
for files in adapter.make_snapshots("outputs", "snap"):
    ds = adapter.get_ds(files, quantities=["density"])
    print(ds.current_time)
~~~

For time range filtering and sampling, use
[`batch_silos`](reading.md#catalog-a-time-series) to build the input list.

## Inspect chemistry metadata

The `microphysics` helper uses C Silo to read the snapshot header. Use it
for PION outputs with MPv10 chemistry enabled and element and ion tracer
metadata.

~~~python
from pypion import microphysics

chem = microphysics(["chemistry_run_0000.00000000.silo"])
chem.load_chemistry()
print(chem.get_elements())
print(chem.get_chemical_tracers())
~~~

`load_chemistry()` populates `chemistry_container` with the process flags
and metadata available in the header. `get_chemical_tracers()` groups
tracer names by element. Read a specific tracer grid with the
`ReadData.get_*array` method for your snapshot rank.
