# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/test_analysis.py.
"""Regression tests for projection geometry and material-aware emissivity."""

import unittest
from tempfile import TemporaryDirectory

import numpy as np
import pytest

zarr = pytest.importorskip("zarr", minversion="3")
pytest.importorskip("scipy")

from pypion.synthetic.emission import (
    M_H,
    emissivity_halpha,
    emissivity_ir_24um,
    emissivity_radio_ff,
    freefree_number_densities,
    number_densities,
)
from pypion.synthetic.raytrace import rotate_project
from pypion.synthetic.maps import SyntheticMaps


class ProjectionTests(unittest.TestCase):
    def test_rotation_preserves_total_optically_thin_emission(self):
        volume = np.zeros((5, 7, 9), dtype=float)
        volume[1:4, 2:6, 3:8] = 2.0
        image = rotate_project(
            volume,
            cell_size_cm=3.0,
            inclination_deg=37.0,
            pa_deg=23.0,
            origin_index=(2, 3, 4),
        )
        self.assertAlmostEqual(image.sum(), volume.sum() * 3.0, places=10)


class EmissivityTests(unittest.TestCase):
    def test_fully_ionized_h_he_number_densities(self):
        x_h = 1.0 / 1.4
        y_he = 0.1
        n_e, n_p = number_densities(M_H, x_h, y_he)
        n_e_ff, n_z2 = freefree_number_densities(M_H, x_h, y_he)
        self.assertAlmostEqual(float(n_p), x_h)
        self.assertAlmostEqual(float(n_e), x_h * 1.2)
        self.assertAlmostEqual(float(n_e_ff), float(n_e))
        self.assertAlmostEqual(float(n_z2), 1.0)

    def test_h_he_emissivity_scaling_at_fixed_mass_density(self):
        rho = np.asarray([M_H])
        temperature = np.asarray([1.0e4])
        x_h = 1.0 / 1.4
        y_he = 0.1
        pure_halpha = emissivity_halpha(rho, temperature)[0]
        mixed_halpha = emissivity_halpha(
            rho,
            temperature,
            hydrogen_mass_fraction=x_h,
            helium_to_hydrogen_number_ratio=y_he,
        )[0]
        pure_radio = emissivity_radio_ff(rho, temperature)[0]
        mixed_radio = emissivity_radio_ff(
            rho,
            temperature,
            hydrogen_mass_fraction=x_h,
            helium_to_hydrogen_number_ratio=y_he,
        )[0]
        self.assertAlmostEqual(mixed_halpha / pure_halpha, x_h * x_h * 1.2)
        self.assertAlmostEqual(
            mixed_radio / pure_radio, x_h * x_h * 1.2 * 1.4
        )

    def test_pure_wind_contains_no_dust(self):
        shape = (2, 2, 2)
        coords = np.zeros(shape)
        eps = emissivity_ir_24um(
            np.full(shape, 1e-23),
            np.full(shape, 1e4),
            coords,
            coords,
            coords,
            np.ones(shape),
        )
        np.testing.assert_array_equal(eps, 0.0)


