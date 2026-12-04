from pathlib import Path
import subprocess
import sys

import pytest


def test_single_block_log_plot_crops_ghost_cells(tmp_path):
    pytest.importorskip("rusilo")
    pytest.importorskip("numpy")
    pytest.importorskip("matplotlib")
    root = Path(__file__).resolve().parents[2]
    output = tmp_path / "zone.png"
    result = subprocess.run(
        [
            sys.executable, str(root / "plot_temperature_slice.py"),
            "--file", str(root / "tests/fixtures/multiblock.silo"),
            "--variable", "left/zone", "--log", "--verbose", "--dpi", "60",
            "--output", str(output),
        ],
        capture_output=True,
        text=True,
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert "Slice data range: [11, 22]" in result.stdout
    assert output.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")


def test_refined_slice_uses_fine_cells_and_visible_limits(monkeypatch):
    np = pytest.importorskip("numpy")
    matplotlib = pytest.importorskip("matplotlib")
    refinement = pytest.importorskip("rusilo.refinement")
    matplotlib.use("Agg")
    from matplotlib import pyplot as plt

    class Tile:
        units = "K"
        centering = "zone"

        def __init__(self, x, values):
            self.x, self.values = x, values

        def coordinates(self):
            return self.x, [0, 1], [0, 1]

        def asarray(self):
            return np.asarray([[self.values]])

    def selection(path, name, axis, coordinate):
        if path == "outside":
            raise refinement.SliceOutsideGridError()
        assert name == "temperature" and axis == "z" and coordinate == 0.5
        return tiles[path]

    tiles = {
        "coarse": Tile([0, 1, 2], [100, 2]),
        "fine": Tile([0, 0.5, 1], [3, 4]),
    }

    class FakeSilo:
        def __init__(self, path):
            self.path = path

        def read_slice(self, name, axis, *, coordinate):
            return selection(self.path, name, axis, coordinate)

    monkeypatch.setattr(refinement, "SiloFile", FakeSilo)
    plane = refinement.read_refined_slice(
        ["coarse", "fine", "outside"], "temperature", coordinate=0.5
    )
    assert plane.tiles == (tiles["coarse"], tiles["fine"])
    fig, ax = plt.subplots()
    try:
        image = plane.plot(ax, log=True)
        assert list(ax.collections)[-1] is image
        assert image.get_clim() == (2, 4)
        assert ax.get_xlim() == (0, 2)
        np.testing.assert_array_equal(image.get_array().ravel(), [3, 4])
    finally:
        plt.close(fig)
