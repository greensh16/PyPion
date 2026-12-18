# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/plot.py.
"""
Plotting utilities for synthetic observational maps.

Produces figures comparable to Green et al. (2022) Figs. 9, 10, 12, 14.
"""

import matplotlib.colors as mcolors
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.ticker import AutoMinorLocator

# Band configuration: (key, display_label, unit_label, colormap, log_scale)
BAND_CONFIG = [
    ("xray_erg_cm2_s_arcsec2", "X-ray (0.3–2 keV)",  r"erg cm$^{-2}$ s$^{-1}$ arcsec$^{-2}$",
     "plasma",  True),
    ("halpha_rayleigh",         r"H$\alpha$ 6563 Å",    "Rayleigh",
     "Reds",    True),
    ("radio_jy_sr",             "Radio 6 GHz",          r"Jy sr$^{-1}$",
     "Blues",   True),
    ("ir_mjy_sr",               r"IR 24 $\mu$m",        r"MJy sr$^{-1}$",
     "inferno", True),
]


def plot_all_bands(maps, title=None, dist_pc=135.0,
                   figsize=(14, 10), vmin_percentile=10.0,
                   save_path=None, show=True):
    """
    Plot all four synthetic emission maps in a 2×2 grid.

    Parameters
    ----------
    maps           : dict  Output of SyntheticMaps.compute_all().
    title          : str   Overall figure title.
    dist_pc        : float Source distance for arcsecond axis labelling.
    figsize        : tuple Figure size (width, height) in inches.
    vmin_percentile: float Percentile used to set lower colour scale limit.
    save_path      : str   If set, save figure to this path.
    show           : bool  Call plt.show() at the end.

    Returns
    -------
    fig, axes : matplotlib Figure and Axes array.
    """
    x_pc = maps["xvec_pc"]
    y_pc = maps["yvec_pc"]

    # Convert pc → arcsec at source distance
    pc_to_arcsec = 1.0 / dist_pc * (180.0 / np.pi * 3600.0)
    x_as = x_pc * pc_to_arcsec
    y_as = y_pc * pc_to_arcsec

    fig, axes = plt.subplots(2, 2, figsize=figsize, constrained_layout=True)
    axes = axes.ravel()

    for ax, (key, label, unit, cmap, log_scale) in zip(axes, BAND_CONFIG):
        data = maps[key]

        # Replace zeros / negatives with NaN for log scale
        if log_scale:
            data = data.copy()
            data[data <= 0] = np.nan

        vmin = np.nanpercentile(data, vmin_percentile)
        vmax = np.nanmax(data)
        if np.isnan(vmin) or vmin <= 0:
            vmin = vmax * 1e-4

        norm = mcolors.LogNorm(vmin=vmin, vmax=vmax) if log_scale else mcolors.Normalize(vmin=vmin, vmax=vmax)

        im = ax.pcolormesh(
            x_as, y_as, data,
            cmap=cmap, norm=norm, shading="nearest", rasterized=True,
        )
        cb = fig.colorbar(im, ax=ax, pad=0.02, fraction=0.046)
        cb.set_label(unit, fontsize=9)

        ax.set_xlabel("RA offset [arcsec]", fontsize=10)
        ax.set_ylabel("Dec offset [arcsec]", fontsize=10)
        ax.set_title(label, fontsize=11, fontweight="bold")
        ax.set_aspect("equal")
        ax.xaxis.set_minor_locator(AutoMinorLocator())
        ax.yaxis.set_minor_locator(AutoMinorLocator())

        # Mark star position
        ax.plot(0, 0, "*", color="white", markersize=8, markeredgecolor="k",
                markeredgewidth=0.5, zorder=10)

    if title:
        fig.suptitle(title, fontsize=13, fontweight="bold")

    if save_path:
        fig.savefig(save_path, dpi=150, bbox_inches="tight")
        print(f"Saved figure: {save_path}")

    if show:
        plt.show()

    return fig, axes


