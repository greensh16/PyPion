"""Read and plot PION snapshots written with the Silo PDB II driver."""

import argparse
import re
from dataclasses import dataclass
from functools import cached_property
from math import isfinite
from os import PathLike
from pathlib import Path
from typing import Optional, Tuple

from .refinement import _plot_planes, _tile_plane, _visible_limits, read_refined_slice
from .rusilo import SiloFile

_FILENAME = re.compile(
    r"(?P<series>.+?)(?:_level(?P<level>[0-9]+))?"
    r"(?:_(?P<group>[0-9]{4,}))?\.(?P<timestep>[0-9]+)\.silo"
)
_CM_PER_PC = 3.085677581491367e18
_SECONDS_PER_MYR = 3.15576e13


@dataclass(frozen=True)
class Snapshot:
    """The primary Silo files for a single output, ordered coarse to fine."""

    paths: Tuple[Path, ...]
    series: Optional[str] = None
    timestep: Optional[int] = None

    def __post_init__(self):
        paths = tuple(Path(path) for path in self.paths)
        if not paths:
            raise ValueError("A snapshot needs at least one level file")
        object.__setattr__(self, "paths", paths)

    def read_level(self, field, level=0):
        """Read one active scalar grid, including its physical coordinates."""
        return SiloFile(self.paths[level]).read_region(field)

    @cached_property
    def header(self):
        """The coarsest level's simulation header."""
        return read_header(self.paths[0])


def discover_snapshots(directory, *, series=None):
    """Discover serial or PMPIO snapshots, excluding companion groups."""
    groups = {}
    for path in Path(directory).iterdir():
        match = _FILENAME.fullmatch(path.name)
        if match is None or not path.is_file():
            continue
        run, level, group, timestep = match.groups()
        if (series is not None and run != series) or int(group or 0) != 0:
            continue
        key = (run, int(timestep))
        files = groups.setdefault(key, {})
        index = int(level or 0)
        if index in files:
            raise ValueError(f"Duplicate PION level {index} in {run} output {timestep}")
        files[index] = path

    snapshots = []
    for (run, timestep), files in sorted(groups.items()):
        levels = sorted(files)
        if levels != list(range(len(levels))):
            raise ValueError(f"Incomplete levels {levels} in {run} output {timestep}")
        snapshots.append(
            Snapshot(tuple(files[level] for level in levels), run, timestep)
        )
    return tuple(snapshots)


@dataclass(frozen=True)
class PionHeader:
    """Numeric PION header data. Grid axes are in x, y, z order."""

    cycle: int
    time_seconds: float
    dimensions: int
    num_levels: int
    grid_shape: Tuple[int, ...]
    num_domains: int
    domain_min: Tuple[float, ...]
    domain_max: Tuple[float, ...]
    level_min: Tuple[float, ...]
    level_max: Tuple[float, ...]

    @property
    def time_myr(self):
        return self.time_seconds / _SECONDS_PER_MYR


