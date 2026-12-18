# SPDX-License-Identifier: Apache-2.0
"""Synthetic observational maps from stellar-wind Zarr snapshots.

Ported from stellar-wind's ``analysis`` package. Needs the ``synthetic``
extra (``pip install 'pypion[synthetic]'``).

Quick start
-----------
    from pypion.synthetic import SyntheticMaps, plot_all_bands
    sm = SyntheticMaps("stellar-wind.zarr", snap_idx=-1)
    maps = sm.compute_all(inclination_deg=45.0)
    plot_all_bands(maps, save_path="maps_45deg.pdf")
"""

from .maps import SyntheticMaps
from .plot import plot_all_bands, plot_time_evolution

__all__ = ["SyntheticMaps", "plot_all_bands", "plot_time_evolution"]
