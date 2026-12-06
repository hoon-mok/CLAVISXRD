// SPDX-License-Identifier: Apache-2.0
//! Edits of the molecule builder: new atoms at ideal geometry, hydrogens, deletion and bonds.

use clavisxrd::molecule::edit::{apply, Edit};
use clavisxrd::molecule::{angle, Structure};

fn add(s: &mut Structure, element: &str, to: usize, order: u8) -> usize {
    apply(s, &Edit::AddBonded { element: element.into(), to, order }).unwrap()[0]
}

fn atom(element: &str) -> Structure {
    let mut s = Structure::default();
    apply(&mut s, &Edit::AddAtom { element: element.into(), at: [0.0; 3] }).unwrap();
    s
}

fn count(s: &Structure, element: &str) -> usize {
    s.elements.iter().filter(|e| *e == element).count()
}

#[test]
fn hydrogens_fill_the_valences() {
    let mut methane = atom("C");
    apply(&mut methane, &Edit::AddHydrogens).unwrap();
    assert_eq!(count(&methane, "H"), 4);

    let mut ethane = atom("C");
    add(&mut ethane, "C", 0, 1);
    apply(&mut ethane, &Edit::AddHydrogens).unwrap();
    assert_eq!(count(&ethane, "H"), 6);
    assert_eq!(ethane.formula(), "C2H6");

    let mut methanol = atom("C");
    add(&mut methanol, "O", 0, 1);
    apply(&mut methanol, &Edit::AddHydrogens).unwrap();
    assert_eq!(count(&methanol, "H"), 4);
    assert_eq!(methanol.formula(), "CH4O");

    let mut co2 = atom("C");
    add(&mut co2, "O", 0, 2);
    add(&mut co2, "O", 0, 2);
    assert!(apply(&mut co2, &Edit::AddHydrogens).unwrap().is_empty());
    assert!((angle(&co2, 1, 0, 2) - 180.0).abs() < 1e-6, "O=C=O is linear");

    let mut xe = atom("Xe");
    assert!(apply(&mut xe, &Edit::AddHydrogens).unwrap().is_empty());
    assert!(apply(&mut xe, &Edit::AddBonded { element: "H".into(), to: 0, order: 1 }).is_err());
}

#[test]
fn new_atoms_take_the_ideal_angles() {
    let mut s = atom("C");
    for _ in 0..4 {
        add(&mut s, "H", 0, 1);
    }
    for (a, b) in [(1, 2), (1, 3), (1, 4), (2, 3), (2, 4), (3, 4)] {
        let t = angle(&s, a, 0, b);
        assert!((t - 109.47).abs() < 0.5, "H-C-H {a} {b}: {t}");
    }
    for h in 1..5 {
        let d = s.distance(0, h);
        assert!((d - 1.07).abs() < 1e-9, "C-H {d}");
    }

    let mut f = atom("C");
    add(&mut f, "O", 0, 2);
    add(&mut f, "H", 0, 1);
    add(&mut f, "H", 0, 1);
    for (a, b) in [(1, 2), (1, 3), (2, 3)] {
        let t = angle(&f, a, 0, b);
        assert!((t - 120.0).abs() < 0.5, "formaldehyde {a} {b}: {t}");
    }

    let mut chain = atom("C");
    let mut last = 0;
    for _ in 0..3 {
        last = add(&mut chain, "C", last, 1);
    }
    let d = clavisxrd::molecule::dihedral(&chain, 0, 1, 2, 3);
    assert!((d.abs() - 180.0).abs() < 1.0, "a new chain is a zigzag: {d}");
}

#[test]
fn deleting_atoms_renumbers_the_bonds() {
    let mut s = atom("C");
    add(&mut s, "O", 0, 1);
    add(&mut s, "C", 1, 1);
    apply(&mut s, &Edit::AddHydrogens).unwrap();
    let n = s.len();
    apply(&mut s, &Edit::Delete { atoms: vec![0] }).unwrap();
    assert_eq!(s.len(), n - 1);
    assert_eq!(s.elements[0], "O");
    for b in &s.bonds {
        assert!(b.a < s.len() && b.b < s.len());
    }
    apply(&mut s, &Edit::RemoveHydrogens).unwrap();
    assert_eq!(s.elements, vec!["O", "C"]);
    assert_eq!(s.bonds.len(), 1);
    assert_eq!((s.bonds[0].a, s.bonds[0].b), (0, 1));
}

