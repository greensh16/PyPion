#!/usr/bin/env python3
"""
Setup script for Rusilo Python bindings.

This setup.py provides an alternative to maturin for building the Python extension.
It uses setuptools-rust to compile the Rust extension module.

Usage:
    python setup.py build_ext --inplace
    python setup.py sdist
    python setup.py bdist_wheel
"""

from setuptools import setup, find_packages
from setuptools_rust import Binding, RustExtension

# Read the README file
with open("README.md", "r", encoding="utf-8") as fh:
    long_description = fh.read()

# Package metadata
setup(
    name="rusilo",
    version="0.1.0",
    author="Rusilo Contributors",
    author_email="rusilo@example.com",
    description="A Python library for reading and manipulating Silo files",
    long_description=long_description,
    long_description_content_type="text/markdown",
    url="https://github.com/user/rusilo",
    project_urls={
        "Bug Tracker": "https://github.com/user/rusilo/issues",
        "Documentation": "https://github.com/user/rusilo#readme",
        "Source Code": "https://github.com/user/rusilo",
    },
    classifiers=[
        "Development Status :: 3 - Alpha",
        "Intended Audience :: Developers",
        "Intended Audience :: Science/Research",
        "License :: OSI Approved :: MIT License",
        "License :: OSI Approved :: Apache Software License",
        "Operating System :: OS Independent",
        "Programming Language :: Python :: 3",
        "Programming Language :: Python :: 3.8",
        "Programming Language :: Python :: 3.9",
        "Programming Language :: Python :: 3.10",
        "Programming Language :: Python :: 3.11",
        "Programming Language :: Python :: 3.12",
        "Programming Language :: Python :: 3.13",
        "Programming Language :: Python :: 3.14",
        "Programming Language :: Rust",
        "Topic :: Scientific/Engineering",
        "Topic :: Software Development :: Libraries :: Python Modules",
    ],
    package_dir={"": "python"},
    packages=find_packages(where="python"),
    python_requires=">=3.8,<3.15",
    rust_extensions=[
        RustExtension(
            "rusilo.rusilo",
            path="Cargo.toml",
            binding=Binding.PyO3,
            features=["rusilo-py"],
            debug=False,
        )
    ],
    install_requires=[],
    extras_require={
        "grid": ["numpy"],
        "plot": ["numpy", "matplotlib>=3.5"],
        "pion": ["numpy", "matplotlib>=3.5", "astropy"],
        "dev": [
            "pytest>=6.0",
            "pytest-cov",
            "black",
            "isort",
            "mypy",
            "ruff",
            "setuptools-rust>=1.0.0",
        ],
        "docs": [
            "sphinx>=4.0",
            "sphinx-rtd-theme",
            "myst-parser",
        ],
    },
    zip_safe=False,
    license="MIT OR Apache-2.0",
    keywords=["silo", "scientific", "data", "hdf5", "simulation"],
    include_package_data=True,
    package_data={
        "rusilo": ["py.typed"],
    },
)
