import os
from pathlib import Path

import pytest


def test_native_hdf5_reader():
    np = pytest.importorskip("numpy")
    rusilo = pytest.importorskip("rusilo")
    if not hasattr(rusilo, "NativeSiloFile"):
        if os.environ.get("RUSILO_REQUIRE_NATIVE") == "1":
            pytest.fail("The installed wheel is missing the native HDF5 reader")
        pytest.skip("The installed wheel was built without ffi")

    fixture = Path(__file__).resolve().parents[2] / "tests/fixtures/native-hdf5.silo"
    silo = rusilo.NativeSiloFile(fixture)
    assert silo.file_path == str(fixture)
    assert "grid" in silo.list_meshes()
    assert "temperature" in silo.list_variables()
    assert silo.get_mesh("grid").coordinates() == [[10, 20, 40, 80], [100, 110, 120]]
    variable = silo.get_variable("temperature")
    assert variable.mesh_name == "grid"
    assert variable.units == "K" and variable.centering == "zone"
    assert variable.active_bounds == ((0, 1), (0, 2), (0, 3))
    values = variable.asarray()
    assert values.dtype == np.float32 and not values.flags.writeable
    np.testing.assert_array_equal(values, [[[1, 2, 3], [4, 5, 6]]])
