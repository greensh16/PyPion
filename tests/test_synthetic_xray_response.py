# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/test_xray_response.py.
"""Tests for validated X-ray response tables."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
import pytest

pytest.importorskip("scipy")

from pypion.synthetic.xray_response import XrayResponseTable, write_response_table


class XrayResponseTests(unittest.TestCase):
    def test_log_interpolation_and_temperature_bounds(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "response.npz"
            temperatures = np.logspace(5.0, 8.0, 7)
            coefficients = 2.0e-23 * (temperatures / 1.0e6) ** 0.5
            metadata = {
                "generator": "unit-test",
                "atomic_database": "synthetic",
                "abundance_model": "synthetic",
                "energy_band_kev": [0.3, 2.0],
            }
            write_response_table(
                path, temperatures, {"unabsorbed": coefficients}, metadata
            )
            table = XrayResponseTable(path)
            sampled = table.coefficient(
                np.asarray([1.0e4, 1.0e6, 1.0e7, 1.0e9]), "unabsorbed"
            )
            self.assertEqual(sampled[0], 0.0)
            self.assertEqual(sampled[-1], 0.0)
            self.assertAlmostEqual(sampled[1], 2.0e-23)
            self.assertGreater(sampled[2], sampled[1])

    def test_missing_provenance_is_rejected(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "response.npz"
            np.savez_compressed(
                path,
                temperature_k=np.logspace(5.0, 8.0, 7),
                unabsorbed_emissivity_erg_cm3_s=np.ones(7),
                metadata_json=np.asarray('{"schema":"stellar-wind-xray-response-v1"}'),
            )
            with self.assertRaises(ValueError):
                XrayResponseTable(path)


if __name__ == "__main__":
    unittest.main()
