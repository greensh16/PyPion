# pion-reader: Python library for PION

Reads and plots the Silo snapshot files written by
[PION](https://gitlab.git.nrw/jmackey1/pion-dev), on uniform and nested
grids in 1D, 2D and 3D: both the current layout (all levels of a snapshot
in one set of files, PION 3.0.0-dev.2 and later) and the older one (one file
per level).  It continues PyPion (Sam Green et al.; the `pypion` package on
PyPI), with the module renamed from `pypion` to `pion_reader`.

The source is in `src/pion_reader`, example plotting scripts are in
`examples/`, and `tests/` reads PION snapshots of both layouts
(`pytest tests`).

# Installation

```
python3 -m pip install pion-reader          # or "pion-reader[yt]" with yt
```

```python
from pion_reader.ReadData import ReadData
data = ReadData("MyRun_0000.00000100.silo")    # all levels of a snapshot
rho = data.get_2Darray("Density")              # one array per level
```

Scripts written for PyPion only need `pypion` replaced by `pion_reader` in
their imports.

The Silo Python module is installed separately: see the
[PION documentation](https://pion-docs-dev.readthedocs.io/en/latest/python.html)
(or the script in `src/silo/` of this repository).

# Documentation

Usage: https://pion-docs-dev.readthedocs.io/en/latest/python.html

Developers: see `doc/dev.md`; format the code with `tools/format.sh`
(yapf) before committing.

# Developers/Maintainers

* Samuel Green
* Jonathan Mackey
* Arun Mathew
