# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/synthetic.py.
"""
High-level interface: load a simulation snapshot and produce synthetic maps.

Usage
-----
    from pypion.synthetic import SyntheticMaps
    sm = SyntheticMaps("stellar-wind.zarr", snap_idx=-1)
    maps = sm.compute_all(inclination_deg=45.0)
    sm.save_fits(maps, "snap200_45deg.fits")

or from the command line:
    python -m pypion.synthetic --zarr stellar-wind.zarr --snap -1 --inc 45

Snapshots are read with `pypion.StellarWindData` (needs the ``zarr`` extra).
Projection needs a uniform grid, so only level 0 (the full grid) is used.
"""

import argparse
from pathlib import Path

import numpy as np

from ..stellar_wind import StellarWindData

from .emission import (
    PC_CM,
    emissivity_halpha,
    emissivity_ir_24um,
    emissivity_radio_ff,
    emissivity_xray,
    number_densities,
)
from .raytrace import (
    apply_beam,
    axis_project,
    rotate_project,
    surface_brightness_sr_to_arcsec2,
)

# ── Unit conversion factors ────────────────────────────────────────────────────
# Hα Rayleigh: 1 R = 10^6 / (4π) photons cm⁻² s⁻¹ sr⁻¹
# Hα photon energy at 6563 Å: E = hc/λ = 3.03e-12 erg
HALPHA_PHOTON_ERG = 3.03e-12
RAYLEIGH = 1e6 / (4.0 * np.pi) * HALPHA_PHOTON_ERG   # erg cm⁻² s⁻¹ sr⁻¹ per Rayleigh

# Radio: 1 Jy = 10^-23 erg cm⁻² s⁻¹ Hz⁻¹ sr⁻¹ (per steradian, NOT per beam)
JY = 1e-23

# IR: 1 MJy/sr = 10^-17 erg cm⁻² s⁻¹ Hz⁻¹ sr⁻¹
MJY_SR = 1e-17


