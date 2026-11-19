// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// `fprime` is a port of GSAS-II 5.10.3 `GSASIIElem.FPcalc` (UChicago Argonne, LLC; see NOTICE),
// changed from Python to Rust. Method: Cromer & Liberman (1981), Acta Cryst. A37, 267,
// doi:10.1107/S0567739481000600.

//! X-ray form factors f0 (Cromer–Mann) and anomalous dispersion f′, f″.

/// One atomic orbital's photo-absorption data, as `GSASIIElem.GetXsectionCoeff` prepares it.
#[derive(Debug)]
pub struct Orbital {
    pub if_be: u8,
    pub bind_en: f64,
    pub bb: f64,
    pub xsec_ip: [f64; 5],
    pub el_eterm: f64,
    pub sedge: f64,
    pub nval: usize,
    pub lener: [f64; 11],
    pub lxsect: [f64; 11],
}

#[derive(Debug)]
pub struct ElementData {
    pub symbol: &'static str,
    pub fa: [f64; 4],
    pub fb: [f64; 4],
    pub fc: f64,
    pub orbitals: &'static [Orbital],
}

/// keV·Å, the constant in GSAS-II `GSASIImath.wavekE`.
const HC_KEV_A: f64 = 12.397639;

pub fn element(symbol: &str) -> Result<&'static ElementData, String> {
    crate::data::scatter_data::ELEMENTS
        .iter()
        .find(|e| e.symbol.eq_ignore_ascii_case(symbol))
        .ok_or_else(|| format!("no X-ray scattering data for element {symbol:?}"))
}

impl ElementData {
    /// Non-resonant form factor at `sq` = (sin θ / λ)², Å⁻².
    pub fn f0(&self, sq: f64) -> f64 {
        self.fa.iter().zip(&self.fb).map(|(a, b)| a * (-b * sq).exp()).sum::<f64>() + self.fc
    }

    /// (f′, f″) at wavelength `lambda` (Å).
    pub fn fprime(&self, lambda: f64) -> (f64, f64) {
        fpcalc(self.orbitals, HC_KEV_A / lambda)
    }
}

/// Three-point Aitken interpolation of log cross section at log energy `lkev`.
fn aitken(o: &Orbital, lkev: f64) -> f64 {
    let n = o.nval;
    let mut j = n - 1;
    for i in 0..n {
        if o.lener[i] <= lkev {
            j = i;
        }
    }
    j = j.min(n - 3);
    let mut t = [0.0; 6];
    for i in 0..3 {
        t[i] = o.lxsect[i + j];
        t[i + 3] = o.lener[i + j] - lkev;
    }
    t[1] = (t[0] * t[4] - t[1] * t[3]) / (o.lener[j + 1] - o.lener[j]);
    t[2] = (t[0] * t[5] - t[2] * t[3]) / (o.lener[j + 2] - o.lener[j]);
    (t[1] * t[5] - t[2] * t[4]) / (o.lener[j + 2] - o.lener[j + 1])
}

/// Five-point Gauss–Legendre integral of the Kramers–Kronig integrand.
fn dgauss(o: &Orbital, cx: f64, rx: f64, isig: u8) -> f64 {
    const ALG: [f64; 5] = [0.11846344252810, 0.23931433524968, 0.284444444444, 0.23931433524968, 0.11846344252810];
    const XLG: [f64; 5] = [0.04691007703067, 0.23076534494716, 0.5, 0.76923465505284, 0.95308992296933];
    let bb = o.bb;
    let b2 = bb * bb;
    let r2 = rx * rx;
    let mut d = 0.0;
    for i in 0..5 {
        let x = XLG[i];
        let x2 = x * x;
        let xs = o.xsec_ip[i];
        let s = match isig {
            0 => bb * (xs * (b2 / x2) - cx * r2) / (r2 * x2 - b2),
            1 => 0.5 * bb * b2 * xs / (x.sqrt() * (r2 * x2 - x * b2)),
            2 => {
                let t = x * x2 * r2 - b2 / x;
                2.0 * bb * (xs * b2 / (t * x2 * x2) - (cx * r2 / t))
            }
            _ => bb * b2 * (xs - o.sedge * x2) / (r2 * x2 * x2 - x2 * b2),
        };
        d += ALG[i] * s;
    }
    d
}

fn fpcalc(orbitals: &[Orbital], kev: f64) -> (f64, f64) {
    const AU: f64 = 2.80022e7;
    const C1: f64 = 0.02721;
    const C: f64 = 137.0367;
    let lkev = kev.ln();
    let rx = kev / C1;
    let (mut fp, mut fpp) = (0.0, 0.0);
    // GSAS-II subtracts the energy term of the last orbital with IfBe != 0.
    let mut el_eterm = 0.0;
    for o in orbitals {
        let bb = o.bb;
        if o.if_be != 0 {
            el_eterm = o.el_eterm;
        }
        let mut cx = 0.0;
        if o.bind_en <= kev {
            cx = aitken(o, lkev).exp() / AU;
        }
        let mut corr = 0.0;
        let fpi = if o.if_be == 0 && o.bind_en >= kev {
            cx = 0.0;
            corr = 0.5 * o.sedge * bb * bb * ((rx - bb) / (-rx - bb)).ln() / rx;
            dgauss(o, cx, rx, 3)
        } else {
            if cx != 0.0 {
                corr = -0.5 * cx * rx * ((rx + bb) / (rx - bb)).ln();
            }
            dgauss(o, cx, rx, o.if_be)
        };
        fp += (fpi + corr) * C / (2.0 * std::f64::consts::PI.powi(2));
        fpp += C * cx * rx / (4.0 * std::f64::consts::PI);
    }
    if !orbitals.is_empty() {
        fp -= el_eterm;
    }
    (fp, fpp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f0_at_zero_is_close_to_electron_count() {
        assert!((element("O").unwrap().f0(0.0) - 8.0).abs() < 0.01);
        assert!((element("xe").unwrap().f0(0.0) - 54.0).abs() < 0.01);
    }

    #[test]
    fn unknown_element_is_an_error() {
        assert!(element("Qq").is_err());
        assert!(element("").is_err());
    }
}
