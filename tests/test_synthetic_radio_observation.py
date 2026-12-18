# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/test_radio_observation.py.
"""Tests for radio beam and unit conversions."""

import unittest

import numpy as np
import pytest

pytest.importorskip("scipy")

from pypion.synthetic.radio_observation import (
    _beam_kernel,
    convolve_valid_map,
    gaussian_beam_solid_angle_sr,
)


class RadioObservationTests(unittest.TestCase):
    def test_beam_kernel_is_normalized(self):
        kernel = _beam_kernel(4.0, 2.0, 31.0)
        self.assertAlmostEqual(float(np.sum(kernel)), 1.0, places=12)
        self.assertTrue(np.all(kernel >= 0.0))

    def test_uniform_surface_brightness_survives_convolution(self):
        values = np.full((51, 51), 7.0)
        valid = np.ones_like(values, dtype=bool)
        convolved, supported = convolve_valid_map(
            values, valid, _beam_kernel(5.0, 3.0, 15.0)
        )
        np.testing.assert_allclose(convolved[supported], 7.0, rtol=1.0e-12)

    def test_beam_solid_angle(self):
        value = gaussian_beam_solid_angle_sr(10.0, 5.0)
        expected = np.pi / (4.0 * np.log(2.0)) * 50.0 / (206264.80624709636**2)
        self.assertAlmostEqual(value, expected, places=18)


if __name__ == "__main__":
    unittest.main()
