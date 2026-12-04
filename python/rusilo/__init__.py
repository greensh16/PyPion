"""
Rusilo - A Python library for reading and manipulating Silo files

This library provides Python bindings for the Rusilo Rust library, allowing
you to read and work with Silo scientific data files from Python.

Classes:
    SiloFile: Main interface for opening and reading Silo files
    Mesh: Represents computational meshes with geometry and topology
    Variable: Represents scientific data fields on meshes
    RectilinearGrid: An assembled scalar multiblock field

Example:
    >>> import rusilo
    >>> 
    >>> # Open a Silo file
    >>> silo_file = rusilo.SiloFile("tests/fixtures/rectilinear.silo")
    >>> 
    >>> # List available objects
    >>> meshes = silo_file.list_meshes()
    >>> variables = silo_file.list_variables()
    >>> 
    >>> # Get a mesh
    >>> mesh = silo_file.get_mesh(meshes[0])
    >>> print(f"Mesh has {mesh.num_nodes} nodes and {mesh.num_zones} zones")
    >>> 
    >>> # Get a variable
    >>> var = silo_file.get_variable(variables[0])
    >>> data = var.data()
    >>> print(f"Variable data range: {min(data)} to {max(data)}")
"""

# Import the Rust-generated classes
from . import rusilo as _native
from .refinement import RefinedSlice, read_refined_slice
from .rusilo import (
    Mesh, RectilinearGrid, SiloFile, SliceOutsideGridError, Variable,
    __author__, __version__,
)

__all__ = [
    "SiloFile",
    "Mesh", 
    "Variable",
    "RectilinearGrid",
    "SliceOutsideGridError",
    "RefinedSlice",
    "read_refined_slice",
    "__version__",
    "__author__",
]

if hasattr(_native, "NativeSiloFile"):
    NativeSiloFile = _native.NativeSiloFile
    __all__.append("NativeSiloFile")

# Package metadata
__title__ = "rusilo"
__description__ = "A Python library for reading and manipulating Silo files"
__url__ = "https://github.com/user/rusilo"
__license__ = "MIT OR Apache-2.0"
