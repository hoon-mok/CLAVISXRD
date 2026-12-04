// SPDX-License-Identifier: Apache-2.0
//! The L-BFGS minimizer on MMFF94 and MMFF94s against RDKit's minima (`fixtures/golden/mmff`):
//! energies, bond lengths and angles of every golden molecule, runs in slices, frozen atoms, the
//! choice of force field in `Options`, and the atoms of estimated terms.

use clavisxrd::molecule::optimize::{optimize, Descent, Optimized, Options};
use clavisxrd::molecule::{angle, energy, uff, Bond, Structure};
use serde_json::Value;

const VARIANTS: [&str; 2] = ["MMFF94", "MMFF94s"];

/// Every molecule of the RDKit MMFF goldens, from their manifest.
fn names() -> Vec<String> {
    let path = format!("{}/fixtures/golden/mmff/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut names: Vec<String> = manifest["sha256"]
        .as_object()
        .unwrap()
        .keys()
        .filter_map(|k| k.strip_prefix("fixtures/golden/mmff/")?.strip_suffix(".json").map(str::to_string))
        .collect();
    names.sort();
    names
}

fn golden(name: &str) -> Value {
    let path = format!("{}/fixtures/golden/mmff/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn points(v: &Value) -> Vec<[f64; 3]> {
    v.as_array().unwrap().iter().map(|p| std::array::from_fn(|k| p[k].as_f64().unwrap())).collect()
}

fn structure(g: &Value) -> Structure {
    Structure {
        elements: g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect(),
        xyz: points(&g["xyz"]),
        bonds: g["bonds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Bond { a: b[0].as_u64().unwrap() as usize, b: b[1].as_u64().unwrap() as usize, order: b[2].as_u64().unwrap() as u8 })
            .collect(),
        charges: g.get("charges").map_or_else(Vec::new, |c| c.as_array().unwrap().iter().map(|q| q.as_i64().unwrap() as i8).collect()),
    }
}

fn options(force_field: &str, max_steps: usize) -> Options {
    Options { max_steps, force_field: force_field.into(), ..Options::default() }
}

/// What differs from RDKit's minimum: energy beyond 0.01 kcal/mol, a bond beyond 0.002 Å, an angle
/// beyond 0.3°, or a run that did not converge. Empty when it matches.
fn off_from_rdkit(g: &Value, variant: &str, out: &Optimized) -> Vec<String> {
    let mut off = Vec::new();
    let min = &g["variants"][variant]["minimized"];
    let want = min["energy"].as_f64().unwrap();
    if !out.converged {
        off.push(format!("stopped on {} after {} steps", out.reason, out.steps));
    }
    if (out.energy - want).abs() > 0.01 {
        off.push(format!("energy {} vs RDKit {want}", out.energy));
    }
    let rd = Structure { xyz: points(&min["xyz"]), ..structure(g) };
    for b in &rd.bonds {
        let d = out.structure.distance(b.a, b.b) - rd.distance(b.a, b.b);
        if d.abs() > 0.002 {
            off.push(format!("bond {}-{} off by {d:.4} Å", b.a, b.b));
        }
    }
    for j in 0..rd.len() {
        let nb = rd.neighbours(j);
        for x in 0..nb.len() {
            for y in x + 1..nb.len() {
                let d = angle(&out.structure, nb[x], j, nb[y]) - angle(&rd, nb[x], j, nb[y]);
                if d.abs() > 0.3 {
                    off.push(format!("angle {}-{j}-{} off by {d:.3}°", nb[x], nb[y]));
                }
            }
        }
    }
    off
}

#[test]
fn every_molecule_reaches_the_rdkit_minimum_in_both_variants() {
    let mut failures = Vec::new();
    for name in names() {
        let g = golden(&name);
        let s = structure(&g);
        for variant in VARIANTS {
            let out = optimize(&s, &options(&variant.to_lowercase(), 5000)).unwrap_or_else(|e| panic!("{name} {variant}: {e}"));
            assert_eq!(out.force_field, variant.to_lowercase());
            for line in off_from_rdkit(&g, variant, &out) {
                failures.push(format!("{name} {variant}: {line}"));
            }
        }
    }
    assert!(failures.is_empty(), "{} deviations:\n{}", failures.len(), failures.join("\n"));
}

/// A descent stepped a few steps at a time keeps its L-BFGS memory, so it walks the same path as one
/// run: THF from the raw SMILES embedding in MMFF94, in slices of 5.
#[test]
fn an_mmff94_descent_stepped_in_slices_is_one_run() {
    let start = clavisxrd::molecule::smiles::embed_smiles("C1CCOC1").unwrap().structure;
    let o = options("mmff94", 2000);
    let whole = optimize(&start, &o).unwrap();
    assert!(whole.converged, "{whole:?}");
    assert_eq!(whole.force_field, "mmff94");
    let mut d = Descent::new(&start, &o).unwrap();
    let mut last = d.run(5);
    let mut slices = 1;
    while !d.done() {
        let r = d.run(5);
        assert!(r.steps > last.steps || d.done(), "no progress at {}", r.steps);
        last = r;
        slices += 1;
    }
    assert!(slices > 2, "only {slices} slices");
    assert_eq!((last.steps, last.converged, last.reason.as_str()), (whole.steps, whole.converged, whole.reason.as_str()));
    assert_eq!(last.energy, whole.energy);
    assert_eq!(last.structure.xyz, whole.structure.xyz);
}

#[test]
fn frozen_atoms_do_not_move_in_mmff() {
    let s = structure(&golden("EtOH"));
    // Start away from the minimum so that the free atoms really move.
    let mut start = s.clone();
    for (i, p) in start.xyz.iter_mut().enumerate() {
        p[0] += 0.05 * (i % 3) as f64;
    }
    for variant in ["mmff94", "mmff94s"] {
        let mut frozen = vec![false; s.len()];
        frozen[0] = true;
        frozen[2] = true;
        let out = optimize(&start, &Options { frozen, ..options(variant, 2000) }).unwrap();
        assert_eq!(out.structure.xyz[0], start.xyz[0], "{variant}");
        assert_eq!(out.structure.xyz[2], start.xyz[2], "{variant}");
        assert_ne!(out.structure.xyz[1], start.xyz[1], "{variant}: a free atom did not move");
        assert!(out.converged, "{variant}: {}", out.reason);
    }
}

#[test]
fn an_unknown_force_field_is_an_error_naming_it() {
    let s = structure(&golden("EtOH"));
    let err = optimize(&s, &options("gaff", 10)).unwrap_err();
    assert!(err.contains("gaff"), "{err}");
    let err = Descent::new(&s, &options("MMFF95", 10)).err().unwrap();
    assert!(err.contains("MMFF95"), "{err}");
    let err = energy(&s, "gaff").unwrap_err();
    assert!(err.contains("gaff"), "{err}");
}

#[test]
fn options_without_a_force_field_mean_uff() {
    let o: Options = serde_json::from_str(r#"{"max_steps": 50}"#).unwrap();
    assert_eq!(o.force_field, "uff");
    assert_eq!(serde_json::from_str::<Options>("{}").unwrap(), Options::default());
    let s = structure(&golden("EtOH"));
    let out = optimize(&s, &o).unwrap();
    assert_eq!(out.force_field, "uff");
    assert!(out.estimated.is_empty());
    let named: Options = serde_json::from_str(r#"{"force_field": "mmff94s"}"#).unwrap();
    assert_eq!(optimize(&s, &named).unwrap().force_field, "mmff94s");
}

#[test]
fn estimated_terms_are_reported_for_mmff_only() {
    let co2 = structure(&golden("CO2"));
    let out = optimize(&co2, &options("mmff94", 500)).unwrap();
    assert!(!out.estimated.is_empty(), "CO2 has estimated terms");
    assert!(out.estimated.iter().all(|t| (2..=4).contains(&t.len()) && t.iter().all(|&i| i < co2.len())));
    let etoh = structure(&golden("EtOH"));
    assert!(optimize(&etoh, &options("mmff94", 500)).unwrap().estimated.is_empty());
    assert!(optimize(&co2, &options("uff", 500)).unwrap().estimated.is_empty());
}

#[test]
fn energy_follows_the_chosen_force_field() {
    let g = golden("EtOH");
    let s = structure(&g);
    for variant in VARIANTS {
        let want = g["variants"][variant]["energy"].as_f64().unwrap();
        let got = energy(&s, &variant.to_lowercase()).unwrap();
        assert!((got - want).abs() <= 1e-4, "{variant}: {got} vs RDKit {want}");
    }
    assert_eq!(energy(&s, "uff").unwrap(), uff::ForceField::new(&s).unwrap().energy(&s.xyz));
}
