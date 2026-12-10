# Installation

PyPion requires Python 3.9 or later. A virtual environment keeps NumPy,
Astropy, Matplotlib, and any optional dependencies together.

~~~bash
python3 -m venv ~/pypion-venv
source ~/pypion-venv/bin/activate
python -m pip install --upgrade pip
~~~

## Choose a reader

| Workload | Reader and dependencies |
| --- | --- |
| Read or plot PDB II snapshots without compiling the Silo Python module | Install `pypion` and select `backend="rusilo"`. |
| Read HDF5-backed Silo snapshots | Install PyPion and build C Silo with HDF5 support. Use the default backend. |
| Use `batch_silos`, the `yt` adapter, or chemistry metadata helpers | Install the C Silo Python module. Add the `yt` extra if you use the adapter. |

PION's layout numbers describe how refinement levels are stored. The Silo
driver, such as PDB II or HDF5, determines which reader can open the file.

## Use the bundled Rusilo reader for PDB II

~~~bash
python -m pip install pypion
python -c "from pypion.rusilo import SiloFile; print(SiloFile)"
~~~

Select the backend when you open the snapshot.

~~~python
from pypion.ReadData import ReadData

reader = ReadData("snap_0000.00000000.silo", backend="rusilo")
~~~

PyPion wheels include the Rust extension. The older
`pip install 'pypion[rusilo]'` command still works. If pip builds PyPion
from source for your platform, install a stable Rust toolchain and a linker
first. See the [PyPion files on PyPI](https://pypi.org/project/pypion/#files)
for available wheels.

## Install the default C Silo backend

Install the compiler and build tools for your platform.

- Debian or Ubuntu uses `sudo apt install build-essential cmake wget python3-dev python3-venv`.
- macOS uses the Apple command-line tools (`xcode-select --install`) and
  `brew install python3 cmake wget`. On Apple Silicon, use native Arm64
  Python, Homebrew, and terminal processes together.

With the virtual environment active, build Silo using the PyPion installer.

~~~bash
python -m pip install pypion
git clone https://github.com/greensh16/PyPion.git ~/PyPion
mkdir -p ~/.cache/pypion-silo-build
cd ~/.cache/pypion-silo-build
bash ~/PyPion/src/silo/install_silo.sh
python -c "import Silo; print(Silo.__file__)"
~~~

The script installs Silo in `~/.local/silo` by default, or in
`SILO_PREFIX` if set. It registers the library location in the active
virtual environment. For HDF5 files, set `SILO_HDF5_DIR` to the root of
an installed HDF5 library before running the installer.

Install the optional adapter with `python -m pip install 'pypion[yt]'`
after setting up the environment. See [analysis with yt](analysis.md) for
an example.

## Troubleshooting installation

- `ModuleNotFoundError: No module named 'Silo'` on the default backend
  usually means the environment cannot find the compiled module. Activate
  the virtual environment you used for the build and run the import check
  above. For PDB II snapshots you can select `backend="rusilo"` instead.
- A wrong architecture or undefined symbol when importing `Silo` usually
  means the extension and Python were built for different architectures or
  Python versions. Rebuild Silo with the target environment active.
- If Linux finds `Silo` but cannot load the shared Silo library, try
  `export LD_LIBRARY_PATH="$HOME/.local/silo/lib:$LD_LIBRARY_PATH"`.
  Use your installation path if you set `SILO_PREFIX`.
