"""Reading stellar-wind Zarr stores.

The stores are built here with the layout that stellar-wind's src/store.rs
writes: (time, z, y, x) float32 fields chunked per snapshot with Blosc LZ4,
cell-centre coordinates in pc, time in Myr, the finest refinement level under
refined/, and snapshot_complete for distributed runs. Needs zarr >= 3.
"""

import numpy as np
import pytest
from astropy import units as u

zarr = pytest.importorskip("zarr", minversion="3")

from pypion import StellarWindData, stellar_wind_snapshots  # noqa: E402
from pypion.stellar_wind import PC_CM  # noqa: E402

NX, NY, NZ = 8, 6, 4
DX = 0.05  # pc
MINS = (-0.2, -0.15, -0.1)
TIMES = (0.01, 0.02, 0.03, 0.04)  # Myr; a store with room for four snapshots
FINE = {"level": 1, "lo": (4, 2, 2), "shape": (6, 4, 4)}


def field_values(x, y, z, snapshot):
    """A field whose value encodes its position, to check the axis order."""
    zz, yy, xx = np.meshgrid(z, y, x, indexing="ij")
    return (xx + 10 * yy + 100 * zz + 1000 * snapshot).astype(np.float32)


def write_coordinates(group, n, mins, width, lo=(0, 0, 0)):
    centres = []
    for axis, name in enumerate("xyz"):
        values = mins[axis] + (lo[axis] + np.arange(n[axis]) + 0.5) * width
        array = group.create_array(name,
                                   shape=(n[axis], ),
                                   dtype="float64",
                                   dimension_names=[name],
                                   compressors=None)
        array.attrs.update({"units": "pc", "long_name": f"{name} position"})
        array[:] = values
        centres.append(values)
    return centres


def write_fields(group,
                 coords,
                 snapshots,
                 names=("density", "velocity_x", "pressure")):
    x, y, z = coords
    n_snap = len(TIMES)
    codec = zarr.codecs.BloscCodec(cname="lz4",
                                   clevel=6,
                                   shuffle="shuffle",
                                   typesize=4)
    units = {
        "density": "g cm-3",
        "velocity_x": "km s-1",
        "pressure": "dyne cm-2"
    }
    for name in names:
        array = group.create_array(
            name,
            shape=(n_snap, z.size, y.size, x.size),
            chunks=(1, z.size, y.size, x.size),
            dtype="float32",
            fill_value=0.0,
            dimension_names=["time", "z", "y", "x"],
            compressors=[codec],
        )
        array.attrs.update({"units": units[name], "coordinates": "time z y x"})
        for snapshot in snapshots:
            array[snapshot] = field_values(x, y, z, snapshot)


def make_store(path, *, refined=False, distributed=False, committed=(0, 1, 2)):
    root = zarr.open_group(str(path), mode="w", zarr_format=3)
    root.attrs.update({
        "code": "stellar-wind",
        "config": {
            "nx": NX,
            "ny": NY,
            "nz": NZ
        },
        "derived": {
            "pc_per_cell": DX
        },
        "units": {
            "length": "pc",
            "time": "Myr"
        },
    })
    coords = write_coordinates(root, (NX, NY, NZ), MINS, DX)
    written = range(len(TIMES)) if distributed else committed
    write_fields(root, coords, written)
    time = root.create_array("time",
                             shape=(len(TIMES), ),
                             dtype="float64",
                             dimension_names=["time"],
                             compressors=None)
    # Serial runs write a snapshot's time last; distributed runs commit it
    # with snapshot_complete.
    times = np.zeros(len(TIMES))
    for snapshot in written:
        times[snapshot] = TIMES[snapshot]
    time[:] = times
    if distributed:
        root.attrs["distributed_io"] = {
            "schema": "stellar-wind-distributed-zarr-v1"
        }
        marker = root.create_array("snapshot_complete",
                                   shape=(len(TIMES), ),
                                   dtype="uint8",
                                   compressors=None)
        flags = np.zeros(len(TIMES), dtype=np.uint8)
        flags[list(committed)] = 1
        marker[:] = flags
    if refined:
        fine = root.create_group("refined")
        width = DX / 2**FINE["level"]
        fine.attrs.update({
            "level": FINE["level"],
            "cell_width_pc": width,
            "lower_cell_index": list(FINE["lo"])
        })
        fine_coords = write_coordinates(fine, FINE["shape"], MINS, width,
                                        FINE["lo"])
        write_fields(fine, fine_coords, committed)
    return path