class SyntheticMaps:
    """
    Load a simulation snapshot and compute synthetic emission maps.

    Pass a stellar-wind Zarr store path, or use `SyntheticMaps.from_pion`
    for 3D PION Silo snapshots.

    Parameters
    ----------
    zarr_path   : str or Path
        Path to the Zarr store (e.g. ``../stellar-wind.zarr``).
    snap_idx    : int
        Snapshot index.  -1 = last snapshot.
    config_path : deprecated
        Ignored. Provenance is read from the immutable Zarr root attributes.
    """

    def __init__(
        self,
        zarr_path=None,
        snap_idx=-1,
        config_path=None,
        xray_response_table=None,
        xray_channel="unabsorbed",
        *,
        reader=None,
    ):
        if reader is None:
            self.zarr_path = Path(zarr_path)
            reader = StellarWindData(self.zarr_path, snapshot=snap_idx)
        else:
            self.zarr_path = None
        self.reader = reader
        self.xray_response = None
        self.xray_channel = xray_channel
        if xray_response_table is not None:
            from .xray_response import XrayResponseTable

            self.xray_response = XrayResponseTable(xray_response_table)
            self.xray_model_metadata = self.xray_response.provenance(xray_channel)
        else:
            self.xray_model_metadata = {
                "kind": "hydrogen_helium_freefree_continuum_proxy",
                "energy_band_kev": [0.3, 2.0],
            }

        self.root_attrs = self.reader.attrs
        self.config = self.reader.config
        self.derived = self.reader.derived
        photoionized = self.config.get("photoionized_thermal", {})
        if photoionized.get("enabled", False):
            self.hydrogen_mass_fraction = float(
                photoionized["hydrogen_mass_fraction"]
            )
            self.helium_to_hydrogen_number_ratio = float(
                photoionized["helium_to_hydrogen_number_ratio"]
            )
            self.composition_source = "photoionized_thermal"
        else:
            self.hydrogen_mass_fraction = 1.0
            self.helium_to_hydrogen_number_ratio = 0.0
            self.composition_source = "legacy_pure_hydrogen"
        composition = getattr(self.reader, "composition", None)
        if composition:
            self.hydrogen_mass_fraction = composition["hydrogen_mass_fraction"]
            self.helium_to_hydrogen_number_ratio = composition[
                "helium_to_hydrogen_number_ratio"
            ]
            self.composition_source = composition["source"]

        # Coordinate vectors of the full grid (level 0)
        self.x_pc, self.y_pc, self.z_pc = self.reader.coordinates()
        self.times_myr = self.reader.times_myr()  # (n_snap,)
        self.completed_snapshots = self.reader.snapshots
        snap_idx = self.reader.snapshot

        # Cell size in cm
        dx_pc = self.x_pc[1] - self.x_pc[0]
        self.cell_size_cm = float(dx_pc) * PC_CM

        print(f"Cell size: {dx_pc:.4f} pc = {self.cell_size_cm:.3e} cm")

        star_index = self.derived.get("star_index")
        if star_index is None or len(star_index) != 3:
            raise ValueError("Zarr provenance is missing derived.star_index")
        self.star_index_zyx = tuple(int(v) for v in reversed(star_index))
        star_position = self.derived.get("star_position_pc", [0.0, 0.0, 0.0])
        self.star_position_pc = tuple(float(v) for v in star_position)

        # 3D coordinate grids (nz, ny, nx), z-major
        ZZ, YY, XX = np.meshgrid(self.z_pc, self.y_pc, self.x_pc, indexing="ij")
        self.XX_pc = XX
        self.YY_pc = YY
        self.ZZ_pc = ZZ
        self._load_snapshot_fields(snap_idx)

    @classmethod
    def from_pion(
        cls,
        snapshots,
        snap_idx=-1,
        *,
        level=0,
        backend="silo",
        wind_tracer="Tr000_WIND",
        star_position_pc=None,
        ambient_density=None,
        ambient_temperature=None,
        mu=None,
        xray_response_table=None,
        xray_channel="unabsorbed",
    ):
        """Compute maps from 3D PION snapshots.

        `snapshots` is one snapshot (a primary filename, or the list of level
        files that `ReadData` takes) or a time series as returned by
        `batch_silos`; `snap_idx` selects one of them. Maps use one uniform
        refinement `level` (0 is the whole domain).

        PION snapshots carry no stellar-wind provenance, so:

        - the star (the rotation origin and the dust-heating source) is at
          `star_position_pc`, or else at the header's ``NG_centre``;
        - `prepare_observational_maps` needs `ambient_density` (g cm-3) and
          `ambient_temperature` (K) to subtract the uniform ISM;
        - without a ``Temperature`` field, pass the mean molecular weight `mu`
          to derive the temperature from pressure and density;
        - the dust map uses the `wind_tracer` field and is NaN without it.

        The H and He mass fractions come from the header when PION wrote them.
        """
        from .pion_source import PionSnapshots

        reader = PionSnapshots(
            snapshots,
            snap_idx,
            level=level,
            backend=backend,
            wind_tracer=wind_tracer,
            star_position_pc=star_position_pc,
            ambient_density=ambient_density,
            ambient_temperature=ambient_temperature,
            mu=mu,
        )
        return cls(
            xray_response_table=xray_response_table,
            xray_channel=xray_channel,
            reader=reader,
        )

    def _load_snapshot_fields(self, snap_idx, announce=True):
        """Load one completed snapshot into this reusable projection object."""

        snap_idx = int(snap_idx)
        if snap_idx not in self.completed_snapshots:
            raise IndexError(f"snapshot {snap_idx} has not been written")
        self.snap_idx = snap_idx
        self.time_myr = float(self.times_myr[snap_idx])
        if announce:
            print(
                f"Loaded snapshot {snap_idx} ({self.completed_snapshots.size} completed)  "
                f"t = {self.time_myr:.3f} Myr"
            )
            print("Reading density …")
        self.density = self.reader.read_field("density", snapshot=snap_idx)
        if announce:
            print("Reading temperature …")
        self.temperature = self.reader.read_field("temperature", snapshot=snap_idx)
        if "wind_fraction" not in self.reader.fields():
            self.wind_fraction = None
            if announce:
                print(
                    "Wind-material tracer absent; the IR dust map will be NaN."
                )
        else:
            if announce:
                print("Reading wind-material tracer …")
            try:
                self.wind_fraction = self.reader.read_field("wind_fraction", snapshot=snap_idx)
            except KeyError:
                self.wind_fraction = None
                if announce:
                    print("Wind-material tracer absent; the dust map will be NaN.")

    # ── Emissivity computation ────────────────────────────────────────────────

    # All four return emissivity per steradian, so that the line-of-sight
    # integral in raytrace is a surface brightness in erg cm⁻² s⁻¹ sr⁻¹ and the
    # per-steradian unit conversions below are dimensionally correct.

    def emissivity_xray(self):
        """Soft X-ray (0.3–2 keV) emissivity [erg cm⁻³ s⁻¹ sr⁻¹]."""
        if self.xray_response is not None:
            return self.xray_response.volume_emissivity(
                self.density,
                self.temperature,
                channel=self.xray_channel,
                hydrogen_mass_fraction=self.hydrogen_mass_fraction,
                helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
            )
        return emissivity_xray(
            self.density.copy(),
            self.temperature.copy(),
            hydrogen_mass_fraction=self.hydrogen_mass_fraction,
            helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
        )

    def emissivity_halpha(self):
        """Hα emissivity [erg cm⁻³ s⁻¹ sr⁻¹]."""
        return emissivity_halpha(
            self.density.copy(),
            self.temperature.copy(),
            hydrogen_mass_fraction=self.hydrogen_mass_fraction,
            helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
        )

    def emissivity_radio(self, nu_hz=6e9):
        """Free-free radio emissivity [erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹]."""
        return emissivity_radio_ff(
            self.density.copy(),
            self.temperature.copy(),
            nu_hz=nu_hz,
            hydrogen_mass_fraction=self.hydrogen_mass_fraction,
            helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
        )

    def emissivity_ir(self):
        """24 μm IR dust emissivity [erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹]."""
        if self.wind_fraction is None:
            raise ValueError(
                "this store predates the wind-material tracer; regenerate it before computing dust emission"
            )
        return emissivity_ir_24um(
            self.density.copy(), self.temperature.copy(),
            self.XX_pc, self.YY_pc, self.ZZ_pc,
            self.wind_fraction,
            star_pos_pc=self.star_position_pc,
        )

    # ── Map production ────────────────────────────────────────────────────────

    def _project_volume(self, emissivity, inclination_deg, pa_deg, projection_axis):
        if projection_axis is not None:
            return axis_project(emissivity, self.cell_size_cm, axis=projection_axis)
        return rotate_project(
            emissivity,
            self.cell_size_cm,
            inclination_deg=inclination_deg,
            pa_deg=pa_deg,
            origin_index=self.star_index_zyx,
        )

    def _assemble_maps(
        self,
        projected,
        inclination_deg,
        pa_deg,
        projection_axis,
        beam_fwhm_arcsec,
        metadata=None,
    ):
        if beam_fwhm_arcsec is not None:
            plate_scale = self._plate_scale_arcsec_per_pixel()
            fwhm_pix = beam_fwhm_arcsec / plate_scale
            print(f"Applying {beam_fwhm_arcsec}\" beam ({fwhm_pix:.1f} pixels) …")
            for key in projected:
                projected[key] = apply_beam(projected[key], fwhm_pix)

        xvec, yvec = self._sky_coordinates(
            projected["xray"].shape, projection_axis, inclination_deg, pa_deg
        )
        maps = {
            "xray_erg_cm2_s_sr": projected["xray"],
            "xray_erg_cm2_s_arcsec2": surface_brightness_sr_to_arcsec2(
                projected["xray"]
            ),
            "halpha_erg_cm2_s_sr": projected["halpha"],
            "halpha_rayleigh": projected["halpha"] / RAYLEIGH,
            "radio_erg_cm2_s_Hz_sr": projected["radio"],
            "radio_jy_sr": projected["radio"] / JY,
            "ir_erg_cm2_s_sr": projected["ir"],
            "ir_mjy_sr": projected["ir"] / MJY_SR,
            "emission_measure": projected["emission_measure"] / PC_CM,
            "xvec_pc": xvec,
            "yvec_pc": yvec,
            "inclination_deg": inclination_deg,
            "position_angle_deg": pa_deg,
            "time_myr": self.time_myr,
            "xray_model": self.xray_model_metadata,
        }
        if metadata:
            maps.update(metadata)
        return maps

    def projected_domain_depth(
        self, inclination_deg=0.0, pa_deg=0.0, projection_axis=None
    ):
        """Return the line-of-sight path length through the Cartesian domain."""

        occupancy = np.ones(self.density.shape, dtype=np.float32)
        return self._project_volume(
            occupancy, inclination_deg, pa_deg, projection_axis
        )

    def prepare_observational_maps(
        self,
        maps,
        projected_depth=None,
        footprint_threshold_cells=0.5,
        crop=True,
    ):
        """Subtract uniform-ISM emission and crop to the valid projection.

        The background is calculated from the configured ambient density and
        temperature, then multiplied by the projected domain depth.  This
        removes the uniform emitting ISM without confusing reduced path length
        at a rotated box edge for astrophysical structure.
        """

        if footprint_threshold_cells <= 0.0:
            raise ValueError("footprint_threshold_cells must be positive")
        if projected_depth is None:
            projected_depth = self.projected_domain_depth(
                maps["inclination_deg"], maps.get("position_angle_deg", 0.0)
            )
        projected_depth = np.asarray(projected_depth, dtype=np.float64)
        expected_shape = np.asarray(maps["halpha_rayleigh"]).shape
        if projected_depth.shape != expected_shape:
            raise ValueError("projected depth does not match the synthetic maps")

        rho_ism = float(self.derived.get("rho_ism_gcm3", np.nan))
        t_ism = float(self.config.get("t_ism_k", np.nan))
        if not np.isfinite(rho_ism) or rho_ism <= 0.0:
            raise ValueError("Zarr provenance is missing a positive ambient density")
        if not np.isfinite(t_ism) or t_ism <= 0.0:
            raise ValueError("Zarr provenance is missing a positive ambient temperature")

        scalar_rho = np.asarray([rho_ism], dtype=np.float64)
        scalar_temperature = np.asarray([t_ism], dtype=np.float64)
        halpha_emissivity = float(
            emissivity_halpha(
                scalar_rho,
                scalar_temperature,
                hydrogen_mass_fraction=self.hydrogen_mass_fraction,
                helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
            )[0]
        )
        radio_emissivity = float(
            emissivity_radio_ff(
                scalar_rho,
                scalar_temperature,
                nu_hz=6e9,
                hydrogen_mass_fraction=self.hydrogen_mass_fraction,
                helium_to_hydrogen_number_ratio=self.helium_to_hydrogen_number_ratio,
            )[0]
        )
        halpha_background = projected_depth * halpha_emissivity / RAYLEIGH
        radio_background = projected_depth * radio_emissivity / JY
        valid = projected_depth > footprint_threshold_cells * self.cell_size_cm
        if not np.any(valid):
            raise ValueError("projection footprint is empty")

        prepared = dict(maps)
        prepared.update(
            {
                "valid_footprint": valid,
                "projected_domain_depth_cm": projected_depth,
                "halpha_ambient_rayleigh": halpha_background,
                "radio_ambient_jy_sr": radio_background,
                "halpha_rayleigh_background_subtracted": (
                    np.asarray(maps["halpha_rayleigh"]) - halpha_background
                ),
                "radio_jy_sr_background_subtracted": (
                    np.asarray(maps["radio_jy_sr"]) - radio_background
                ),
                "ambient_background": {
                    "density_g_cm3": rho_ism,
                    "temperature_k": t_ism,
                    "composition_source": self.composition_source,
                    "hydrogen_mass_fraction": self.hydrogen_mass_fraction,
                    "helium_to_hydrogen_number_ratio": self.helium_to_hydrogen_number_ratio,
                    "halpha_emissivity_erg_cm3_s_sr": halpha_emissivity,
                    "radio_emissivity_erg_cm3_s_hz_sr": radio_emissivity,
                    "footprint_threshold_cells": footprint_threshold_cells,
                },
            }
        )
        if not crop:
            return prepared

        rows, columns = np.nonzero(valid)
        y_slice = slice(int(rows.min()), int(rows.max()) + 1)
        x_slice = slice(int(columns.min()), int(columns.max()) + 1)
        full_shape = valid.shape
        for key, value in tuple(prepared.items()):
            if isinstance(value, np.ndarray) and value.shape == full_shape:
                prepared[key] = value[y_slice, x_slice]
        prepared["xvec_pc"] = np.asarray(prepared["xvec_pc"])[x_slice]
        prepared["yvec_pc"] = np.asarray(prepared["yvec_pc"])[y_slice]
        prepared["projection_crop"] = {
            "full_shape": list(full_shape),
            "y_index_bounds": [y_slice.start, y_slice.stop],
            "x_index_bounds": [x_slice.start, x_slice.stop],
        }
        return prepared

    def compute_all(self, inclination_deg=0.0, pa_deg=0.0,
                    beam_fwhm_arcsec=None, projection_axis=None):
        """
        Compute synthetic surface brightness maps for all four bands.

        Parameters
        ----------
        inclination_deg : float
            Inclination of the ISM flow direction from the plane of sky [deg].
            0° = flow in plane of sky (default).
            45° matches one of the Green et al. (2022) simulations.
        pa_deg          : float
            Position angle rotation [deg].
        beam_fwhm_arcsec : float or None
            If set, convolve with a Gaussian beam of this FWHM [arcsec].
        projection_axis : int or None
            If set (0, 1, or 2), use simple axis-aligned projection instead of rotation.

        Returns
        -------
        maps : dict with keys:
            'xray_erg_cm2_s_sr'    — X-ray surface brightness
            'xray_erg_cm2_s_arcsec2' — converted to arcsec⁻²
            'halpha_erg_cm2_s_sr'  — Hα surface brightness
            'halpha_rayleigh'      — in Rayleigh
            'radio_erg_cm2_s_Hz_sr' — 6 GHz surface brightness
            'radio_jy_sr'          — in Jy/sr
            'ir_erg_cm2_s_sr'      — 24 μm surface brightness
            'ir_mjy_sr'            — in MJy/sr
            'emission_measure'     — EM = ∫ n_e n_p dl [cm⁻⁶ pc]
            'xvec_pc', 'yvec_pc'   — sky-plane coordinate vectors [pc]
            'inclination_deg', 'time_myr'
        """
        if projection_axis not in (None, 0, 1, 2):
            raise ValueError("projection_axis must be None, 0, 1, or 2")
        if beam_fwhm_arcsec is not None and beam_fwhm_arcsec <= 0.0:
            raise ValueError("beam_fwhm_arcsec must be positive")

        print("Computing X-ray emissivity …")
        eps_x = self.emissivity_xray()
        I_x = self._project_volume(eps_x, inclination_deg, pa_deg, projection_axis)
        del eps_x

        print("Computing Hα emissivity …")
        eps_ha = self.emissivity_halpha()
        I_ha = self._project_volume(eps_ha, inclination_deg, pa_deg, projection_axis)
        del eps_ha

        print("Computing radio emissivity …")
        eps_r = self.emissivity_radio()
        I_r = self._project_volume(eps_r, inclination_deg, pa_deg, projection_axis)
        del eps_r

        if self.wind_fraction is None:
            print("No wind-material tracer: the IR dust map is NaN.")
            I_ir = np.full_like(I_x, np.nan, dtype=np.float64)
        else:
            print("Computing IR emissivity …")
            eps_ir = self.emissivity_ir()
            I_ir = self._project_volume(eps_ir, inclination_deg, pa_deg, projection_axis)
            del eps_ir

        # Emission measure
        n_e, n_p = number_densities(
            self.density,
            self.hydrogen_mass_fraction,
            self.helium_to_hydrogen_number_ratio,
        )
        em = n_e * n_p
        del n_e, n_p
        I_em = self._project_volume(em, inclination_deg, pa_deg, projection_axis)
        del em

        return self._assemble_maps(
            {
                "xray": I_x,
                "halpha": I_ha,
                "radio": I_r,
                "ir": I_ir,
                "emission_measure": I_em,
            },
            inclination_deg,
            pa_deg,
            projection_axis,
            beam_fwhm_arcsec,
        )

    def compute_time_average(
        self,
        snapshot_indices,
        inclination_deg=0.0,
        pa_deg=0.0,
        beam_fwhm_arcsec=None,
        projection_axis=None,
    ):
        """Project emissivity averaged over a sequence of completed snapshots.

        Averaging the three-dimensional emissivity before projection is both
        memory bounded and mathematically equivalent to averaging optically
        thin maps under a fixed viewing geometry.  It also reduces an
        arbitrary-angle late-time average to one rotation per band.
        """

        if projection_axis not in (None, 0, 1, 2):
            raise ValueError("projection_axis must be None, 0, 1, or 2")
        if beam_fwhm_arcsec is not None and beam_fwhm_arcsec <= 0.0:
            raise ValueError("beam_fwhm_arcsec must be positive")
        snapshots = [int(value) for value in snapshot_indices]
        if not snapshots:
            raise ValueError("snapshot_indices must not be empty")
        if len(set(snapshots)) != len(snapshots):
            raise ValueError("snapshot_indices must not contain duplicates")
        missing = [value for value in snapshots if value not in self.completed_snapshots]
        if missing:
            raise IndexError(f"snapshots have not been written: {missing}")

        means = {}
        volume_totals = {
            "xray": [],
            "halpha": [],
            "radio": [],
            "ir": [],
            "emission_measure": [],
        }
        times = []
        for count, snap in enumerate(snapshots, 1):
            self._load_snapshot_fields(snap, announce=False)
            times.append(self.time_myr)
            print(
                f"Accumulating late-time emissivity {count}/{len(snapshots)}: "
                f"snapshot {snap}, t={self.time_myr:.6g} Myr",
                flush=True,
            )
            producers = (
                ("xray", self.emissivity_xray),
                ("halpha", self.emissivity_halpha),
                ("radio", self.emissivity_radio),
                ("ir", self.emissivity_ir),
            )
            for key, producer in producers:
                if key == "ir" and self.wind_fraction is None:
                    continue
                emissivity = producer()
                volume_totals[key].append(float(np.sum(emissivity, dtype=np.float64)))
                if key not in means:
                    means[key] = np.asarray(emissivity, dtype=np.float64)
                else:
                    means[key] += (emissivity - means[key]) / count
                del emissivity
            n_e, n_p = number_densities(
                self.density,
                self.hydrogen_mass_fraction,
                self.helium_to_hydrogen_number_ratio,
            )
            emissivity = n_e * n_p
            del n_e, n_p
            volume_totals["emission_measure"].append(
                float(np.sum(emissivity, dtype=np.float64))
            )
            if "emission_measure" not in means:
                means["emission_measure"] = np.asarray(emissivity, dtype=np.float64)
            else:
                means["emission_measure"] += (
                    emissivity - means["emission_measure"]
                ) / count
            del emissivity

        projected = {}
        if 0 < len(volume_totals["ir"]) < len(snapshots):
            raise ValueError("the wind-material tracer is missing from some snapshots")
        for key in ("xray", "halpha", "radio", "ir", "emission_measure"):
            if key not in means:
                continue
            print(f"Projecting late-time mean {key} emissivity …", flush=True)
            projected[key] = self._project_volume(
                means.pop(key), inclination_deg, pa_deg, projection_axis
            )
        if "ir" not in projected:
            projected["ir"] = np.full_like(projected["xray"], np.nan, dtype=np.float64)

        variability = {}
        for key, values in volume_totals.items():
            if not values:
                continue
            values = np.asarray(values, dtype=np.float64)
            mean = float(np.mean(values))
            variability[key] = {
                "mean_volume_sum": mean,
                "standard_deviation_volume_sum": float(np.std(values)),
                "fractional_standard_deviation": (
                    float(np.std(values) / abs(mean)) if mean != 0.0 else None
                ),
            }
        return self._assemble_maps(
            projected,
            inclination_deg,
            pa_deg,
            projection_axis,
            beam_fwhm_arcsec,
            metadata={
                "time_myr": float(np.mean(times)),
                "time_range_myr": np.asarray([min(times), max(times)]),
                "snapshot_indices": np.asarray(snapshots, dtype=np.int64),
                "sample_count": len(snapshots),
                "volume_sum_variability": variability,
            },
        )

    def _sky_coordinates(self, image_shape, projection_axis, inclination_deg, pa_deg):
        """Coordinate vectors matching the projected array axes, star-centred."""
        sx, sy, sz = self.star_position_pc
        if projection_axis == 0 or (
            projection_axis is None and inclination_deg == 0.0 and pa_deg == 0.0
        ):
            return self.x_pc - sx, self.y_pc - sy
        if projection_axis == 1:
            return self.x_pc - sx, self.z_pc - sz
        if projection_axis == 2:
            return self.y_pc - sy, self.z_pc - sz
        dx_pc = self.cell_size_cm / PC_CM
        ny, nx = image_shape
        return (
            (np.arange(nx) - (nx - 1) / 2.0) * dx_pc,
            (np.arange(ny) - (ny - 1) / 2.0) * dx_pc,
        )

    def _plate_scale_arcsec_per_pixel(self, dist_pc=135.0):
        """Arcseconds per pixel at the given distance."""
        dx_rad = (self.x_pc[1] - self.x_pc[0]) / dist_pc
        return np.degrees(dx_rad) * 3600.0

    # ── FITS output (requires astropy) ────────────────────────────────────────

    def save_fits(self, maps, output_path, dist_pc=135.0):
        """
        Save all maps to a multi-extension FITS file.

        Requires astropy.

        Parameters
        ----------
        maps        : dict  Output of compute_all().
        output_path : str   Output .fits filename.
        dist_pc     : float Source distance [pc] for WCS.
        """
        try:
            from astropy.io import fits
        except ImportError:
            print("astropy not installed.  Skipping FITS output.")
            return

        plate_arcsec = self._plate_scale_arcsec_per_pixel(dist_pc=dist_pc)

        hdulist = [fits.PrimaryHDU()]
        band_info = {
            "xray_erg_cm2_s_arcsec2": ("XRAY_SOFT", "erg/cm2/s/arcsec2", "X-ray 0.3-2 keV"),
            "halpha_rayleigh_background_subtracted": (
                "HALPHA",
                "Rayleigh",
                "Halpha 6563A, uniform ambient subtracted",
            ),
            "radio_jy_sr_background_subtracted": (
                "RADIO_6GHZ",
                "Jy/sr",
                "Radio 6 GHz free-free, uniform ambient subtracted",
            ),
            "ir_mjy_sr": ("IR_24UM", "MJy/sr", "IR 24 micron dust"),
            "emission_measure": ("EM", "cm-6 pc", "Emission measure"),
        }
        for key, (extname, unit, comment) in band_info.items():
            source_key = key
            if source_key not in maps:
                source_key = {
                    "halpha_rayleigh_background_subtracted": "halpha_rayleigh",
                    "radio_jy_sr_background_subtracted": "radio_jy_sr",
                }.get(key, key)
            data = np.asarray(maps[source_key], dtype=np.float32)
            if "valid_footprint" in maps and maps["valid_footprint"].shape == data.shape:
                data = np.where(maps["valid_footprint"], data, np.nan)
            hdr = fits.Header()
            hdr["EXTNAME"]  = extname
            hdr["BUNIT"]    = unit
            hdr["COMMENT"]  = comment
            hdr["INCL_DEG"] = maps["inclination_deg"]
            hdr["TIME_MYR"] = maps["time_myr"]
            # Simple WCS
            hdr["CTYPE1"] = "RA---TAN"
            hdr["CTYPE2"] = "DEC--TAN"
            hdr["CRPIX1"] = int(np.argmin(np.abs(maps["xvec_pc"]))) + 1
            hdr["CRPIX2"] = int(np.argmin(np.abs(maps["yvec_pc"]))) + 1
            hdr["CRVAL1"] = 0.0
            hdr["CRVAL2"] = 0.0
            hdr["CDELT1"] = -plate_arcsec / 3600.0   # deg/pixel
            hdr["CDELT2"] =  plate_arcsec / 3600.0
            hdulist.append(fits.ImageHDU(data=data, header=hdr))

        fits.HDUList(hdulist).writeto(output_path, overwrite=True)
        print(f"Saved FITS: {output_path}")


