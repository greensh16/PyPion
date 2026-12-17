"""Rusilo reads PDB char and long symbols (strings, block lists, Ncell).

The SiloFile tests use the Rusilo fixtures; the OpenData tests compare the
rusilo backend with C Silo for every variable of a PION snapshot's header.
"""

import glob
import os
from pathlib import Path

import pytest

from pypion.SiloHeader_data import OpenData

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "rust" / "rusilo" / "tests" / "fixtures"
DATA = ROOT / "tests" / "data"


def silo_file(path):
    from pypion.rusilo import SiloFile
    return SiloFile(str(path))


def test_read_string():
    silo = silo_file(FIXTURES / "multiblock.silo")
    assert silo.read_string("_fileinfo") == "Multiblock regression fixture"
    assert silo.read_string("/_fileinfo") == "Multiblock regression fixture"
    # a multivar's block names, separated by ';'
    assert silo.read_string(
        "Temperature_varnames") == ";/right/zone;/left/zone;"


def test_read_string_external_blocks():
    silo = silo_file(FIXTURES / "external-master.silo")
    assert silo.read_string("Temperature_varnames") == (
        ";./external-blocks.silo:/left/zone;external-blocks.silo:/right/zone;")


def test_read_string_errors():
    silo = silo_file(FIXTURES / "multiblock.silo")
    with pytest.raises(KeyError):
        silo.read_string("no_such_symbol")
    with pytest.raises(RuntimeError, match="char symbol"):
        silo.read_string("Temperature")  # a Silo object, not a char array


def test_read_long():
    silo = silo_file(DATA / "2d" / "new4" / "snap_0000.00000000.silo")
    assert silo.list_entries()["header/Ncell"] == "long"
    assert list(silo.read_numeric("/header/Ncell")) == [32 * 48]


def test_list_entries():
    silo = silo_file(FIXTURES / "pion-1d.silo")
    entries = silo.list_entries()
    assert entries["_fileinfo"] == "char"
    assert entries["header/"] == "Directory"
    assert entries["header/t_sim"] == "double"
    assert entries["header/NGrid"] == "integer"
    # every symbol that read_numeric or read_string can read is listed
    for name, kind in entries.items():
        if kind == "char":
            silo.read_string(name)
        elif kind in ("short", "integer", "float", "double"):
            silo.read_numeric(name)


SNAPSHOTS = [
    sorted(glob.glob(str(DATA / "2d" / "old" / "snap_level0*_0000.*.silo"))),
    str(DATA / "2d" / "new1" / "snap_0000.00000000.silo"),
    str(DATA / "3d" / "new4" / "snap_0000.00000000.silo"),
]


@pytest.mark.parametrize("files", SNAPSHOTS)
def test_header_same_as_c_silo(files):
    pytest.importorskip("Silo")
    expected = OpenData(files)
    actual = OpenData(files, backend="rusilo")
    try:
        toc, rtoc = expected.header_info(), actual.header_info()
        assert rtoc.var_names == tuple(toc.var_names)
        assert rtoc.dir_names == tuple(toc.dir_names)
        assert (rtoc.nvar, rtoc.ndir) == (toc.nvar, toc.ndir)
        for name in toc.var_names:
            value = actual._read_var("/header", name)
            try:
                reference = expected._read_var("/header", name)
            except UnicodeDecodeError:
                # PION writes some strings (tracer_str) as a fixed-size
                # buffer with uninitialised bytes after the NUL; C Silo
                # decodes the whole buffer and fails, Rusilo stops at the NUL.
                assert isinstance(value, (str, tuple)), name
                continue
            assert value == reference, name
    finally:
        expected.close()
        actual.close()


def test_block_names_same_as_c_silo():
    pytest.importorskip("Silo")
    files = str(DATA / "2d" / "new4" / "snap_0000.00000000.silo")
    expected = OpenData(files)
    actual = OpenData(files, backend="rusilo")
    try:
        blocks = actual._read_var("/level_00", "Density_varnames")
        assert blocks == expected._read_var("/level_00", "Density_varnames")
        # blocks in the snapshot's second file
        assert any(":" in block for block in blocks)
    finally:
        expected.close()
        actual.close()