def read_header(source):
    """Read PION simulation metadata from a PDB II path or open SiloFile."""
    silo = source if isinstance(source, SiloFile) else SiloFile(source)

    def scalar(name, *, integer=False):
        values = silo.read_numeric(name)
        if len(values) != 1 or (integer and not isinstance(values[0], int)):
            raise ValueError(
                f"{name} must contain one {'integer' if integer else 'value'}"
            )
        return values[0]

    dims = scalar("header/gridndim", integer=True)
    if dims not in (1, 2, 3):
        raise ValueError("PION gridndim must be 1, 2, or 3")

    def extent(name):
        return tuple(float(value) for value in silo.read_numeric(f"header/{name}"))

    header = PionHeader(
        cycle=scalar("cycle", integer=True),
        time_seconds=float(scalar("header/t_sim")),
        dimensions=dims,
        num_levels=scalar("header/grid_nlevels", integer=True),
        grid_shape=tuple(silo.read_numeric("header/NGrid")),
        num_domains=scalar("header/MPI_nproc", integer=True),
        domain_min=extent("Xmin"),
        domain_max=extent("Xmax"),
        level_min=extent("level_xmin"),
        level_max=extent("level_xmax"),
    )
    if (
        not isfinite(header.time_seconds)
        or min(header.num_levels, header.num_domains) < 1
    ):
        raise ValueError("Invalid PION time, level count, or domain count")
    if not dims <= len(header.grid_shape) <= 3 or any(
        not isinstance(size, int) or size < 1 for size in header.grid_shape[:dims]
    ):
        raise ValueError("Invalid PION NGrid dimensions")
    for label, lo, hi in (
        ("domain", header.domain_min, header.domain_max),
        ("level", header.level_min, header.level_max),
    ):
        if (
            len(lo) != len(hi)
            or not dims <= len(lo) <= 3
            or any(
                not (isfinite(a) and isfinite(b) and a < b)
                for a, b in zip(lo[:dims], hi[:dims])
            )
        ):
            raise ValueError(f"Invalid PION {label} extents")
    return header


def _snapshot(files):
    if isinstance(files, Snapshot):
        return files
    if isinstance(files, (str, PathLike)):
        return Snapshot((Path(files),))
    return Snapshot(tuple(files))


def _seconds_quantity(value):
    try:
        from astropy import units
    except ImportError as error:
        raise ImportError(
            "Install rusilo[pion] for the legacy Astropy time quantity"
        ) from error

    return value * units.second


class ReadData:
    """ReadData-style array dictionaries for existing PION analyses."""

    def __init__(self, files):
        self._snapshot = _snapshot(files)
        self._level = 0
        self._headers = {}

    def open(self, level):
        if not 0 <= level < len(self._snapshot.paths):
            raise IndexError(f"No PION level {level}")
        self._level = level

    def close(self):
        self._level = None

    def _header(self, level):
        if level not in self._headers:
            self._headers[level] = read_header(self._snapshot.paths[level])
        return self._headers[level]

    @property
    def header(self):
        if self._level is None:
            raise ValueError("ReadData is closed")
        return self._header(self._level)

    def cycle(self):
        return self.header.cycle

    def sim_time(self):
        return _seconds_quantity(self.header.time_seconds)

    def nlevels(self):
        return self.header.num_levels

    def ndim(self):
        return self.header.dimensions

    def ngrid(self):
        return list(self.header.grid_shape)

    def nproc(self):
        return self.header.num_domains

    def xmin(self):
        return self.header.domain_min

    def xmax(self):
        return self.header.domain_max

    def level_min(self):
        return self.header.level_min

    def level_max(self):
        return self.header.level_max

    def _arrays(self, param, rank):
        seconds = self.header.time_seconds
        times = _seconds_quantity(seconds) if rank == 3 else seconds
        data, lower, upper = [], [], []
        for level, path in enumerate(self._snapshot.paths):
            header = self._header(level)
            if header.dimensions != rank:
                raise ValueError(f"Expected a {rank}D PION grid in {path}")
            grid = self._snapshot.read_level(param, level)
            if sum(bool(axis) for axis in grid.coordinates()) != rank:
                raise ValueError(f"PION header and mesh rank disagree in {path}")
            # The legacy arrays are writable float64 with inactive axes removed.
            data.append(
                grid.asarray().astype("float64").reshape(grid.shape[3 - rank :])
            )
            lower.append(header.level_min)
            upper.append(header.level_max)
        return {
            "data": data,
            "max_extents": upper,
            "min_extents": lower,
            "sim_time": times,
        }

    def get_1Darray(self, param):
        return self._arrays(param, 1)

    def get_2Darray(self, param):
        return self._arrays(param, 2)

    def get_3Darray(self, param):
        return self._arrays(param, 3)


def _parsec_planes(tiles, axis):
    planes = (_tile_plane(tile, axis) for tile in tiles)
    return [(x / _CM_PER_PC, y / _CM_PER_PC, data) for x, y, data in planes]


