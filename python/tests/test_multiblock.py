from pathlib import Path
import shutil

import pytest

FIXTURES = Path(__file__).resolve().parents[2] / "tests" / "fixtures"

def test_multiblock_grid_returns_a_numpy_view():
    np = pytest.importorskip("numpy")
    rusilo = pytest.importorskip("rusilo")
    fixture = Path(__file__).resolve().parents[2] / "tests/fixtures/multiblock.silo"
    file = rusilo.SiloFile(str(fixture))

    grid = file.get_multiblock_grid("Temperature")
    assert isinstance(grid, rusilo.RectilinearGrid)
    assert grid.shape == (1, 2, 4)
    assert grid.centering == "zone"
    assert grid.mesh_name == "Mesh"
    assert grid.units == "K"
    assert grid.coordinates() == ([0, 1, 3, 4, 6], [10, 20, 40], [])

    values = grid.data()
    assert values.shape == grid.shape and values.dtype == np.float64
    assert not values.flags.writeable
    assert np.shares_memory(values, grid.data())
    np.testing.assert_array_equal(values[0], [[11, 12, 13, 14], [21, 22, 23, 24]])

    del grid, file
    assert values[0, 1, 3] == 24


def test_single_block_reports_stored_shape_and_active_bounds():
    rusilo = pytest.importorskip("rusilo")
    fixture = Path(__file__).resolve().parents[2] / "tests/fixtures/multiblock.silo"
    variable = rusilo.SiloFile(fixture).get_variable("left/zone")
    assert variable.grid_shape == (1, 2, 4)
    assert variable.active_bounds == ((0, 1), (0, 2), (1, 3))
    assert variable.data() == [-99, 11, 12, -99, -99, 21, 22, -99]


def test_selective_reads_match_full_grid():
    np = pytest.importorskip("numpy")
    rusilo = pytest.importorskip("rusilo")
    silo = rusilo.SiloFile(FIXTURES / "multiblock.silo")
    grid = silo.get_multiblock_grid("Temperature")
    values = grid.asarray()

    region = silo.read_region("Temperature", x=(1, 3), y=(1, 2))
    np.testing.assert_array_equal(region.asarray(), values[:, 1:2, 1:3])
    assert region.coordinates() == ([1, 3, 4], [20, 40], [])
    assert region.data_type == grid.data_type
    assert not region.asarray().flags.writeable

    for coordinate, index in [(0, 0), (3, 2), (6, 3)]:
        by_coordinate = silo.read_slice("Temperature", "x", coordinate=coordinate)
        by_index = silo.read_slice("Temperature", "x", index=index)
        np.testing.assert_array_equal(by_coordinate.asarray(), values[:, :, index:index + 1])
        assert by_coordinate.coordinates() == by_index.coordinates()
    np.testing.assert_array_equal(
        silo.read_slice("Temperature", "y").asarray(), values[:, 1:2, :]
    )
    np.testing.assert_array_equal(
        silo.read_slice("left/zone").asarray(), values[:, :, :2]
    )
    assert silo.read_slice("Nodes", "x", coordinate=2.25).coordinates()[0] == [3]

    with pytest.raises(rusilo.SliceOutsideGridError):
        silo.read_slice("Temperature", "x", coordinate=10)
    with pytest.raises(ValueError, match="finite"):
        silo.read_slice("Temperature", "x", coordinate=float("nan"))
    with pytest.raises(ValueError, match="one of"):
        silo.read_slice("Temperature", index=0, coordinate=0)
    with pytest.raises(ValueError, match="Region"):
        silo.read_region("Temperature", x=(2, 1))


def test_external_block_files_and_native_numpy_types(tmp_path):
    np = pytest.importorskip("numpy")
    rusilo = pytest.importorskip("rusilo")
    for name in ("external-master.silo", "external-blocks.silo"):
        shutil.copy(FIXTURES / name, tmp_path / name)
    silo = rusilo.SiloFile(tmp_path / "external-master.silo")
    grid = silo.get_multiblock_grid("Temperature")
    assert grid.coordinates() == ([0, 1, 3, 4, 6], [10, 20, 40], [])
    assert grid.asarray().dtype == np.float32
    assert grid.data().dtype == np.float64
    np.testing.assert_array_equal(grid.asarray()[0], [[11, 12, 13, 14], [21, 22, 23, 24]])
    np.testing.assert_array_equal(
        silo.read_slice("Temperature", "x", coordinate=4).asarray(), [[[14], [24]]]
    )

    companion = rusilo.SiloFile(tmp_path / "external-blocks.silo")
    tags = companion.get_variable("left/tags")
    assert tags.data_type == "int16"
    values = tags.asarray()
    assert values.dtype == np.int16 and not values.flags.writeable
    assert values.shape == (1, 2, 2)
    np.testing.assert_array_equal(values, [[[-7, 3], [1024, 0]]])
    np.testing.assert_array_equal(companion.read_region("left/tags").asarray(), values)
    assert companion.get_variable("right/zone").active_bounds == ((0, 1), (0, 2), (0, 2))
    velocity = companion.get_variable("left/velocity").asarray()
    assert velocity.dtype == np.float32 and velocity.shape == (2, 1, 2, 2)
    np.testing.assert_array_equal(velocity[0, 0], [[11, 12], [21, 22]])
    np.testing.assert_array_equal(velocity[1], -velocity[0])
    del tags, companion
    assert values[0, 0, 1] == 3

    (tmp_path / "external-blocks.silo").unlink()
    with pytest.raises(FileNotFoundError, match="external-blocks"):
        silo.get_multiblock_grid("Temperature")
