"""Read snapshots from the Zarr v3 stores written by stellar-wind.

stellar-wind (a 3D MHD bow-shock code) writes one Zarr store per run. Each
field is a ``(time, z, y, x)`` float32 array with one chunk per snapshot,
next to cell-centre coordinate vectors ``x``, ``y``, ``z`` in parsecs and a
``time`` vector in Myr. A statically refined run also stores its finest
level as a uniform box under ``refined/``. Distributed (multi-rank) runs mark
finished snapshots in ``snapshot_complete``.

`StellarWindData` opens one snapshot of a store and returns it in the same
shape as `ReadData`: per-level arrays ordered coarse to fine, level extents
in centimetres, and the time in seconds. Reading needs ``zarr >= 3``
(``pip install 'pypion[zarr]'``).
"""

from dataclasses import dataclass
from math import isfinite
from os import PathLike, fsdecode
from pathlib import Path
from typing import Tuple

import numpy as np
from astropy import units as u

PC_CM = (1 * u.pc).to_value(u.cm)

# Field arrays written by stellar-wind, in its own units.
NATIVE_FIELDS = (
    "density",
    "velocity_x",
    "velocity_y",
    "velocity_z",
    "pressure",
    "mach",
    "temperature",
    "mag_x",
    "mag_y",
    "mag_z",
    "wind_fraction",
    "ionized_fraction",
)

# PION field names that have an unambiguous stellar-wind counterpart, with the
# factor that converts the stored value to PION's CGS unit.
PION_ALIASES = {
    "Density": ("density", 1.0, "g cm-3"),
    "Pressure": ("pressure", 1.0, "dyne cm-2"),
    "Temperature": ("temperature", 1.0, "K"),
    "VelocityX": ("velocity_x", 1.0e5, "cm s-1"),
    "VelocityY": ("velocity_y", 1.0e5, "cm s-1"),
    "VelocityZ": ("velocity_z", 1.0e5, "cm s-1"),
}

_TIME_UNITS = {"sec": u.s, "yr": u.yr, "kyr": u.kyr, "Myr": u.Myr}


def _open_group(path):
    try:
        import zarr
    except ImportError as error:
        raise ImportError(
            "Reading stellar-wind stores needs zarr >= 3. "
            "Install it with: python -m pip install 'pypion[zarr]'") from error
    if int(zarr.__version__.split(".")[0]) < 3:
        raise ImportError(
            f"stellar-wind stores are Zarr v3; zarr {zarr.__version__} cannot read them. "
            "Install zarr >= 3.")
    path = Path(fsdecode(path))
    if not (path / "zarr.json").is_file():
        raise FileNotFoundError(
            f"{path} is not a Zarr v3 store (no zarr.json)")
    group = zarr.open_group(str(path), mode="r")
    for name in ("time", "x", "y", "z"):
        if name not in group:
            raise ValueError(
                f"{path} is not a stellar-wind store: no '{name}' array")
    return group


def _committed(group):
    """Indices of the snapshots that a store holds in full."""
    if "snapshot_complete" in group:
        return np.flatnonzero(np.asarray(group["snapshot_complete"][:]) == 1)
    # Serial stores write the time after every field; the first snapshot
    # comes one output interval after t = 0, and unwritten entries are 0.
    times = np.asarray(group["time"][:], dtype=np.float64)
    return np.flatnonzero(np.isfinite(times) & (times > 0.0))


def stellar_wind_snapshots(store,
                           start_time=None,
                           finish_time=None,
                           time_unit=None,
                           out_frequency=None):
    """Return the indices of the complete snapshots in a stellar-wind store.

    Bounds are inclusive and use `time_unit` ('sec', 'yr', 'kyr' or 'Myr';
    seconds when omitted), like `batch_silos`. `out_frequency` keeps every
    nth snapshot after filtering. Pass an index to `StellarWindData`.
    """
    group = _open_group(store)
    indices = _committed(group)
    times = np.asarray(group["time"][:], dtype=np.float64)[indices] * u.Myr
    unit = _TIME_UNITS.get(time_unit or "sec")
    if unit is None:
        raise ValueError(
            f"Unknown time_unit {time_unit!r}; choose from {sorted(_TIME_UNITS)}"
        )
    keep = np.ones(indices.size, dtype=bool)
    if start_time is not None:
        keep &= times >= start_time * unit
    if finish_time is not None:
        keep &= times <= finish_time * unit
    selected = [int(index) for index in indices[keep]]
    if out_frequency is not None:
        if out_frequency < 1:
            raise ValueError("out_frequency must be positive")
        selected = selected[::out_frequency]
    return selected


