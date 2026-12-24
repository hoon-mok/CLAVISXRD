// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Port of the GSAS-II 5.10.3 Fortran routines PSVFCJO, PSVOIGT, LORENTZ and GAULEG
// (sources/powsubs; UChicago Argonne, LLC, see NOTICE), changed from REAL*4 Fortran to
// f64 Rust, value only (no derivatives). Methods: Thompson, Cox & Hastings (1987),
// J. Appl. Cryst. 20, 79; Finger, Cox & Jephcoat (1994), J. Appl. Cryst. 27, 892.

//! Constant-wavelength peak shape: TCH pseudo-Voigt with FCJ axial-divergence asymmetry.
//! Angles in centidegrees, Gaussian variance `sig` in centideg², Lorentzian FWHM `gam` in centideg.

const STOFW: f64 = 2.35482005;
const SQ2PI: f64 = 2.506628275;
/// LORENTZ.FOR uses this value for π; kept so the normalisation matches GSAS-II.
const PI_LORENTZ: f64 = 3.1415292654;

fn lorentz(dt: f64, gam: f64) -> f64 {
    if gam.abs() > 5.0e-6 {
        2.0 * gam / PI_LORENTZ / (gam * gam + 4.0 * dt * dt)
    } else {
        0.0
    }
}

/// Thompson–Cox–Hastings pseudo-Voigt with its width and mixing worked out once per peak.
struct PseudoVoigt {
    fwhm: f64,
    eta: f64,
    sigp: f64,
}

impl PseudoVoigt {
    fn new(sig: f64, gam: f64) -> Self {
        const COFT: [f64; 6] = [1.0, 2.69269, 2.42843, 4.47163, 0.07842, 1.0];
        const COFN: [f64; 3] = [1.36603, -0.47719, 0.11116];
        let fwhg = STOFW * sig.sqrt().max(0.001);
        let mut pgl = fwhg.powi(5);
        let mut sumhm = pgl;
        for c in &COFT[1..] {
            pgl = pgl / fwhg * gam;
            sumhm += c * pgl;
        }
        let fwhm = sumhm.powf(0.2);
        let frac = gam / fwhm;
        let eta = COFN[0] * frac + COFN[1] * frac * frac + COFN[2] * frac.powi(3);
        let sigp = (fwhm / STOFW).powi(2);
        Self { fwhm, eta, sigp }
    }

    fn at(&self, dx: f64) -> f64 {
        let ex = (-0.5 * dx * dx / self.sigp).max(-20.0);
        let tg = STOFW * ex.exp() / (SQ2PI * self.fwhm);
        self.eta * lorentz(dx, self.fwhm) + (1.0 - self.eta) * tg
    }
}

/// Thompson–Cox–Hastings pseudo-Voigt at offset `dx`.
pub fn pseudo_voigt(dx: f64, sig: f64, gam: f64) -> f64 {
    PseudoVoigt::new(sig, gam).at(dx)
}

/// Gauss–Legendre nodes and weights on [-1, 1] (Numerical Recipes `gauleg`).
fn gauleg(n: usize) -> (Vec<f64>, Vec<f64>) {
    let (mut x, mut w) = (vec![0.0; n], vec![0.0; n]);
    for i in 1..=n.div_ceil(2) {
        let mut z = (std::f64::consts::PI * (i as f64 - 0.25) / (n as f64 + 0.5)).cos();
        let mut pp;
        loop {
            let (mut p1, mut p2) = (1.0, 0.0);
            for j in 1..=n {
                let p3 = p2;
                p2 = p1;
                p1 = ((2.0 * j as f64 - 1.0) * z * p2 - (j as f64 - 1.0) * p3) / j as f64;
            }
            pp = n as f64 * (z * p1 - p2) / (z * z - 1.0);
            let z1 = z;
            z = z1 - p1 / pp;
            if (z - z1).abs() <= 1e-14 {
                break;
            }
        }
        x[i - 1] = -z;
        x[n - i] = z;
        w[i - 1] = 2.0 / ((1.0 - z * z) * pp * pp);
        w[n - i] = w[i - 1];
    }
    (x, w)
}

/// Quadrature sizes PSVFCJO chooses from (`NTERMS`).
const NTERMS: [usize; 34] = [
    2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 140, 160, 180, 200, 220,
    240, 260, 280, 300, 400,
];

/// Every NTERMS table, computed once (PSVFCJO caches them the same way).
fn gauleg_tables() -> &'static [(Vec<f64>, Vec<f64>)] {
    static TABLES: std::sync::OnceLock<Vec<(Vec<f64>, Vec<f64>)>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| NTERMS.iter().map(|&n| gauleg(n)).collect())
}

fn acosd(v: f64) -> f64 {
    v.clamp(-1.0, 1.0).acos().to_degrees()
}

/// An FCJ-asymmetric pseudo-Voigt peak with everything that does not depend on the grid point
/// worked out once.
pub(crate) struct FcjPeak {
    ttheta: f64,
    voigt: PseudoVoigt,
    /// Offset (centidegrees) and weight of each quadrature point; empty for a symmetric peak.
    nodes: Vec<(f64, f64)>,
    sumwg: f64,
}

