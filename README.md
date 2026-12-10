# PyPion

[![PyPI version](https://img.shields.io/pypi/v/pypion?logo=pypi&label=PyPI)](https://pypi.org/project/pypion/)
[![Release workflow](https://github.com/greensh16/PyPion/actions/workflows/python-publish.yml/badge.svg?event=push)](https://github.com/greensh16/PyPion/actions/workflows/python-publish.yml)
[![Zenodo DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25029325.svg)](https://doi.org/10.5281/zenodo.25029325)
[![Documentation](https://img.shields.io/badge/docs-PyPion-blue)](https://www.sgreen.au/PyPion/)
[![License](https://img.shields.io/badge/license-BSD--3--Clause-lightgrey)](https://github.com/greensh16/PyPion/blob/master/LICENSE.md)

PyPion reads and plots Silo snapshots from
[PION](https://gitlab.git.nrw/jmackey1/pion-dev) simulations. It supports
uniform and nested grids in 1D, 2D, and 3D, including older snapshots with
one file per refinement level and split format 2 snapshots.

## Get started

PyPion includes the Rusilo reader for PDB II snapshots.

```bash
python -m pip install pypion
```

Select `backend="rusilo"` to read PDB II snapshots with the bundled reader.
The [quickstart](https://www.sgreen.au/PyPion/quickstart.html) uses it to read a
split snapshot. For the default C Silo backend and HDF5 support, see the
[installation guide](https://www.sgreen.au/PyPion/installation.html).

If you’re upgrading from `pion-reader` 2.0.0 or 2.0.1, install `pypion`
and change imports from `pion_reader` to `pypion`.

## Documentation

- [Reading snapshots](https://www.sgreen.au/PyPion/reading.html) and
  [plotting grids and slices](https://www.sgreen.au/PyPion/plotting.html)
- [yt and chemistry analysis](https://www.sgreen.au/PyPion/analysis.html)
  and the [API reference](https://www.sgreen.au/PyPion/api.html)
- [Developer guide](https://www.sgreen.au/PyPion/dev.html)

## Maintainers

* Samuel Green
* Jonathan Mackey
* Arun Mathew