@dataclass(frozen=True)
class StellarWindSlice:
    """A physical plane through every level that contains it, coarse to fine.

    Each plane is ``(horizontal_edges, vertical_edges, values)`` with cell
    edges in centimetres and values shaped ``(vertical, horizontal)``.
    """

    axis: str
    coordinate: float
    planes: Tuple[Tuple[np.ndarray, np.ndarray, np.ndarray], ...]
    field: str
    units: str

    def plot(self, ax, *, cmap="inferno", log=False, limits=None):
        """Draw the levels at native resolution in parsecs; return the mappable."""
        from .refinement import _plot_planes

        horizontal, vertical = (c for c in "xyz" if c != self.axis)
        image = _plot_planes(ax,
                             self._planes_pc(),
                             cmap=cmap,
                             log=log,
                             limits=limits)
        ax.set_xlabel(f"{horizontal.upper()} (pc)")
        ax.set_ylabel(f"{vertical.upper()} (pc)")
        return image

    def _planes_pc(self):
        return [(h / PC_CM, v / PC_CM, values) for h, v, values in self.planes]


class StellarWindData:
    """One snapshot of a stellar-wind Zarr store, read like `ReadData`.

    `snapshot` is an index into the store's time axis; negative values count
    back from the last complete snapshot. Level 0 is the full grid and level
    1, when the run used static refinement, is the finest-level box.
    """

    def __init__(self, store, snapshot=-1):
        if isinstance(store, (str, bytes, PathLike)):
            self.path = Path(fsdecode(store))
        else:
            raise TypeError(
                "store must be the path of a stellar-wind Zarr store")
        self._group = _open_group(self.path)
        self.snapshots = _committed(self._group)
        if self.snapshots.size == 0:
            raise ValueError(f"{self.path} contains no complete snapshots")
        snapshot = int(snapshot)
        if snapshot < 0:
            try:
                snapshot = int(self.snapshots[snapshot])
            except IndexError as error:
                raise IndexError(
                    f"snapshot {snapshot} is outside the {self.snapshots.size} complete snapshots"
                ) from error
        elif snapshot not in self.snapshots:
            raise IndexError(
                f"snapshot {snapshot} of {self.path} is not complete")
        self.snapshot = snapshot
        self.attrs = dict(self._group.attrs)
        self.config = self.attrs.get("config", {})
        self.derived = self.attrs.get("derived", {})
        self.level = 0
        self._levels = [self._group]
        if "refined" in self._group and "density" in self._group["refined"]:
            self._levels.append(self._group["refined"])

    # -- context manager -------------------------------------------------
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
        return False

    def close(self):
        """Release the store. Arrays already returned remain usable."""
        self._group = None
        self._levels = []

    def _require_open(self):
        if self._group is None:
            raise ValueError("stellar-wind store is closed")

    # -- header-style queries --------------------------------------------
    def fields(self):
        """Names of the stored fields, in stellar-wind's own spelling."""
        self._require_open()
        return [name for name in NATIVE_FIELDS if name in self._group]

    def coordinates(self, level=0):
        """Cell-centre coordinate vectors ``(x, y, z)`` of a level, in pc."""
        self._require_open()
        group = self._levels[level]
        return tuple(np.asarray(group[axis][:], dtype=np.float64) for axis in "xyz")

    def times_myr(self):
        """Times of every slot on the store's time axis, in Myr.

        Slots of incomplete snapshots are included; `snapshots` lists the
        complete ones.
        """
        self._require_open()
        return np.asarray(self._group["time"][:], dtype=np.float64)

    def read_field(self, param, *, snapshot=None, level=0):
        """Read one level of a field as a ``(z, y, x)`` array in the store's dtype.

        Unlike `get_3Darray`, this keeps float32 values to save memory and can
        read any complete `snapshot` of the store (default: the selected one).
        PION names are converted to CGS as in `get_3Darray`.
        """
        self._require_open()
        snapshot = self.snapshot if snapshot is None else int(snapshot)
        if snapshot not in self.snapshots:
            raise IndexError(f"snapshot {snapshot} of {self.path} is not complete")
        if not 0 <= level < len(self._levels):
            raise IndexError(f"No stellar-wind level {level}")
        name, factor, _ = self._resolve(param)
        group = self._levels[level]
        if name not in group:
            raise KeyError(f"{self.path} has no field {name!r} on level {level}")
        values = np.asarray(group[name][snapshot])
        return values * values.dtype.type(factor) if factor != 1.0 else values

    def _resolve(self, param):
        """Map a field name to (stored name, factor, unit string)."""
        if param in PION_ALIASES:
            return PION_ALIASES[param]
        if param in NATIVE_FIELDS:
            return param, 1.0, None
        raise KeyError(
            f"Unknown field {param!r}. Use one of {list(NATIVE_FIELDS)} "
            f"or a PION name from {list(PION_ALIASES)}")

    def units(self, param):
        """Unit string of the values `get_3Darray(param)` returns."""
        self._require_open()
        name, _, unit = self._resolve(param)
        if unit is not None:
            return unit
        if name not in self._group:
            raise KeyError(f"{self.path} has no field {name!r}")
        return self._group[name].attrs.get("units", "")

    def sim_time(self):
        """Snapshot time as an Astropy quantity in seconds."""
        self._require_open()
        return (float(self._group["time"][self.snapshot]) * u.Myr).to(u.s)

    def ndim(self):
        return 3

    def ngrid(self):
        """Grid sizes of the current level in coordinate order (x, y, z)."""
        self._require_open()
        level = self._levels[self.level]
        return [int(level[axis].shape[0]) for axis in "xyz"]

    def nlevels(self):
        self._require_open()
        return len(self._levels)

    def nlevels_to_read(self):
        return self.nlevels()

    def open(self, level):
        """Select a zero-based level for `ngrid`, `level_min` and `level_max`."""
        self._require_open()
        if not 0 <= level < len(self._levels):
            raise IndexError(f"No stellar-wind level {level}")
        self.level = level

    def _edges_pc(self, level, axis):
        group = self._levels[level]
        centres = np.asarray(group[axis][:], dtype=np.float64)
        width = group.attrs.get("cell_width_pc") if level > 0 else None
        if width is None:
            if centres.size > 1:
                width = float(centres[1] - centres[0])
            else:
                width = float(self.derived["pc_per_cell"])
        return np.concatenate(
            (centres - 0.5 * width, [centres[-1] + 0.5 * width]))

    def _bounds_cm(self, level):
        edges = [self._edges_pc(level, axis) for axis in "xyz"]
        return (
            [float(e[0]) * PC_CM for e in edges],
            [float(e[-1]) * PC_CM for e in edges],
        )

    def level_min(self):
        """Lower bounds (x, y, z) of the current level in cm."""
        self._require_open()
        return self._bounds_cm(self.level)[0]

    def level_max(self):
        """Upper bounds (x, y, z) of the current level in cm."""
        self._require_open()
        return self._bounds_cm(self.level)[1]

    def xmin(self):
        self._require_open()
        return self._bounds_cm(0)[0]

    def xmax(self):
        self._require_open()
        return self._bounds_cm(0)[1]

    def xmin_all(self):
        self._require_open()
        return [
            self._bounds_cm(level)[0] for level in range(len(self._levels))
        ]

    def xmax_all(self):
        self._require_open()
        return [
            self._bounds_cm(level)[1] for level in range(len(self._levels))
        ]

    # -- arrays ----------------------------------------------------------
    def _read_level(self, level, name, factor):
        group = self._levels[level]
        if name not in group:
            where = "the refined box of " if level else ""
            raise KeyError(f"{where}{self.path} has no field {name!r}")
        values = np.array(group[name][self.snapshot], dtype=np.float64)
        if factor != 1.0:
            values *= factor
        return values

    def get_3Darray(self, param):
        """Read a field on every level as ``(z, y, x)`` float64 arrays.

        Returns the same dictionary as `ReadData.get_3Darray`: ``data``
        (coarse to fine), ``min_extents`` and ``max_extents`` in cm in
        (x, y, z) order, and ``sim_time`` in seconds. stellar-wind names
        give values in the store's units; PION names such as ``VelocityX``
        give PION's CGS units.
        """
        self._require_open()
        name, factor, _ = self._resolve(param)
        levels = range(len(self._levels))
        bounds = [self._bounds_cm(level) for level in levels]
        return {
            "data":
            [self._read_level(level, name, factor) for level in levels],
            "min_extents": [low for low, _ in bounds],
            "max_extents": [high for _, high in bounds],
            "sim_time": self.sim_time().value,
        }

    def get_1Darray(self, param):
        raise ValueError("stellar-wind stores are 3D; use get_3Darray")

    def get_2Darray(self, param):
        raise ValueError("stellar-wind stores are 3D; use get_3Darray")

    def read_refined_slice(self, param, *, axis="z", coordinate=0.0):
        """Read the plane at `coordinate` (cm) normal to `axis` on every level.

        Levels that do not contain the plane are skipped; the coarse level
        must contain it. Returns a `StellarWindSlice`.
        """
        self._require_open()
        if axis not in ("x", "y", "z"):
            raise ValueError("Slice axis must be x, y, or z")
        if not isfinite(coordinate):
            raise ValueError("Slice coordinate must be finite")
        name, factor, _ = self._resolve(param)
        target_pc = coordinate / PC_CM
        normal = "xyz".index(axis)
        horizontal, vertical = (c for c in "xyz" if c != axis)
        # Field arrays are (time, z, y, x): axis x is array axis 3, z is 1.
        array_axis = 3 - normal
        planes = []
        for level, group in enumerate(self._levels):
            edges = self._edges_pc(level, axis)
            if not edges[0] <= target_pc <= edges[-1]:
                if level == 0:
                    raise ValueError(
                        f"{axis} = {coordinate:g} cm is outside the grid "
                        f"[{edges[0] * PC_CM:g}, {edges[-1] * PC_CM:g}] cm")
                continue
            if name not in group:
                raise KeyError(
                    f"{self.path} has no field {name!r} on level {level}")
            index = min(
                int(np.searchsorted(edges, target_pc, side="right")) - 1,
                edges.size - 2)
            selector = [self.snapshot, slice(None), slice(None), slice(None)]
            selector[array_axis] = index
            values = np.array(group[name][tuple(selector)], dtype=np.float64)
            if factor != 1.0:
                values *= factor
            planes.append((
                self._edges_pc(level, horizontal) * PC_CM,
                self._edges_pc(level, vertical) * PC_CM,
                values,
            ))
        return StellarWindSlice(axis, float(coordinate), tuple(planes), param,
                                self.units(param))

    def plot_slices(self,
                    param,
                    *,
                    y=0.0,
                    z=0.0,
                    cmap="viridis",
                    log=False,
                    limits=None):
        """Plot XZ and XY planes at y and z (cm) with a common colour scale.

        Like `Plotting3d.plot_slices`, every level is drawn at its native
        resolution. Creates and returns the figure.
        """
        from matplotlib import pyplot as plt
        from .refinement import _plot_planes, _visible_limits

        xz = self.read_refined_slice(param, axis="y", coordinate=y)
        xy = self.read_refined_slice(param, axis="z", coordinate=z)
        xz_planes, xy_planes = xz._planes_pc(), xy._planes_pc()
        if limits is None:
            if log:
                xz_planes = [(h, v, np.where(d > 0, d, np.nan))
                             for h, v, d in xz_planes]
                xy_planes = [(h, v, np.where(d > 0, d, np.nan))
                             for h, v, d in xy_planes]
            bounds = [
                _visible_limits(planes) for planes in (xz_planes, xy_planes)
            ]
            limits = min(low for low, _ in bounds), max(high
                                                        for _, high in bounds)
        label = f"{param} ({xz.units})" if xz.units else param
        time_myr = self.sim_time().to_value(u.Myr)
        fig, (left, right) = plt.subplots(1,
                                          2,
                                          figsize=(10, 5),
                                          layout="constrained")
        try:
            _plot_planes(left, xz_planes, cmap=cmap, log=log, limits=limits)
            image = _plot_planes(right,
                                 xy_planes,
                                 cmap=cmap,
                                 log=log,
                                 limits=limits)
            left.set(xlabel="X (pc)",
                     ylabel="Z (pc)",
                     title=f"XZ at y = {y / PC_CM:.3g} pc")
            right.set(xlabel="X (pc)",
                      ylabel="Y (pc)",
                      title=f"XY at z = {z / PC_CM:.3g} pc")
            fig.suptitle(f"{label} at {time_myr:.5f} Myr")
            fig.colorbar(image,
                         ax=[left, right],
                         orientation="horizontal",
                         label=label)
        except Exception:
            plt.close(fig)
            raise
        return fig