@pytest.fixture
def uniform(tmp_path):
    return make_store(tmp_path / "uniform.zarr")


@pytest.fixture
def refined(tmp_path):
    return make_store(tmp_path / "refined.zarr", refined=True)


def test_uniform_snapshot_matches_readdata_layout(uniform):
    with StellarWindData(uniform) as reader:
        assert reader.snapshot == 2  # last complete snapshot
        assert reader.nlevels() == 1 and reader.ndim() == 3
        assert reader.ngrid() == [NX, NY, NZ]
        result = reader.get_3Darray("density")
        assert set(result) == {
            "data", "min_extents", "max_extents", "sim_time"
        }
        (density, ) = result["data"]
        assert density.shape == (NZ, NY, NX) and density.dtype == np.float64
        x, y, z = (np.asarray(reader._group[a][:]) for a in "xyz")
        np.testing.assert_allclose(density, field_values(x, y, z, 2))
        lower = [m * PC_CM for m in MINS]
        upper = [
            m * PC_CM + n * DX * PC_CM for m, n in zip(MINS, (NX, NY, NZ))
        ]
        close = {"rtol": 1e-12, "atol": 1e-9 * PC_CM}
        np.testing.assert_allclose(result["min_extents"][0], lower, **close)
        np.testing.assert_allclose(result["max_extents"][0], upper, **close)
        assert result["sim_time"] == pytest.approx(
            (0.03 * u.Myr).to_value(u.s))
        assert reader.sim_time().unit == u.s


def test_snapshot_selection(uniform):
    with StellarWindData(uniform, snapshot=0) as reader:
        assert reader.get_3Darray("density")["data"][0].min() < 1000
    with StellarWindData(uniform, snapshot=-2) as reader:
        assert reader.snapshot == 1
    with pytest.raises(IndexError, match="not complete"):
        StellarWindData(uniform, snapshot=3)
    with pytest.raises(IndexError):
        StellarWindData(uniform, snapshot=-4)


def test_pion_names_use_cgs(uniform):
    with StellarWindData(uniform) as reader:
        native = reader.get_3Darray("velocity_x")["data"][0]
        pion = reader.get_3Darray("VelocityX")["data"][0]
        np.testing.assert_allclose(pion, native * 1e5)
        assert reader.units("velocity_x") == "km s-1"
        assert reader.units("VelocityX") == "cm s-1"
        np.testing.assert_array_equal(
            reader.get_3Darray("Density")["data"][0],
            reader.get_3Darray("density")["data"][0])
        assert reader.fields() == ["density", "velocity_x", "pressure"]
        with pytest.raises(KeyError, match="no field 'mach'"):
            reader.get_3Darray("mach")
        with pytest.raises(KeyError, match="Unknown field"):
            reader.get_3Darray("NG_Mask")


def test_refined_box_is_level_one(refined):
    with StellarWindData(refined) as reader:
        assert reader.nlevels() == 2
        result = reader.get_3Darray("density")
        coarse, fine = result["data"]
        nx, ny, nz = FINE["shape"]
        assert fine.shape == (nz, ny, nx)
        width = DX / 2
        lower = [m + lo * width for m, lo in zip(MINS, FINE["lo"])]
        upper = [low + n * width for low, n in zip(lower, FINE["shape"])]
        close = {"rtol": 1e-12, "atol": 1e-9 * PC_CM}
        np.testing.assert_allclose(result["min_extents"][1],
                                   np.array(lower) * PC_CM, **close)
        np.testing.assert_allclose(result["max_extents"][1],
                                   np.array(upper) * PC_CM, **close)
        fx, fy, fz = (np.asarray(reader._group["refined"][a][:])
                      for a in "xyz")
        np.testing.assert_allclose(fine,
                                   field_values(fx, fy, fz, 2),
                                   rtol=1e-6)
        reader.open(1)
        assert reader.ngrid() == list(FINE["shape"])
        np.testing.assert_allclose(reader.level_min(),
                                   np.array(lower) * PC_CM, **close)
        assert len(reader.xmin_all()) == 2
        with pytest.raises(IndexError):
            reader.open(2)


