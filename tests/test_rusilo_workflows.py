from pathlib import Path
import sys

from astropy import units as u
import numpy as np
import pytest

from pypion.ReadData import ReadData
from pypion.util import batch_silos


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "rust/rusilo/tests/fixtures"
DATA = ROOT / "tests/data"


@pytest.fixture(autouse=True)
def block_external_readers(monkeypatch):
    monkeypatch.setitem(sys.modules, "Silo", None)
    monkeypatch.setitem(sys.modules, "rusilo", None)


def test_embedded_2d_levels_match_one_file_per_level():
    old = ReadData(
        [FIXTURES / f"pion-2d-level{level:02d}.silo" for level in range(2)],
        backend="rusilo",
    )
    embedded = ReadData(FIXTURES / "pion-format2-2d.silo", backend="rusilo")
    try:
        expected = old.get_2Darray("Density")
        actual = embedded.get_2Darray("Density")
        assert embedded.format == 2
        assert embedded.nlevels_to_read() == 2
        for name in ("min_extents", "max_extents", "sim_time"):
            assert actual[name] == expected[name]
        for actual_level, expected_level in zip(actual["data"], expected["data"]):
            np.testing.assert_array_equal(actual_level, expected_level)
    finally:
        old.close()
        embedded.close()


def test_refined_slice_uses_physical_coordinates_and_skips_outside_fine_level():
    reader = ReadData(FIXTURES / "pion-format2-3d.silo", backend="rusilo")
    try:
        plane = reader.read_refined_slice("Temperature", axis="y", coordinate=0.0)
        assert len(plane.tiles) == 2
        np.testing.assert_array_equal(
            plane.tiles[1].asarray(), reader.db.read_slice(
                "level_01/Temperature", "y", coordinate=0.0
            ).asarray()
        )
        outside_fine = reader.read_refined_slice(
            "Temperature", axis="y", coordinate=(2.5 * u.pc).to_value(u.cm)
        )
        assert len(outside_fine.tiles) == 1
        with pytest.raises(ValueError, match="Slice axis"):
            reader.read_refined_slice("Temperature", axis="invalid")
    finally:
        reader.close()


def test_split_format2_refined_slice_matches_format1():
    old_files = batch_silos(DATA / "3d/old", "snap", backend="rusilo")
    split_files = batch_silos(DATA / "3d/new4", "snap", backend="rusilo")
    assert len(old_files) == len(split_files) == 1
    assert len(old_files[0]) == 3 and len(split_files[0]) == 1
    assert "_0000." in split_files[0][0]

    old = ReadData(old_files[0], backend="rusilo")
    split = ReadData(split_files[0], backend="rusilo")
    try:
        expected = old.read_refined_slice("Density", axis="z", coordinate=0)
        actual = split.read_refined_slice("Density", axis="z", coordinate=0)
        assert len(actual.tiles) == len(expected.tiles) == 3
        for new_level, old_level in zip(actual.tiles, expected.tiles):
            np.testing.assert_array_equal(new_level.asarray(), old_level.asarray())
            assert new_level.coordinates() == old_level.coordinates()
    finally:
        old.close()
        split.close()


def test_paired_refined_slices_share_a_color_scale():
    from matplotlib import pyplot as plt
    from pypion.Plotting_Classes import Plotting3d

    reader = Plotting3d(FIXTURES / "pion-format2-3d.silo", backend="rusilo")
    try:
        figure = reader.plot_slices("Density", y=0, z=0)
    finally:
        reader.close()
    try:
        left, right, colorbar = figure.axes
        assert left.get_ylabel() == "Z (pc)"
        assert right.get_ylabel() == "Y (pc)"
        assert len(left.collections) == len(right.collections) == 2
        assert left.collections[0].get_clim() == right.collections[0].get_clim() == (1, 112)
        assert colorbar.get_xlabel().startswith("Density")
        np.testing.assert_array_equal(left.collections[0].get_array().ravel(), [1, 2, 7, 8])
        np.testing.assert_array_equal(right.collections[1].get_array().ravel(),
                                      [107, 108, 109, 110, 111, 112])
    finally:
        plt.close(figure)
