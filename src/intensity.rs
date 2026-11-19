// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Per-reflection intensity factor, so that the integrated intensity is |F|² · `icorr`.
//! Follows GSAS-II 5.10.3 `GSASIIstrMath.getPowderProfile` for constant-wavelength X-ray
//! data with unit scales and no texture, absorption or extinction.

/// Bragg angle 2θ (degrees) of spacing `d` at `lambda`, or None beyond 180°.
pub fn two_theta(d: f64, lambda: f64) -> Option<f64> {
    let s = lambda / (2.0 * d);
    (s <= 1.0).then(|| 2.0 * s.asin().to_degrees())
}

/// Polarisation factor for polarisation fraction `polariz` at azimuth 0
/// (GSAS-II `GSASIIpwd.Polarization`): (1 − P) cos²2θ + P.
pub fn polarization(polariz: f64, tth_deg: f64) -> f64 {
    (1.0 - polariz) * tth_deg.to_radians().cos().powi(2) + polariz
}

/// Lorentz factor 1/(2 sin²θ cos θ).
pub fn lorentz(tth_deg: f64) -> f64 {
    let th = (tth_deg / 2.0).to_radians();
    1.0 / (2.0 * th.sin().powi(2) * th.cos())
}

/// multiplicity · polarisation · Lorentz / V, with V the cell volume in Å³.
pub fn icorr(multiplicity: u32, tth_deg: f64, polariz: f64, volume: f64) -> f64 {
    multiplicity as f64 * polarization(polariz, tth_deg) * lorentz(tth_deg) / volume
}