impl FcjPeak {
    /// A peak at `ttheta` (centidegrees) with S/L = `sl` and H/L = `hl`.
    pub(crate) fn new(ttheta: f64, sig: f64, gam: f64, sl: f64, hl: f64) -> Self {
        let voigt = PseudoVoigt::new(sig, gam);
        let (a, b) = (sl, hl);
        if a == 0.0 && b == 0.0 {
            return Self { ttheta, voigt, nodes: Vec::new(), sumwg: 0.0 };
        }
        let tthetad = 0.01 * ttheta;
        let (sin2t, cos2t) = tthetad.to_radians().sin_cos();
        let (sin2t2, cos2t2) = (sin2t * sin2t, cos2t * cos2t);
        let apb = a + b;
        let amb = a - b;
        let mut einfl = acosd((1.0 + amb * amb).sqrt() * cos2t);
        let tmp = (1.0 + apb * apb).sqrt() * cos2t;
        if a == 0.0 || b == 0.0 {
            einfl = acosd(cos2t);
        }
        let emin = if tmp.abs() <= 1.0 {
            acosd(tmp)
        } else if tmp > 0.0 {
            0.0
        } else {
            180.0
        };

        let span = (tthetad - emin).abs();
        let k = if gam <= 0.0 { (span * 200.0) as usize } else { (300.0 * span / gam) as usize };
        let table = NTERMS.iter().position(|&n| n >= k).unwrap_or(NTERMS.len() - 1);
        let ngt = NTERMS[table];
        let (xp, wp) = &gauleg_tables()[table];

        let mut nodes = Vec::with_capacity(ngt - ngt / 2);
        let mut sumwg = 0.0;
        for kk in ngt / 2..ngt {
            let delta = emin + (tthetad - emin) * xp[kk];
            let (sind, cosd) = delta.to_radians().sin_cos();
            let t = if ttheta > 4500.0 { cosd * cosd - cos2t2 } else { sin2t2 - sind * sind };
            let f = if t > 0.0 { cos2t.abs() / t.sqrt() } else { 1.0 };
            let g = if (delta - emin).abs() > (einfl - emin).abs() {
                2.0 * if a >= b { b } else { a } * f / cosd
            } else {
                (-1.0 + apb * f) / cosd
            };
            sumwg += wp[kk] * g;
            nodes.push((delta * 100.0, wp[kk] * g));
        }
        Self { ttheta, voigt, nodes, sumwg }
    }

    /// The profile at offset `dtt` (centidegrees) from the peak.
    pub(crate) fn at(&self, dtt: f64) -> f64 {
        if self.nodes.is_empty() {
            return self.voigt.at(dtt);
        }
        let mut sumwrg = 0.0;
        for &(delta, wg) in &self.nodes {
            sumwrg += wg * self.voigt.at(dtt + self.ttheta - delta);
        }
        sumwrg / self.sumwg
    }
}

/// FCJ-asymmetric pseudo-Voigt at offset `dtt` from a peak at `ttheta` (both centidegrees),
/// with S/L = `sl` and H/L = `hl`.
pub fn fcj_voigt(dtt: f64, ttheta: f64, sig: f64, gam: f64, sl: f64, hl: f64) -> f64 {
    FcjPeak::new(ttheta, sig, gam, sl, hl).at(dtt)
}