class StoreTests(unittest.TestCase):
    @staticmethod
    def _uniform_store(directory, density_value=1e-23, temperature_value=8200.0):
        group = zarr.open_group(directory, mode="w")
        group.attrs["config"] = {"n_snap_target": 1, "t_ism_k": temperature_value}
        group.attrs["derived"] = {
            "star_index": [0, 0, 0],
            "star_position_pc": [-0.5, -0.5, -0.5],
            "rho_ism_gcm3": density_value,
        }
        coords = np.array([-0.5, 0.5])
        for name in ("x", "y", "z"):
            group.create_array(name, data=coords)
        group.create_array("time", data=np.array([0.1]))
        shape = (1, 2, 2, 2)
        group.create_array("density", data=np.full(shape, density_value))
        group.create_array("temperature", data=np.full(shape, temperature_value))
        group.create_array("wind_fraction", data=np.zeros(shape))
        return group

    def test_last_snapshot_skips_unwritten_fill_slots(self):
        with TemporaryDirectory() as directory:
            group = zarr.open_group(directory, mode="w")
            group.attrs["config"] = {"n_snap_target": 2}
            group.attrs["derived"] = {
                "star_index": [0, 0, 0],
                "star_position_pc": [-0.5, -0.5, -0.5],
            }
            coords = np.array([-0.5, 0.5])
            for name in ("x", "y", "z"):
                group.create_array(name, data=coords)
            group.create_array("time", data=np.array([0.1, 0.0]))
            shape = (2, 2, 2, 2)
            group.create_array("density", data=np.full(shape, 1e-23))
            group.create_array("temperature", data=np.full(shape, 1e4))
            group.create_array("wind_fraction", data=np.zeros(shape))

            maps = SyntheticMaps(directory, snap_idx=-1).compute_all(projection_axis=0)
            self.assertEqual(maps["time_myr"], 0.1)
            self.assertEqual(maps["emission_measure"].shape, (2, 2))

    def test_photoionized_store_uses_h_he_provenance(self):
        with TemporaryDirectory() as directory:
            group = self._uniform_store(directory)
            group.attrs["config"] = {
                "n_snap_target": 1,
                "t_ism_k": 8200.0,
                "photoionized_thermal": {
                    "enabled": True,
                    "hydrogen_mass_fraction": 0.714,
                    "helium_to_hydrogen_number_ratio": 0.1,
                },
            }
            products = SyntheticMaps(directory, snap_idx=0)
            self.assertEqual(products.composition_source, "photoionized_thermal")
            self.assertEqual(products.hydrogen_mass_fraction, 0.714)
            self.assertEqual(products.helium_to_hydrogen_number_ratio, 0.1)
            maps = products.compute_all(projection_axis=0)
            prepared = products.prepare_observational_maps(maps, crop=False)
            background = prepared["ambient_background"]
            self.assertEqual(background["composition_source"], "photoionized_thermal")
            self.assertEqual(background["hydrogen_mass_fraction"], 0.714)

    def test_time_average_matches_mean_of_axis_projected_maps(self):
        with TemporaryDirectory() as directory:
            group = zarr.open_group(directory, mode="w")
            group.attrs["config"] = {"n_snap_target": 2}
            group.attrs["derived"] = {
                "star_index": [0, 0, 0],
                "star_position_pc": [-0.5, -0.5, -0.5],
            }
            coords = np.array([-0.5, 0.5])
            for name in ("x", "y", "z"):
                group.create_array(name, data=coords)
            group.create_array("time", data=np.array([0.1, 0.2]))
            density = np.stack(
                (np.full((2, 2, 2), 1e-23), np.full((2, 2, 2), 2e-23))
            )
            temperature = np.stack(
                (np.full((2, 2, 2), 1e4), np.full((2, 2, 2), 2e4))
            )
            group.create_array("density", data=density)
            group.create_array("temperature", data=temperature)
            group.create_array("wind_fraction", data=np.zeros_like(density))

            products = SyntheticMaps(directory, snap_idx=0)
            first = products.compute_all(projection_axis=0)
            products._load_snapshot_fields(1, announce=False)
            second = products.compute_all(projection_axis=0)
            averaged = products.compute_time_average([0, 1], projection_axis=0)

            for key in (
                "xray_erg_cm2_s_arcsec2",
                "halpha_rayleigh",
                "radio_jy_sr",
                "ir_mjy_sr",
                "emission_measure",
            ):
                np.testing.assert_allclose(averaged[key], 0.5 * (first[key] + second[key]))
            self.assertEqual(averaged["sample_count"], 2)
            np.testing.assert_array_equal(averaged["snapshot_indices"], [0, 1])

    def test_uniform_ambient_subtraction_and_footprint_crop(self):
        with TemporaryDirectory() as directory:
            self._uniform_store(directory)
            products = SyntheticMaps(directory, snap_idx=0)
            maps = products.compute_all(projection_axis=0)
            depth = products.projected_domain_depth(projection_axis=0)
            prepared = products.prepare_observational_maps(
                maps, projected_depth=depth
            )

            self.assertTrue(prepared["valid_footprint"].all())
            for residual_key, background_key in (
                (
                    "halpha_rayleigh_background_subtracted",
                    "halpha_ambient_rayleigh",
                ),
                ("radio_jy_sr_background_subtracted", "radio_ambient_jy_sr"),
            ):
                relative = np.max(
                    np.abs(prepared[residual_key]) / prepared[background_key]
                )
                self.assertLess(relative, 1e-7)
            self.assertEqual(prepared["projection_crop"]["full_shape"], [2, 2])


if __name__ == "__main__":
    unittest.main()
