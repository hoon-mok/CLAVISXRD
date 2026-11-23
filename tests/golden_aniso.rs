// SPDX-License-Identifier: Apache-2.0
//! Anisotropic displacement against GSAS-II 5.10.3 (fixtures from tools/golden/make_golden_aniso.py).

mod common;

use clavisxrd::cif::{parse_cif, Structure};
use clavisxrd::sf::UnitCell;
use common::{csv, root};
use serde_json::Value;

const LAMBDA: f64 = 1.540598;

fn aniso_manifest() -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join("fixtures/golden/aniso/manifest.json")).expect("aniso manifest")).unwrap()
}

fn structure(cif: &str) -> Structure {
    parse_cif(&std::fs::read_to_string(root().join("fixtures/golden/aniso").join(cif)).unwrap()).unwrap()
}

/// Worst |F|² relative error over reflections with I/Imax >= 1e-4, as in tests/golden.rs.
fn worst(s: &Structure, refl_csv: &str) -> f64 {
    let cell = UnitCell::from_structure(s).unwrap();
    let disp = cell.dispersion(LAMBDA);
    let rows = csv(&format!("aniso/{refl_csv}"));
    let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
    rows.iter()
        .filter(|r| r[6] * r[7] >= 1e-4 * imax)
        .map(|r| {
            let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
            let f2 = cell.f_squared(hkl, s.cell.d_spacing(hkl), &disp);
            ((f2 - r[6]) / r[6]).abs()
        })
        .fold(0.0, f64::max)
}

#[test]
fn aniso_fcalc_sq_matches_gsas() {
    let m = aniso_manifest();
    for (name, c) in m["cases"].as_object().unwrap() {
        let s = structure(c["cif"].as_str().unwrap());
        for site in &s.sites {
            let g = &c["atoms"][site.label.as_str()];
            match g["adp"].as_str().unwrap() {
                "A" => {
                    let want: Vec<f64> = g["u"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                    assert_eq!(site.u_aniso.map(|u| u.to_vec()), Some(want), "{name}/{}: U_ij as GSAS-II read them", site.label);
                }
                _ => assert!(site.u_aniso.is_none() && (site.u_iso - g["u"].as_f64().unwrap()).abs() < 1e-12),
            }
        }
        let w = worst(&s, c["refl_csv"].as_str().unwrap());
        println!("{name}: {} reflections, max |F|^2 rel err {w:.2e}", c["reflections"]);
        assert!(w <= 1e-3, "{name}: |F|^2 rel err {w:e}");
    }
}

/// Negative control: dropping the off-diagonal U_ij must break the agreement, so the test above
/// really exercises the rotated anisotropic tensor and not only its diagonal.
#[test]
fn aniso_off_diagonal_terms_matter() {
    let m = aniso_manifest();
    let c = &m["cases"]["aniso-P21c"];
    let mut s = structure(c["cif"].as_str().unwrap());
    for site in &mut s.sites {
        if let Some(u) = site.u_aniso.as_mut() {
            u[3..].fill(0.0);
        }
    }
    let w = worst(&s, c["refl_csv"].as_str().unwrap());
    println!("aniso-P21c without off-diagonal U_ij: max |F|^2 rel err {w:.2e}");
    assert!(w > 1e-3, "off-diagonal U_ij went unnoticed ({w:e})");
}
