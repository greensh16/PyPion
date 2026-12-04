"""Read and plot physical slices through nested rectilinear grids."""

from dataclasses import dataclass
from math import isfinite
from typing import Tuple

from .rusilo import RectilinearGrid, SiloFile, SliceOutsideGridError


@dataclass(frozen=True)
class RefinedSlice:
    """A physical plane as zone-centered grids ordered coarse to fine."""

    axis: str
    coordinate: float
    tiles: Tuple[RectilinearGrid, ...]

    def plot(self, ax, *, cmap="inferno", log=False, limits=None):
        """Draw the tiles at native resolution and return the colorbar mappable."""
        axis = "xyz".index(self.axis)
        horizontal, vertical = (i for i in range(3) if i != axis)
        planes = [_tile_plane(tile, axis) for tile in self.tiles]
        image = _plot_planes(ax, planes, cmap=cmap, log=log, limits=limits)
        ax.set_xlabel("xyz"[horizontal].upper() + " (file coordinates)")
        ax.set_ylabel("xyz"[vertical].upper() + " (file coordinates)")
        return image


def _tile_plane(tile, axis):
    import numpy as np

    horizontal, vertical = (i for i in range(3) if i != axis)
    coords = tile.coordinates()
    return (
        np.asarray(coords[horizontal]),
        np.asarray(coords[vertical]),
        tile.asarray().squeeze(axis=2 - axis),
    )


def _visible_limits(planes):
    import numpy as np

    limits = []
    for index, (x, y, values) in enumerate(planes):
        visible = np.isfinite(values)
        if index + 1 < len(planes):
            finer_x, finer_y, _ = planes[index + 1]
            inside_x = (x[:-1] >= finer_x[0]) & (x[1:] <= finer_x[-1])
            inside_y = (y[:-1] >= finer_y[0]) & (y[1:] <= finer_y[-1])
            visible &= ~(inside_y[:, None] & inside_x)
        good = values[visible]
        if good.size:
            limits.append((float(good.min()), float(good.max())))
    if not limits:
        raise ValueError("The slice has no finite visible values")
    return min(low for low, _ in limits), max(high for _, high in limits)


def _plot_planes(ax, planes, *, cmap, log, limits):
    from matplotlib.colors import LogNorm, Normalize
    from matplotlib.pyplot import get_cmap

    if not planes:
        raise ValueError("A refined slice needs at least one tile")
    lower, upper = _visible_limits(planes) if limits is None else limits
    if not (isfinite(lower) and isfinite(upper) and lower <= upper):
        raise ValueError("Color limits must be finite and ordered")
    if log and lower <= 0:
        raise ValueError("Logarithmic plotting requires positive color limits")
    norm = (LogNorm if log else Normalize)(vmin=lower, vmax=upper)
    # Keep the coarse layer hidden even where a fine cell is invalid.
    colors = get_cmap(cmap).with_extremes(bad=ax.get_facecolor())
    for x, y, values in planes:
        image = ax.pcolormesh(x, y, values, shading="flat", cmap=colors, norm=norm)
    ax.set_aspect("equal")
    return image


def read_refined_slice(files, name, *, axis="z", coordinate=0.0):
    """Read a scalar plane from nested three-dimensional files, coarse to fine."""
    if axis not in ("x", "y", "z"):
        raise ValueError("Slice axis must be x, y, or z")
    if not isfinite(coordinate):
        raise ValueError("Slice coordinate must be finite")
    tiles = []
    previous_axes = None
    for path in files:
        try:
            tile = SiloFile(path).read_slice(name, axis, coordinate=coordinate)
        except SliceOutsideGridError:
            if not tiles:
                raise
            continue
        coordinates = tile.coordinates()
        if tile.centering != "zone" or not all(coordinates):
            raise ValueError(
                "Refinement requires a three-dimensional zone-centered field"
            )
        in_plane = [nodes for label, nodes in zip("xyz", coordinates) if label != axis]
        if previous_axes is not None:
            if tile.units != tiles[0].units:
                raise ValueError("Refinement levels must have matching units")
            if any(
                fine[0] < coarse[0] or fine[-1] > coarse[-1]
                for coarse, fine in zip(previous_axes, in_plane)
            ):
                raise ValueError(
                    "Refinement levels must be nested and ordered coarse to fine"
                )
        tiles.append(tile)
        previous_axes = in_plane
    if not tiles:
        raise ValueError("At least one refinement file is required")
    return RefinedSlice(axis, coordinate, tuple(tiles))
