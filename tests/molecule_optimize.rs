// SPDX-License-Identifier: Apache-2.0
//! The L-BFGS minimizer against RDKit's UFF minima (`fixtures/golden/uff`): energies, bond
//! lengths and angles, shifted starts, frozen atoms, and runs in slices.

use clavisxrd::molecule::optimize::{optimize, Descent, Optimized, Options};
use clavisxrd::molecule::uff::ForceField;
use clavisxrd::molecule::{angle, Bond, Structure};
use serde_json::Value;

/// Every molecule of the RDKit UFF goldens, from their manifest.
fn names() -> Vec<String> {
    let path = format!("{}/fixtures/golden/uff/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut names: Vec<String> = manifest["sha256"]
        .as_object()
        .unwrap()
        .keys()
        .filter_map(|k| k.strip_prefix("fixtures/golden/uff/")?.strip_suffix(".json").map(str::to_string))
        .collect();
    names.sort();
    names
}

fn golden(name: &str) -> Value {
    let path = format!("{}/fixtures/golden/uff/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn points(v: &Value) -> Vec<[f64; 3]> {
    v.as_array().unwrap().iter().map(|p| std::array::from_fn(|k| num(&p[k]))).collect()
}

fn structure(g: &Value) -> Structure {
    Structure {
        elements: g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect(),
        xyz: points(&g["xyz"]),
        bonds: g["kekule"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Bond { a: b[0].as_u64().unwrap() as usize, b: b[1].as_u64().unwrap() as usize, order: b[2].as_u64().unwrap() as u8 })
            .collect(),
        charges: vec![],
    }
}

fn run(s: &Structure, max_steps: usize) -> Optimized {
    optimize(s, &Options { max_steps, ..Options::default() }).unwrap()
}

/// Molecules whose RDKit gradient is not the derivative of RDKit's energy (see `tests/uff_golden.rs`).
const RDKIT_GRADIENT_WRONG: [&str; 1] = ["PH3"];

/// Energy within 0.01 kcal/mol of RDKit's minimum, bonds within 0.002 Å and angles within 0.3°.
fn assert_rdkit_minimum(name: &str, g: &Value, out: &Optimized) {
    let want = num(&g["minimized"]["energy"]);
    assert!(out.converged, "{name}: stopped on {}", out.reason);
    if RDKIT_GRADIENT_WRONG.contains(&name) {
        // RDKit's minimizer leaves these where they started; ours must at least go lower.
        assert!(out.energy < want - 0.01, "{name}: {} vs RDKit's unmoved {want}", out.energy);
        return;
    }
    assert!((out.energy - want).abs() <= 0.01, "{name}: {} vs RDKit {want}", out.energy);
    let rd = Structure { xyz: points(&g["minimized"]["xyz"]), ..structure(g) };
    for b in &rd.bonds {
        let d = out.structure.distance(b.a, b.b) - rd.distance(b.a, b.b);
        assert!(d.abs() <= 0.002, "{name}: bond {}-{} off by {d:.4} Å", b.a, b.b);
    }
    for j in 0..rd.len() {
        let nb = rd.neighbours(j);
        for x in 0..nb.len() {
            for y in x + 1..nb.len() {
                let d = angle(&out.structure, nb[x], j, nb[y]) - angle(&rd, nb[x], j, nb[y]);
                assert!(d.abs() <= 0.3, "{name}: angle {}-{j}-{} off by {d:.3}°", nb[x], nb[y]);
            }
        }
    }
}

#[test]
fn every_molecule_reaches_the_rdkit_minimum() {
    for name in names().iter() {
        let g = golden(name);
        assert_rdkit_minimum(name, &g, &run(&structure(&g), 2000));
    }
}

#[test]
fn shifted_starts_converge() {
    for name in names().iter() {
        let g = golden(name);
        let mut s = structure(&g);
        let pattern = [[0.3, 0.0, 0.0], [0.0, 0.3, 0.0], [0.0, 0.0, 0.3], [-0.3, 0.0, 0.0], [0.0, -0.3, 0.0], [0.0, 0.0, -0.3]];
        for (i, p) in s.xyz.iter_mut().enumerate() {
            for k in 0..3 {
                p[k] += pattern[i % 6][k];
            }
        }
        let out = run(&s, 2000);
        assert!(out.converged, "{name}: stopped on {} after {} steps", out.reason, out.steps);
        assert!(out.energy <= num(&g["minimized"]["energy"]) + 0.01, "{name}: {}", out.energy);
    }
}

#[test]
fn frozen_atoms_do_not_move() {
    let g = golden("EtOH");
    let s = structure(&g);
    let mut frozen = vec![false; s.len()];
    frozen[0] = true;
    frozen[2] = true;
    let out = optimize(&s, &Options { frozen, ..Options::default() }).unwrap();
    assert_eq!(out.structure.xyz[0], s.xyz[0]);
    assert_eq!(out.structure.xyz[2], s.xyz[2]);
    assert!(out.converged && out.energy < ForceField::new(&s).unwrap().energy(&s.xyz));
    let wrong = optimize(&s, &Options { frozen: vec![true], ..Options::default() }).unwrap_err();
    assert!(wrong.contains("frozen"), "{wrong}");
}

#[test]
fn slices_continue_the_descent() {
    let g = golden("EtOH");
    let s = structure(&g);
    let whole = run(&s, 500);
    let mut part = s.clone();
    let mut last = None;
    for _ in 0..25 {
        let out = run(&part, 20);
        assert!(out.steps <= 20);
        part = out.structure.clone();
        last = Some(out);
    }
    let last = last.unwrap();
    assert!((last.energy - whole.energy).abs() <= 1e-6, "slices {} vs one run {}", last.energy, whole.energy);
    let first = run(&s, 20);
    assert_eq!((first.steps, first.reason.as_str(), first.converged), (20, "steps", false));
}

#[test]
fn the_same_input_gives_the_same_output() {
    let g = golden("neohexane");
    let a = serde_json::to_string(&run(&structure(&g), 500)).unwrap();
    let b = serde_json::to_string(&run(&structure(&g), 500)).unwrap();
    assert_eq!(a, b);
}

/// A descent stepped a few steps at a time keeps its L-BFGS memory, so it walks the same path as one
/// run: THF from the raw SMILES embedding, whose ring needs the memory to converge, in slices of 5.
#[test]
fn a_descent_stepped_in_slices_is_one_run() {
    let start = clavisxrd::molecule::smiles::embed_smiles("C1CCOC1").unwrap().structure;
    let whole = optimize(&start, &Options { max_steps: 2000, ..Options::default() }).unwrap();
    assert!(whole.converged, "{whole:?}");
    let mut d = Descent::new(&start, &Options { max_steps: 2000, ..Options::default() }).unwrap();
    let mut last = d.run(5);
    let mut slices = 1;
    while !d.done() {
        let r = d.run(5);
        assert!(r.steps > last.steps || d.done(), "no progress at {}", r.steps);
        last = r;
        slices += 1;
    }
    assert!(slices > 10);
    assert_eq!((last.steps, last.converged, last.reason.as_str()), (whole.steps, whole.converged, whole.reason.as_str()));
    assert_eq!(last.energy, whole.energy);
    assert_eq!(last.structure.xyz, whole.structure.xyz);
}
