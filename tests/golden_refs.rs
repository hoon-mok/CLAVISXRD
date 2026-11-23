// SPDX-License-Identifier: Apache-2.0
//! Semiclathrate and dry-ice references against GSAS-II 5.10.3 (fixtures from tools/golden/make_golden_refs.py).

mod common;

use clavisxrd::pattern::{simulate, Instrument, Radiation, Sample};
use clavisxrd::sf::UnitCell;
use clavisxrd::symmetry::{expand_site, SITE_TOL};
use common::{csv, manifest, root, structure};
use serde_json::Value;

fn refs_manifest() -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join("fixtures/golden/refs/manifest.json")).expect("refs manifest")).unwrap()
}

/// The P1 golden instruments (`instrument_cu1` / `instrument_sync`), as tests/golden.rs builds them.
fn instrument(name: &str) -> Instrument {
    let m = manifest();
    let p = &m["profile"];
    let g = |k: &str| p[k].as_f64().unwrap();
    Instrument {
        radiation: Radiation::XRay,
        lam1: m["instruments"][name]["lam"]["Lam"].as_f64().unwrap(),
        lam2: None,
        polariz: m["polariz"].as_f64().unwrap(),
        zero: 0.0,
        uvw: [g("U"), g("V"), g("W")],
        xyz: [g("X"), g("Y"), g("Z")],
        shl: g("SH/L"),
    }
}

fn rwp(ours: &[f64], gsas: &[f64]) -> f64 {
    let floor = 1e-6 * gsas.iter().cloned().fold(0.0, f64::max);
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in ours.iter().zip(gsas) {
        let w = 1.0 / b.max(floor);
        num += w * (a - b).powi(2);
        den += w * b * b;
    }
    (num / den).sqrt()
}

#[test]
fn reference_cifs_match_gsas() {
    let m = refs_manifest();
    for c in m["cases"].as_array().unwrap() {
        let (name, inst_name) = (c["reference"].as_str().unwrap(), c["instrument"].as_str().unwrap());
        let s = structure(name);
        assert!(s.warnings.is_empty(), "{name}: {:?}", s.warnings);
        assert_eq!(s.sites.len() as u64, c["sites"].as_u64().unwrap(), "{name}: site count");
        for site in &s.sites {
            let want = c["site_mult"][site.label.as_str()].as_u64().unwrap_or_else(|| panic!("{name}: {} not in GSAS-II", site.label));
            assert_eq!(expand_site(&s.ops, site.frac, SITE_TOL).len() as u64, want, "{name}/{}: multiplicity", site.label);
        }

        let inst = instrument(inst_name);
        let cell = UnitCell::from_structure(&s).unwrap();
        let disp = cell.dispersion(inst.lam1);
        let rows = csv(&format!("refs/{}", c["refl_csv"].as_str().unwrap()));
        let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
        let wf = rows
            .iter()
            .filter(|r| r[6] * r[7] >= 1e-4 * imax)
            .map(|r| {
                let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
                ((cell.f_squared(hkl, s.cell.d_spacing(hkl), &disp) - r[6]) / r[6]).abs()
            })
            .fold(0.0, f64::max);
        let pat = csv(&format!("refs/{}", c["pattern_csv"].as_str().unwrap()));
        let x: Vec<f64> = pat.iter().map(|r| r[0]).collect();
        let g: Vec<f64> = pat.iter().map(|r| r[1]).collect();
        let r = rwp(&simulate(&s, &inst, &Sample::default(), &x, 1.0).unwrap(), &g) * 100.0;
        println!("{name:10} {inst_name:5} sites {:3} refl {:5}  max |F|^2 rel err {wf:.2e}  Rwp {r:.4} %", s.sites.len(), rows.len());
        assert!(wf <= 1e-3, "{name} {inst_name}: |F|^2 rel err {wf:e}");
        assert!(r <= 1.0, "{name} {inst_name}: Rwp {r} %");
    }
}

/// Negative control: without the cations (C, N, P sites; water and Br stay), the semiclathrate
/// patterns no longer match, so the agreement above really includes the guests.
#[test]
fn dropping_cations_breaks_semiclathrate_agreement() {
    for name in ["TBAB-P-4", "TBPB-Pmma"] {
        let mut s = structure(name);
        let before = s.sites.len();
        s.sites.retain(|x| !matches!(x.element.as_str(), "C" | "N" | "P"));
        assert!(s.sites.len() < before, "{name}: no cation sites found");
        let pat = csv(&format!("refs/{name}_cu1_pattern.csv"));
        let x: Vec<f64> = pat.iter().map(|r| r[0]).collect();
        let g: Vec<f64> = pat.iter().map(|r| r[1]).collect();
        let r = rwp(&simulate(&s, &instrument("cu1"), &Sample::default(), &x, 1.0).unwrap(), &g) * 100.0;
        println!("{name} without cations: Rwp {r:.1} %");
        assert!(r > 1.0, "{name}: cation removal went unnoticed (Rwp {r} %)");
    }
}

/// Negative control: TBAB (P-4) has no inversion centre, so with Br anomalous scattering the
/// Friedel mate −h has a different |F|². Evaluating it instead of GSAS-II's member must fail.
#[test]
fn friedel_mate_breaks_noncentrosymmetric_agreement() {
    let s = structure("TBAB-P-4");
    let cell = UnitCell::from_structure(&s).unwrap();
    let disp = cell.dispersion(instrument("cu1").lam1);
    let rows = csv("refs/TBAB-P-4_cu1_refl.csv");
    let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
    let w = rows
        .iter()
        .filter(|r| r[6] * r[7] >= 1e-4 * imax)
        .map(|r| {
            let mate = [-r[0] as i32, -r[1] as i32, -r[2] as i32];
            ((cell.f_squared(mate, s.cell.d_spacing(mate), &disp) - r[6]) / r[6]).abs()
        })
        .fold(0.0, f64::max);
    println!("TBAB-P-4 Friedel mates: max |F|^2 rel err {w:.2e}");
    assert!(w > 1e-3, "Friedel mates went unnoticed ({w:e})");
}