def test_refined_slice_picks_the_containing_cell(refined):
    with StellarWindData(refined) as reader:
        # z = 0.03 pc lies inside the fine box (z from -0.05 to 0.05 pc).
        plane = reader.read_refined_slice("density",
                                          axis="z",
                                          coordinate=0.03 * PC_CM)
        assert len(plane.planes) == 2
        (cx, cy, coarse), (fx, fy, fine) = plane.planes
        assert coarse.shape == (NY, NX) and fine.shape == (4, 6)
        assert cx.size == NX + 1 and fy.size == 4 + 1

        # Decode z from value = x + 10 y + 100 z + 1000 * snapshot.
        def z_of(value, x_edges, y_edges, width):
            x = x_edges[0] / PC_CM + width / 2
            y = y_edges[0] / PC_CM + width / 2
            return (value - x - 10 * y - 2000) / 100

        # Coarse z cells are 0.05 pc wide from -0.1 pc: 0.03 is in [0, 0.05].
        assert z_of(coarse[0, 0], cx, cy, DX) == pytest.approx(0.025, abs=1e-5)
        # Fine z cells are 0.025 pc wide from -0.05 pc: 0.03 is in [0.025, 0.05].
        assert z_of(fine[0, 0], fx, fy, DX / 2) == pytest.approx(0.0375,
                                                                 abs=1e-5)
        # Outside the fine box only the coarse level is returned.
        outside = reader.read_refined_slice("density",
                                            axis="z",
                                            coordinate=-0.08 * PC_CM)
        assert len(outside.planes) == 1
        with pytest.raises(ValueError, match="outside the grid"):
            reader.read_refined_slice("density",
                                      axis="z",
                                      coordinate=1.0 * PC_CM)


def test_plot_slices_returns_a_figure(refined):
    pytest.importorskip("pypion.rusilo")
    import matplotlib
    matplotlib.use("Agg")
    from matplotlib import pyplot as plt

    with StellarWindData(refined) as reader:
        fig = reader.plot_slices("density", y=0.0, z=0.03 * PC_CM, log=True)
    assert len(fig.axes) == 3
    plt.close(fig)


def test_distributed_store_uses_commit_markers(tmp_path):
    path = make_store(tmp_path / "dist.zarr",
                      distributed=True,
                      committed=(0, 1))
    assert stellar_wind_snapshots(path) == [0, 1]
    with StellarWindData(path) as reader:
        assert reader.snapshot == 1
    with pytest.raises(IndexError, match="not complete"):
        StellarWindData(path, snapshot=2)


def test_catalog_filters_by_time(uniform):
    assert stellar_wind_snapshots(uniform) == [0, 1, 2]
    assert stellar_wind_snapshots(uniform, start_time=15,
                                  time_unit="kyr") == [1, 2]
    assert stellar_wind_snapshots(uniform, finish_time=0.02,
                                  time_unit="Myr") == [0, 1]
    assert stellar_wind_snapshots(uniform, out_frequency=2) == [0, 2]
    with pytest.raises(ValueError, match="time_unit"):
        stellar_wind_snapshots(uniform, start_time=1, time_unit="Gyr")


def test_closed_store_and_bad_paths(uniform, tmp_path):
    reader = StellarWindData(uniform)
    reader.close()
    with pytest.raises(ValueError, match="closed"):
        reader.get_3Darray("density")
    with pytest.raises(FileNotFoundError):
        StellarWindData(tmp_path / "missing.zarr")
    empty = make_store(tmp_path / "empty.zarr", committed=())
    with pytest.raises(ValueError, match="no complete snapshots"):
        StellarWindData(empty)
