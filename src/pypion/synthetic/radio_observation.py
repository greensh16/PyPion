# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/radio_observation.py.
#!/usr/bin/env python3
"""Forward-model a synthetic 6-GHz map into a declared radio beam.

This performs image-plane beam convolution and a surface-brightness comparison.
It deliberately does not impersonate interferometric uv sampling. A paper-grade
VLA comparison should subsequently inject the sky model through the measured
uv coverage or an equivalent CASA simulation; that limitation is written into
every output report.
"""

from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path

os.environ.setdefault("MPLBACKEND", "Agg")

import matplotlib.pyplot as plt
import numpy as np
from scipy.signal import fftconvolve


ARCSEC_PER_RADIAN = 180.0 / math.pi * 3600.0


def gaussian_beam_solid_angle_sr(major_arcsec, minor_arcsec):
    if major_arcsec <= 0.0 or minor_arcsec <= 0.0:
        raise ValueError("beam axes must be positive")
    return (
        math.pi
        / (4.0 * math.log(2.0))
        * major_arcsec
        * minor_arcsec
        / ARCSEC_PER_RADIAN**2
    )


def _beam_kernel(major_pixels, minor_pixels, position_angle_deg):
    if major_pixels <= 0.0 or minor_pixels <= 0.0:
        raise ValueError("beam axes in pixels must be positive")
    sigma_major = major_pixels / (2.0 * math.sqrt(2.0 * math.log(2.0)))
    sigma_minor = minor_pixels / (2.0 * math.sqrt(2.0 * math.log(2.0)))
    radius = max(2, int(math.ceil(5.0 * max(sigma_major, sigma_minor))))
    y, x = np.mgrid[-radius : radius + 1, -radius : radius + 1]
    angle = math.radians(position_angle_deg)
    major_coordinate = x * math.cos(angle) + y * math.sin(angle)
    minor_coordinate = -x * math.sin(angle) + y * math.cos(angle)
    kernel = np.exp(
        -0.5
        * (
            (major_coordinate / sigma_major) ** 2
            + (minor_coordinate / sigma_minor) ** 2
        )
    )
    kernel /= np.sum(kernel)
    return kernel


def convolve_valid_map(values, valid, kernel):
    values = np.asarray(values, dtype=np.float64)
    valid = np.asarray(valid, dtype=bool)
    if values.shape != valid.shape:
        raise ValueError("radio map and footprint shapes differ")
    weights = fftconvolve(valid.astype(np.float64), kernel, mode="same")
    numerator = fftconvolve(np.where(valid, values, 0.0), kernel, mode="same")
    convolved = np.full_like(values, np.nan)
    supported = weights > 0.5
    convolved[supported] = numerator[supported] / weights[supported]
    return convolved, supported


