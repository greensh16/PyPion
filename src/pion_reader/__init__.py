"""Old name of the pypion module (pion-reader 2.0.x on PyPI).

``import pion_reader`` and ``from pion_reader.ReadData import ReadData``
still work, but give the modules of ``pypion``.  New scripts should import
``pypion``.
"""

import importlib
import importlib.abc
import importlib.util
import sys
import warnings

warnings.warn(
    "the module pion_reader has been renamed back to pypion: "
    "replace 'pion_reader' by 'pypion' in your imports",
    DeprecationWarning,
    stacklevel=2)


class _AliasLoader(importlib.abc.Loader):

    def __init__(self, target):
        self.target = target

    def create_module(self, spec):
        return importlib.import_module(self.target)

    def exec_module(self, module):
        pass


class _AliasFinder(importlib.abc.MetaPathFinder):
    """Imports pion_reader.X as pypion.X (the same module object)."""

    def find_spec(self, fullname, path=None, target=None):
        if not fullname.startswith(__name__ + "."):
            return None
        new = "pypion" + fullname[len(__name__):]
        if importlib.util.find_spec(new) is None:
            return None
        return importlib.util.spec_from_loader(fullname, _AliasLoader(new))


sys.meta_path.insert(0, _AliasFinder())

from pypion import *  # noqa: E402,F401,F403
