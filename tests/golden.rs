// SPDX-License-Identifier: Apache-2.0
//! T3 golden tests against GSAS-II 5.10.3 (fixtures from tools/golden/make_golden.py).

mod common;

use std::collections::HashMap;

use clavisxrd::reflections::generate;
use clavisxrd::symmetry::{expand_site, hkl_orbit, representative, SITE_TOL};
use common::*;

/// Site multiplicities GSAS-II derived when it read our CIF (the simulation project), not the
/// values stored in the lab GPX (sI LMC is stored there as 8 although (0,1/4,1/2) is 6d).
#[test]
fn sites_expand_to_gsas_multiplicity() {
    let m = manifest();
    for c in m["cases"].as_array().unwrap() {
        let name = c["reference"].as_str().unwrap();
        let s = structure(name);
        let golden: HashMap<&str, u64> =
            c["site_mult"].as_object().unwrap().iter().map(|(k, v)| (k.as_str(), v.as_u64().unwrap())).collect();
        assert_eq!(s.sites.len(), golden.len(), "{name}: site count");
        for site in &s.sites {
            let n = expand_site(&s.ops, site.frac, SITE_TOL).len() as u64;
            assert_eq!(n, golden[site.label.as_str()], "{name}/{}: images in cell", site.label);
        }
    }
}

mod scatter {
    use clavisxrd::scatter::element;

    #[test]
    fn f0_fprime_match_gsas() {
        let m = super::manifest();
        let table = m["scattering"].as_object().expect("manifest scattering");
        let (mut worst_f0, mut worst_fp) = (0.0f64, 0.0f64);
        for (el, v) in table {
            let e = element(el).unwrap();
            for (s, f0) in v["f0"].as_object().unwrap() {
                let s: f64 = s.parse().unwrap();
                worst_f0 = worst_f0.max((e.f0(s * s) - f0.as_f64().unwrap()).abs());
            }
            for (lam, a) in v["anomalous"].as_object().unwrap() {
                let (fp, fpp) = e.fprime(lam.parse().unwrap());
                let err = (fp - a["fp"].as_f64().unwrap()).abs().max((fpp - a["fpp"].as_f64().unwrap()).abs());
                assert!(err <= 1e-4, "{el} at {lam} A: f'={fp}, f''={fpp} vs {a}");
                worst_fp = worst_fp.max(err);
            }
        }
        assert!(worst_f0 <= 1e-6, "f0 abs err {worst_f0:e}");
        println!("scatter: {} elements, max f0 err {worst_f0:.1e}, max f'/f'' err {worst_fp:.1e}", table.len());
    }
}

/// Worst relative errors (|F|², Icorr) against GSAS-II over reflections with I/Imax >= 1e-4.
fn sf_errors(s: &clavisxrd::cif::Structure, case: &Case) -> (f64, f64) {
    use clavisxrd::intensity::{icorr, two_theta};
    let cell = clavisxrd::sf::UnitCell::from_structure(s).unwrap();
    let (lam, ..) = instrument(&case.instrument);
    let polariz = manifest()["polariz"].as_f64().unwrap();
    let disp = cell.dispersion(lam);
    let rows = csv(&case.refl_csv);
    let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
    let (mut wf, mut wi) = (0.0f64, 0.0f64);
    for r in rows.iter().filter(|r| r[6] * r[7] >= 1e-4 * imax) {
        let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
        let d = s.cell.d_spacing(hkl);
        let f2 = cell.f_squared(hkl, d, &disp);
        let ic = icorr(r[3] as u32, two_theta(d, lam).unwrap(), polariz, s.cell.volume());
        wf = wf.max(((f2 - r[6]) / r[6]).abs());
        wi = wi.max(((ic - r[7]) / r[7]).abs());
    }
    (wf, wi)
}

mod sf {
    use super::*;

    #[test]
    fn fcalc_sq_and_icorr_match_gsas() {
        for case in cases() {
            let (wf, wi) = sf_errors(&structure(&case.reference), &case);
            println!("{:24} max |F|^2 rel err {wf:.2e}  max Icorr rel err {wi:.2e}", case.refl_csv);
            assert!(wf <= 1e-3, "{}: |F|^2 rel err {wf:e}", case.refl_csv);
            assert!(wi <= 1e-6, "{}: Icorr rel err {wi:e}", case.refl_csv);
        }
    }

    /// Negative control: without the CH4 carbons the sI pattern no longer matches,
    /// so the comparison above really includes the guests.
    #[test]
    fn dropping_guests_breaks_agreement() {
        let case = cases().into_iter().find(|c| c.reference == "sI-CH4" && c.instrument == "cu1").unwrap();
        let mut s = structure("sI-CH4");
        s.sites.retain(|x| x.element != "C");
        let (wf, _) = sf_errors(&s, &case);
        println!("sI-CH4 without guests: max |F|^2 rel err {wf:.2e}");
        assert!(wf > 1e-2, "guest removal went unnoticed ({wf:e})");
    }
}

mod profile {
    use super::*;

