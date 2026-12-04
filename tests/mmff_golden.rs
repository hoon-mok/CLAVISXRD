// SPDX-License-Identifier: Apache-2.0
//! MMFF94 and MMFF94s against RDKit 2026.03.1 (`tools/golden/make_golden_mmff.py`): atom types and
//! charges of the 25 golden molecules, and the refusal of elements MMFF has no types for.

use clavisxrd::molecule::mmff::{params::tables, type_atoms};
use clavisxrd::molecule::{Bond, Structure};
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

fn structure(g: &Value) -> Structure {
    Structure {
        elements: g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect(),
        xyz: g["xyz"].as_array().unwrap().iter().map(|p| std::array::from_fn(|k| p[k].as_f64().unwrap())).collect(),
        bonds: g["bonds"].as_array().unwrap().iter().map(|b| Bond { a: b[0].as_u64().unwrap() as usize, b: b[1].as_u64().unwrap() as usize, order: b[2].as_u64().unwrap() as u8 }).collect(),
        charges: vec![],
    }
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

#[test]
fn the_golden_set_is_the_25_molecules() {
    assert_eq!(names().len(), 25);
}

#[test]
fn atom_types_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        let typed = type_atoms(&structure(&g)).unwrap_or_else(|e| panic!("{name}: {e}"));
        for variant in VARIANTS {
            let want: Vec<u8> = g["variants"][variant]["types"].as_array().unwrap().iter().map(|t| t.as_u64().unwrap() as u8).collect();
            assert_eq!(typed.types, want, "{name} {variant}: atom types");
        }
    }
}

#[test]
fn formal_charges_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        let typed = type_atoms(&structure(&g)).unwrap_or_else(|e| panic!("{name}: {e}"));
        for variant in VARIANTS {
            let want = floats(&g["variants"][variant]["formal_charges"]);
            assert_eq!(typed.formal_charges.len(), want.len(), "{name} {variant}");
            for (i, (mine, rd)) in typed.formal_charges.iter().zip(&want).enumerate() {
                assert!((mine - rd).abs() <= 1e-9, "{name} {variant}: formal charge of atom {i}: {mine} vs RDKit {rd}");
            }
        }
    }
}

#[test]
fn partial_charges_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        let typed = type_atoms(&structure(&g)).unwrap_or_else(|e| panic!("{name}: {e}"));
        for variant in VARIANTS {
            let want = floats(&g["variants"][variant]["partial_charges"]);
            assert_eq!(typed.partial_charges.len(), want.len(), "{name} {variant}");
            for (i, (mine, rd)) in typed.partial_charges.iter().zip(&want).enumerate() {
                assert!((mine - rd).abs() <= 1e-4, "{name} {variant}: partial charge of atom {i}: {mine} vs RDKit {rd}");
            }
        }
    }
}

#[test]
fn elements_without_mmff_types_are_refused_with_a_pointer_to_uff() {
    for el in ["Xe", "Fe"] {
        let lone = Structure { elements: vec![el.into()], xyz: vec![[0.0; 3]], bonds: vec![], charges: vec![] };
        let e = type_atoms(&lone).unwrap_err();
        assert_eq!(e, format!("MMFF94 has no type for atom 0 ({el}); use UFF"));
    }
    let mut methane = structure(&golden("CH4"));
    methane.elements[3] = "Si".into();
    let e = type_atoms(&methane).unwrap_err();
    assert!(e.contains("atom 3 (Si)") && e.contains("use UFF"), "{e}");
}

#[test]
fn the_parameter_tables_hold_the_published_rows() {
    let t = tables();
    assert_eq!(t.bond[&(0, 1, 2)], (4.539, 1.482));
    assert_eq!(t.ang[&(0, 1, 1, 1)], (0.851, 109.608));
    assert_eq!(t.def[&1], [1, 1, 1, 0]);
    assert_eq!(t.def[&20], [20, 1, 1, 0]);
    assert_eq!(t.prop[&55].val, 34);
    assert_eq!(t.pbci[&2].pbci, -0.135);
    assert_eq!(t.chg[&(0, 1, 2)], -0.1382);
    assert_eq!(t.bndk[&(1, 6)], (1.084, 5.15));
    assert_eq!(t.vdw_consts.power, 0.25);
    assert_eq!(t.vdw[&6].da, 'A');
    assert!(t.oop[0].len() > 100 && t.oop[1].len() > 100 && t.tor[0].len() > 900 && t.tor[1].len() > 900);
    assert!(t.ang.len() > 2300 && t.stbn.len() > 280 && t.dfsb.len() == 30 && t.hl.len() > 20 && t.covrad.len() == 18);
}
