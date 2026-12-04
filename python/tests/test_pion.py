import shutil
import subprocess
import sys
from pathlib import Path

import pytest

pion = pytest.importorskip("rusilo.pion")
FIXTURES = Path(__file__).resolve().parents[2] / "tests" / "fixtures"
LEVELS_2D = tuple(FIXTURES / f"pion-2d-level{level:02d}.silo" for level in (0, 1))


def test_discovery_groups_serial_and_primary_files(tmp_path):
    for name in (
        "Run_A_level01_0000.00000010.silo",
        "Run_A_level00_0000.00000010.silo",
        "Run_A_level00_0005.00000010.silo",
        "Run_A_0042.00000005.silo",
        "Run_A_10000.00000005.silo",
        "Run_A_0000.00000002.silo",
        "Run_B.00000003.silo",
        "notes.silo",
    ):
        (tmp_path / name).touch()
    (tmp_path / "Directory.00000001.silo").mkdir()
    snapshots = pion.discover_snapshots(tmp_path, series="Run_A")
    assert [(item.series, item.timestep) for item in snapshots] == [
        ("Run_A", 2),
        ("Run_A", 10),
    ]
    assert [path.name for path in snapshots[1].paths] == [
        "Run_A_level00_0000.00000010.silo",
        "Run_A_level01_0000.00000010.silo",
    ]
    assert pion.discover_snapshots(tmp_path, series="Run_B")[0].timestep == 3
    assert pion.discover_snapshots(tmp_path, series="Run") == ()

    (tmp_path / "Run_A_level03_0000.00000010.silo").touch()
    with pytest.raises(ValueError, match="Incomplete levels"):
        pion.discover_snapshots(tmp_path)
    (tmp_path / "Run_B_0000.00000003.silo").touch()
    with pytest.raises(ValueError, match="Duplicate PION level"):
        pion.discover_snapshots(tmp_path, series="Run_B")


def test_read_pion_header_uses_typed_pdb_symbols():
    from rusilo import SiloFile

    silo = SiloFile(LEVELS_2D[1])
    header = pion.read_header(silo)
    assert (header.cycle, header.dimensions, header.num_levels, header.num_domains) == (
        10,
        2,
        2,
        1,
    )
    assert header.grid_shape == (2, 3, 2)
    assert header.time_seconds == 3.15576e13 and header.time_myr == 1
    assert header.level_min[0] == header.domain_max[0] / 4
    assert header.level_max[1] == header.domain_max[1] / 2
    assert silo.read_numeric("/cycle") == [10]
    assert isinstance(silo.read_numeric("header/t_sim")[0], float)
    with pytest.raises(KeyError, match="header/missing"):
        silo.read_numeric("header/missing")
    with pytest.raises(RuntimeError, match="PDB type char"):
        silo.read_numeric("_fileinfo")


@pytest.mark.parametrize(
    "rank,files,shape",
    [
        (1, ("pion-1d.silo",), (2,)),
        (2, ("pion-2d-level00.silo", "pion-2d-level01.silo"), (3, 2)),
        (3, ("pion-3d.silo",), (2, 3, 2)),
    ],
)
def test_readdata_preserves_legacy_dictionary(rank, files, shape):
    np = pytest.importorskip("numpy")
    if rank == 3:
        units = pytest.importorskip("astropy.units")
    reader = pion.ReadData([FIXTURES / file for file in files])
    arrays = getattr(reader, f"get_{rank}Darray")("Density")
    assert set(arrays) == {"data", "sim_time", "min_extents", "max_extents"}
    assert reader.ndim() == rank and reader.nlevels() == len(files)
    assert reader.cycle() == 10
    for level, values in enumerate(arrays["data"]):
        expected = np.arange(1 + 100 * level, 1 + 100 * level + np.prod(shape))
        assert values.shape == shape and values.dtype == np.float64
        assert values.flags.writeable
        np.testing.assert_array_equal(values.ravel(), expected)
        reader.open(level)
        assert arrays["min_extents"][level] == reader.level_min()
        assert arrays["max_extents"][level] == reader.level_max()
    if rank == 3:
        assert arrays["sim_time"].to_value(units.Myr) == pytest.approx(1)
    else:
        assert arrays["sim_time"] == 3.15576e13
    reader.close()
    with pytest.raises(ValueError, match="closed"):
        reader.cycle()


def test_nested_and_reflected_2d_plots():
    np = pytest.importorskip("numpy")
    matplotlib = pytest.importorskip("matplotlib")
    matplotlib.use("Agg")
    from matplotlib import pyplot as plt

    fig = pion.plot_2d(LEVELS_2D, "Density")
    try:
        ax = fig.axes[0]
        assert len(ax.collections) == 2
        assert ax.get_xlabel() == "X (pc)"
        np.testing.assert_allclose(
            ax.collections[-1].get_coordinates()[0, :, 0], [0.5, 1, 1.5]
        )
        assert ax.collections[-1].get_clim() == (1, 106)
    finally:
        plt.close(fig)

    fig = pion.plot_reflected_2d(LEVELS_2D, "Density", "Temperature")
    try:
        ax = fig.axes[0]
        assert len(ax.collections) == 4 and len(fig.axes) == 3
        np.testing.assert_allclose(ax.get_ylim(), (-3, 3))
        finest_reflection = ax.collections[-1]
        np.testing.assert_allclose(
            finest_reflection.get_coordinates()[:, 0, 1], [-1.5, -1, -0.5, 0]
        )
        np.testing.assert_array_equal(
            finest_reflection.get_array().ravel(), [1050, 1060, 1030, 1040, 1010, 1020]
        )
    finally:
        plt.close(fig)


def test_paired_3d_slices_share_one_range():
    np = pytest.importorskip("numpy")
    matplotlib = pytest.importorskip("matplotlib")
    matplotlib.use("Agg")
    from matplotlib import pyplot as plt

    fig = pion.plot_slices_3d(FIXTURES / "pion-3d.silo", "Density")
    try:
        xz, xy, _ = fig.axes
        assert xz.get_ylabel() == "Z (pc)" and xy.get_ylabel() == "Y (pc)"
        assert xz.collections[0].get_clim() == xy.collections[0].get_clim() == (1, 12)
        np.testing.assert_array_equal(
            xz.collections[0].get_array().ravel(), [1, 2, 7, 8]
        )
        np.testing.assert_array_equal(
            xy.collections[0].get_array().ravel(), [7, 8, 9, 10, 11, 12]
        )
    finally:
        plt.close(fig)


def test_batch_cli(tmp_path):
    pytest.importorskip("numpy")
    pytest.importorskip("matplotlib")
    for level, source in enumerate(LEVELS_2D):
        for step in (10, 20):
            shutil.copyfile(
                source, tmp_path / f"Test_level{level:02d}_0000.{step:08d}.silo"
            )
    output = tmp_path / "plots"
    completed = subprocess.run(
        [
            sys.executable,
            "-m",
            "rusilo.pion",
            str(tmp_path),
            "Density",
            "--reflect-with",
            "Temperature",
            "--output",
            str(output),
            "--dpi",
            "60",
        ],
        capture_output=True,
        text=True,
    )
    assert completed.returncode == 0, completed.stderr
    images = sorted(output.glob("*.png"))
    assert [path.name for path in images] == ["Test.00000010.png", "Test.00000020.png"]
    for path in images:
        assert path.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
