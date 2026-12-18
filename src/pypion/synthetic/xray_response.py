# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/xray_response.py.
"""Validated temperature-response tables for observation-grade X-ray maps.

The repository does not bundle atomic emissivities or calibration products.
Instead, this module defines and validates the exact table contract consumed by
the synthetic-map pipeline. Tables may be generated with AtomDB/APEC and, for
instrument channels, folded through a declared absorption model and response.
No continuum proxy is silently substituted when a table is requested.
"""

from __future__ import annotations

import json
import math
from pathlib import Path

import numpy as np

from .emission import FOUR_PI, number_densities


SCHEMA = "stellar-wind-xray-response-v1"
TEMPERATURE_KEY = "temperature_k"
CHANNEL_SUFFIX = "_emissivity_erg_cm3_s"


class XrayResponseTable:
    """Log-interpolated CIE emissivity per electron-proton emission measure."""

    def __init__(self, path):
        self.path = Path(path)
        with np.load(self.path, allow_pickle=False) as archive:
            if "metadata_json" not in archive or TEMPERATURE_KEY not in archive:
                raise ValueError("X-ray table needs metadata_json and temperature_k")
            self.metadata = json.loads(str(archive["metadata_json"].item()))
            self.temperature_k = np.asarray(archive[TEMPERATURE_KEY], dtype=np.float64)
            self.channels = {
                key.removesuffix(CHANNEL_SUFFIX): np.asarray(archive[key], dtype=np.float64)
                for key in archive.files
                if key.endswith(CHANNEL_SUFFIX)
            }
        self._validate()

    def _validate(self):
        if self.metadata.get("schema") != SCHEMA:
            raise ValueError(f"unsupported X-ray response schema: {self.metadata.get('schema')}")
        if self.temperature_k.ndim != 1 or self.temperature_k.size < 4:
            raise ValueError("temperature_k must be a one-dimensional grid of >=4 values")
        if not np.all(np.isfinite(self.temperature_k)) or np.any(self.temperature_k <= 0.0):
            raise ValueError("temperature_k must be positive and finite")
        if np.any(np.diff(self.temperature_k) <= 0.0):
            raise ValueError("temperature_k must be strictly increasing")
        if not self.channels:
            raise ValueError("X-ray response table has no emissivity channels")
        for name, values in self.channels.items():
            if values.shape != self.temperature_k.shape:
                raise ValueError(f"X-ray channel {name} has the wrong shape")
            if not np.all(np.isfinite(values)) or np.any(values < 0.0):
                raise ValueError(f"X-ray channel {name} must be finite and non-negative")
        for key in ("generator", "atomic_database", "abundance_model", "energy_band_kev"):
            if key not in self.metadata:
                raise ValueError(f"X-ray response metadata is missing {key}")

    def coefficient(self, temperature_k, channel="unabsorbed"):
        """Return band emissivity coefficient [erg cm^3 s^-1]."""

        if channel not in self.channels:
            raise KeyError(
                f"X-ray channel {channel!r} is absent; available: {sorted(self.channels)}"
            )
        temperature = np.asarray(temperature_k, dtype=np.float64)
        values = self.channels[channel]
        positive = values > 0.0
        if np.count_nonzero(positive) < 2:
            raise ValueError(f"X-ray channel {channel} has fewer than two positive values")
        grid = self.temperature_k[positive]
        coefficients = values[positive]
        interpolated = np.interp(
            np.log10(np.maximum(temperature, 1.0)),
            np.log10(grid),
            np.log10(coefficients),
            left=np.nan,
            right=np.nan,
        )
        result = np.zeros_like(temperature, dtype=np.float64)
        inside = np.isfinite(interpolated)
        result[inside] = 10.0 ** interpolated[inside]
        return result

    def volume_emissivity(
        self,
        density_g_cm3,
        temperature_k,
        channel="unabsorbed",
        hydrogen_mass_fraction=1.0,
        helium_to_hydrogen_number_ratio=0.0,
    ):
        """Return isotropic volume emissivity [erg cm^-3 s^-1 sr^-1]."""

        n_e, n_h = number_densities(
            density_g_cm3,
            hydrogen_mass_fraction,
            helium_to_hydrogen_number_ratio,
        )
        return n_e * n_h * self.coefficient(temperature_k, channel) / FOUR_PI

    def provenance(self, channel):
        if channel not in self.channels:
            raise KeyError(channel)
        return {
            "kind": "tabulated_cie_response",
            "path": str(self.path.resolve()),
            "channel": channel,
            "metadata": self.metadata,
        }


def write_response_table(path, temperature_k, channels, metadata):
    """Write a validated response table from externally generated arrays."""

    metadata = dict(metadata)
    metadata["schema"] = SCHEMA
    arrays = {
        TEMPERATURE_KEY: np.asarray(temperature_k, dtype=np.float64),
        "metadata_json": np.asarray(json.dumps(metadata, sort_keys=True)),
    }
    for name, values in channels.items():
        arrays[f"{name}{CHANNEL_SUFFIX}"] = np.asarray(values, dtype=np.float64)
    np.savez_compressed(path, **arrays)
    return XrayResponseTable(path)


def validate_response_table(path):
    table = XrayResponseTable(path)
    return {
        "schema": SCHEMA,
        "path": str(table.path.resolve()),
        "temperature_bins": int(table.temperature_k.size),
        "temperature_range_k": [
            float(table.temperature_k[0]),
            float(table.temperature_k[-1]),
        ],
        "channels": sorted(table.channels),
        "metadata": table.metadata,
        "valid": True,
    }


def _main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("table", type=Path)
    args = parser.parse_args()
    print(json.dumps(validate_response_table(args.table), indent=2))


if __name__ == "__main__":
    _main()
