// SPDX-License-Identifier: Apache-2.0
//! Constant-wavelength neutron (PNC) against GSAS-II 5.10.3 (fixtures from tools/golden/make_golden_neutron.py).

mod common;

use clavisxrd::cif::parse_cif;
use clavisxrd::intensity::{icorr, two_theta};
use clavisxrd::pattern::{simulate, Instrument, Radiation, Sample};
use clavisxrd::sf::UnitCell;
use common::{csv, root, structure};
use serde_json::Value;

fn neutron_manifest() -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join("fixtures/golden/neutron/manifest.json")).expect("neutron manifest")).unwrap()
}

/// The PNC golden instrument. `polariz` is the file's 0.5, which GSAS-II ignores for neutrons.
fn pnc(m: &Value) -> Instrument {
    let p = &m["profile"];
    let g = |k: &str| p[k].as_f64().unwrap();
    Instrument {
        radiation: Radiation::Neutron,
        lam1: m["lam"].as_f64().unwrap(),
        lam2: None,
        polariz: m["polariz_in_file"].as_f64().unwrap(),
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
fn neutron_fcalc_icorr_and_pattern_match_gsas() {
    let m = neutron_manifest();
    let inst = pnc(&m);
    for c in m["cases"].as_array().unwrap() {
        let name = c["reference"].as_str().unwrap();
        let s = structure(name);
        let cell = UnitCell::from_structure(&s).unwrap();
        let b = cell.neutron_lengths().unwrap();
        let rows = csv(&format!("neutron/{}", c["refl_csv"].as_str().unwrap()));
        let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
        let (mut wf, mut wi) = (0.0f64, 0.0f64);
        for r in rows.iter().filter(|r| r[6] * r[7] >= 1e-4 * imax) {
            let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
            let d = s.cell.d_spacing(hkl);
            let f2 = cell.f_squared_neutron(hkl, d, &b);
            let ic = icorr(r[3] as u32, two_theta(d, inst.lam1).unwrap(), 1.0, s.cell.volume());
            wf = wf.max(((f2 - r[6]) / r[6]).abs());
            wi = wi.max(((ic - r[7]) / r[7]).abs());
        }
        let pat = csv(&format!("neutron/{}", c["pattern_csv"].as_str().unwrap()));
        let x: Vec<f64> = pat.iter().map(|r| r[0]).collect();
        let g: Vec<f64> = pat.iter().map(|r| r[1]).collect();
        let y = simulate(&s, &inst, &Sample::default(), &x, 1.0).unwrap();
        let r = rwp(&y, &g) * 100.0;
        println!("{name} PNC: max |F|^2 rel err {wf:.2e}, max Icorr rel err {wi:.2e}, Rwp {r:.4} %");
        assert!(wf <= 1e-3, "{name}: |F|^2 rel err {wf:e}");
        assert!(wi <= 1e-6, "{name}: Icorr rel err {wi:e}");
        assert!(r <= 1.0, "{name}: Rwp {r} %");
    }
}

/// Negative control: treating the neutron pattern as X-ray (f0 + polarisation 0.5) must fail.
#[test]
fn xray_path_does_not_match_neutron_golden() {
    let m = neutron_manifest();
    let inst = Instrument { radiation: Radiation::XRay, ..pnc(&m) };
    let pat = csv("neutron/Ih_pnc_pattern.csv");
    let x: Vec<f64> = pat.iter().map(|r| r[0]).collect();
    let g: Vec<f64> = pat.iter().map(|r| r[1]).collect();
    let y = simulate(&structure("Ih"), &inst, &Sample::default(), &x, 1.0).unwrap();
    let r = rwp(&y, &g) * 100.0;
    println!("Ih computed as X-ray against the PNC golden: Rwp {r:.1} %");
    assert!(r > 10.0, "X-ray path went unnoticed (Rwp {r} %)");
}

/// Resonant absorbers (GSAS-II `BW-LS` entries such as natural Gd) are refused, not guessed.
#[test]
fn resonant_nucleus_is_an_error() {
    let cif = "data_gd\n_cell_length_a 4\n_cell_length_b 4\n_cell_length_c 4\n_cell_angle_alpha 90\n_cell_angle_beta 90\n_cell_angle_gamma 90\n_symmetry_space_group_name_H-M 'P 1'\nloop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n_atom_site_U_iso_or_equiv\nGd1 Gd 0 0 0 0.01\n";
    let s = parse_cif(cif).unwrap();
    let e = UnitCell::from_structure(&s).unwrap().neutron_lengths().unwrap_err();
    assert!(e.contains("resonant"), "{e}");
    let x: Vec<f64> = (0..100).map(|i| 10.0 + 0.5 * i as f64).collect();
    let inst = pnc(&neutron_manifest());
    assert!(simulate(&s, &inst, &Sample::default(), &x, 1.0).is_err());
}
