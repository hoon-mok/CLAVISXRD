// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Port of the GSAS-II 5.10.3 Fortran routines EPSVOIGT, HFUNC, GERFC and EXPINT (sources/powsubs),
// changed from REAL*4 Fortran to f64 Rust, value only; they carry the Los Alamos National
// Laboratory notice reproduced in NOTICE. Positions, widths, windows and intensity factors follow
// `GSASIIlattice.Dsp2pos`, `GSASIIpwd.getWidthsTOF` and the TOF branches of
// `GSASIIstrMath.getPowderProfile` (UChicago Argonne, LLC; see NOTICE).

//! Time-of-flight neutron powder patterns (GSAS-II `PNT`). Times in µs, d in Å.

use serde::{Deserialize, Serialize};

use crate::cif::Structure;
use crate::pattern::Sample;
use crate::reflections::generate;
use crate::sf::UnitCell;

/// One time-of-flight bank, GSAS-II `.instprm` keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TofInstrument {
    /// Total flight path, m.
    #[serde(rename = "fltPath")]
    pub flt_path: f64,
    /// Bank angle 2θ, degrees.
    #[serde(rename = "2-theta")]
    pub two_theta: f64,
    /// TOF = difC·d + difA·d² + difB/d + Zero.
    #[serde(rename = "difC")]
    pub dif_c: f64,
    #[serde(rename = "difA", default)]
    pub dif_a: f64,
    #[serde(rename = "difB", default)]
    pub dif_b: f64,
    #[serde(rename = "Zero", default)]
    pub zero: f64,
    /// Rise α = alpha/d and decay β = beta-0 + beta-1/d⁴ + beta-q/d², µs⁻¹.
    pub alpha: f64,
    #[serde(rename = "beta-0")]
    pub beta_0: f64,
    #[serde(rename = "beta-1")]
    pub beta_1: f64,
    #[serde(rename = "beta-q", default)]
    pub beta_q: f64,
    /// σ² = sig-0 + sig-1·d² + sig-2·d⁴ + sig-q·d, µs².
    #[serde(rename = "sig-0", default)]
    pub sig_0: f64,
    #[serde(rename = "sig-1")]
    pub sig_1: f64,
    #[serde(rename = "sig-2", default)]
    pub sig_2: f64,
    #[serde(rename = "sig-q", default)]
    pub sig_q: f64,
    /// Lorentzian FWHM X·d + Y·d² + Z, µs.
    #[serde(rename = "X", default)]
    pub x: f64,
    #[serde(rename = "Y", default)]
    pub y: f64,
    #[serde(rename = "Z", default)]
    pub z: f64,
}

/// 8 ln 2, GSAS-II `ateln2`.
const ATELN2: f64 = 5.545177444479562;
/// EPSVOIGT keeps √σ² and γ above this.
const WIDTH_FLOOR: f64 = 1e-5;

/// Peak shape terms at one d: rise, decay (µs⁻¹), Gaussian variance (µs²), Lorentzian FWHM (µs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub alp: f64,
    pub bet: f64,
    pub sig: f64,
    pub gam: f64,
}

impl TofInstrument {
    /// Read a single-bank `PNT` `.instprm` text.
    pub fn from_instprm(text: &str) -> Result<Self, String> {
        let mut map = serde_json::Map::new();
        let items = text.lines().filter(|l| !l.trim_start().starts_with('#')).flat_map(|l| l.split(';'));
        for item in items {
            let Some((key, value)) = item.split_once(':') else { continue };
            let (key, value) = (key.trim().to_string(), value.trim());
            let v = value.parse::<f64>().map_or_else(|_| value.into(), serde_json::Value::from);
            if map.insert(key.clone(), v).is_some() {
                return Err(format!("instprm: {key} is given twice (only one bank is read)"));
            }
        }
        match map.get("Type").and_then(|t| t.as_str()) {
            Some(t) if t.starts_with("PNT") => {}
            Some(t) => return Err(format!("instprm: Type {t} is not time-of-flight (PNT)")),
            None => return Err("instprm: missing Type".to_string()),
        }
        let inst: Self = serde_json::from_value(map.into()).map_err(|e| format!("instprm: {e}"))?;
        inst.validate()?;
        Ok(inst)
    }