def plot_single(maps, key, label=None, unit=None, cmap="plasma",
                log_scale=True, dist_pc=135.0,
                figsize=(6, 5), contour_levels=None,
                save_path=None, show=True):
    """
    Plot a single emission map with optional contour overlay.

    Parameters
    ----------
    maps     : dict
    key      : str  Key in maps dict (e.g. 'xray_erg_cm2_s_arcsec2').
    contour_levels : array_like, optional
        Values at which to draw contours (in the same units as the map).
    """
    x_pc = maps["xvec_pc"]
    y_pc = maps["yvec_pc"]
    pc_to_arcsec = 1.0 / dist_pc * (180.0 / np.pi * 3600.0)
    x_as = x_pc * pc_to_arcsec
    y_as = y_pc * pc_to_arcsec

    data = maps[key].copy()
    if log_scale:
        data[data <= 0] = np.nan

    vmin = np.nanpercentile(data, 5)
    vmax = np.nanmax(data)
    if np.isnan(vmin) or vmin <= 0:
        vmin = vmax * 1e-4

    norm = mcolors.LogNorm(vmin=vmin, vmax=vmax) if log_scale else \
           mcolors.Normalize(vmin=vmin, vmax=vmax)

    fig, ax = plt.subplots(figsize=figsize, constrained_layout=True)
    im = ax.pcolormesh(x_as, y_as, data, cmap=cmap, norm=norm,
                       shading="nearest", rasterized=True)
    cb = fig.colorbar(im, ax=ax, pad=0.02)
    if unit:
        cb.set_label(unit)

    if contour_levels is not None:
        ax.contour(x_as, y_as, maps[key], levels=contour_levels,
                   colors="white", linewidths=0.8, alpha=0.7)

    ax.set_xlabel("RA offset [arcsec]")
    ax.set_ylabel("Dec offset [arcsec]")
    ax.set_aspect("equal")
    ax.plot(0, 0, "*", color="white", markersize=10, markeredgecolor="k", zorder=10)

    if label:
        ax.set_title(label, fontweight="bold")

    if save_path:
        fig.savefig(save_path, dpi=150, bbox_inches="tight")
        print(f"Saved: {save_path}")
    if show:
        plt.show()

    return fig, ax


def plot_emission_measure(maps, dist_pc=135.0, figsize=(6, 5),
                          save_path=None, show=True):
    """Plot the emission measure map EM = ∫ n_e n_p dl."""
    return plot_single(
        maps, key="emission_measure",
        label=r"Emission Measure  $\int n_e n_p \, dl$",
        unit=r"cm$^{-6}$ pc",
        cmap="viridis", log_scale=True,
        dist_pc=dist_pc, figsize=figsize,
        save_path=save_path, show=show,
    )


def plot_time_evolution(zarr_path, snap_indices, band_key="xray_erg_cm2_s_arcsec2",
                        inclination_deg=0.0, dist_pc=135.0, figsize=None,
                        save_path=None, show=True):
    """
    Panel plot showing the evolution of one band over multiple snapshots.

    Parameters
    ----------
    zarr_path    : str   Path to Zarr store.
    snap_indices : list  Snapshot indices to plot.
    band_key     : str   Which emission map to show.
    """
    from .maps import SyntheticMaps

    n = len(snap_indices)
    if figsize is None:
        figsize = (4 * n, 4)

    fig, axes = plt.subplots(1, n, figsize=figsize, constrained_layout=True)
    if n == 1:
        axes = [axes]

    # Determine common colour scale from first and last snap
    sm0 = SyntheticMaps(zarr_path, snap_idx=snap_indices[-1])
    maps0 = sm0.compute_all(inclination_deg=inclination_deg)
    vmax = np.nanmax(maps0[band_key])
    vmin = np.nanpercentile(maps0[band_key][maps0[band_key] > 0], 5)
    norm = mcolors.LogNorm(vmin=vmin, vmax=vmax)

    pc_to_as = 1.0 / dist_pc * (180.0 / np.pi * 3600.0)

    for ax, si in zip(axes, snap_indices):
        sm = SyntheticMaps(zarr_path, snap_idx=si)
        maps = sm.compute_all(inclination_deg=inclination_deg)
        data = maps[band_key].copy()
        data[data <= 0] = np.nan
        x_as = maps["xvec_pc"] * pc_to_as
        y_as = maps["yvec_pc"] * pc_to_as
        ax.pcolormesh(x_as, y_as, data, cmap="plasma", norm=norm,
                      shading="nearest", rasterized=True)
        ax.set_title(f"t = {maps['time_myr']:.3f} Myr", fontsize=9)
        ax.set_aspect("equal")
        ax.plot(0, 0, "*", color="white", ms=8, mec="k", zorder=10)
        ax.set_xlabel("RA [arcsec]")
        if ax == axes[0]:
            ax.set_ylabel("Dec [arcsec]")

    if save_path:
        fig.savefig(save_path, dpi=150, bbox_inches="tight")
        print(f"Saved: {save_path}")
    if show:
        plt.show()

    return fig, axes
