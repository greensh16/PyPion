# Plotting grids and slices

PyPion returns one NumPy array per refinement level. Use each level's
physical extent and draw the coarsest level first so finer grids cover
their own regions.

## Plot the 2D pressure fixture

Run this example in the directory containing the two
[quickstart files](quickstart.md). It overlays the two pressure grids with
one colour scale and marks the fine grid's boundary.

~~~python
import matplotlib.pyplot as plt
from matplotlib.colors import Normalize
from matplotlib.patches import Rectangle

from pypion.ReadData import ReadData

reader = ReadData("snap_0000.00000000.silo", backend="rusilo")
try:
    result = reader.get_2Darray("Pressure")
finally:
    reader.close()

levels = result["data"]
norm = Normalize(
    vmin=min(grid.min() for grid in levels),
    vmax=max(grid.max() for grid in levels),
)
fig, ax = plt.subplots(figsize=(5, 5), layout="constrained")
for grid, lo, hi in zip(levels, result["min_extents"], result["max_extents"]):
    image = ax.imshow(
        grid,
        origin="lower",
        extent=(lo[0], hi[0], lo[1], hi[1]),
        interpolation="nearest",
        cmap="magma",
        norm=norm,
    )
lo, hi = result["min_extents"][0], result["max_extents"][0]
ax.set(xlim=(lo[0], hi[0]), ylim=(lo[1], hi[1]), xlabel="x [cm]", ylabel="y [cm]")

lo, hi = result["min_extents"][1], result["max_extents"][1]
ax.add_patch(
    Rectangle(
        (lo[0], lo[1]), hi[0] - lo[0], hi[1] - lo[1],
        fill=False, edgecolor="white", linestyle="--", linewidth=1,
    )
)
fig.colorbar(image, ax=ax, label="Pressure [file units]")
fig.savefig("pressure.png", dpi=160)
plt.close(fig)
~~~

~~~{figure} images/pressure-format2.png
:alt: Pressure image of a two-level PION snapshot with the finer grid outlined in white.
:width: 540px

Pressure in the split format 2 fixture. The dashed box marks the region
covered by the finer grid.
~~~

For positive fields spanning several orders of magnitude, use Matplotlib's
`LogNorm` and mask nonpositive values before plotting. For a headless run,
set `MPLBACKEND=Agg` when launching Python.

## Plot paired 3D slices by physical coordinate

For a PDB II snapshot, the bundled Rusilo reader can read only the
planes you need. Run this example from a PyPion checkout. It uses a split
format 2 fixture and works with format 1 level files too.

```python
from pypion.Plotting_Classes import Plotting3d

reader = Plotting3d("tests/data/3d/new4/snap_0000.00000000.silo", backend="rusilo")
try:
    figure = reader.plot_slices("Density", y=0.0, z=0.0, log=True)
    figure.savefig("density-slices.png")
finally:
    reader.close()
```

The positions `y` and `z` are in cm and the axes are shown in parsecs.
The panels share a colour scale. The reader skips fine levels that do not
intersect the plane.

For a single plane, call
`reader.read_refined_slice("Density", axis="z", coordinate=0.0)` on a
`ReadData` instance with the Rusilo backend. Draw it with `plane.plot(ax)`
or use `plane.tiles` to inspect each level. Combine either approach with
[`batch_silos(..., backend="rusilo")`](reading.md#catalog-a-time-series)
to process a time series without C Silo.

## Select a 3D plane by grid index

A volume is indexed `[z, y, x]`. To select the XY plane at the middle
z index of the coarsest density grid, run this example from the root of a
[PyPion checkout](https://github.com/greensh16/PyPion/tree/v2.2.0).

~~~python
from pypion.ReadData import ReadData

reader = ReadData("tests/data/3d/new4/snap_0000.00000000.silo", backend="rusilo")
try:
    result = reader.get_3Darray("Density")
finally:
    reader.close()

volume = result["data"][0]
xy = volume[volume.shape[0] // 2, :, :]
lo, hi = result["min_extents"][0], result["max_extents"][0]
xy_extent = (lo[0], hi[0], lo[1], hi[1])
~~~

Plot `xy` with `imshow(xy, origin="lower", extent=xy_extent)`.
For an XZ plane, select a y index with `volume[:, iy, :]` and use x and
z for the extent. For multiple levels at one physical position, calculate
the index from each level's bounds and skip levels outside the plane.

## Plot a 1D profile

For a uniform 1D level, compute cell centres from its bounds and the
number of cells. Run the example from the PyPion checkout to plot the
coarsest level of the 1D fixture.

~~~python
import matplotlib.pyplot as plt
import numpy as np

from pypion.ReadData import ReadData

reader = ReadData("tests/data/1d/new4/snap_0000.00000000.silo", backend="rusilo")
try:
    result = reader.get_1Darray("Density")
finally:
    reader.close()

x_min = result["min_extents"][0][0]
x_max = result["max_extents"][0][0]
profile = result["data"][0]
dx = (x_max - x_min) / profile.size
x = x_min + (np.arange(profile.size) + 0.5) * dx

fig, ax = plt.subplots()
ax.plot(x, profile)
ax.set(xlabel="x [cm]", ylabel="Density [g/cm³]", yscale="log")
fig.savefig("density-profile.png", dpi=160)
plt.close(fig)
~~~

## Use the built-in plotting helpers

`Plotting2d` and `Plotting3d` inherit `ReadData` and accept the same
snapshot input and backend option.

- `Plotting2d.plotsilo_2d` draws two fields on opposite sides of the
  x-axis, reflecting the second panel. Pass the view bounds as Astropy
  quantities in parsecs and supply each field's colour settings.
- `Plotting2d.plot2d_1` draws one field in log space with preset limits.
- `Plotting3d.XZXYslice` draws perpendicular XZ and XY planes using a
  shared integer slice index. Use the manual NumPy approach above when
  you need independent indices or fixed physical positions.

See the [API reference](api.md#plotting) for signatures and settings.
