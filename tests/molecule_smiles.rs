// SPDX-License-Identifier: Apache-2.0
//! SMILES reading against RDKit's molecules, and the first geometry against RDKit's UFF minima
//! (`fixtures/golden/uff`).

use clavisxrd::molecule::smiles::{from_smiles, topology};
use clavisxrd::molecule::uff::ForceField;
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

#[test]
fn smiles_give_the_rdkit_atoms_and_bond_orders() {
    for name in names().iter() {
        let g = golden(name);
        let (mine, _) = topology(g["smiles"].as_str().unwrap()).unwrap();
        let mut elements: Vec<String> = g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect();
        let mut got = mine.elements.clone();
        elements.sort();
        got.sort();
        assert_eq!(got, elements, "{name}");
        let mut want: Vec<u64> = g["kekule"].as_array().unwrap().iter().map(|b| b[2].as_u64().unwrap()).collect();
        let mut orders: Vec<u64> = mine.bonds.iter().map(|b| b.order as u64).collect();
        want.sort_unstable();
        orders.sort_unstable();
        assert_eq!(orders, want, "{name} bond orders");
    }
}

#[test]
fn smiles_geometry_reaches_the_rdkit_minimum() {
    for name in names().iter() {
        let g = golden(name);
        let out = from_smiles(g["smiles"].as_str().unwrap()).unwrap();
        let (s, e) = (out.structure, out.energy);
        let want = g["minimized"]["energy"].as_f64().unwrap();
        assert!(out.converged, "{name}: stopped on {}", out.reason);
        assert!(e <= want + 0.05, "{name}: {e} vs RDKit {want}");
        assert!((ForceField::new(&s).unwrap().energy(&s.xyz) - e).abs() < 1e-9, "{name}: reported energy is the structure's");
    }
}

#[test]
fn smiles_forms() {
    let ammonium = topology("[NH4+]").unwrap().0;
    assert_eq!(ammonium.formula(), "H4N");
    assert_eq!(ammonium.charges, vec![1, 0, 0, 0, 0]);
    let pyrrole = topology("c1cc[nH]c1").unwrap().0;
    assert_eq!(pyrrole.bonds.iter().filter(|b| b.order == 2).count(), 2);
    let pyridine = topology("c1ccncc1").unwrap().0;
    assert_eq!(pyridine.bonds.iter().filter(|b| b.order == 2).count(), 3);
    assert_eq!(topology("CC(C)(C)C").unwrap().0.formula(), "C5H12");
    assert_eq!(topology("C%10CC%10").unwrap().0.formula(), "C3H6");
    assert_eq!(topology("[C@@H](F)(Cl)Br").unwrap().0.formula(), "CHBrClF");
    assert_eq!(topology("F/C=C\\F").unwrap().0.formula(), "C2H2F2");
    let thiophene = topology("c1ccsc1").unwrap().0;
    assert_eq!(thiophene.formula(), "C4H4S");
    let two = from_smiles("O.O").unwrap().structure;
    assert_eq!(two.formula(), "H4O2");
    assert!(two.distance(0, 1) > 3.0, "fragments start apart");
}

#[test]
fn bad_smiles_are_refused_with_a_reason() {
    for bad in ["", "C(", "C)", "C1CC", "[Xx]", "C=", "c1cccc1", "Q", "C11", "(C)", "C%1", "[C", "C%", "[]", ".", "[C+9]", "[C++++]", "C%+1", "C1.C1x", "[C:x]"] {
        let e = topology(bad).unwrap_err();
        assert!(!e.is_empty(), "{bad:?}");
    }
}

/// The metal ions MMFF94 types (plan P3-J) read from SMILES as unbonded, charged atoms with no
/// hydrogens added, and the UFF minimisation of the default builder accepts them.
#[test]
fn metal_ions_read_and_embed() {
    for (smiles, metal, charge) in [("[Na+].[Cl-]", "Na", 1), ("[Li+].[F-]", "Li", 1), ("[K+].[Br-]", "K", 1), ("[Mg+2].O.O", "Mg", 2), ("[Ca+2].O", "Ca", 2), ("[Zn+2].O", "Zn", 2), ("[Fe+2].O", "Fe", 2), ("[Fe+3].O", "Fe", 3), ("[Cu+].O", "Cu", 1), ("[Cu+2].O", "Cu", 2)] {
        let out = from_smiles(smiles).unwrap_or_else(|e| panic!("{smiles}: {e}"));
        let s = &out.structure;
        let i = s.elements.iter().position(|e| e == metal).unwrap_or_else(|| panic!("{smiles}: no {metal}"));
        assert_eq!(s.charge(i), charge, "{smiles}");
        assert!(s.neighbours(i).is_empty(), "{smiles}: the ion has bonds");
        assert!(out.energy.is_finite(), "{smiles}");
    }
    let tms = from_smiles("C[Si](C)(C)C").unwrap();
    assert_eq!(tms.structure.len(), 17);
}
