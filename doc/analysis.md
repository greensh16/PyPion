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

## Synthetic maps from stellar-wind and PION snapshots

`pypion.synthetic` turns a stellar-wind or 3D PION snapshot into optically thin
X-ray, H&alpha;, 6 GHz free-free, 24 &mu;m dust and emission-measure maps. It
reads the store with `StellarWindData` and uses the full grid (level 0).
Install the `synthetic` extra, which adds zarr and SciPy.

~~~bash
python -m pip install 'pypion[synthetic]'
~~~

~~~python
from pypion.synthetic import SyntheticMaps, plot_all_bands

maps_tool = SyntheticMaps("run.zarr", snap_idx=-1)
maps = maps_tool.compute_all(inclination_deg=45.0)
prepared = maps_tool.prepare_observational_maps(maps)
maps_tool.save_fits(prepared, "maps_45deg.fits")
plot_all_bands(maps, save_path="maps_45deg.pdf")
~~~

`compute_time_average(snapshot_indices, ...)` averages the emissivity over
several snapshots before projecting it. Pass `xray_response_table` to
`SyntheticMaps` to use a validated APEC response table from
`pypion.synthetic.xray_response` instead of the built-in continuum proxy.
The dust map needs the `wind_fraction` tracer. Without it, the IR map is
filled with NaN and the other bands are still computed.

### PION snapshots

`SyntheticMaps.from_pion` takes one 3D snapshot (the files `ReadData`
takes) or a series from `batch_silos`, and projects one refinement level,
because projection needs a uniform grid. Level 0 covers the whole domain.

~~~python
from pypion import batch_silos
from pypion.synthetic import SyntheticMaps

series = batch_silos("outputs", "snap", backend="rusilo")
maps_tool = SyntheticMaps.from_pion(
    series, snap_idx=-1, level=0, backend="rusilo",
    ambient_density=1.34e-23, ambient_temperature=8200.0,
)
maps = maps_tool.compute_all(inclination_deg=45.0)
late = maps_tool.compute_time_average(range(len(series) - 5, len(series)))
~~~

PION snapshots don't record the stellar-wind run settings the maps use, so:

- The star, which is the rotation origin and heats the dust, sits at
  `star_position_pc`, or at the header's `NG_centre` when that is omitted.
- `prepare_observational_maps` subtracts the uniform ISM only if you pass
  `ambient_density` (g cm<sup>-3</sup>) and `ambient_temperature` (K).
- Without a `Temperature` field, pass the mean molecular weight `mu` to
  derive the temperature from pressure and density.
- The dust map reads the passive tracer named by `wind_tracer`
  (default `Tr000_WIND`).
- The H and He mass fractions come from the header's `EP_Hydrogen_MassFrac`
  and `EP_Helium_MassFrac`.

The same pipeline runs from the command line, and
`pypion.synthetic.radio_observation` convolves a saved radio map with an
observing beam.

~~~bash
python -m pypion.synthetic --zarr run.zarr --snap -1 --inc 45 --output maps.fits
python -m pypion.synthetic --pion snap_0000.00001000.silo --backend rusilo --inc 45
python -m pypion.synthetic.radio_observation --map maps.npz --beam-major-arcsec 1.5 \
    --beam-minor-arcsec 1.0 --upper-limit-mjy-beam 0.05 --output-dir radio
~~~