/// Peak window (degrees below, degrees above) as GSAS-II `getWidthsCW`: 50 FWHM plus the
/// axial-divergence term on the low-angle side, 75 FWHM on the high side, swapped above 90°.
pub fn window(pos: f64, sig: f64, gam: f64, shl: f64) -> (f64, f64) {
    let fwhm = (2.355 * sig.sqrt() / 100.0 + gam / 100.0).max(0.0001);
    let fmin = 50.0 * (fwhm + shl * pos.to_radians().cos().abs());
    let fmax = 75.0 * fwhm;
    if pos > 90.0 {
        (fmax, fmin)
    } else {
        (fmin, fmax)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauleg_integrates_polynomials() {
        for n in [2, 10, 400] {
            let (x, w) = gauleg(n);
            let s: f64 = w.iter().sum();
            let m2: f64 = x.iter().zip(&w).map(|(x, w)| x * x * w).sum();
            assert!((s - 2.0).abs() < 1e-12 && (m2 - 2.0 / 3.0).abs() < 1e-12, "n={n}");
        }
    }

    #[test]
    fn pseudo_voigt_is_normalised() {
        let (sig, gam) = (4.0, 3.0);
        let area: f64 = (-20000..=20000).map(|i| pseudo_voigt(i as f64 * 0.05, sig, gam) * 0.05).sum();
        // Lorentz tails beyond ±1000 centideg and the π typo account for the residue.
        assert!((area - 1.0).abs() < 2e-3, "{area}");
    }

    // The formula as it stood when every grid point worked the peak out again. macOS rounds the last
    // digit of some sines differently when the cosine is computed in the same call, and the compiler
    // picks the call, so the old formula runs with both.
    #[inline(never)]
    fn together(v: f64) -> (f64, f64) {
        v.sin_cos()
    }

    #[inline(never)]
    fn apart(v: f64) -> (f64, f64) {
        (v.sin(), std::hint::black_box(v).cos())
    }

    fn old_pseudo_voigt(dx: f64, sig: f64, gam: f64) -> f64 {
        const COFT: [f64; 6] = [1.0, 2.69269, 2.42843, 4.47163, 0.07842, 1.0];
        const COFN: [f64; 3] = [1.36603, -0.47719, 0.11116];
        let fwhg = STOFW * sig.sqrt().max(0.001);
        let mut pgl = fwhg.powi(5);
        let mut sumhm = pgl;
        for c in &COFT[1..] {
            pgl = pgl / fwhg * gam;
            sumhm += c * pgl;
        }
        let fwhm = sumhm.powf(0.2);
        let frac = gam / fwhm;
        let eta = COFN[0] * frac + COFN[1] * frac * frac + COFN[2] * frac.powi(3);
        let sigp = (fwhm / STOFW).powi(2);
        let ex = (-0.5 * dx * dx / sigp).max(-20.0);
        let tg = STOFW * ex.exp() / (SQ2PI * fwhm);
        eta * lorentz(dx, fwhm) + (1.0 - eta) * tg
    }

    fn old_fcj_voigt(dtt: f64, ttheta: f64, sig: f64, gam: f64, sl: f64, hl: f64, sin_cos: fn(f64) -> (f64, f64)) -> f64 {
        let (a, b) = (sl, hl);
        if a == 0.0 && b == 0.0 {
            return old_pseudo_voigt(dtt, sig, gam);
        }
        let tthetad = 0.01 * ttheta;
        let (sin2t, cos2t) = tthetad.to_radians().sin_cos();
        let (sin2t2, cos2t2) = (sin2t * sin2t, cos2t * cos2t);
        let apb = a + b;
        let amb = a - b;
        let mut einfl = acosd((1.0 + amb * amb).sqrt() * cos2t);
        let tmp = (1.0 + apb * apb).sqrt() * cos2t;
        if a == 0.0 || b == 0.0 {
            einfl = acosd(cos2t);
        }
        let emin = if tmp.abs() <= 1.0 {
            acosd(tmp)
        } else if tmp > 0.0 {
            0.0
        } else {
            180.0
        };

        let span = (tthetad - emin).abs();
        let k = if gam <= 0.0 { (span * 200.0) as usize } else { (300.0 * span / gam) as usize };
        let table = NTERMS.iter().position(|&n| n >= k).unwrap_or(NTERMS.len() - 1);
        let ngt = NTERMS[table];
        let (xp, wp) = &gauleg_tables()[table];

        let (mut sumwg, mut sumwrg) = (0.0, 0.0);
        for kk in ngt / 2..ngt {
            let delta = emin + (tthetad - emin) * xp[kk];
            let r = old_pseudo_voigt(dtt + ttheta - delta * 100.0, sig, gam);
            let (sind, cosd) = sin_cos(delta.to_radians());
            let t = if ttheta > 4500.0 { cosd * cosd - cos2t2 } else { sin2t2 - sind * sind };
            let f = if t > 0.0 { cos2t.abs() / t.sqrt() } else { 1.0 };
            let g = if (delta - emin).abs() > (einfl - emin).abs() {
                2.0 * if a >= b { b } else { a } * f / cosd
            } else {
                (-1.0 + apb * f) / cosd
            };
            sumwg += wp[kk] * g;
            sumwrg += wp[kk] * g * r;
        }
        sumwrg / sumwg
    }

    #[test]
    fn a_peak_built_once_gives_the_same_bits() {
        let mut n = 0;
        for ttheta in [300.0, 1234.5, 4499.0, 4500.0, 4501.0, 8999.0, 9100.0, 15000.0] {
            for sig in [0.001, 0.7, 25.0] {
                for gam in [0.0, 0.001, 1.3, 40.0] {
                    for (sl, hl) in [(0.0, 0.0), (0.001, 0.001), (0.02, 0.02), (0.03, 0.01), (0.01, 0.03), (0.0, 0.02), (0.02, 0.0)] {
                        let peak = FcjPeak::new(ttheta, sig, gam, sl, hl);
                        for i in -40..=40 {
                            let dtt = i as f64 * 3.7;
                            let old = [together, apart].map(|sin_cos| old_fcj_voigt(dtt, ttheta, sig, gam, sl, hl, sin_cos));
                            let new = peak.at(dtt);
                            assert!(old.iter().any(|v| v.to_bits() == new.to_bits()), "{dtt} {ttheta} {sig} {gam} {sl} {hl}: {old:?} {new}");
                            assert_eq!(old_pseudo_voigt(dtt, sig, gam).to_bits(), pseudo_voigt(dtt, sig, gam).to_bits());
                            n += new.is_finite() as usize;
                        }
                    }
                }
            }
        }
        assert!(n > 50_000, "{n} finite values");
    }
}
