// SPDX-License-Identifier: Apache-2.0
//! UFF against RDKit 2026.03.1 (`tools/golden/make_golden_uff.py`): atom types, every term's
//! parameters, energy and gradient at the input geometry, and the analytic gradient against
//! finite differences.

use clavisxrd::molecule::uff::ForceField;
use clavisxrd::molecule::{Bond, Structure};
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

/// Molecules whose RDKit gradient is not the derivative of RDKit's own energy (the inversion about
/// P: 84 kcal/mol/Å off at the PH3 input, see `tools/golden/env.md`), so RDKit's minimizer does not
/// move them either.
const RDKIT_GRADIENT_WRONG: [&str; 1] = ["PH3"];

fn golden(name: &str) -> Value {
    let path = format!("{}/fixtures/golden/uff/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn idx(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn structure(g: &Value) -> Structure {
    Structure {
        elements: g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect(),
        xyz: g["xyz"].as_array().unwrap().iter().map(|p| std::array::from_fn(|k| num(&p[k]))).collect(),
        bonds: g["kekule"].as_array().unwrap().iter().map(|b| Bond { a: idx(&b[0]), b: idx(&b[1]), order: b[2].as_u64().unwrap() as u8 }).collect(),
        charges: vec![],
    }
}

fn close(a: f64, b: f64, abs: f64, rel: f64) -> bool {
    (a - b).abs() <= abs.max(rel * b.abs())
}

fn same_pair(x: (usize, usize), y: (usize, usize)) -> bool {
    x == y || x == (y.1, y.0)
}

#[test]
fn atom_types_match_rdkit() {
    for name in names().iter() {
        let g = golden(name);
        let ff = ForceField::new(&structure(&g)).unwrap();
        let want: Vec<&str> = g["atoms"].as_array().unwrap().iter().map(|a| a["label"].as_str().unwrap()).collect();
        assert_eq!(ff.typed.labels, want, "{name}");
        let aromatic: Vec<bool> = g["atoms"].as_array().unwrap().iter().map(|a| a["aromatic"].as_bool().unwrap()).collect();
        assert_eq!(ff.typed.aromatic, aromatic, "{name} aromaticity");
    }
}

#[test]
fn term_parameters_match_rdkit() {
    for name in names().iter() {
        let g = golden(name);
        let ff = ForceField::new(&structure(&g)).unwrap();
        let t = &g["terms"];

        let bonds = t["bond"].as_array().unwrap();
        assert_eq!(ff.bonds.len(), bonds.len(), "{name} bonds");
        for b in bonds {
            let mine = ff.bonds.iter().find(|x| same_pair((x.a, x.b), (idx(&b[0]), idx(&b[1])))).unwrap();
            assert!(close(mine.kb, num(&b[2]), 1e-9, 1e-12) && close(mine.r0, num(&b[3]), 1e-12, 1e-12), "{name} bond {b}: {mine:?}");
        }

        let angles = t["angle"].as_array().unwrap();
        assert_eq!(ff.angles.len(), angles.len(), "{name} angles");
        for a in angles {
            let mine = ff
                .angles
                .iter()
                .find(|x| x.centre == idx(&a[1]) && same_pair((x.a, x.c), (idx(&a[0]), idx(&a[2]))))
                .unwrap_or_else(|| panic!("{name}: no angle {a}"));
            assert!(close(mine.ka, num(&a[3]), 1e-9, 1e-12), "{name} angle {a}: ka {}", mine.ka);
            assert!(close(mine.theta0.to_degrees(), num(&a[4]), 1e-9, 1e-12), "{name} angle {a}: theta0 {}", mine.theta0.to_degrees());
        }

        let torsions = t["torsion"].as_array().unwrap();
        assert_eq!(ff.torsions.len(), torsions.len(), "{name} torsions");
        for x in torsions {
            let four = [idx(&x[0]), idx(&x[1]), idx(&x[2]), idx(&x[3])];
            let mine = ff
                .torsions
                .iter()
                .find(|m| [m.a, m.b, m.c, m.d] == four || [m.d, m.c, m.b, m.a] == four)
                .unwrap_or_else(|| panic!("{name}: no torsion {x}"));
            assert!(close(mine.v, num(&x[4]), 1e-12, 1e-12), "{name} torsion {x}: V {}", mine.v);
        }

        let inversions = t["inversion"].as_array().unwrap();
        let centres: Vec<usize> = inversions.iter().map(|x| idx(&x[1])).collect();
        assert_eq!(ff.inversions.len(), 3 * centres.len(), "{name} inversions");
        for x in inversions {
            let mine = ff.inversions.iter().find(|m| m.centre == idx(&x[1])).unwrap();
            assert!(close(mine.k, num(&x[4]), 1e-12, 1e-12), "{name} inversion {x}: K {}", mine.k);
        }

        let vdw = t["vdw"].as_array().unwrap();
        assert_eq!(ff.vdw.len(), vdw.len(), "{name} van der Waals pairs");
        for x in vdw {
            let mine = ff.vdw.iter().find(|m| same_pair((m.a, m.b), (idx(&x[0]), idx(&x[1])))).unwrap();
            assert!(close(mine.x, num(&x[2]), 1e-12, 1e-12) && close(mine.d, num(&x[3]), 1e-12, 1e-12), "{name} vdw {x}");
        }
    }
}

#[test]
fn energy_and_gradient_match_rdkit() {
    for name in names().iter() {
        let g = golden(name);
        let s = structure(&g);
        let ff = ForceField::new(&s).unwrap();
        let mut grad = vec![[0.0; 3]; s.len()];
        let e = ff.energy_and_gradient(&s.xyz, Some(&mut grad));
        let want = num(&g["energy"]);
        assert!(close(e, want, 1e-4, 1e-6), "{name}: energy {e} vs RDKit {want}");
        if RDKIT_GRADIENT_WRONG.contains(&name.as_str()) {
            // Checked against finite differences below instead.
            continue;
        }
        let rd: Vec<f64> = g["gradient"].as_array().unwrap().iter().map(num).collect();
        for (i, gi) in grad.iter().enumerate() {
            for k in 0..3 {
                assert!((gi[k] - rd[3 * i + k]).abs() <= 1e-4, "{name}: gradient atom {i} axis {k}: {} vs RDKit {}", gi[k], rd[3 * i + k]);
            }
        }
    }
}

#[test]
fn the_gradient_is_the_derivative_of_the_energy() {
    for name in names().iter() {
        let g = golden(name);
        let s = structure(&g);
        let ff = ForceField::new(&s).unwrap();
        let mut grad = vec![[0.0; 3]; s.len()];
        ff.energy_and_gradient(&s.xyz, Some(&mut grad));
        let h = 1e-5;
        for i in 0..s.len() {
            for k in 0..3 {
                let mut plus = s.xyz.clone();
                let mut minus = s.xyz.clone();
                plus[i][k] += h;
                minus[i][k] -= h;
                let fd = (ff.energy(&plus) - ff.energy(&minus)) / (2.0 * h);
                assert!((fd - grad[i][k]).abs() <= 1e-4, "{name}: atom {i} axis {k}: analytic {} vs numeric {fd}", grad[i][k]);
            }
        }
    }
}

#[test]
fn molecules_the_force_field_cannot_take_are_refused_with_a_reason() {
    let bare = Structure { elements: vec!["C".into(), "C".into()], xyz: vec![[0.0; 3], [1.5, 0.0, 0.0]], bonds: vec![Bond { a: 0, b: 1, order: 1 }], charges: vec![] };
    let e = ForceField::new(&bare).unwrap_err();
    assert!(e.contains("add hydrogens"), "{e}");
    let mut stacked = structure(&golden("CH4"));
    stacked.xyz[2] = stacked.xyz[1];
    let e = ForceField::new(&stacked).unwrap_err();
    assert!(e.contains("same place"), "{e}");
    let mut crowded = structure(&golden("CH4"));
    for k in 0..7 {
        crowded.elements.push("H".into());
        crowded.xyz.push([3.0 + k as f64, 3.0, 3.0]);
        crowded.bonds.push(Bond { a: 0, b: crowded.len() - 1, order: 1 });
    }
    let e = ForceField::new(&crowded).unwrap_err();
    assert!(e.contains("at most 6"), "{e}");
    let mut broken = structure(&golden("CH4"));
    broken.bonds.push(Bond { a: 0, b: 9, order: 1 });
    assert!(ForceField::new(&broken).is_err());
    // Sulfur with three single bonds has no UFF type.
    let bad = Structure {
        elements: vec!["H".into(), "S".into(), "H".into(), "H".into()],
        xyz: vec![[1.3, 0.0, 0.0], [0.0; 3], [0.0, 1.3, 0.0], [0.0, 0.0, 1.3]],
        bonds: vec![Bond { a: 1, b: 0, order: 1 }, Bond { a: 1, b: 2, order: 1 }, Bond { a: 1, b: 3, order: 1 }],
        charges: vec![],
    };
    let e = ForceField::new(&bad).unwrap_err();
    assert!(e.contains("atom 2"), "{e}");
}
