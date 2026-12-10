# pypion: Python library for PION

[![PyPI version](https://img.shields.io/pypi/v/pypion?logo=pypi&label=PyPI)](https://pypi.org/project/pypion/)
[![Release workflow](https://github.com/greensh16/PyPion/actions/workflows/python-publish.yml/badge.svg?event=push)](https://github.com/greensh16/PyPion/actions/workflows/python-publish.yml)
[![Zenodo DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25028060.svg)](https://doi.org/10.5281/zenodo.25028060)
[![Documentation](https://img.shields.io/badge/docs-PION-blue)](https://pion-docs-dev.readthedocs.io/en/latest/python.html)
[![License](https://img.shields.io/badge/license-BSD--3--Clause-lightgrey)](https://github.com/greensh16/PyPion/blob/master/LICENSE.md)

Reads and plots the Silo snapshot files written by
[PION](https://gitlab.git.nrw/jmackey1/pion-dev), on uniform and nested
grids in 1D, 2D and 3D: both the current layout (all levels of a snapshot
in one set of files, PION 3.0.0-dev.2 and later) and the older one (one file
per level).

Versions 2.0.0 and 2.0.1 were released as `pion-reader` on PyPI, with the
module renamed to `pion_reader`.  From 2.1.0 the package is `pypion` again,
and so is the module: replace `pion_reader` by `pypion` in your imports.
(pion-reader 2.0.2 only installs pypion, plus a module `pion_reader` that
imports pypion's modules under the old name, with a deprecation warning.)

The source is in `src/pypion`, example plotting scripts are in
`examples/`, and `tests/` reads PION snapshots of both layouts
(`pytest tests`).

```python
from pypion.ReadData import ReadData
data = ReadData("MyRun_0000.00000100.silo")    # all levels of a snapshot
rho = data.get_2Darray("Density")              # one array per level
```

# Installation

## Opt in to Rusilo for PDB II snapshots

Install PyPion with the Rusilo extra in a virtual environment:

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
```

Pass a list of level files for format 1. For format 2, pass the primary
file and keep any companion files in the same directory. Rusilo assembles
the domains into one NumPy array per level. This backend works without the
C Silo Python module. Use the default C Silo backend for HDF5 snapshots and
for the low-level C Silo methods on the reader.

## Install the default C Silo backend

pypion is installed from PyPI with `pip`, but it also needs the python
module of the [Silo library](https://github.com/LLNL/Silo), which is not on
PyPI and has to be compiled.  The script `src/silo/install_silo.sh` in this
repository does this.

Recent Linux distributions and Homebrew do not allow `pip install` into the
system python, so install pypion in a virtual environment.

### 1. Install the build tools

* Debian/Ubuntu:
  ```bash
  sudo apt install build-essential cmake wget python3-dev python3-venv
  ```
* MacOS: install the Apple command-line tools (`xcode-select --install`) and
  [Homebrew](https://brew.sh/), then
  ```bash
  brew install python3 cmake wget
  ```

### 2. Create a virtual environment and install pypion

```bash
python3 -m venv ~/pion-venv
source ~/pion-venv/bin/activate
python -m pip install --upgrade pip
python -m pip install pypion          # or "pypion[yt]" with yt
```

### 3. Compile and install Silo with its python module

With the virtual environment still active, run the install script in an empty
directory (it downloads and compiles Silo there; you can delete the directory
afterwards):

```bash
git clone https://github.com/greensh16/PyPion.git ~/PyPion
mkdir -p ~/.cache/silo-build && cd ~/.cache/silo-build
bash ~/PyPion/src/silo/install_silo.sh
```

This installs Silo in `~/.local/silo` (set `SILO_PREFIX` to change this), and
adds a file `silo_local.pth` to the virtual environment so that `import Silo`
works.  The python module only works with the python version it was compiled
for, so if you upgrade python or create a new virtual environment, run the
script again.

On Apple Silicon Macs, make sure that Homebrew, python and the terminal are
all native (`arm64`), not running under Rosetta.

### 4. Check the installation

```bash
python -c "import Silo; from pypion.ReadData import ReadData; print(Silo.__file__)"
```

Activate the virtual environment (`source ~/pion-venv/bin/activate`) every
time you open a new terminal to use pypion.

# Documentation

Installation and usage are also described in the PION documentation:
https://pion-docs-dev.readthedocs.io/en/latest/python.html

Developers: see `doc/dev.md`; format the code with `tools/format.sh`
(yapf) before committing.

# Developers/Maintainers

* Samuel Green
* Jonathan Mackey
* Arun Mathew
