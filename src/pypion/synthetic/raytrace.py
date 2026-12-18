# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/raytrace.py.
"""
Raytracing / line-of-sight projection engine.

For optically thin emission, the surface brightness is simply the
line-of-sight integral of the volumetric emissivity:

    I(x_sky, y_sky) = ∫ ε(r) dl   [erg cm⁻² s⁻¹ sr⁻¹]

Three projection modes:
  1. axis_project  — sum along one Cartesian axis (z, y, or x)
  2. rotate_project — rotate the volume by inclination angle θ, then project
  3. ray_cast      — explicit ray casting for arbitrary geometry (slower)

All functions work on numpy arrays in physical units (CGS or simulation units).
"""

import numpy as np
from scipy.ndimage import gaussian_filter
from scipy.ndimage import rotate as ndimage_rotate

PC_CM = 3.086e18   # cm per parsec


def axis_project(emissivity_3d, cell_size_cm, axis=2):
    """
    Project a 3D emissivity cube along a Cartesian axis.

    Integrates ε × dl along the specified axis, where dl = cell_size_cm.

    Parameters
    ----------
    emissivity_3d : ndarray, shape (nz, ny, nx)
        Volumetric emissivity **per steradian** [erg cm⁻³ s⁻¹ sr⁻¹], or the
        per-frequency equivalent.  Every function in `emission.py` returns this
        convention; the 1/4π is applied there, not here.
        Layout: z-major (z is axis 0, x is axis 2), matching the Zarr output.
    cell_size_cm  : float
        Physical cell size [cm].
    axis          : int
        Axis to integrate along.  Default 2 = x-axis (face-on view showing y-z).
        0 = z (bird's-eye, showing x-y plane).
        1 = y (showing x-z plane).

    Returns
    -------
    I : ndarray, shape (remaining two axes)
        Surface brightness [erg cm⁻² s⁻¹ sr⁻¹].
    """
    return emissivity_3d.sum(axis=axis) * cell_size_cm


def rotate_project(emissivity_3d, cell_size_cm,
                   inclination_deg=0.0, pa_deg=0.0,
                   reshape=True, origin_index=None):
    """
    Rotate the emissivity cube and project along the new z-axis.

    This simulates viewing the bow shock from an arbitrary direction.

    inclination_deg=0   → line of sight is along the simulation z-axis
                          (bow shock in the plane of the sky)
    inclination_deg=90  → line of sight is along the simulation x-axis
                          (star moving away from / toward observer)

    Parameters
    ----------
    emissivity_3d   : ndarray, shape (nz, ny, nx)
        Volumetric emissivity, z-major layout.
    cell_size_cm    : float
        Physical cell size [cm].
    inclination_deg : float
        Angle between ISM flow direction (x) and plane of sky [degrees].
        0° = flow in plane of sky (face-on bow shock).
        90° = flow along line of sight.
    pa_deg          : float
        Position-angle rotation in the final sky plane [degrees].
    reshape         : bool
        If True, allow scipy to expand the array to avoid clipping.
    origin_index    : tuple or None
        Stellar cell index in array order (z, y, x).  When rotating, the cube
        is padded asymmetrically so this point lies at the rotation centre.

    Returns
    -------
    I : ndarray (2D)
        Projected surface brightness [erg cm⁻² s⁻¹ sr⁻¹].
    """
    vol = emissivity_3d.copy().astype(np.float64)
    if vol.ndim != 3:
        raise ValueError("emissivity_3d must be a three-dimensional array")
    if not np.isfinite([inclination_deg, pa_deg]).all():
        raise ValueError("viewing angles must be finite")

    rotating = inclination_deg != 0.0 or pa_deg != 0.0
    input_sum = vol.sum(dtype=np.float64)
    if rotating and origin_index is not None:
        if len(origin_index) != 3:
            raise ValueError("origin_index must contain (z, y, x)")
        pads = []
        for n, origin in zip(vol.shape, origin_index):
            origin = int(origin)
            if not 0 <= origin < n:
                raise ValueError("origin_index lies outside emissivity_3d")
            radius = max(origin, n - 1 - origin)
            pads.append((radius - origin, radius - (n - 1 - origin)))
        vol = np.pad(vol, pads, mode="constant", constant_values=0.0)

    # Rotate in the x-z plane by inclination_deg
    # (tilt the ISM flow direction toward/away from observer)
    if inclination_deg != 0.0:
        # scipy rotate: axes=(0,2) rotates in z-x plane, i.e. tilts x toward z
        vol = ndimage_rotate(vol, inclination_deg, axes=(0, 2),
                             reshape=reshape, order=1, prefilter=False)

    # Position angle is a sky-plane rotation after inclination.  The line of
    # sight is array axis 0, so the sky plane is (y, x) = axes (1, 2).
    if pa_deg != 0.0:
        vol = ndimage_rotate(vol, pa_deg, axes=(1, 2),
                             reshape=reshape, order=1, prefilter=False)

    # Linear interpolation is not exactly conservative. Emissivity is
    # non-negative, so a single global correction restores the volume integral
    # without changing morphology or surface-brightness ratios.
    if rotating and input_sum > 0.0:
        rotated_sum = vol.sum(dtype=np.float64)
        if rotated_sum > 0.0:
            vol *= input_sum / rotated_sum

    # Project along axis 0 (the z-axis after rotation)
    return axis_project(vol, cell_size_cm, axis=0)


def apply_beam(image_2d, beam_fwhm_pixels):
    """
    Convolve a projected image with a Gaussian beam (telescope PSF).

    Parameters
    ----------
    image_2d         : ndarray (2D)
        Surface brightness map.
    beam_fwhm_pixels : float
        FWHM of the Gaussian beam in pixels.
        Convert arcseconds to pixels: pixels = arcsec / plate_scale_arcsec_per_pixel.

    Returns
    -------
    smoothed : ndarray (2D)
    """
    sigma = beam_fwhm_pixels / (2.0 * np.sqrt(2.0 * np.log(2.0)))
    return gaussian_filter(image_2d, sigma=sigma)


def surface_brightness_sr_to_arcsec2(I_sr):
    """
    Convert surface brightness from per-steradian to per-arcsec².

    1 sr = (180/π × 3600)² arcsec² ≈ 4.254e10 arcsec²

    Parameters
    ----------
    I_sr : array
        Surface brightness [erg cm⁻² s⁻¹ sr⁻¹].

    Returns
    -------
    I_arcsec2 : array
        Surface brightness [erg cm⁻² s⁻¹ arcsec⁻²].
    """
    ARCSEC_PER_SR = (180.0 / np.pi * 3600.0) ** 2   # ≈ 4.254e10
    return I_sr / ARCSEC_PER_SR


def emission_measure_map(n_e_3d, n_p_3d, cell_size_cm, axis=2):
    """
    Compute the emission measure  EM = ∫ n_e n_p dl  [cm⁻⁶ pc].

    Useful as a diagnostic to compare with X-ray / Hα surface brightness.

    Parameters
    ----------
    n_e_3d, n_p_3d : ndarray, shape (nz, ny, nx)
        Electron and proton number densities [cm⁻³].
    cell_size_cm   : float
    axis           : int  Projection axis (default 2 = x).

    Returns
    -------
    EM : ndarray (2D)  [cm⁻⁶ pc]
    """
    em_vol = n_e_3d * n_p_3d  # cm⁻⁶
    return axis_project(em_vol, cell_size_cm, axis=axis) / PC_CM
