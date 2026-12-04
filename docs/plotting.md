# Plotting Silo and PION data

Use the repository's [`plot_temperature_slice.py`](https://github.com/greensh16/rusilo/blob/main/plot_temperature_slice.py)
script to plot 2D slices of temperature or other fields from Silo files.

## Requirements

Install the plotting extra with `pip install 'rusilo[plot]'`.

## Basic Usage

```bash
python plot_temperature_slice.py \
  --file BN_grad/BN_grad_level00_0000.00474000.silo \
  --variable Temperature \
  --axis z --slice-index 128 \
  --log \
  --output slices/temperature_slice.png
```

## Command Line Options

- `--file, -f`: Path to the Silo file (default: BN_grad/BN_grad_level00_0000.00474000.silo)
- `--levels FILE [FILE ...]`: Nested files supplied in coarse-to-fine order
- `--variable, -v`: Multiblock field or domain-qualified field name (default: Temperature)
- `--axis`: Slice normal, one of `x`, `y`, or `z` (default: `z`)
- `--slice-index, -s`: Active index along the chosen axis (default: middle slice)
- `--coordinate`: Position in file coordinates (default for `--levels`: 0)
- `--output, -o`: Output PNG file path (default: `slices/temperature_slice.png`)
- `--colormap`: Matplotlib colormap name (default: inferno)
- `--log`: Use logarithmic colors. The automatic range covers the full field
  for one file and the visible plane for nested files.
- `--limits MIN MAX`: Set a common color range while reading only the selected plane
- `--dpi`: Output image DPI (default: 300)
- `--verbose, -V`: Enable verbose output

## Plot all four refinement levels

```bash
python plot_temperature_slice.py \
  --levels BN_grad/BN_grad_level*_0000.00474000.silo \
  --variable Temperature --axis z --coordinate 0 --log \
  --output slices/temperature_refinement.png
```

The plot draws each level at its own cell spacing. The finest available
level covers each point in the plane, and coarser cells fill the surrounding
area. A level is skipped when the plane misses it. Each file should contain
the same three-dimensional zone-centered field on a nested rectilinear grid.

## Slice from Python

```python
import matplotlib.pyplot as plt
import rusilo

silo = rusilo.SiloFile("BN_grad/BN_grad_level00_0000.00474000.silo")
plane = silo.read_slice("Temperature", axis="z", index=128)
x, y, z = plane.coordinates()
temperature = plane.asarray()[0]

fig, ax = plt.subplots()
image = ax.pcolormesh(x, y, temperature, shading="flat")
fig.colorbar(image, ax=ax, label="Temperature")
plt.show()
```

For nested files, pass a coarse-to-fine list of paths to
`rusilo.read_refined_slice(paths, "Temperature", axis="z", coordinate=0.0)`.
Call `plane.plot(ax, log=True)` to plot the result and use its return value
for the colorbar.

## Batch plot PION snapshots

Install the PION extra with `pip install 'rusilo[pion]'` to generate one PNG per
discovered timestep.
For 3D data the command draws XZ and XY panels with one color scale.

```bash
python -m rusilo.pion BN_grad Density --series BN_grad \
  --output slices/density_series --log --limits 1e-27 1e-22
```

For 2D nested data it overlays the full grids. Add
`--reflect-with Temperature` on a 2D half-domain to show Density above
Y=0 and Temperature below it. Use `--y` and `--z` to choose the XZ and
XY slice positions in centimetres for 3D output.
