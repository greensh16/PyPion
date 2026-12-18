# SPDX-License-Identifier: Apache-2.0
# Ported from stellar-wind analysis/emission.py.
"""
Emissivity functions for synthetic observational maps.

All functions return volumetric emissivity in CGS units:
    - integrated bands (X-ray, Hα): erg cm⁻³ s⁻¹ sr⁻¹
    - per-frequency (radio, IR): erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹

Inputs are physical density (g/cm³) and temperature (K). The default remains
fully ionised pure hydrogen for legacy stores; callers may provide a hydrogen
mass fraction and He/H number ratio for fully ionised H/He gas.

References:
  - X-ray: optically thin thermal free-free continuum integrated over 0.3–2 keV
  - Hα:   Osterbrock & Ferland (2006) Case B recombination
  - Radio: Rybicki & Lightman (1979) free-free bremsstrahlung
  - IR:    optically thin equilibrium blackbody-grain approximation at 24 μm
"""

import numpy as np

# ── Physical constants (CGS) ──────────────────────────────────────────────────
M_H    = 1.6726e-24   # proton mass [g]
K_B    = 1.3806e-16   # Boltzmann constant [erg K⁻¹]
H_PLANCK = 6.626e-27  # Planck constant [erg s]
C_LIGHT  = 2.998e10   # speed of light [cm/s]
SIGMA_SB = 5.671e-5   # Stefan–Boltzmann [erg cm⁻² s⁻¹ K⁻⁴]
PC_CM    = 3.086e18   # parsec in cm
LSUN     = 3.828e33   # solar luminosity [erg/s]
FOUR_PI  = 4.0 * np.pi

# Case B effective recombination coefficient for Hα at 1e4 K [cm³ s⁻¹]
# (Osterbrock & Ferland 2006, table 4.4).
ALPHA_HALPHA_1E4 = 1.17e-13
# Hα photon energy, hc/6563 Å [erg].
HALPHA_PHOTON_ERG = 3.03e-12

# ── ζ Ophiuchi stellar parameters ─────────────────────────────────────────────
ZETA_OPH_LUMINOSITY = 3e5 * LSUN   # ~3×10⁵ L_sun (O9.2 IV)
ZETA_OPH_TEFF       = 30500.0       # K
ZETA_OPH_DIST_PC    = 135.0         # pc (Gaia)
ZETA_OPH_DIST_CM    = ZETA_OPH_DIST_PC * PC_CM


def _composition(hydrogen_mass_fraction, helium_to_hydrogen_number_ratio):
    x_h = float(hydrogen_mass_fraction)
    y_he = float(helium_to_hydrogen_number_ratio)
    if not 0.0 < x_h <= 1.0:
        raise ValueError("hydrogen_mass_fraction must be in (0, 1]")
    if y_he < 0.0:
        raise ValueError("helium_to_hydrogen_number_ratio must be non-negative")
    return x_h, y_he


def number_densities(
    rho_cgs,
    hydrogen_mass_fraction=1.0,
    helium_to_hydrogen_number_ratio=0.0,
):
    """
    Electron and proton number densities for fully ionised H/He gas.

    Parameters
    ----------
    rho_cgs : array_like
        Mass density [g cm⁻³].

    Returns
    -------
    n_e, n_p : arrays of shape matching rho_cgs [cm⁻³]
    """
    x_h, y_he = _composition(
        hydrogen_mass_fraction, helium_to_hydrogen_number_ratio
    )
    n_p = x_h * np.asarray(rho_cgs, dtype=float) / M_H
    n_e = n_p * (1.0 + 2.0 * y_he)
    return n_e, n_p


def freefree_number_densities(
    rho_cgs,
    hydrogen_mass_fraction=1.0,
    helium_to_hydrogen_number_ratio=0.0,
):
    """Return ``n_e`` and ``sum(Z_i^2 n_i)`` for fully ionised H/He."""
    x_h, y_he = _composition(
        hydrogen_mass_fraction, helium_to_hydrogen_number_ratio
    )
    n_h = x_h * np.asarray(rho_cgs, dtype=float) / M_H
    return n_h * (1.0 + 2.0 * y_he), n_h * (1.0 + 4.0 * y_he)


# ── X-ray (0.3–2 keV) ─────────────────────────────────────────────────────────

KEV_ERG = 1.602176634e-9


def _xray_freefree_cooling_function(T_K, e_min_kev=0.3, e_max_kev=2.0,
                                    gaunt_factor=1.2):
    """Hydrogen free-free continuum cooling in an energy band [erg cm³ s⁻¹].

    This is the frequency integral of the standard non-relativistic thermal
    bremsstrahlung emissivity.  It is deliberately a transparent continuum
    approximation; metal-line emission requires an externally generated
    XSPEC/APEC response table and is not silently impersonated by hand-entered
    numbers.
    """
    T = np.maximum(np.asarray(T_K, dtype=float), 1.0)
    x1 = e_min_kev * KEV_ERG / (K_B * T)
    x2 = e_max_kev * KEV_ERG / (K_B * T)
    return (6.8e-38 * K_B / H_PLANCK * gaunt_factor * np.sqrt(T)
            * (np.exp(-x1) - np.exp(-x2)))


