# Quickstart

Read a split format 2 snapshot and inspect both levels. The example uses
two fixtures from the same [PyPion v2.2.0 tag](https://github.com/greensh16/PyPion/tree/v2.2.0/tests/data/2d/new4).

In a [virtual environment](installation.md), install PyPion with Rusilo
and download the two files into a working directory.

~~~bash
python -m pip install 'pypion[rusilo]'
base=https://raw.githubusercontent.com/greensh16/PyPion/v2.2.0/tests/data/2d/new4
curl -fLO "$base/snap_0000.00000000.silo"
curl -fLO "$base/snap_0001.00000000.silo"
~~~

Pass the `_0000` file to `ReadData`. Keep the `_0001` file beside it so
Rusilo can resolve the remaining domains.

~~~python
from pypion.ReadData import ReadData

reader = ReadData("snap_0000.00000000.silo", backend="rusilo")
try:
    print("Layout:", reader.format)
    print("Refinement levels:", reader.nlevels())
    print("Simulation time:", reader.sim_time())
    result = reader.get_2Darray("Pressure")
finally:
    reader.close()

print("Grid shapes:", [grid.shape for grid in result["data"]])
~~~

The layout is `2`, and the two grids are each `(48, 32)` in `(y, x)`
order. The levels cover different physical regions even though they have
the same shape. Use `min_extents` and `max_extents` to place them in
physical space.

Continue to [plot these grids](plotting.md) or learn how to
[open other snapshot layouts](reading.md).