    pub fn validate(&self) -> Result<(), String> {
        let finite = [
            self.dif_a, self.dif_b, self.zero, self.beta_0, self.beta_1, self.beta_q, self.sig_0, self.sig_1, self.sig_2,
            self.sig_q, self.x, self.y, self.z,
        ];
        for (name, v) in [("difC", self.dif_c), ("alpha", self.alpha), ("fltPath", self.flt_path)] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} must be positive"));
            }
        }
        if !(self.two_theta.is_finite() && 0.0 < self.two_theta.abs() && self.two_theta.abs() < 360.0) {
            return Err("2-theta must be a bank angle other than 0".to_string());
        }
        if !finite.iter().all(|v| v.is_finite()) {
            return Err("time-of-flight parameters must be finite".to_string());
        }
        Ok(())
    }

    /// Flight time (µs) of spacing `d`.
    pub fn tof(&self, d: f64) -> f64 {
        self.dif_c * d + self.dif_a * d * d + self.dif_b / d + self.zero
    }

    /// Wavelength (Å) that reaches the detector at `d`.
    pub fn wavelength(&self, d: f64) -> f64 {
        self.dif_c * d / (252.816 * self.flt_path)
    }

    /// Lorentz factor sin θ · d⁴.
    pub fn lorentz(&self, d: f64) -> f64 {
        (self.two_theta.abs() / 2.0).to_radians().sin() * d.powi(4)
    }

    /// Instrument terms plus isotropic size (µm) and strain (×10⁶) broadening, each with its
    /// Lorentzian fraction (GSAS-II `GetReflSigGamTOF`, `GetSampleSigGam`, `GetReflAlpBet`).
    pub fn shape(&self, d: f64, (size, size_mix): (f64, f64), (strain, strain_mix): (f64, f64)) -> Shape {
        let sgam = 1e-4 * self.dif_c * d * d / size;
        let mgam = 1e-6 * self.dif_c * d * strain;
        let sig_s = ((sgam * (1.0 - size_mix)).powi(2) + (mgam * (1.0 - strain_mix)).powi(2)) / ATELN2;
        let d2 = d * d;
        Shape {
            alp: self.alpha / d,
            bet: self.beta_0 + self.beta_1 / (d2 * d2) + self.beta_q / d2,
            sig: self.sig_0 + self.sig_1 * d2 + self.sig_2 * d2 * d2 + self.sig_q * d + sig_s,
            gam: self.x * d + self.y * d2 + self.z + sgam * size_mix + mgam * strain_mix,
        }
    }
}

/// e^x e^{y²} erfc(y).
fn hfunc(x: f64, y: f64) -> f64 {
    use std::f64::consts::{FRAC_2_SQRT_PI, PI};
    let exp = |v: f64| if v > -75.0 { v.exp() } else { 0.0 };
    if y >= 6.0 {
        exp(x) * FRAC_2_SQRT_PI / (y + (y * y + 4.0 / PI).sqrt())
    } else if y <= -6.375 {
        2.0 * exp(y * y + x)
    } else {
        exp(y * y + x) * erfc(y)
    }
}

/// Horner sum as GERFC evaluates it: `lead` first, then each of `c`.
fn horner(lead: f64, c: &[f64], x: f64) -> f64 {
    c.iter().fold(lead, |s, v| s * x + v)
}

fn erfc(y: f64) -> f64 {
    const P: [f64; 4] = [3.1611237, 113.86415, 377.48524, 3209.3776];
    const Q: [f64; 4] = [23.601291, 244.02464, 1282.6165, 2844.2368];
    const P1: [f64; 8] = [0.56418850, 8.8831498, 66.119190, 298.63514, 881.95222, 1712.0476, 2051.0784, 1230.3394];
    const Q1: [f64; 8] = [15.744926, 117.69395, 537.18110, 1621.3896, 3290.7992, 4362.6191, 3439.3677, 1230.3394];
    const P2: [f64; 5] = [-3.0532663e-1, -3.6034490e-1, -1.2578173e-1, -1.6083785e-2, -6.5874916e-4];
    const Q2: [f64; 5] = [2.5685202, 1.8729528, 5.2790510e-1, 6.0518341e-2, 2.3352050e-3];
    let x = y.abs();
    let xsq = x * x;
    if x < 0.477 {
        return 1.0 - y * horner(0.18577771, &P, xsq) / horner(1.0, &Q, xsq);
    }
    let res = if x >= 6.375 {
        0.0
    } else if x <= 4.0 {
        horner(2.1531154e-8, &P1, x) / horner(1.0, &Q1, x) * (-xsq).exp()
    } else {
        let xi = 1.0 / xsq;
        (0.56418958 + xi * horner(-1.6315387e-2, &P2, xi) / horner(1.0, &Q2, xi)) / x * (-xsq).exp()
    };
    if y < 0.0 {
        2.0 - res
    } else {
        res
    }
}

