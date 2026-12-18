# SPDX-License-Identifier: Apache-2.0
"""Present a series of 3D PION snapshots to `SyntheticMaps`.

`SyntheticMaps` was written for stellar-wind Zarr stores. This adapter gives
PION Silo snapshots the same small interface as `pypion.StellarWindData`:
complete snapshot indices, cell-centre coordinates in pc, times in Myr, field
reads in CGS units, and the provenance the maps need (star position, ambient
state, composition).

Projection needs a uniform grid, so one refinement level is used. Level 0
covers the whole domain; finer levels cover smaller, nested boxes.
"""

from os import PathLike, fsdecode
import warnings

import numpy as np
from astropy import units as u

from ..ReadData import ReadData

PC_CM = (1 * u.pc).to_value(u.cm)
MYR_S = (1 * u.Myr).to_value(u.s)
M_H = 1.6735575e-24  # g
K_B = 1.380649e-16  # erg K-1


def _as_snapshot_list(snapshots):
    """Normalise one snapshot or a `batch_silos` list to a list of file lists."""
    if isinstance(snapshots, (str, bytes, PathLike)):
        return [[fsdecode(snapshots)]]
    snapshots = list(snapshots)
    if not snapshots:
        raise ValueError("No PION snapshots given")
    if all(isinstance(item, (str, bytes, PathLike)) for item in snapshots):
        # The level files of one snapshot, as ReadData accepts them.
        return [[fsdecode(item) for item in snapshots]]
    return [[fsdecode(path) for path in ([item] if isinstance(item, (str, bytes, PathLike))
                                         else item)] for item in snapshots]


class PionSnapshots:
    """A time series of 3D PION snapshots read like a stellar-wind store."""

    def __init__(self,
                 snapshots,
                 snapshot=-1,
                 *,
                 level=0,
                 backend="silo",
                 wind_tracer="Tr000_WIND",
                 star_position_pc=None,
                 ambient_density=None,
                 ambient_temperature=None,
                 mu=None):
        self.files = _as_snapshot_list(snapshots)
        self.snapshots = np.arange(len(self.files))
        snapshot = int(snapshot)
        if not -len(self.files) <= snapshot < len(self.files):
            raise IndexError(f"snapshot {snapshot} is outside the {len(self.files)} snapshots")
        self.snapshot = int(self.snapshots[snapshot])
        self.level = int(level)
        self.backend = backend
        self.wind_tracer = wind_tracer
        self.mu = mu
        self._times = None

        reader = self._open(self.snapshot)
        try:
            if int(reader.ndim()) != 3:
                raise ValueError("Synthetic maps need 3D PION snapshots")
            if not 0 <= self.level < reader.nlevels_to_read():
                raise IndexError(f"No PION level {self.level} in the supplied files")
            reader.open(self.level)
            lower = np.asarray(reader.level_min(), dtype=np.float64)[:3] / PC_CM
            upper = np.asarray(reader.level_max(), dtype=np.float64)[:3] / PC_CM
            ngrid = reader.ngrid()[:3]
            header = self._header(reader)
            available = self._available_fields(reader)
        finally:
            reader.close()
        width = (upper - lower) / np.asarray(ngrid)
        self._coords = tuple(lower[a] + (np.arange(ngrid[a]) + 0.5) * width[a] for a in range(3))
        self._available = available

        if star_position_pc is None:
            star_position_pc = header.get("NG_centre")
            if star_position_pc is None:
                warnings.warn(
                    "No star position given and the header has no NG_centre; using the origin",
                    stacklevel=3)
                star_position_pc = (0.0, 0.0, 0.0)
            else:
                star_position_pc = np.asarray(star_position_pc, dtype=np.float64)[:3] / PC_CM
        star = np.asarray(star_position_pc, dtype=np.float64)
        index = np.clip(np.floor((star - lower) / width).astype(int), 0, np.asarray(ngrid) - 1)

        self.attrs = {"code": "pion", "header": header}
        self.config = {}
        if ambient_temperature is not None:
            self.config["t_ism_k"] = float(ambient_temperature)
        self.derived = {
            "star_index": [int(i) for i in index],
            "star_position_pc": [float(v) for v in star],
        }
        if ambient_density is not None:
            self.derived["rho_ism_gcm3"] = float(ambient_density)

        hydrogen = header.get("EP_Hydrogen_MassFrac")
        helium = header.get("EP_Helium_MassFrac")
        if hydrogen is not None and float(hydrogen) > 0.0:
            helium = float(helium or 0.0)
            self.composition = {
                "source": "pion_header",
                "hydrogen_mass_fraction": float(hydrogen),
                # n_He / n_H = (Y / 4 m_H) / (X / m_H)
                "helium_to_hydrogen_number_ratio": helium / (4.0 * float(hydrogen)),
            }
        else:
            self.composition = None

    def _open(self, snapshot):
        return ReadData(self.files[snapshot], backend=self.backend)

    @staticmethod
    def _header(reader):
        header = {}
        for name in ("NG_centre", "EP_Hydrogen_MassFrac", "EP_Helium_MassFrac", "Gamma"):
            try:
                header[name] = reader._read_var("/header", name)
            except Exception:  # absent from this PION version or run
                continue
        return header

    def _available_fields(self, reader):
        if reader._backend == "rusilo":
            prefix = reader.level_dir().strip("/")
            prefix = f"{prefix}/" if prefix else ""
            return {
                name[len(prefix):]
                for name, kind in reader._rusilo_entries().items()
                if name.startswith(prefix) and "/" not in name[len(prefix):]
            }
        return None  # C Silo: discover fields by trying to read them

    def _has(self, pion_name):
        return self._available is None or pion_name in self._available

    # -- interface used by SyntheticMaps ------------------------------------
    def fields(self):
        names = ["density"]
        if self._has("Temperature") or (self.mu is not None and self._has("Pressure")):
            names.append("temperature")
        if self.wind_tracer and self._has(self.wind_tracer):
            names.append("wind_fraction")
        return names

    def coordinates(self, level=0):
        return self._coords

    def times_myr(self):
        if self._times is None:
            times = []
            for snapshot in range(len(self.files)):
                reader = self._open(snapshot)
                try:
                    times.append(reader.sim_time().to_value(u.s) / MYR_S)
                finally:
                    reader.close()
            self._times = np.asarray(times)
        return self._times

    def _read(self, reader, name):
        return np.asarray(reader.get_3Darray(name)["data"][self.level], dtype=np.float64)

    def read_field(self, param, *, snapshot=None, level=0):
        snapshot = self.snapshot if snapshot is None else int(snapshot)
        reader = self._open(snapshot)
        try:
            if param == "density":
                return self._read(reader, "Density")
            if param == "temperature":
                if self._has("Temperature"):
                    try:
                        return self._read(reader, "Temperature")
                    except Exception:
                        if self.mu is None or not self._has("Pressure"):
                            raise
                if self.mu is None:
                    raise KeyError(
                        "The snapshot has no Temperature field; pass mu to derive it from Pressure")
                density = self._read(reader, "Density")
                pressure = self._read(reader, "Pressure")
                return self.mu * M_H * pressure / (density * K_B)
            if param == "wind_fraction":
                try:
                    return self._read(reader, self.wind_tracer)
                except Exception as error:
                    raise KeyError(f"The snapshot has no {self.wind_tracer} tracer") from error
            raise KeyError(f"Unknown field {param!r}")
        finally:
            reader.close()
