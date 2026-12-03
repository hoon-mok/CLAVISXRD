// SPDX-License-Identifier: Apache-2.0
//! Bond perception and the molecule file formats, against RDKit's `DetermineBonds` on the UFF
//! goldens (`tools/golden/make_golden_uff.py`).

use clavisxrd::molecule::io::{read, write, Format};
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

fn golden(name: &str) -> Value {
    let path = format!("{}/fixtures/golden/uff/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn structure(g: &Value) -> Structure {
    Structure {
        elements: g["elements"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect(),
        xyz: g["xyz"].as_array().unwrap().iter().map(|p| std::array::from_fn(|k| p[k].as_f64().unwrap())).collect(),
        bonds: g["kekule"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Bond { a: b[0].as_u64().unwrap() as usize, b: b[1].as_u64().unwrap() as usize, order: b[2].as_u64().unwrap() as u8 })
            .collect(),
        charges: vec![],
    }
}

fn xyz_text(s: &Structure) -> String {
    write(s, Format::Xyz, "test")
}

/// Bonds as sorted pairs.
fn pairs(s: &Structure) -> Vec<(usize, usize)> {
    let mut p: Vec<_> = s.bonds.iter().map(|b| (b.a.min(b.b), b.a.max(b.b))).collect();
    p.sort();
    p
}

/// Same bonds; same order on every bond outside an aromatic ring, same order sum on every atom.
fn same_bonds(a: &Structure, b: &Structure, aromatic: &[bool], what: &str) {
    assert_eq!(pairs(a), pairs(b), "{what}: bonds");
    for x in &a.bonds {
        let y = b.bonds[b.bond_between(x.a, x.b).unwrap()];
        if !(aromatic[x.a] && aromatic[x.b]) {
            assert_eq!(x.order, y.order, "{what}: order of bond {}-{}", x.a, x.b);
        }
    }
    for i in 0..a.len() {
        assert_eq!(a.valence(i), b.valence(i), "{what}: order sum of atom {i}");
    }
}

fn aromatic(g: &Value) -> Vec<bool> {
    g["atoms"].as_array().unwrap().iter().map(|a| a["aromatic"].as_bool().unwrap()).collect()
}

#[test]
fn bonds_from_coordinates_match_rdkit() {
    for name in names().iter() {
        let g = golden(name);
        let s = structure(&g);
        let r = read(&xyz_text(&s), Format::Xyz).unwrap();
        assert!(r.perceived && r.orders_ok, "{name}");
        let mut expected = s.clone();
        expected.bonds = g["perceived"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| Bond { a: b[0].as_u64().unwrap() as usize, b: b[1].as_u64().unwrap() as usize, order: b[2].as_u64().unwrap() as u8 })
            .collect();
        // RDKit's DetermineBonds makes DMSO the charged S+–O- form; ours stays neutral (S=O), as
        // in RDKit's own Kekulé form of the SMILES, which is checked below for every molecule.
        let charged = (0..s.len()).any(|i| expected.valence(i) != s.valence(i));
        assert_eq!(charged, name == "DMSO", "{name}: RDKit's perception changes the valences");
        if !charged {
            same_bonds(&expected, &r.structure, &aromatic(&g), name);
        }
        same_bonds(&s, &r.structure, &aromatic(&g), name);
    }
}

#[test]
fn files_round_trip() {
    for name in names().iter() {
        let g = golden(name);
        let s = structure(&g);
        let close = |r: &Structure, tol: f64, what: &str| {
            assert_eq!(r.elements, s.elements, "{name} {what}");
            for (p, q) in r.xyz.iter().zip(&s.xyz) {
                for k in 0..3 {
                    assert!((p[k] - q[k]).abs() <= tol, "{name} {what}: {p:?} vs {q:?}");
                }
            }
        };
        let mol = read(&write(&s, Format::Mol, name), Format::Mol).unwrap();
        close(&mol.structure, 1e-4, "mol");
        assert_eq!(mol.structure.bonds, s.bonds, "{name} mol bonds");
        assert_eq!(&mol.title, name);
        let pdb = read(&write(&mol.structure, Format::Pdb, name), Format::Pdb).unwrap();
        close(&pdb.structure, 1e-3, "pdb");
        assert!(!pdb.perceived, "{name}: the PDB has CONECT records");
        same_bonds(&s, &pdb.structure, &vec![false; s.len()], &format!("{name} pdb"));
        let back = read(&write(&pdb.structure, Format::Mol, name), Format::Mol).unwrap();
        same_bonds(&s, &back.structure, &vec![false; s.len()], &format!("{name} mol again"));
    }
}

#[test]
fn a_pdb_without_conect_gets_its_bonds_from_the_coordinates() {
    let pdb = "HETATM    1  C   CO2     1       0.000   0.000   0.000  1.00  0.00           C\n\
               HETATM    2  O1  CO2     1       1.160   0.000   0.000  1.00  0.00           O\n\
               HETATM    3  O2  CO2     1      -1.160   0.000   0.000  1.00  0.00           O\n\
               END\n";
    let r = read(pdb, Format::Pdb).unwrap();
    assert!(r.perceived && r.orders_ok);
    assert_eq!(r.structure.bonds.len(), 2);
    assert!(r.structure.bonds.iter().all(|b| b.order == 2), "O=C=O: {:?}", r.structure.bonds);
}

#[test]
fn a_conect_listed_twice_is_a_double_bond() {
    let pdb = "HETATM    1  C1  ACE     1       0.000   0.000   0.000  1.00  0.00           C\n\
               HETATM    2  O1  ACE     1       1.220   0.000   0.000  1.00  0.00           O\n\
               HETATM    3  H1  ACE     1      -0.550   0.940   0.000  1.00  0.00           H\n\
               HETATM    4  H2  ACE     1      -0.550  -0.940   0.000  1.00  0.00           H\n\
               CONECT    1    2    2    3    4\n\
               CONECT    2    1    1\n\
               CONECT    3    1\n\
               CONECT    4    1\n\
               END\n";
    let s = read(pdb, Format::Pdb).unwrap().structure;
    assert_eq!(s.bonds.len(), 3);
    assert_eq!(s.bonds[s.bond_between(0, 1).unwrap()].order, 2);
    assert_eq!(s.formula(), "CH2O");
}

#[test]
fn aromatic_mol_bonds_become_a_kekule_form() {
    let g = golden("benzene");
    let s = structure(&g);
    let mol = write(&s, Format::Mol, "benzene");
    // Mark every C-C bond aromatic (type 4), as some programs write benzene. Bond lines are the
    // 12-character lines of four numbers.
    let marked: String = mol
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let is_cc = l.len() == 12
                && f.len() == 4
                && [f[0], f[1]].iter().all(|i| i.parse::<usize>().is_ok_and(|i| s.elements[i - 1] == "C"));
            if is_cc {
                format!("{}  4  0", &l[..6])
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let r = read(&marked, Format::Mol).unwrap();
    assert!(r.orders_ok);
    for i in 0..r.structure.len() {
        let want = if r.structure.elements[i] == "C" { 4 } else { 1 };
        assert_eq!(r.structure.valence(i), want, "atom {i}");
    }
    assert_eq!(r.structure.bonds.iter().filter(|b| b.order == 2).count(), 3);
}

#[test]
fn charges_are_read_and_written() {
    let mut s = Structure { elements: vec!["N".into(), "H".into(), "H".into(), "H".into(), "H".into()], ..Default::default() };
    s.xyz = vec![[0.0; 3], [1.0, 0.0, 0.0], [-0.3, 0.9, 0.0], [-0.3, -0.5, 0.8], [-0.3, -0.5, -0.8]];
    s.bonds = (1..5).map(|h| Bond { a: 0, b: h, order: 1 }).collect();
    s.charges = vec![1, 0, 0, 0, 0];
    let r = read(&write(&s, Format::Mol, "ammonium"), Format::Mol).unwrap();
    assert_eq!(r.structure.charges, vec![1, 0, 0, 0, 0]);
}

#[test]
fn malformed_files_are_refused_with_a_reason() {
    let cases: [(&str, Format, &str); 6] = [
        ("", Format::Xyz, "number of atoms"),
        ("2\nx\nC 0 0 0\n", Format::Xyz, "announces 2"),
        ("1\nx\nQq 0 0 0\n", Format::Xyz, "unknown element"),
        ("1\nx\nC 0 zero 0\n", Format::Xyz, "not a number"),
        ("t\n\n\n  1  0  0  0  0  0  0  0  0  0999 V3000\n", Format::Mol, "V3000"),
        ("END\n", Format::Pdb, "no atoms"),
    ];
    for (text, format, part) in cases {
        let e = read(text, format).unwrap_err();
        assert!(e.contains(part), "{text:?}: {e}");
    }
    assert!(Format::parse("cif").is_err());
    assert_eq!(Format::parse(".SDF").unwrap(), Format::Mol);
}
