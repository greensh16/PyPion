# SPDX-License-Identifier: Apache-2.0
"""Synthetic maps from the 3D PION fixtures, read with the bundled Rusilo backend."""

import glob
import os

import numpy as np
import pytest

pytest.importorskip("scipy")
pytest.importorskip("pypion.rusilo")

from pypion.ReadData import ReadData  # noqa: E402
from pypion.synthetic import SyntheticMaps  # noqa: E402
from pypion.synthetic.pion_source import K_B, M_H, PC_CM  # noqa: E402

DATA = os.path.join(os.path.dirname(__file__), "data", "3d")
NEW1 = os.path.join(DATA, "new1", "snap_0000.00000000.silo")
NEW4 = os.path.join(DATA, "new4", "snap_0000.00000000.silo")
OLD = sorted(glob.glob(os.path.join(DATA, "old", "snap_level0*_0000.*.silo")))
BANDS = ("xray_erg_cm2_s_arcsec2", "halpha_rayleigh", "radio_jy_sr", "emission_measure")


def pion_maps(files, **kwargs):
    kwargs.setdefault("backend", "rusilo")
    kwargs.setdefault("mu", 0.6)
    return SyntheticMaps.from_pion(files, **kwargs)


@pytest.mark.parametrize("level", [0, 2])
def test_grid_and_fields_match_readdata(level):
    maps = pion_maps(NEW1, level=level)
    reader = ReadData(NEW1, backend="rusilo")
    try:
        result = reader.get_3Darray("Density")
        pressure = reader.get_3Darray("Pressure")["data"][level]
        reader.open(level)
        lower, upper = reader.level_min(), reader.level_max()
    finally:
        reader.close()
    np.testing.assert_array_equal(maps.density, result["data"][level])
    np.testing.assert_allclose(maps.temperature,
                               0.6 * M_H * pressure / (result["data"][level] * K_B))
    for axis, centres in enumerate((maps.x_pc, maps.y_pc, maps.z_pc)):
        width = centres[1] - centres[0]
        assert (centres[0] - width / 2) * PC_CM == pytest.approx(lower[axis])
        assert (centres[-1] + width / 2) * PC_CM == pytest.approx(upper[axis])
    assert maps.composition_source == "pion_header"
    assert maps.reader.derived["star_position_pc"] == [0.0, 0.0, 0.0]


def test_layouts_give_the_same_maps():
    reference = pion_maps(NEW1).compute_all(projection_axis=0)
    for files in (NEW4, OLD):
        maps = pion_maps(files).compute_all(projection_axis=0)
        for band in BANDS:
            np.testing.assert_allclose(maps[band], reference[band], rtol=1e-5)


def test_rotated_maps_without_tracer_have_nan_dust():
    maps = pion_maps(NEW1)
    result = maps.compute_all(inclination_deg=30.0, pa_deg=10.0)
    assert np.isnan(result["ir_mjy_sr"]).all()
    assert np.isfinite(result["xray_erg_cm2_s_arcsec2"]).all()
    assert result["xray_erg_cm2_s_arcsec2"].max() > 0.0


def test_temperature_needs_a_field_or_mu():
    with pytest.raises(KeyError, match="pass mu"):
        pion_maps(NEW1, mu=None)


def test_background_subtraction_needs_ambient_state():
    maps = pion_maps(NEW1)
    result = maps.compute_all(projection_axis=0)
    with pytest.raises(ValueError, match="ambient"):
        maps.prepare_observational_maps(result)
    maps = pion_maps(NEW1, ambient_density=1e-24, ambient_temperature=1e4)
    prepared = maps.prepare_observational_maps(maps.compute_all(projection_axis=0), crop=False)
    assert prepared["ambient_background"]["density_g_cm3"] == 1e-24


def test_time_series_and_star_position():
    maps = pion_maps([[NEW1], [NEW4]], snap_idx=0, star_position_pc=(2.0, -2.0, 0.0))
    assert list(maps.completed_snapshots) == [0, 1]
    assert maps.star_index_zyx == (8, 6, 9)
    single = maps.compute_all(projection_axis=0)
    averaged = maps.compute_time_average([0, 1], projection_axis=0)
    assert averaged["sample_count"] == 2
    assert np.isnan(averaged["ir_mjy_sr"]).all()
    for band in BANDS:
        np.testing.assert_allclose(averaged[band], single[band], rtol=1e-5)
