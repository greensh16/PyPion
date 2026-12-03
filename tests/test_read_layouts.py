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

import numpy as np
import pytest

from pion_reader.ReadData import ReadData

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