def emissivity_xray(
    rho_cgs,
    T_K,
    T_min=10**5.5,
    hydrogen_mass_fraction=1.0,
    helium_to_hydrogen_number_ratio=0.0,
):
    """
    Soft X-ray (0.3–2 keV) volumetric emissivity.

    ε_X = n_e × Σ(Z_i² n_i) × Λ_X(T) / 4π
                                      [erg cm⁻³ s⁻¹ sr⁻¹]

    Λ_X is a band-integrated hydrogen free-free continuum cooling function, so
    the 1/4π converts it to a per-steradian emissivity. Without it the line-of-
    sight integral in `raytrace.axis_project` is not a surface brightness and
    the per-steradian unit conversions downstream are wrong by 4π.

    Gas below T_min contributes negligibly and is masked to zero.

    Parameters
    ----------
    rho_cgs : array_like  Mass density [g cm⁻³]
    T_K     : array_like  Temperature [K]
    T_min   : float       Minimum temperature threshold [K]

    Returns
    -------
    emissivity : ndarray  [erg cm⁻³ s⁻¹ sr⁻¹]
    """
    T_K = np.asarray(T_K, dtype=float)
    n_e, n_z2 = freefree_number_densities(
        rho_cgs, hydrogen_mass_fraction, helium_to_hydrogen_number_ratio
    )
    lam_x  = _xray_freefree_cooling_function(T_K)
    eps    = n_e * n_z2 * lam_x / FOUR_PI
    eps[T_K < T_min] = 0.0
    return eps


# ── Hα (6563 Å) ───────────────────────────────────────────────────────────────

def emissivity_halpha(
    rho_cgs,
    T_K,
    T_max=3e4,
    hydrogen_mass_fraction=1.0,
    helium_to_hydrogen_number_ratio=0.0,
):
    """
    Hα (6563 Å) volumetric emissivity via Case B recombination.

    ε_Hα = n_e × n_p × j_Hα(T) / 4π      [erg cm⁻³ s⁻¹ sr⁻¹]

    j_Hα(T) = α_Hα^eff(T) × hν_Hα
            = 1.17e-13 × (T / 1e4)^(-0.9) × 3.03e-12
            = 3.545e-25 × (T / 1e4)^(-0.9)  erg cm³ s⁻¹

    where α_Hα^eff = 1.17e-13 cm³ s⁻¹ at 1e4 K is the Case B effective
    recombination coefficient (Osterbrock & Ferland 2006) and hν_Hα =
    3.03e-12 erg is the photon energy.

    Gas above T_max is too hot for significant Hα and is masked.

    Parameters
    ----------
    rho_cgs : array_like  Mass density [g cm⁻³]
    T_K     : array_like  Temperature [K]
    T_max   : float       Maximum temperature [K]

    Returns
    -------
    emissivity : ndarray  [erg cm⁻³ s⁻¹ sr⁻¹]
    """
    T_K = np.asarray(T_K, dtype=float)
    n_e, n_p = number_densities(
        rho_cgs, hydrogen_mass_fraction, helium_to_hydrogen_number_ratio
    )
    T_safe = np.maximum(T_K, 1.0)
    j_halpha = ALPHA_HALPHA_1E4 * HALPHA_PHOTON_ERG * (T_safe / 1e4) ** (-0.9)
    eps = n_e * n_p * j_halpha / FOUR_PI
    eps[T_K > T_max] = 0.0
    eps[T_K < 1e3]   = 0.0
    return eps


# ── Radio 6 GHz (free-free) ───────────────────────────────────────────────────

def emissivity_radio_ff(
    rho_cgs,
    T_K,
    nu_hz=6e9,
    hydrogen_mass_fraction=1.0,
    helium_to_hydrogen_number_ratio=0.0,
):
    """
    Free-free (thermal bremsstrahlung) emissivity at frequency ν.

    ε_ff = 6.8e-38 × n_e × Σ(Z_i² n_i) × T^(-0.5) × g_ff / 4π
                                          [erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹]

    Gaunt factor (Altenhoff et al. 1960 radio approximation):
    g_ff = 11.96 × (T / 1e4)^0.15 × (ν / GHz)^(-0.1)

    Note the units the fit expects: T in units of 1e4 K and ν in GHz. Feeding it
    raw K and raw Hz gives g_ff ≈ 40 instead of ≈ 10 at 1e4 K / 6 GHz, and the
    wrong temperature scaling across the map.

    The exp(−hν/kT) factor is omitted: it is 1 − 3e-5 at 6 GHz.

    Parameters
    ----------
    rho_cgs : array_like  Mass density [g cm⁻³]
    T_K     : array_like  Temperature [K]
    nu_hz   : float       Frequency [Hz], default 6e9 (6 GHz)

    Returns
    -------
    emissivity : ndarray  [erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹]
    """
    n_e, n_z2 = freefree_number_densities(
        rho_cgs, hydrogen_mass_fraction, helium_to_hydrogen_number_ratio
    )
    T_safe   = np.maximum(np.asarray(T_K, dtype=float), 100.0)
    g_ff     = 11.96 * (T_safe / 1e4)**0.15 * (nu_hz / 1e9)**(-0.1)
    eps      = 6.8e-38 * n_e * n_z2 * T_safe**(-0.5) * g_ff / FOUR_PI
    return eps