# ── CLI ───────────────────────────────────────────────────────────────────────

def main():
    parser = argparse.ArgumentParser(
        description="Produce synthetic emission maps from a stellar-wind Zarr store "
        "or 3D PION Silo snapshots."
    )
    parser.add_argument("--zarr",    default="stellar-wind.zarr",
                        help="Path to Zarr store")
    parser.add_argument("--snap",    type=int, default=-1,
                        help="Snapshot index (-1 = last)")
    parser.add_argument("--inc",     type=float, default=0.0,
                        help="Inclination angle [deg]")
    parser.add_argument("--pa",      type=float, default=0.0,
                        help="Position angle [deg]")
    parser.add_argument("--beam",    type=float, default=None,
                        help="Gaussian beam FWHM [arcsec]")
    parser.add_argument("--xray-response-table", type=Path,
                        help="validated APEC/response NPZ table")
    parser.add_argument("--xray-channel", default="unabsorbed",
                        help="channel stored in the X-ray response table")
    parser.add_argument("--output",  default=None,
                        help="Output FITS filename (optional)")
    parser.add_argument("--plot",    action="store_true",
                        help="Show matplotlib figure")
    pion = parser.add_argument_group("PION snapshots (instead of --zarr)")
    pion.add_argument("--pion", nargs="+", metavar="FILE",
                      help="Level files of one 3D PION snapshot (or its primary file)")
    pion.add_argument("--level", type=int, default=0,
                      help="Refinement level to project (0 = whole domain)")
    pion.add_argument("--backend", choices=("silo", "rusilo"), default="silo",
                      help="Silo reader")
    pion.add_argument("--wind-tracer", default="Tr000_WIND",
                      help="Passive wind tracer used for the dust map")
    pion.add_argument("--star", nargs=3, type=float, metavar=("X", "Y", "Z"),
                      help="Star position [pc] (default: header NG_centre)")
    pion.add_argument("--mu", type=float,
                      help="Mean molecular weight, to derive T when there is no Temperature field")
    args = parser.parse_args()

    if args.pion:
        sm = SyntheticMaps.from_pion(
            args.pion,
            level=args.level,
            backend=args.backend,
            wind_tracer=args.wind_tracer,
            star_position_pc=args.star,
            mu=args.mu,
            xray_response_table=args.xray_response_table,
            xray_channel=args.xray_channel,
        )
    else:
        sm = SyntheticMaps(
            args.zarr,
            snap_idx=args.snap,
            xray_response_table=args.xray_response_table,
            xray_channel=args.xray_channel,
        )
    maps = sm.compute_all(inclination_deg=args.inc, pa_deg=args.pa,
                          beam_fwhm_arcsec=args.beam)

    if args.output:
        sm.save_fits(maps, args.output)

    if args.plot:
        from .plot import plot_all_bands
        plot_all_bands(maps, title=f"t = {maps['time_myr']:.3f} Myr  i = {args.inc}°")

    return maps


if __name__ == "__main__":
    main()
