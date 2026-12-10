from pathlib import Path
from shutil import copyfile

from astropy import units as u
import numpy as np
import pytest

from pypion.util import batch_silos


DATA = Path(__file__).parent / "data"


@pytest.mark.parametrize(("layout", "file_count"), [
    ("2d/old", 2), ("3d/old", 3), ("2d/new4", 1)
])
def test_batch_silos_reads_headers_and_ignores_companions(layout, file_count):
    snapshots = batch_silos(DATA / layout, "snap")
    assert [len(snapshot) for snapshot in snapshots] == [file_count]
    assert all("_0000." in path for path in snapshots[0])


def test_incomplete_snapshot_is_rejected(tmp_path):
    source = next((DATA / "2d/old").glob("*level00*"))
    copyfile(source, tmp_path / source.name)
    with pytest.raises(RuntimeError, match="Incomplete Silo snapshot"):
        batch_silos(tmp_path, "snap")


def test_yt_catalog_checks_timestep_alignment(tmp_path):
    pytest.importorskip("yt")
    from pypion.pion2yt import pion2yt

    for level, timesteps in enumerate(((0, 200), (0, 100))):
        source = next((DATA / "2d/old").glob(f"*level{level:02d}*"))
        for step in timesteps:
            copyfile(source, tmp_path / f"snap_level{level:02d}_0000.{step:08d}.silo")
    with pytest.raises(RuntimeError, match="Incomplete Silo snapshot at timestep 100"):
        pion2yt().make_snapshots(tmp_path, "snap")


def test_reflected_plot_draws_each_level_with_its_scale():
    from matplotlib import pyplot as plt
    from pypion.Plotting_Classes import Plotting2d

    path = next((DATA / "2d/new1").glob("*.silo"))
    reader = Plotting2d(str(path))
    figure = plt.figure()
    try:
        lower = (np.asarray(reader.xmin()) * u.cm).to(u.pc)
        upper = (np.asarray(reader.xmax()) * u.cm).to(u.pc)
        reader.plotsilo_2d(lower, upper, figure,
                           ["Density", 1, 0, "viridis", "linear"],
                           ["Pressure", 0, -20, "inferno", "log"])
        top, bottom = [ax for ax in figure.axes if ax.images]
        assert len(top.images) == len(bottom.images) == 2
        expected = reader.get_2Darray("Pressure")["data"][1][::-1]
        np.testing.assert_array_equal(bottom.images[-1].get_array(), np.log10(expected))
    finally:
        reader.close()
        plt.close(figure)


def test_3d_slice_extents_follow_the_labeled_axes():
    from matplotlib import pyplot as plt
    from pypion.Plotting_Classes import Plotting3d

    class RectangularSnapshot:
        def get_3Darray(self, field):
            return {
                "data": [np.arange(1., 61.).reshape(3, 4, 5)],
                "min_extents": [[0., 0., 0.]],
                "max_extents": [[u.pc.to(u.cm) * scale for scale in (1, 2, 3)]],
                "sim_time": 0. * u.s,
            }

    figure = plt.figure()
    try:
        Plotting3d.XZXYslice(RectangularSnapshot(), "Density", figure,
                             ["Density", 5, 0, "viridis", "log", 1])
        xz, xy = figure.axes[:2]
        assert xz.get_ylabel() == "z-axis (pc)" and xy.get_ylabel() == "y-axis (pc)"
        np.testing.assert_allclose(xz.get_ylim(), [0, 3])
        np.testing.assert_allclose(xy.get_ylim(), [0, 2])
        np.testing.assert_allclose(xz.images[0].get_extent(), [0, 1, 0, 3])
        np.testing.assert_allclose(xy.images[0].get_extent(), [0, 1, 0, 2])
    finally:
        plt.close(figure)