    /// PSVFCJO port against GSAS-II `getFCJVoigt3` single peaks (fcj_peaks.csv).
    #[test]
    fn fcj_matches_gsas_single_peaks() {
        let rows = csv("fcj_peaks.csv");
        let mut worst = 0.0f64;
        for peak in rows.chunk_by(|a, b| a[..4] == b[..4]) {
            let peak_max = peak.iter().map(|r| r[5]).fold(0.0, f64::max);
            let mut w = 0.0f64;
            for r in peak {
                let (pos, sig, gam, shl, x, want) = (r[0], r[1], r[2], r[3], r[4], r[5]);
                let got = clavisxrd::profile::fcj_voigt((x - pos) * 100.0, pos * 100.0, sig, gam, shl / 2.0, shl / 2.0);
                // GSAS-II runs in single precision: compare relative to the peak height.
                w = w.max((got - want).abs() / peak_max);
            }
            println!("fcj peak {:?}: max |diff|/peak {w:.2e}", &peak[0][..4]);
            // Symmetric peaks agree to single precision. With asymmetry the integrand has a
            // 1/sqrt singularity at the upper limit, where GSAS-II's REAL*4 quadrature nodes
            // and sin² differences carry ~1e-4 error at low angle; the pattern Rwp test bounds
            // the effect on whole patterns.
            let tol = if peak[0][3] == 0.0 { 1e-6 } else { 2e-4 };
            assert!(w < tol, "FCJ peak {:?} differs by {w:e} of peak height", &peak[0][..4]);
            worst = worst.max(w);
        }
        println!("fcj: {} points, max |diff|/peak {worst:.2e}", rows.len());
    }
}

pub fn golden_instrument(name: &str) -> clavisxrd::pattern::Instrument {
    let m = manifest();
    let lam = &m["instruments"][name]["lam"];
    let p = &m["profile"];
    let g = |k: &str| p[k].as_f64().unwrap();
    clavisxrd::pattern::Instrument {
        radiation: clavisxrd::pattern::Radiation::XRay,
        lam1: lam.get("Lam").or_else(|| lam.get("Lam1")).unwrap().as_f64().unwrap(),
        lam2: lam.get("Lam2").map(|l2| (l2.as_f64().unwrap(), lam["I(L2)/I(L1)"].as_f64().unwrap())),
        polariz: m["polariz"].as_f64().unwrap(),
        zero: 0.0,
        uvw: [g("U"), g("V"), g("W")],
        xyz: [g("X"), g("Y"), g("Z")],
        shl: g("SH/L"),
    }
}

/// Rwp with weights 1/max(y_gsas, 1e-6·max y_gsas).
pub fn rwp(ours: &[f64], gsas: &[f64]) -> f64 {
    let floor = 1e-6 * gsas.iter().cloned().fold(0.0, f64::max);
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in ours.iter().zip(gsas) {
        let w = 1.0 / b.max(floor);
        num += w * (a - b).powi(2);
        den += w * b * b;
    }
    (num / den).sqrt()
}

mod pattern {
    use super::*;
    use clavisxrd::pattern::{simulate, Sample};

    #[test]
    fn pattern_rwp_against_gsas() {
        println!("{:24} {:>10} {:>10}", "case", "Rwp %", "sum ratio");
        let mut failures = Vec::new();
        for case in cases() {
            let rows = csv(&case.pattern_csv);
            let x: Vec<f64> = rows.iter().map(|r| r[0]).collect();
            let g: Vec<f64> = rows.iter().map(|r| r[1]).collect();
            let y = simulate(&structure(&case.reference), &golden_instrument(&case.instrument), &Sample::default(), &x, 1.0)
                .unwrap();
            let r = rwp(&y, &g) * 100.0;
            let ratio = y.iter().sum::<f64>() / g.iter().sum::<f64>();
            println!("{:24} {:>10.4} {:>10.6}", case.pattern_csv, r, ratio);
            if r > 1.0 {
                failures.push(case.pattern_csv.clone());
            }
        }
        assert!(failures.is_empty(), "Rwp > 1%: {failures:?}");
    }
}

#[test]
fn refl_hkl_mult_d() {
    for case in cases() {
        let s = structure(&case.reference);
        let (lam, lo, hi, _) = instrument(&case.instrument);
        let golden = csv(&case.refl_csv);
        let (d_hi, d_lo) = (d_from_two_theta(lam, lo), d_from_two_theta(lam, hi));
        // GSAS-II keeps reflections whose peaks reach into the range, so search a little wider.
        let ours = generate(&s, d_lo * 0.95, d_hi * 1.05).unwrap();
        let by_orbit: HashMap<[i32; 3], u32> = ours.iter().map(|r| (r.hkl, r.multiplicity)).collect();
        let mut worst_d = 0.0f64;
        let mut golden_orbits = std::collections::HashSet::new();
        for row in &golden {
            let hkl = [row[0] as i32, row[1] as i32, row[2] as i32];
            let d = s.cell.d_spacing(hkl);
            worst_d = worst_d.max(((d - row[4]) / row[4]).abs());
            let rep = representative(&hkl_orbit(&s.ops, hkl));
            let mult = by_orbit.get(&rep).unwrap_or_else(|| panic!("{}: {hkl:?} not generated", case.refl_csv));
            assert_eq!(*mult as f64, row[3], "{}: multiplicity of {hkl:?}", case.refl_csv);
            golden_orbits.insert(rep);
        }
        assert!(worst_d <= 1e-5, "{}: d rel err {worst_d:e}", case.refl_csv);
        // Every reflection we generate well inside the range must be in GSAS-II's list.
        let inner = generate(&s, d_from_two_theta(lam, hi - 0.5), d_from_two_theta(lam, lo + 0.5)).unwrap();
        for r in &inner {
            assert!(golden_orbits.contains(&r.hkl), "{}: extra reflection {:?}", case.refl_csv, r.hkl);
        }
        println!("{:24} reflections {:4} max d rel err {:.2e}", case.refl_csv, golden.len(), worst_d);
    }
}
