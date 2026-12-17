"""Reading PION snapshots in both Silo layouts.

The files in tests/data/{1d,2d,3d} are the step-0 snapshots of nested-grid
runs started from the same initial conditions:

- old/:  old layout, one file per level (snap_levelLL_0000.*.silo), written
         by 4 MPI processes (PION before 3.0.0-dev.2);
- new1/: all levels in one file (PION silo_format 2), 1 process;
- new4/: all levels in one snapshot of 2 files (_0000, _0001), 4 processes.

Every level must give the same arrays and extents from all three.  The
old and new4 files were written by the same number of processes and must
agree exactly; new1 may differ from them by round-off (PION's 1D wind
setup is not bit-identical for 1 and 4 processes).

Needs the Silo Python module.  Run with: pytest tests
"""

import glob
import os
from pathlib import Path
import subprocess
import sys

import numpy as np
import pytest

from pypion.ReadData import ReadData

DATA = os.path.join(os.path.dirname(__file__), "data")
GET = {1: "get_1Darray", 2: "get_2Darray", 3: "get_3Darray"}
NLEV = {1: 3, 2: 2, 3: 3}
VARS = ("Density", "Pressure", "VelocityX", "NG_Mask")


def old_files(ndim):
    return sorted(
        glob.glob(
            os.path.join(DATA, f"{ndim}d", "old", "snap_level0*_0000.*.silo")))


def new_file(ndim, run):
    return os.path.join(DATA, f"{ndim}d", run, "snap_0000.00000000.silo")


def read(files, ndim, var):
    r = ReadData(files)
    out = getattr(r, GET[ndim])(var)
    fmt, nlev = r.format, r.nlevels()
    r.close()
    return out, fmt, nlev


@pytest.mark.parametrize("ndim", [1, 2, 3])
def test_layout_detected(ndim):
    _, fmt, nlev = read(old_files(ndim), ndim, "Density")
    assert fmt == 1 and nlev == NLEV[ndim]
    for run in ("new1", "new4"):
        _, fmt, nlev = read(new_file(ndim, run), ndim, "Density")
        assert fmt == 2 and nlev == NLEV[ndim]


@pytest.mark.parametrize("ndim", [1, 2, 3])
@pytest.mark.parametrize("var", VARS)
def test_same_data_all_layouts(ndim, var):
    ref, _, _ = read(old_files(ndim), ndim, var)
    assert len(ref["data"]) == NLEV[ndim]
    for run, exact in (("new4", True), ("new1", False)):
        new, _, _ = read(new_file(ndim, run), ndim, var)
        assert len(new["data"]) == len(ref["data"])
        for a, b in zip(ref["data"], new["data"]):
            assert a.shape == b.shape
            if exact:
                assert np.array_equal(a, b)
            else:
                assert np.allclose(a, b, rtol=1.0e-14, atol=0.0)
        assert np.array_equal(np.array(ref["min_extents"]),
                              np.array(new["min_extents"]))
        assert np.array_equal(np.array(ref["max_extents"]),
                              np.array(new["max_extents"]))
        assert ref["sim_time"] == new["sim_time"]


@pytest.mark.parametrize("backend", ["silo", "rusilo"])
@pytest.mark.parametrize("ndim", [1, 2, 3])
def test_sim_time_is_float_seconds(ndim, backend):
    r = ReadData(new_file(ndim, "new1"), backend=backend)
    try:
        t = getattr(r, GET[ndim])("Density")["sim_time"]
        assert isinstance(t, float)
        assert t == r.sim_time().to_value("s")
    finally:
        r.close()


def test_single_name_and_list_equivalent():
    # a file name and a one-element list give the same result
    a, _, _ = read(new_file(2, "new4"), 2, "Density")
    b, _, _ = read([new_file(2, "new4")], 2, "Density")
    for x, y in zip(a["data"], b["data"]):
        assert np.array_equal(x, y)


