# PyPion

PyPion reads and plots [PION](https://gitlab.git.nrw/jmackey1/pion-dev)
simulation snapshots stored in Silo. It handles uniform and nested grids in
1D, 2D, and 3D. Each refinement level is returned as a NumPy grid with
physical bounds.

Start with the [quickstart](quickstart.md) to read a real split snapshot with
Rusilo. Use the [installation guide](installation.md) to choose a backend
for your files and tools.

~~~{toctree}
:maxdepth: 2

installation
quickstart
reading
plotting
analysis
api
dev
~~~

## Cite PyPion

Use the citation information for the version you ran. The repository
provides a [citation file](https://github.com/greensh16/PyPion/blob/master/CITATION.cff)
with the authors and the DOI for the
[archived v2.1.0 release](https://doi.org/10.5281/zenodo.25028060).

[Source code and issues](https://github.com/greensh16/PyPion) ·
[PyPion on PyPI](https://pypi.org/project/pypion/) ·
[PION documentation](https://pion-docs-dev.readthedocs.io/en/latest/)