/// Imaginary part of e^z E₁(z) at z = `ax` + i`ay`.
fn expint_im(ax: f64, ay: f64) -> f64 {
    let limit = if ax < 0.0 { 0.125 * ax + 4.0 } else { -1.0 };
    let a = ax.hypot(ay);
    if a < 4.0 || ay.abs() < limit {
        const EULER: f64 = 0.5772156649;
        let iter = 10 + 4 * a.round() as usize;
        let t0 = iter as f64 / ((iter + 1) * (iter + 1)) as f64;
        let (mut tx, mut ty) = (ax * t0, ay * t0);
        let (mut sx, mut sy) = (tx, ty);
        for j in (2..=iter).rev() {
            let t = 1.0 / j as f64;
            let (ux, uy) = (1.0 - sx, -sy);
            let t = (1.0 + t) * (1.0 - t * t);
            tx *= t;
            ty *= t;
            (sx, sy) = (tx * ux - ty * uy, tx * uy + ty * ux);
        }
        let (tx, ty) = (1.0 - sx, -sy);
        let sx = -EULER - 0.5 * (ax * ax + ay * ay).ln() + tx * ax - ty * ay;
        let sy = -ay.atan2(ax) + tx * ay + ty * ax;
        let ex = if ax > -75.0 { ax.exp() } else { 0.0 };
        sx * ex * ay.sin() + sy * ex * ay.cos()
    } else {
        let a = if ax < 0.0 { ((ax + 29.0).powi(2) / 9.0 + ay * ay).sqrt() } else { a };
        let iter = 4 + (128.0 / a).round() as usize;
        let mut n = iter as f64;
        let (mut add_x, mut add_y) = (n, 0.0);
        for _ in 1..iter {
            n -= 1.0;
            let (sx, sy) = (ax + add_x, ay + add_y);
            let m = sx * sx + sy * sy;
            let (rx, ry) = (1.0 + n * sx / m, -n * sy / m);
            let m = rx * rx + ry * ry;
            add_x = n * rx / m;
            add_y = -n * ry / m;
        }
        let (zx, zy) = (ax + add_x, ay + add_y);
        -zy / (zx * zx + zy * zy)
    }
}

/// Back-to-back exponentials convolved with a TCH pseudo-Voigt, at offset `dt` µs; unit area.
pub fn eps_voigt(dt: f64, s: &Shape) -> f64 {
    const STOFW: f64 = 2.35482005;
    const COFT: [f64; 6] = [1.0, 2.69269, 2.42843, 4.47163, 0.07842, 1.0];
    const COFN: [f64; 3] = [1.36603, -0.47719, 0.11116];
    let Shape { alp, bet, sig, gam } = *s;
    let gam = gam.max(WIDTH_FLOOR);
    let fwhg = STOFW * sig.max(0.0).sqrt().max(WIDTH_FLOOR);
    let sum: f64 = COFT.iter().enumerate().map(|(i, c)| c * fwhg.powi(5 - i as i32) * gam.powi(i as i32)).sum();
    let fwhm = sum.powf(0.2);
    let frac = gam / fwhm;
    let eta = frac * (COFN[0] + frac * (COFN[1] + frac * COFN[2]));
    let norm = 0.5 * alp * bet / (alp + bet);
    let sigp = (fwhm / STOFW).powi(2);
    let sqsg = (2.0 * sigp).sqrt();
    let ex = -0.5 * dt * dt / sigp;
    let tg = norm * (hfunc(ex, (alp * sigp + dt) / sqsg) + hfunc(ex, (bet * sigp - dt) / sqsg));
    let lorentz = expint_im(-alp * dt, alp * fwhm / 2.0) + expint_im(-bet * dt, bet * fwhm / 2.0);
    let tl = -2.0 * norm * lorentz / std::f64::consts::PI;
    eta * tl + (1.0 - eta) * tg
}

/// Peak window (µs below, µs above), GSAS-II `getWidthsTOF`.
fn window(s: &Shape) -> (f64, f64) {
    let fwhm = 2.355 * s.sig.max(0.0).sqrt() + 2.0 * s.gam;
    (50.0 * fwhm * (1.0 + 1.0 / s.alp), 50.0 * fwhm * (1.0 + 1.0 / s.bet))
}

