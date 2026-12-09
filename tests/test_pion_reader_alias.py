"""The old module name pion_reader (pion-reader 2.0.x) gives pypion's modules."""

import importlib
import sys

import pytest


def test_pion_reader_alias():
    for name in [m for m in sys.modules if m.split(".")[0] == "pion_reader"]:
        del sys.modules[name]
    with pytest.warns(DeprecationWarning, match="pypion"):
        importlib.import_module("pion_reader")
    import pypion.util
    import pion_reader.util
    from pion_reader.ReadData import ReadData
    assert pion_reader.util is pypion.util
    assert ReadData is importlib.import_module("pypion.ReadData").ReadData
    with pytest.raises(ModuleNotFoundError):
        importlib.import_module("pion_reader.no_such_module")