#[test]
fn bonds_charges_and_elements_change() {
    let mut s = atom("C");
    add(&mut s, "C", 0, 1);
    apply(&mut s, &Edit::SetBond { a: 0, b: 1, order: 3 }).unwrap();
    assert_eq!(s.bonds[0].order, 3);
    apply(&mut s, &Edit::SetBond { a: 1, b: 0, order: 0 }).unwrap();
    assert!(s.bonds.is_empty());
    apply(&mut s, &Edit::SetBond { a: 0, b: 1, order: 2 }).unwrap();
    apply(&mut s, &Edit::SetElement { atom: 1, element: "o".into() }).unwrap();
    assert_eq!(s.elements[1], "O");
    apply(&mut s, &Edit::SetCharge { atom: 1, charge: 1 }).unwrap();
    assert_eq!(s.charge(1), 1);
    apply(&mut s, &Edit::SetCharge { atom: 1, charge: 0 }).unwrap();
    assert!(s.charges.is_empty());

    assert!(apply(&mut s, &Edit::SetBond { a: 0, b: 0, order: 1 }).is_err());
    assert!(apply(&mut s, &Edit::SetBond { a: 0, b: 9, order: 1 }).is_err());
    assert!(apply(&mut s, &Edit::SetBond { a: 0, b: 1, order: 4 }).is_err());
    assert!(apply(&mut s, &Edit::AddAtom { element: "Qq".into(), at: [0.0; 3] }).is_err());
    assert!(apply(&mut s, &Edit::AddAtom { element: "C".into(), at: [f64::NAN, 0.0, 0.0] }).is_err());
}

#[test]
fn a_structure_becomes_a_guest_about_its_centre_of_mass() {
    let mut s = atom("C");
    add(&mut s, "O", 0, 2);
    add(&mut s, "O", 0, 2);
    for p in &mut s.xyz {
        p[0] += 5.0;
    }
    let g = s.to_guest("CO2b", "made here").unwrap();
    assert_eq!(g.elements, vec!["C", "O", "O"]);
    assert!(g.xyz[0].iter().all(|v| v.abs() < 1e-9), "C at the centre: {:?}", g.xyz[0]);
    assert!(s.to_guest("CO2 b", "").is_err(), "names are letters and digits");

    let back = Structure::from_guest(&g);
    assert_eq!(back.bonds.len(), 2);
    assert!(back.bonds.iter().all(|b| b.order == 2));
}

#[test]
fn every_built_in_guest_gets_bonds() {
    for m in clavisxrd::refine::guests::library() {
        let s = Structure::from_guest(&m);
        let heavy_or_h = s.elements.iter().filter(|e| !matches!(e.as_str(), "Xe")).count();
        if heavy_or_h > 1 {
            assert!(!s.bonds.is_empty(), "{}", m.name);
            for i in 0..s.len() {
                if s.elements[i] == "H" {
                    assert_eq!(s.neighbours(i).len(), 1, "{}: H {i}", m.name);
                }
            }
        }
    }
}

/// A metal takes no bond in the editor, as in bond perception: it enters as an ion.
#[test]
fn a_metal_takes_no_bond() {
    let mut na = atom("Na");
    assert!(apply(&mut na, &Edit::AddHydrogens).unwrap().is_empty());
    assert!(apply(&mut na, &Edit::AddBonded { element: "Cl".into(), to: 0, order: 1 }).is_err());
    let mut c = atom("C");
    assert!(apply(&mut c, &Edit::AddBonded { element: "Mg".into(), to: 0, order: 1 }).is_err());
    add(&mut c, "C", 0, 1);
    assert!(apply(&mut c, &Edit::SetElement { atom: 1, element: "Mg".into() }).is_err());
    apply(&mut c, &Edit::AddAtom { element: "Zn".into(), at: [5.0, 0.0, 0.0] }).unwrap();
    assert!(apply(&mut c, &Edit::SetBond { a: 0, b: 2, order: 1 }).is_err());
    assert_eq!(c.bonds.len(), 1);
}