def _field_label(tile):
    name = tile.name.rsplit("/", 1)[-1]
    return f"{name} ({tile.units})" if tile.units else name


def _draw(ax, planes, x_label, y_label, *, cmap, log, limits):
    ax.set_xlabel(f"{x_label} (pc)")
    ax.set_ylabel(f"{y_label} (pc)")
    return _plot_planes(ax, planes, cmap=cmap, log=log, limits=limits)


def _tiles_2d(snapshot, field):
    tiles = []
    previous = None
    for level in range(len(snapshot.paths)):
        tile = snapshot.read_level(field, level)
        x, y, z = tile.coordinates()
        if not x or not y or z or tile.centering != "zone":
            raise ValueError("PION 2D plotting requires a zone-centered XY grid")
        if tiles and (
            tile.units != tiles[0].units
            or any(
                fine[0] < coarse[0] or fine[-1] > coarse[-1]
                for coarse, fine in zip(previous, (x, y))
            )
        ):
            raise ValueError(
                "PION 2D grids must be nested coarse to fine with matching units"
            )
        tiles.append(tile)
        previous = (x, y)
    return tiles


def plot_2d(files, field, *, cmap="viridis", log=False, limits=None):
    """Plot nested 2D grids on one figure with axes in parsecs."""
    from matplotlib import pyplot as plt

    snapshot = _snapshot(files)
    tiles = _tiles_2d(snapshot, field)
    time = snapshot.header.time_myr
    fig, ax = plt.subplots(constrained_layout=True)
    try:
        image = _draw(
            ax, _parsec_planes(tiles, 2), "X", "Y", cmap=cmap, log=log, limits=limits
        )
        fig.colorbar(image, ax=ax, label=_field_label(tiles[0]))
        ax.set_title(f"{_field_label(tiles[0])} at {time:.5f} Myr")
        return fig
    except Exception:
        plt.close(fig)
        raise


def plot_reflected_2d(
    files,
    upper,
    lower,
    *,
    cmap="viridis",
    lower_cmap="inferno",
    log=False,
    limits=None,
    lower_limits=None,
):
    """Plot two fields above and below Y=0, using the same half-domain."""
    from matplotlib import pyplot as plt

    snapshot = _snapshot(files)
    top_tiles = _tiles_2d(snapshot, upper)
    bottom_tiles = _tiles_2d(snapshot, lower)
    top = _parsec_planes(top_tiles, 2)
    bottom = _parsec_planes(bottom_tiles, 2)
    if any(y[0] < 0 for _, y, _ in (*top, *bottom)):
        raise ValueError(
            "Reflected plotting requires grids on the nonnegative Y half-domain"
        )
    reflected = [(x, -y[::-1], data[::-1, :]) for x, y, data in bottom]
    time = snapshot.header.time_myr
    fig, ax = plt.subplots(constrained_layout=True)
    try:
        upper_image = _draw(ax, top, "X", "Y", cmap=cmap, log=log, limits=limits)
        lower_image = _draw(
            ax, reflected, "X", "Y", cmap=lower_cmap, log=log, limits=lower_limits
        )
        fig.colorbar(
            upper_image,
            ax=ax,
            location="left",
            panchor=False,
            label=_field_label(top_tiles[0]),
        )
        fig.colorbar(
            lower_image,
            ax=ax,
            location="right",
            panchor=False,
            label=_field_label(bottom_tiles[0]),
        )
        ax.set_title(f"Simulation time {time:.5f} Myr")
        return fig
    except Exception:
        plt.close(fig)
        raise


