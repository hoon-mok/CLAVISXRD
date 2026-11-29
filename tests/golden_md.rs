// SPDX-License-Identifier: Apache-2.0
//! P1.5 golden tests: MD frames as P1 supercells against GSAS-II 5.10.3
//! (fixtures from tools/golden/make_golden_md.py), plus a symmetry-free consistency check.

mod common;

use std::collections::{HashMap, HashSet};

use clavisxrd::cell::Cell;
use clavisxrd::cif::{Site, Structure};
use clavisxrd::gro::read_frame;
use clavisxrd::intensity::{icorr, two_theta};
use clavisxrd::md::structure_from_frame;
use clavisxrd::pattern::{simulate, Instrument, Sample};
use clavisxrd::reflections::generate;
use clavisxrd::sf::UnitCell;
use clavisxrd::symmetry::SymOp;
use common::*;
use serde_json::Value;

fn md_manifest() -> Value {
    let text = std::fs::read_to_string(root().join("fixtures/golden/md/manifest.json")).expect("md manifest");
    serde_json::from_str(&text).expect("md manifest JSON")
}

fn md_csv(name: &str) -> Vec<Vec<f64>> {
    csv(&format!("md/{name}"))
}

/// Cu Kα1 with the P1 golden profile (`instrument_cu1.instprm`).
fn cu1() -> Instrument {
    let m = manifest();
    let p = &m["profile"];
    let g = |k: &str| p[k].as_f64().unwrap();
    Instrument {
        radiation: clavisxrd::pattern::Radiation::XRay,
        lam1: m["instruments"]["cu1"]["lam"]["Lam"].as_f64().unwrap(),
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

fn md_structure(case: &Value) -> Structure {
    let gro = std::fs::read_to_string(root().join(case["gro"].as_str().unwrap())).expect("gro");
    structure_from_frame(&read_frame(&gro, 0).unwrap(), true, case["uiso"].as_f64().unwrap()).unwrap()
}

/// A P1 reflection and its Friedel mate, in one canonical order.
fn friedel(h: [i32; 3]) -> [i32; 3] {
    h.max([-h[0], -h[1], -h[2]])
}

#[test]
fn md_supercells_match_gsas() {
    let m = md_manifest();
    let (lo, hi, _) = {
        let r: Vec<f64> = m["range"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        (r[0], r[1], r[2])
    };
    let inst = cu1();
    for (name, case) in m["cases"].as_object().unwrap() {
        let s = md_structure(case);
        let counts = case["elements"].as_object().unwrap();
        let n: u64 = counts.values().map(|v| v.as_u64().unwrap()).sum();
        assert_eq!(s.sites.len() as u64, n, "{name}: atom count");

        // Reflections: indices, multiplicity and d.
        let golden = md_csv(case["refl_csv"].as_str().unwrap());
        let cell = UnitCell::from_structure(&s).unwrap();
        let disp = cell.dispersion(inst.lam1);
        let (mut wd, mut wf) = (0.0f64, 0.0f64);
        let mut golden_set = HashSet::new();
        for r in &golden {
            let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
            assert_eq!(r[3], 2.0, "{name}: P1 multiplicity of {hkl:?}");
            let d = s.cell.d_spacing(hkl);
            wd = wd.max(((d - r[4]) / r[4]).abs());
            let f2 = cell.f_squared(hkl, d, &disp);
            wf = wf.max(((f2 - r[6]) / r[6]).abs());
            let ic = icorr(2, two_theta(d, inst.lam1).unwrap(), inst.polariz, s.cell.volume());
            assert!(((ic - r[7]) / r[7]).abs() <= 1e-6, "{name}: Icorr of {hkl:?}");
            golden_set.insert(friedel(hkl));
        }
        // Every reflection we find well above the floor, well inside the range, is in GSAS-II's list.
        let d = |t: f64| d_from_two_theta(inst.lam1, t);
        let ours = generate(&s, d(hi - 0.5), d(lo + 0.5)).unwrap();
        let intensity: Vec<f64> = ours
            .iter()
            .map(|r| cell.f_squared(r.hkl, r.d, &disp) * icorr(2, two_theta(r.d, inst.lam1).unwrap(), inst.polariz, s.cell.volume()))
            .collect();
        let imax = intensity.iter().cloned().fold(0.0, f64::max);
        let mut checked = 0;
        for (r, i) in ours.iter().zip(&intensity) {
            assert_eq!(r.multiplicity, 2, "{name}: {:?}", r.hkl);
            if *i >= 2e-4 * imax {
                assert!(golden_set.contains(&friedel(r.hkl)), "{name}: {:?} missing from GSAS-II list", r.hkl);
                checked += 1;
            }
        }

        // Whole pattern.
        let rows = md_csv(case["pattern_csv"].as_str().unwrap());
        let x: Vec<f64> = rows.iter().map(|r| r[0]).collect();
        let g: Vec<f64> = rows.iter().map(|r| r[1]).collect();
        let y = simulate(&s, &inst, &Sample::default(), &x, 1.0).unwrap();
        let r = rwp(&y, &g) * 100.0;
        println!(
            "{name:15} atoms {n:5} golden refl {:4} checked {checked:4}  max d rel {wd:.1e}  max |F|^2 rel {wf:.2e}  Rwp {r:.4} %",
            golden.len()
        );
        assert!(wd <= 1e-6, "{name}: d rel err {wd:e}");
        assert!(wf <= 1e-3, "{name}: |F|^2 rel err {wf:e}");
        assert!(r <= 1.0, "{name}: Rwp {r} %");
    }
}

/// The symmetric sI-CH4 reference, expanded through its operators into a 2×2×2 P1 supercell,
/// gives the same peaks as the symmetric calculation, so the P1 path loses nothing.
#[test]
fn p1_supercell_equals_symmetric_reference() {
    let s = structure("sI-CH4");
    let cell = UnitCell::from_structure(&s).unwrap();
    let mut merged: HashMap<(usize, [i64; 3], u64), f64> = HashMap::new();
    for a in &cell.atoms {
        for t in 0..8 {
            let shift = [(t & 1) as f64, ((t >> 1) & 1) as f64, ((t >> 2) & 1) as f64];
            let f = [0, 1, 2].map(|i| ((a.frac[i].rem_euclid(1.0) + shift[i]) / 2.0).rem_euclid(1.0));
            let key = (a.element, f.map(|v| (v * 1e7).round() as i64), a.u_iso.to_bits());
            *merged.entry(key).or_default() += a.weight;
        }
    }
    let p = s.parameters;
    let big = Cell::from_parameters(2.0 * p[0], 2.0 * p[1], 2.0 * p[2], p[3], p[4], p[5]).unwrap();
    let mut sites: Vec<Site> = merged
        .into_iter()
        .map(|((el, f, u), w)| Site {
            label: String::new(),
            element: cell.elements[el].symbol.to_string(),
            frac: f.map(|v| v as f64 / 1e7),
            occupancy: w,
            u_iso: f64::from_bits(u),
            u_aniso: None,
            sites_per_cell: None,
        })
        .collect();
    sites.sort_by(|a, b| a.frac.partial_cmp(&b.frac).unwrap().then(a.element.cmp(&b.element)));
    let super_s = Structure {
        name: "sI-CH4 2x2x2".into(),
        parameters: [2.0 * p[0], 2.0 * p[1], 2.0 * p[2], p[3], p[4], p[5]],
        cell: big,
        ops: vec![SymOp::parse("x,y,z").unwrap()],
        sites,
        space_group: None,
        warnings: Vec::new(),
    };
    let x: Vec<f64> = (0..=5500).map(|i| 5.0 + 0.01 * i as f64).collect();
    let inst = cu1();
    let sym = simulate(&s, &inst, &Sample::default(), &x, 1.0).unwrap();
    let sup = simulate(&super_s, &inst, &Sample::default(), &x, 1.0).unwrap();
    // Supercell reflection 2h sits at the d of h with F = 8 F(h); odd indices cancel. GSAS-II
    // scales intensity per cell (Icorr ∝ 1/V), so each peak is 64/8 = 8× the symmetric one.
    let sym: Vec<f64> = sym.iter().map(|v| 8.0 * v).collect();
    let r = rwp(&sup, &sym) * 100.0;
    let ratio = sup.iter().sum::<f64>() / sym.iter().sum::<f64>();
    println!("sI-CH4 2x2x2 P1 ({} sites) vs 8 × symmetric: Rwp {r:.2e} %, sum ratio {ratio:.12}", super_s.sites.len());
    assert!(r <= 1e-6, "P1 supercell differs from the symmetric pattern: Rwp {r} %");
}

/// Leaving the hydrogens out changes the MD pattern (the switch really acts).
#[test]
fn hydrogen_switch_changes_pattern() {
    let gro = std::fs::read_to_string(root().join("fixtures/md/sI_222.gro")).unwrap();
    let f = read_frame(&gro, 0).unwrap();
    let with_h = structure_from_frame(&f, true, 0.01).unwrap();
    let no_h = structure_from_frame(&f, false, 0.01).unwrap();
    assert_eq!(no_h.sites.len(), 368);
    assert!(no_h.sites.iter().all(|s| s.element == "O"));
    let x: Vec<f64> = (0..=2500).map(|i| 5.0 + 0.02 * i as f64).collect();
    let a = simulate(&with_h, &cu1(), &Sample::default(), &x, 1.0).unwrap();
    let b = simulate(&no_h, &cu1(), &Sample::default(), &x, 1.0).unwrap();
    let r = rwp(&b, &a) * 100.0;
    println!("sI_222 O-only vs with H: Rwp {r:.2} %");
    assert!(r > 0.1, "hydrogen switch had no visible effect ({r} %)");
    assert!(structure_from_frame(&f, true, -0.01).is_err());
    assert!(structure_from_frame(&f, true, f64::NAN).is_err());
    assert!(structure_from_frame(&f, true, 0.2).is_err());
}