def compare_radio_map(
    map_path,
    beam_major_arcsec,
    beam_minor_arcsec,
    beam_position_angle_deg,
    upper_limit_mjy_beam,
    distance_pc=135.0,
):
    if upper_limit_mjy_beam <= 0.0 or distance_pc <= 0.0:
        raise ValueError("upper limit and distance must be positive")
    map_path = Path(map_path)
    with np.load(map_path, allow_pickle=False) as archive:
        key = (
            "radio_jy_sr_background_subtracted"
            if "radio_jy_sr_background_subtracted" in archive
            else "radio_jy_sr"
        )
        radio = np.asarray(archive[key], dtype=np.float64)
        valid = (
            np.asarray(archive["valid_footprint"], dtype=bool)
            if "valid_footprint" in archive
            else np.isfinite(radio)
        )
        x_pc = np.asarray(archive["xvec_pc"], dtype=np.float64)
        y_pc = np.asarray(archive["yvec_pc"], dtype=np.float64)
    dx_pc = float(np.median(np.diff(x_pc)))
    dy_pc = float(np.median(np.diff(y_pc)))
    if not math.isclose(abs(dx_pc), abs(dy_pc), rel_tol=1.0e-5):
        raise ValueError("radio map pixels are not square")
    plate_scale_arcsec = abs(dx_pc) / distance_pc * ARCSEC_PER_RADIAN
    kernel = _beam_kernel(
        beam_major_arcsec / plate_scale_arcsec,
        beam_minor_arcsec / plate_scale_arcsec,
        beam_position_angle_deg,
    )
    smoothed_jy_sr, supported = convolve_valid_map(radio, valid, kernel)
    beam_sr = gaussian_beam_solid_angle_sr(beam_major_arcsec, beam_minor_arcsec)
    smoothed_mjy_beam = smoothed_jy_sr * beam_sr * 1.0e3
    positive = np.where(supported, np.maximum(smoothed_jy_sr, 0.0), 0.0)
    pixel_sr = (plate_scale_arcsec / ARCSEC_PER_RADIAN) ** 2
    peak = float(np.nanmax(smoothed_mjy_beam))
    return {
        "schema": "stellar-wind-radio-observation-comparison-v1",
        "map_path": str(map_path.resolve()),
        "map_key": key,
        "distance_pc": float(distance_pc),
        "plate_scale_arcsec_per_pixel": plate_scale_arcsec,
        "beam": {
            "major_arcsec": float(beam_major_arcsec),
            "minor_arcsec": float(beam_minor_arcsec),
            "position_angle_deg": float(beam_position_angle_deg),
            "solid_angle_sr": beam_sr,
        },
        "peak_mjy_beam": peak,
        "positive_integrated_flux_mjy": float(np.sum(positive) * pixel_sr * 1.0e3),
        "observational_upper_limit_mjy_beam": float(upper_limit_mjy_beam),
        "peak_to_upper_limit_ratio": peak / upper_limit_mjy_beam,
        "compatible_with_image_plane_upper_limit": peak <= upper_limit_mjy_beam,
        "uv_sampling_applied": False,
        "interpretation": (
            "Image-plane beam comparison only. Interferometric maximum recoverable "
            "scale, measured uv coverage, deconvolution, and correlated map noise are "
            "not applied and must be included before a definitive VLA claim."
        ),
        "_image": smoothed_mjy_beam,
        "_supported": supported,
        "_x_pc": x_pc,
        "_y_pc": y_pc,
    }


def _write_products(result, output_dir):
    output_dir.mkdir(parents=True, exist_ok=True)
    image = result.pop("_image")
    supported = result.pop("_supported")
    x_pc = result.pop("_x_pc")
    y_pc = result.pop("_y_pc")
    with (output_dir / "radio-observation-comparison.json").open(
        "w", encoding="utf-8"
    ) as handle:
        json.dump(result, handle, indent=2)
        handle.write("\n")
    np.savez_compressed(
        output_dir / "radio-observation-beam-map.npz",
        radio_mjy_beam=image,
        valid_footprint=supported,
        xvec_pc=x_pc,
        yvec_pc=y_pc,
    )
    fig, ax = plt.subplots(figsize=(8, 6), constrained_layout=True)
    plotted = ax.pcolormesh(
        x_pc,
        y_pc,
        np.where(supported, image, np.nan),
        shading="auto",
        cmap="inferno",
    )
    ax.contour(
        x_pc,
        y_pc,
        np.where(supported, image, np.nan),
        levels=[result["observational_upper_limit_mjy_beam"]],
        colors="cyan",
        linewidths=1.0,
    )
    ax.set(
        xlabel="sky x [pc]",
        ylabel="sky y [pc]",
        aspect="equal",
        title="Synthetic 6-GHz free-free map in the declared beam",
    )
    fig.colorbar(plotted, ax=ax, label="mJy beam$^{-1}$")
    fig.savefig(output_dir / "radio-observation-comparison.png", dpi=180)
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--map", required=True, type=Path)
    parser.add_argument("--beam-major-arcsec", required=True, type=float)
    parser.add_argument("--beam-minor-arcsec", required=True, type=float)
    parser.add_argument("--beam-position-angle-deg", type=float, default=0.0)
    parser.add_argument("--upper-limit-mjy-beam", required=True, type=float)
    parser.add_argument("--distance-pc", type=float, default=135.0)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()
    result = compare_radio_map(
        args.map,
        args.beam_major_arcsec,
        args.beam_minor_arcsec,
        args.beam_position_angle_deg,
        args.upper_limit_mjy_beam,
        args.distance_pc,
    )
    _write_products(result, args.output_dir.resolve())
    print(f"radio comparison products: {args.output_dir.resolve()}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
