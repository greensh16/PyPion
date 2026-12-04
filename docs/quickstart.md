# Python quickstart

Read a two-block Silo file, select part of the temperature grid, and save an
image. The sample is a small PDB II file from Rusilo's test suite with irregular
cell spacing and a zone-centered temperature field measured in kelvin.

## Install and get the sample

Run these commands in the directory where you want to save the sample and image.
The `plot` extra installs NumPy and Matplotlib.

```bash
python -m pip install 'rusilo[plot]'
curl -fL -o multiblock.silo https://raw.githubusercontent.com/greensh16/rusilo/v0.1.1/tests/fixtures/multiblock.silo
```

## Read the temperature grid

Run the Python snippets in order from that directory. Use
`list_multiblock_variables()` to find assembly candidates and pass the exact
field name to `get_multiblock_grid()`.

```python
import rusilo

silo = rusilo.SiloFile("multiblock.silo")
print(silo.list_multiblock_variables())

grid = silo.get_multiblock_grid("Temperature")
print(grid.shape)                         # (1, 2, 4)
print(grid.centering, grid.units)          # zone K
temperature = grid.asarray()[0]            # The 2D (y, x) plane
print(temperature.tolist())                # [[11.0, 12.0, 13.0, 14.0], [21.0, 22.0, 23.0, 24.0]]
```

The assembled grid removes ghost samples and has shape `(z, y, x)`. The
sample is two-dimensional, so the inactive `z` dimension has length one.
The NumPy array is read-only. Use `temperature.copy()` if you need to edit it.

## Read a region or slice

Use a region or slice directly on the file when you need only part of a large
field. Rusilo reads field data from blocks that intersect the selection.

```python
region = silo.read_region("Temperature", x=(1, 3), y=(1, 2))
print(region.asarray()[0].tolist())         # [[22.0, 23.0]]

plane = silo.read_slice("Temperature", axis="x", coordinate=5.0)
print(plane.asarray()[0, :, 0].tolist())    # [14.0, 24.0]
```

Region bounds use zero-based active indices with an exclusive upper bound.
Here, `x=(1, 3)` spans cells 1 and 2 across the two blocks. The slice selects
the zone containing `x=5.0` in file coordinates and keeps a length-one
`x` dimension.

## Save a plot

`coordinates()` returns axes in `(x, y, z)` order. For this zone-centered
field, the X and Y coordinates are cell edges, so `pcolormesh` draws each
cell at its actual width and height.

```python
import matplotlib.pyplot as plt

x, y, _ = grid.coordinates()
fig, ax = plt.subplots()
image = ax.pcolormesh(x, y, temperature, shading="flat")
fig.colorbar(image, ax=ax, label="Temperature (K)")
ax.set(xlabel="x", ylabel="y", title="Temperature across two Silo blocks")
fig.savefig("temperature.png", dpi=150)
plt.close(fig)
```

For other data, see the [Python API reference](python-usage.md#api-reference)
and the [3D slicing and PION plotting guide](plotting.md).
