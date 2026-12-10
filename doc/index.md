# PyPion

PyPion reads and plots simulation snapshots from
[PION](https://gitlab.git.nrw/jmackey1/pion-dev) on uniform and nested grids
in 1D, 2D, and 3D.

## Read a snapshot

Install the Rusilo extra to read PDB II snapshots without building C Silo.

```bash
python -m pip install 'pypion[rusilo]'
```

```python
from pypion.ReadData import ReadData

reader = ReadData("MyRun_0000.00000100.silo", backend="rusilo")
try:
    density = reader.get_2Darray("Density")
finally:
    reader.close()

coarsest_grid = density["data"][0]
```

For format 1, pass the level files in order from coarsest to finest. For
format 2, pass the primary file and keep any companion files beside it.
The result contains one array and its physical extents per level.

For HDF5 snapshots, use the
[default C Silo backend](https://github.com/greensh16/PyPion#install-the-default-c-silo-backend).
For plotting and analysis examples, see the
[PION Python guide](https://pion-docs-dev.readthedocs.io/en/latest/python.html).

```{toctree}
:maxdepth: 1

dev
```