# ── IR 24 μm (dust) ───────────────────────────────────────────────────────────

def _dust_temperature(x_cm, y_cm, z_cm,
                      star_pos_cm=(0.0, 0.0, 0.0),
                      L_star=ZETA_OPH_LUMINOSITY):
    """
    Equilibrium dust temperature at position (x, y, z).

    Energy balance: π a² × Q_abs × F_UV = 4π a² × σ_SB × T_d⁴
    → T_d = [Q_abs × L / (16π σ_SB d²)]^(1/4)

    Uses Q_abs ≈ 1 for both absorption and emission (blackbody grains).

    Parameters
    ----------
    x_cm, y_cm, z_cm : arrays  Positions relative to star [cm]
    L_star           : float   Stellar luminosity [erg/s]
    Returns
    -------
    T_dust : ndarray  [K]
    """
    dx = x_cm - star_pos_cm[0]
    dy = y_cm - star_pos_cm[1]
    dz = z_cm - star_pos_cm[2]
    r2 = dx**2 + dy**2 + dz**2
    r2 = np.maximum(r2, (0.01 * PC_CM)**2)  # minimum distance: 0.01 pc

    # Equilibrium: absorbed power = emitted power
    # T_d = (L_star / (16π σ r²))^(1/4)
    T_dust = (L_star / (16.0 * np.pi * SIGMA_SB * r2)) ** 0.25
    return T_dust


def _planck_nu(T_K, nu_hz):
    """Planck function B_ν(T) [erg cm⁻² s⁻¹ Hz⁻¹ sr⁻¹]."""
    x = H_PLANCK * nu_hz / (K_B * np.maximum(T_K, 1.0))
    # Avoid overflow
    x = np.minimum(x, 500.0)
    return (2.0 * H_PLANCK * nu_hz**3 / C_LIGHT**2) / (np.exp(x) - 1.0)


def emissivity_ir_24um(rho_cgs, T_K,
                       x_pc, y_pc, z_pc,
                       wind_fraction,
                       star_pos_pc=(0.0, 0.0, 0.0),
                       dust_to_gas=1.0 / 160.0,
                       kappa_24um=10.0,
                       T_sublimation=1500.0,
                       T_wind_threshold=1e6):
    """
    Dust emission at 24 μm (Spitzer MIPS band).

    ε_IR = ρ_dust × κ_ν × B_ν(T_dust)
    ρ_dust = dust_to_gas × ρ_gas × (1 - f_wind)

    Dust is destroyed (sputtered) in the hot wind region (T > T_wind_threshold)
    or above the sublimation temperature.

    Parameters
    ----------
    rho_cgs           : array  Gas density [g cm⁻³]
    T_K               : array  Gas temperature [K]
    x_pc, y_pc, z_pc  : arrays Cell-centre positions [pc]
    wind_fraction     : array  Passive wind-material mass fraction, 0..1
    star_pos_pc       : tuple  Star position [pc], default (0,0,0)
    dust_to_gas       : float  Dust-to-gas mass ratio
    kappa_24um        : float  24 μm opacity [cm² g⁻¹]
    T_sublimation     : float  Grain sublimation temperature [K]
    T_wind_threshold  : float  Gas temperature above which dust is destroyed [K]

    Returns
    -------
    emissivity : ndarray  [erg cm⁻³ s⁻¹ Hz⁻¹ sr⁻¹]
    """
    rho_cgs = np.asarray(rho_cgs, dtype=float)
    T_K = np.asarray(T_K, dtype=float)
    nu_24um = C_LIGHT / (24e-4)   # 24 μm in cm → frequency [Hz]

    # Dust equilibrium temperature from stellar radiation field
    x_cm = x_pc * PC_CM
    y_cm = y_pc * PC_CM
    z_cm = z_pc * PC_CM
    sx, sy, sz = (p * PC_CM for p in star_pos_pc)

    T_dust = _dust_temperature(x_cm, y_cm, z_cm, star_pos_cm=(sx, sy, sz))

    # Dust mass density
    wind_fraction = np.asarray(wind_fraction)
    if wind_fraction.shape != np.shape(rho_cgs):
        raise ValueError("wind_fraction must have the same shape as rho_cgs")
    rho_dust = dust_to_gas * rho_cgs * (1.0 - np.clip(wind_fraction, 0.0, 1.0))

    # Emissivity = ρ_dust × κ × B_ν
    B_nu = _planck_nu(T_dust, nu_24um)
    eps = rho_dust * kappa_24um * B_nu

    # Zero where there is no dust to emit.
    #
    #  - Above T_wind_threshold the grains are sputtered in the hot shocked wind.
    #  - Above T_sublimation they evaporate in the stellar radiation field.
    eps[T_K > T_wind_threshold] = 0.0
    eps[T_dust > T_sublimation] = 0.0
    eps[eps < 0.0] = 0.0

    return eps