def test_level_extents_all_levels():
    r = ReadData(new_file(3, "new4"))
    xmin, xmax = r.xmin_all(), r.xmax_all()
    r.close()
    ro = ReadData(old_files(3))
    assert np.array_equal(np.array(xmin), np.array(ro.xmin_all()))
    assert np.array_equal(np.array(xmax), np.array(ro.xmax_all()))
    ro.close()


def test_relative_name_multifile(monkeypatch):
    # a snapshot split into 2 files, opened by a name without a directory:
    # the domains in the _0001 file must be found next to the _0000 file
    ref, _, _ = read(new_file(2, "new4"), 2, "Density")
    monkeypatch.chdir(os.path.join(DATA, "2d", "new4"))
    rel, _, _ = read("snap_0000.00000000.silo", 2, "Density")
    for a, b in zip(ref["data"], rel["data"]):
        assert np.array_equal(a, b)


@pytest.mark.parametrize("ndim", [1, 2, 3])
@pytest.mark.parametrize("layout", ["old", "new1", "new4"])
def test_rusilo_matches_c_silo(ndim, layout):
    files = old_files(ndim) if layout == "old" else new_file(ndim, layout)
    expected = ReadData(files)
    actual = ReadData(files, backend="rusilo")
    try:
        assert actual.format == expected.format
        assert actual.nlevels_to_read() == expected.nlevels_to_read()
        get_arrays = GET[ndim]
        for var in VARS:
            ref = getattr(expected, get_arrays)(var)
            result = getattr(actual, get_arrays)(var)
            assert result.keys() == ref.keys()
            assert len(result["data"]) == len(ref["data"])
            for values, ref_values in zip(result["data"], ref["data"]):
                np.testing.assert_array_equal(values, ref_values, err_msg=var)
                assert values.dtype == ref_values.dtype
                assert values.flags.writeable
            for key in ("min_extents", "max_extents"):
                np.testing.assert_array_equal(result[key], ref[key])
            assert type(result["sim_time"]) is type(ref["sim_time"])
            assert result["sim_time"] == ref["sim_time"]

        for level in range(actual.nlevels_to_read()):
            expected.open(level)
            actual.open(level)
            for method in ("cycle", "ndim", "ngrid", "nproc", "xmin", "xmax"):
                assert getattr(actual, method)() == getattr(expected, method)()
        assert actual.xmin_all() == expected.xmin_all()
        assert actual.xmax_all() == expected.xmax_all()
    finally:
        actual.close()
        expected.close()


def test_rusilo_preserves_partial_format1_read():
    files = old_files(2)[:1]
    expected = ReadData(files)
    actual = ReadData(files, backend="rusilo")
    try:
        assert actual.nlevels() == expected.nlevels() == 2
        assert actual.nlevels_to_read() == expected.nlevels_to_read() == 1
        ref = expected.get_2Darray("Density")
        result = actual.get_2Darray("Density")
        np.testing.assert_array_equal(result["data"][0], ref["data"][0])
        assert result["data"][1] == ref["data"][1] == [None]
        assert result["min_extents"] == ref["min_extents"]
        assert result["max_extents"] == ref["max_extents"]
    finally:
        actual.close()
        expected.close()


def test_rusilo_reads_relative_split_snapshot_without_external_readers():
    primary = Path(new_file(2, "new4"))
    script = """
import os
from pathlib import Path
import sys

sys.modules["Silo"] = None
sys.modules["rusilo"] = None
from pypion.ReadData import ReadData
from pypion.rusilo import SiloFile

primary = Path(sys.argv[1])
os.chdir(primary.parent)
reader = ReadData(primary.name, backend="rusilo")
try:
    assert reader.format == 2
    assert isinstance(reader.db, SiloFile)
    grids = reader.get_2Darray("Density")["data"]
    assert len(grids) == 2
    assert all(grid.shape == (48, 32) for grid in grids)
finally:
    reader.close()
"""
    subprocess.run([sys.executable, "-c", script, str(primary)], check=True)