def plot_slices_3d(
    files, field, *, y=0.0, z=0.0, cmap="viridis", log=False, limits=None
):
    """Plot XZ and XY planes through the specified file coordinates in cm."""
    from matplotlib import pyplot as plt

    snapshot = _snapshot(files)
    time = snapshot.header.time_myr
    xz = read_refined_slice(snapshot.paths, field, axis="y", coordinate=y)
    xy = read_refined_slice(snapshot.paths, field, axis="z", coordinate=z)
    xz_planes = _parsec_planes(xz.tiles, 1)
    xy_planes = _parsec_planes(xy.tiles, 2)
    if limits is None:
        xz_limits, xy_limits = _visible_limits(xz_planes), _visible_limits(xy_planes)
        limits = min(xz_limits[0], xy_limits[0]), max(xz_limits[1], xy_limits[1])
    fig, (left, right) = plt.subplots(1, 2, figsize=(10, 5), constrained_layout=True)
    try:
        _draw(left, xz_planes, "X", "Z", cmap=cmap, log=log, limits=limits)
        image = _draw(right, xy_planes, "X", "Y", cmap=cmap, log=log, limits=limits)
        left.set_title(f"XZ at y = {y / _CM_PER_PC:.3g} pc")
        right.set_title(f"XY at z = {z / _CM_PER_PC:.3g} pc")
        fig.suptitle(f"{_field_label(xz.tiles[0])} at {time:.5f} Myr")
        fig.colorbar(
            image,
            ax=[left, right],
            orientation="horizontal",
            label=_field_label(xz.tiles[0]),
        )
        return fig
    except Exception:
        plt.close(fig)
        raise


def plot_series(
    directory,
    field,
    output,
    *,
    series=None,
    reflect_with=None,
    y=0.0,
    z=0.0,
    cmap="viridis",
    log=False,
    limits=None,
    dpi=150,
):
    """Write one PNG per discovered PION snapshot and return their paths."""
    from matplotlib import pyplot as plt

    snapshots = discover_snapshots(directory, series=series)
    if not snapshots:
        raise ValueError(f"No PION snapshots found in {directory}")
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    images = []
    options = {"cmap": cmap, "log": log, "limits": limits}
    for snapshot in snapshots:
        header = snapshot.header
        if len(snapshot.paths) != header.num_levels:
            raise ValueError(f"Incomplete snapshot {snapshot.paths[0].name}")
        if header.dimensions == 2 and reflect_with is not None:
            figure = plot_reflected_2d(snapshot, field, reflect_with, **options)
        elif header.dimensions == 2:
            figure = plot_2d(snapshot, field, **options)
        elif header.dimensions == 3 and reflect_with is None:
            figure = plot_slices_3d(snapshot, field, y=y, z=z, **options)
        else:
            raise ValueError(
                "Batch plotting needs 2D or 3D data. Reflection is for 2D grids."
            )
        path = output / f"{snapshot.series}.{snapshot.timestep:08d}.png"
        try:
            figure.savefig(path, dpi=dpi)
        finally:
            plt.close(figure)
        images.append(path)
    return tuple(images)


def main():
    """Command-line entry point for batch plots."""
    parser = argparse.ArgumentParser(description="Plot PION snapshots")
    parser.add_argument("directory", type=Path)
    parser.add_argument("field")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--series", help="Select a simulation series by its exact name")
    parser.add_argument("--reflect-with", help="Field to draw below Y=0 in a 2D plot")
    parser.add_argument("--y", type=float, default=0.0, help="XZ slice position in cm")
    parser.add_argument("--z", type=float, default=0.0, help="XY slice position in cm")
    parser.add_argument("--cmap", default="viridis")
    parser.add_argument("--log", action="store_true")
    parser.add_argument(
        "--limits",
        type=float,
        nargs=2,
        metavar=("MIN", "MAX"),
        help="Set the field's color limits, for the upper field in a reflected plot",
    )
    parser.add_argument("--dpi", type=int, default=150)
    args = parser.parse_args()

    import matplotlib

    matplotlib.use("Agg")
    try:
        for path in plot_series(**vars(args)):
            print(path)
    except (OSError, ValueError, KeyError, RuntimeError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