/// Add one peak of integrated intensity `area` at `pos` to `y` on grid `x`. A shape without a
/// positive rise and decay is left out, as GSAS-II skips bad peaks.
pub(crate) fn add_peak(x: &[f64], y: &mut [f64], pos: f64, s: &Shape, area: f64) {
    if !(s.alp > 0.0 && s.bet > 0.0) {
        return;
    }
    let (below, above) = window(s);
    let i_beg = x.partition_point(|&v| v < pos - below);
    let i_fin = x.partition_point(|&v| v < pos + above).max(i_beg);
    for (xi, yi) in x[i_beg..i_fin].iter().zip(&mut y[i_beg..i_fin]) {
        *yi += area * eps_voigt(xi - pos, s);
    }
}

/// Calculated intensity on the ascending time grid `x` (µs), on GSAS-II's absolute scale with unit
/// phase and histogram scale. `lattice_scale` multiplies a, b and c. As in GSAS-II, only
/// reflections whose position lies inside the grid contribute.
pub fn simulate(
    structure: &Structure,
    inst: &TofInstrument,
    sample: &Sample,
    x: &[f64],
    lattice_scale: f64,
) -> Result<Vec<f64>, String> {
    inst.validate()?;
    if !(x.len() >= 2 && x.iter().all(|v| v.is_finite() && *v > 0.0) && x.windows(2).all(|w| w[1] > w[0])) {
        return Err("time-of-flight grid must be finite, positive, ascending and have at least two points".to_string());
    }
    if !(lattice_scale.is_finite() && lattice_scale > 0.0) {
        return Err("lattice scale must be positive".to_string());
    }
    if !(sample.size > 0.0 && sample.mustrain.is_finite() && (0.0..=1.0).contains(&sample.lgmix)) {
        return Err("sample size must be positive, microstrain finite and LGmix within [0, 1]".to_string());
    }
    let cell = UnitCell::from_structure(structure)?;
    let b = cell.neutron_lengths()?;
    let volume = structure.cell.volume() * lattice_scale.powi(3);
    let (lo, hi) = (x[0], x[x.len() - 1]);
    let mut y = vec![0.0; x.len()];
    for r in generate(structure, lo / inst.dif_c / lattice_scale, f64::INFINITY)? {
        let d = r.d * lattice_scale;
        let pos = inst.tof(d);
        if !(lo < pos && pos < hi) {
            continue;
        }
        let s = inst.shape(d, (sample.size, sample.lgmix), (sample.mustrain, sample.lgmix));
        if !(s.sig >= 0.0 && s.bet > 0.0) {
            return Err(format!("peak widths are not positive at d = {d:.4} Å (σ² {:.4}, β {:.4})", s.sig, s.bet));
        }
        let area = cell.f_squared_neutron(r.hkl, d, &b) * r.multiplicity as f64 * inst.lorentz(d) / volume;
        add_peak(x, &mut y, pos, &s, area);
    }
    Ok(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_has_unit_area() {
        // HFUNC's form for y ≥ 6 is about 1e-4 high.
        for (gam, tol) in [(0.0, 5e-4), (20.0, 1e-2)] {
            let s = Shape { alp: 0.5, bet: 0.03, sig: 300.0, gam };
            let area: f64 = (-40_000..=40_000).map(|i| eps_voigt(i as f64 * 0.25, &s) * 0.25).sum();
            assert!((area - 1.0).abs() < tol, "gam {gam}: {area}");
        }
    }

    #[test]
    fn erfc_values() {
        for (y, want) in [(-1.0, 1.842700793), (0.0, 1.0), (0.3, 0.671373241), (2.0, 0.004677735), (5.0, 1.5374597944e-12)] {
            assert!((erfc(y) / want - 1.0).abs() < 1e-6, "{y}");
        }
    }

    #[test]
    fn instprm_errors_name_the_key() {
        let text = include_str!("../fixtures/golden/tof/instrument_pnt.instprm");
        assert_eq!(TofInstrument::from_instprm(text).unwrap().dif_c, 3500.0);
        let without = |k: &str| text.lines().filter(|l| !l.starts_with(k)).collect::<Vec<_>>().join("\n");
        for key in ["difC", "alpha", "2-theta", "fltPath", "Type"] {
            let e = TofInstrument::from_instprm(&without(key)).unwrap_err();
            assert!(e.contains(key), "{e}");
        }
        assert!(TofInstrument::from_instprm(&text.replace("PNT", "PXC")).unwrap_err().contains("PXC"));
        assert!(TofInstrument::from_instprm(&text.replace("difC:3500.", "difC:abc")).is_err());
        assert!(TofInstrument::from_instprm(&text.replace("difC:3500.", "difC:-1")).unwrap_err().contains("difC"));
        assert!(TofInstrument::from_instprm(&format!("{text}\n{text}")).unwrap_err().contains("twice"));
    }
}
