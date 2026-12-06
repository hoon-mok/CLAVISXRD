// SPDX-License-Identifier: Apache-2.0
//! MMFF94 and MMFF94s against RDKit 2026.03.1 (`tools/golden/make_golden_mmff.py`): atom types and
//! charges of the 57 golden molecules, every term's parameters and energy, the total energy and
//! gradient, the analytic gradient against finite differences, and the refusal of elements MMFF
//! has no types for.

use clavisxrd::molecule::mmff::{params::tables, type_atoms, ForceField, Variant};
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
        charges: g.get("charges").map_or_else(Vec::new, |c| c.as_array().unwrap().iter().map(|q| q.as_i64().unwrap() as i8).collect()),
    }
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

#[test]
fn the_golden_set_is_the_57_molecules() {
    assert_eq!(names().len(), 57);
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
    methane.elements[3] = "B".into();
    let e = type_atoms(&methane).unwrap_err();
    assert!(e.contains("atom 3 (B)") && e.contains("use UFF"), "{e}");
}

/// MMFF94 types a metal only as one of its ions: on its own, with the type's charge.
#[test]
fn metals_are_typed_only_as_their_ions() {
    let lone = |el: &str, q: i8| Structure { elements: vec![el.into()], xyz: vec![[0.0; 3]], bonds: vec![], charges: vec![q] };
    for (el, q, t) in [("Li", 1, 92), ("Na", 1, 93), ("K", 1, 94), ("Mg", 2, 99), ("Ca", 2, 96), ("Zn", 2, 95), ("Fe", 2, 87), ("Fe", 3, 88), ("Cu", 1, 97), ("Cu", 2, 98)] {
        let typed = type_atoms(&lone(el, q)).unwrap_or_else(|e| panic!("{el}{q:+}: {e}"));
        assert_eq!((typed.types[0], typed.formal_charges[0], typed.partial_charges[0]), (t, f64::from(q), f64::from(q)), "{el}{q:+}");
    }
    for (el, q) in [("Na", 0), ("Na", 2), ("Mg", 1), ("Fe", 1), ("Cu", 3), ("Zn", 0)] {
        let e = type_atoms(&lone(el, q)).unwrap_err();
        assert!(e.contains("use UFF"), "{el}{q:+}: {e}");
    }
    // Two wrong charges that cancel still leave each atom without a type.
    let pair = Structure { elements: vec!["Na".into(), "Na".into()], xyz: vec![[0.0; 3], [4.0, 0.0, 0.0]], bonds: vec![], charges: vec![2, 0] };
    assert_eq!(type_atoms(&pair).unwrap_err(), "MMFF94 has no type for atom 0 (Na); use UFF");
    let bonded = Structure { elements: vec!["Na".into(), "Cl".into()], xyz: vec![[0.0; 3], [2.4, 0.0, 0.0]], bonds: vec![Bond { a: 0, b: 1, order: 1 }], charges: vec![] };
    assert_eq!(type_atoms(&bonded).unwrap_err(), "MMFF94 has no type for atom 0 (Na); use UFF");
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

fn idx(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn close(a: f64, b: f64, abs: f64, rel: f64) -> bool {
    (a - b).abs() <= abs.max(rel * b.abs())
}

fn variant_of(name: &str) -> Variant {
    if name == "MMFF94" { Variant::Mmff94 } else { Variant::Mmff94s }
}

/// A term's parameters equal the golden's: relative 1e-6 or absolute 1e-6.
fn same(mine: &[f64], want: &[Value]) -> bool {
    mine.len() == want.len() && mine.iter().zip(want).all(|(m, w)| close(*m, num(w), 1e-6, 1e-6))
}

fn field(g: &Value, variant: &str) -> ForceField {
    ForceField::new(&structure(g), variant_of(variant)).unwrap_or_else(|e| panic!("{}: {e}", g["name"]))
}

/// Terms through the golden list: same count, and each golden term has a counterpart (found by
/// `find`) whose parameters and `estimated` flag equal it.
fn check<T>(label: &str, want: &[Value], mine: &[T], find: impl Fn(&T, &Value) -> bool, params: impl Fn(&T, &Value) -> (Vec<f64>, usize, Option<bool>)) {
    assert_eq!(mine.len(), want.len(), "{label}: number of terms");
    for w in want {
        let t = mine.iter().find(|t| find(t, w)).unwrap_or_else(|| panic!("{label}: no term for RDKit's {w}"));
        let (values, skip, estimated) = params(t, w);
        assert!(same(&values, &w.as_array().unwrap()[skip..skip + values.len()]), "{label}: RDKit {w}, mine {values:?}");
        if let Some(est) = estimated {
            assert_eq!(est, w.as_array().unwrap().last().unwrap().as_bool().unwrap(), "{label}: estimated flag of {w}");
        }
    }
}

fn ends(w: &Value, n: usize) -> (usize, usize) {
    (idx(&w[0]), idx(&w[n - 1]))
}

fn same_ends(a: usize, b: usize, w: (usize, usize)) -> bool {
    (a, b) == w || (b, a) == w
}

#[test]
fn term_parameters_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        for variant in VARIANTS {
            let ff = field(&g, variant);
            let want = &g["variants"][variant]["terms"];
            let l = |what: &str| format!("{name} {variant} {what}");
            let list = |k: &str| want[k].as_array().unwrap().clone();
            check(&l("bond"), &list("bond"), &ff.bonds, |t, w| same_ends(t.a, t.b, ends(w, 2)), |t, w| {
                assert_eq!(t.bond_type as usize, idx(&w[2]), "{name} {variant} bond type {w}");
                (vec![t.kb, t.r0], 3, Some(t.estimated))
            });
            check(&l("angle"), &list("angle"), &ff.angles, |t, w| t.j == idx(&w[1]) && same_ends(t.i, t.k, (idx(&w[0]), idx(&w[2]))), |t, w| {
                assert_eq!(t.angle_type as usize, idx(&w[3]), "{name} {variant} angle type {w}");
                (vec![t.ka, t.theta0], 4, Some(t.estimated))
            });
            check(&l("stretch-bend"), &list("stretch_bend"), &ff.stretch_bends, |t, w| t.j == idx(&w[1]) && same_ends(t.i, t.k, (idx(&w[0]), idx(&w[2]))), |t, w| {
                assert_eq!(t.sb_type as usize, idx(&w[3]), "{name} {variant} stretch-bend type {w}");
                let flip = t.i != idx(&w[0]);
                (if flip { vec![t.kba_kji, t.kba_ijk] } else { vec![t.kba_ijk, t.kba_kji] }, 4, Some(t.estimated))
            });
            check(&l("torsion"), &list("torsion"), &ff.torsions, |t, w| {
                let four = [idx(&w[0]), idx(&w[1]), idx(&w[2]), idx(&w[3])];
                [t.i, t.j, t.k, t.l] == four || [t.l, t.k, t.j, t.i] == four
            }, |t, w| {
                assert_eq!(t.torsion_type as usize, idx(&w[4]), "{name} {variant} torsion type {w}");
                (vec![t.v1, t.v2, t.v3], 5, Some(t.estimated))
            });
            check(&l("out-of-plane"), &list("oop"), &ff.oops, |t, w| t.j == idx(&w[1]) && t.l == idx(&w[3]) && same_ends(t.i, t.k, (idx(&w[0]), idx(&w[2]))), |t, _| (vec![t.koop], 4, None));
            check(&l("van der Waals"), &list("vdw"), &ff.vdw, |t, w| (t.a, t.b) == (idx(&w[0]), idx(&w[1])), |t, _| (vec![t.rstar, t.eps], 2, None));
        }
    }
}

#[test]
fn estimated_terms_match_rdkit_flags() {
    for name in names() {
        let g = golden(&name);
        for variant in VARIANTS {
            let ff = field(&g, variant);
            let mut want: Vec<Vec<usize>> = Vec::new();
            for (kind, n) in [("bond", 2), ("angle", 3), ("stretch_bend", 3), ("torsion", 4)] {
                for w in g["variants"][variant]["terms"][kind].as_array().unwrap() {
                    if w.as_array().unwrap().last().unwrap().as_bool().unwrap() {
                        let mut atoms: Vec<usize> = (0..n).map(|k| idx(&w[k])).collect();
                        if atoms[0] > atoms[n - 1] {
                            atoms.reverse();
                        }
                        want.push(atoms);
                    }
                }
            }
            want.sort();
            want.dedup();
            assert_eq!(ff.estimated(), want, "{name} {variant}: estimated atom lists");
        }
    }
    let estimated = |name: &str| field(&golden(name), "MMFF94").estimated();
    assert!(!estimated("CO2").is_empty() && !estimated("N2").is_empty());
    assert!(estimated("EtOH").is_empty());
}

#[test]
fn term_energies_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        for variant in VARIANTS {
            let got = field(&g, variant).term_energies(&structure(&g).xyz);
            for (k, term) in ["Bond", "Angle", "StretchBend", "Oop", "Torsion", "VdW", "Ele"].iter().enumerate() {
                let want = num(&g["variants"][variant]["term_energy"][term]);
                assert!(close(got[k], want, 1e-4, 1e-6), "{name} {variant}: {term} energy {} vs RDKit {want}", got[k]);
            }
        }
    }
}

#[test]
fn energy_and_gradient_match_rdkit() {
    for name in names() {
        let g = golden(&name);
        for variant in VARIANTS {
            let (ff, xyz) = (field(&g, variant), structure(&g).xyz);
            let mut grad = vec![[0.0; 3]; xyz.len()];
            let e = ff.energy_and_gradient(&xyz, Some(&mut grad));
            let want = num(&g["variants"][variant]["energy"]);
            assert!(close(e, want, 1e-4, 1e-6), "{name} {variant}: energy {e} vs RDKit {want}");
            assert!(close(ff.energy(&xyz), e, 1e-12, 1e-12), "{name} {variant}: energy() and energy_and_gradient() differ");
            let rd: Vec<f64> = g["variants"][variant]["gradient"].as_array().unwrap().iter().map(num).collect();
            for (i, gi) in grad.iter().enumerate() {
                for k in 0..3 {
                    assert!((gi[k] - rd[3 * i + k]).abs() <= 1e-4, "{name} {variant}: gradient atom {i} axis {k}: {} vs RDKit {}", gi[k], rd[3 * i + k]);
                }
            }
        }
    }
}

#[test]
fn the_gradient_is_the_derivative_of_the_energy() {
    for name in names() {
        let g = golden(&name);
        let xyz = structure(&g).xyz;
        for variant in VARIANTS {
            let ff = field(&g, variant);
            let mut grad = vec![[0.0; 3]; xyz.len()];
            ff.energy_and_gradient(&xyz, Some(&mut grad));
            let h = 1e-5;
            for i in 0..xyz.len() {
                for k in 0..3 {
                    let (mut plus, mut minus) = (xyz.clone(), xyz.clone());
                    plus[i][k] += h;
                    minus[i][k] -= h;
                    let fd = (ff.energy(&plus) - ff.energy(&minus)) / (2.0 * h);
                    assert!((fd - grad[i][k]).abs() <= 1e-4, "{name} {variant}: atom {i} axis {k}: analytic {} vs numeric {fd}", grad[i][k]);
                }
            }
        }
    }
}

/// Heavy atoms with `bonds` as `(a, b, order)`, charges as `(atom, charge)`, and `h[i]` hydrogens
/// on atom `i`, all at the origin: the typer reads the graph, not the geometry.
fn with_hydrogens(heavy: &[&str], bonds: &[(usize, usize, u8)], charges: &[(usize, i8)], h: &[usize]) -> Structure {
    let mut s = Structure { elements: heavy.iter().map(|e| e.to_string()).collect(), ..Default::default() };
    s.bonds = bonds.iter().map(|&(a, b, order)| Bond { a, b, order }).collect();
    for (i, &count) in h.iter().enumerate() {
        for _ in 0..count {
            s.elements.push("H".into());
            s.bonds.push(Bond { a: i, b: s.elements.len() - 1, order: 1 });
        }
    }
    s.xyz = vec![[0.0; 3]; s.elements.len()];
    s.charges = vec![0; s.elements.len()];
    for &(i, q) in charges {
        s.charges[i] = q;
    }
    s
}

#[test]
fn over_valent_atoms_are_refused_naming_the_atom() {
    let cases = [
        ("neutral N with four single bonds", with_hydrogens(&["N"], &[], &[], &[4]), "atom 0 (N)"),
        ("neutral O with three bonds", with_hydrogens(&["O"], &[], &[], &[3]), "atom 0 (O)"),
        ("H with two bonds", with_hydrogens(&["H", "H", "H"], &[(0, 1, 1), (1, 2, 1)], &[], &[0, 0, 0]), "atom 1 (H)"),
        ("C with five bond orders", with_hydrogens(&["C", "O"], &[(0, 1, 2)], &[], &[3, 0]), "atom 0 (C)"),
        ("nitro drawn with a neutral pentavalent N", with_hydrogens(&["C", "N", "O", "O"], &[(0, 1, 1), (1, 2, 2), (1, 3, 2)], &[], &[3, 0, 0, 0]), "atom 1 (N)"),
        ("Cl with two bonds", with_hydrogens(&["Cl", "C", "C"], &[(0, 1, 1), (0, 2, 1)], &[], &[0, 3, 3]), "atom 0 (Cl)"),
        ("S with five bonds and no charge", with_hydrogens(&["S", "C"], &[(0, 1, 1)], &[], &[4, 3]), "atom 0 (S)"),
    ];
    for (what, s, atom) in cases {
        let e = type_atoms(&s).unwrap_err();
        assert!(e.starts_with("MMFF94 has no type for") && e.contains(atom) && e.ends_with("use UFF"), "{what}: {e}");
    }
}

#[test]
fn atoms_no_rule_covers_are_refused_not_given_a_default_type() {
    let cases = [
        ("carbocation", with_hydrogens(&["C"], &[], &[(0, 1)], &[3]), "atom 0 (C)"),
        ("carbanion", with_hydrogens(&["C"], &[], &[(0, -1)], &[3]), "atom 0 (C)"),
        ("H2", with_hydrogens(&["H", "H"], &[(0, 1, 1)], &[], &[0, 0]), "atom 0 (H)"),
        ("HF", with_hydrogens(&["H", "F"], &[(0, 1, 1)], &[], &[0, 0]), "atom 0 (H)"),
        ("HN=S, a neutral N only the anion rule would take", with_hydrogens(&["N", "S"], &[(0, 1, 2)], &[], &[1, 0]), "atom 0 (N)"),
    ];
    for (what, s, atom) in cases {
        let e = type_atoms(&s).unwrap_err();
        assert!(e.contains(atom) && e.ends_with("use UFF"), "{what}: {e}");
    }
    let methyl = with_hydrogens(&["C"], &[], &[], &[3]);
    let e = type_atoms(&methyl).unwrap_err();
    assert!(e.contains("atom 0 (C)") && e.contains("add hydrogens"), "under-bonded C: {e}");
}

#[test]
fn charges_the_rules_drop_are_refused_instead_of_lost() {
    let sulfonium = with_hydrogens(&["C", "S", "C", "C"], &[(0, 1, 1), (1, 2, 1), (1, 3, 1)], &[(1, 1)], &[3, 0, 3, 3]);
    let e = type_atoms(&sulfonium).unwrap_err();
    assert!(e.contains("charge") && e.ends_with("use UFF"), "sulfonium: {e}");
    let cyanide = with_hydrogens(&["C", "N"], &[(0, 1, 3)], &[(0, -1)], &[0, 0]);
    assert!(type_atoms(&cyanide).unwrap_err().contains("charge"), "cyanide");
    let mut ammonium = with_hydrogens(&["N"], &[], &[(0, 1)], &[4]);
    assert!(type_atoms(&ammonium).is_ok(), "an ammonium ion is typed");
    ammonium.charges[0] = 0;
    assert!(type_atoms(&ammonium).is_err(), "the same atoms without the charge are not");
}

#[test]
fn perchlorate_keeps_its_seven_bonded_chlorine() {
    let perchlorate = with_hydrogens(&["Cl", "O", "O", "O", "O"], &[(0, 1, 1), (0, 2, 2), (0, 3, 2), (0, 4, 2)], &[(1, -1)], &[0; 5]);
    let typed = type_atoms(&perchlorate).unwrap();
    assert_eq!(typed.types, vec![77, 32, 32, 32, 32], "RDKit 2026.03.1 types ClO4- so");
    assert!(typed.formal_charges[1..].iter().all(|q| (q + 0.25).abs() < 1e-9) && typed.formal_charges[0] == 0.0);
}

fn assert_finite(what: &str, ff: &ForceField, xyz: &[[f64; 3]]) {
    let mut grad = vec![[0.0; 3]; xyz.len()];
    let e = ff.energy_and_gradient(xyz, Some(&mut grad));
    assert!(e.is_finite(), "{what}: energy {e}");
    assert!(grad.iter().flatten().all(|v| v.is_finite()), "{what}: gradient {grad:?}");
}

#[test]
fn energy_and_gradient_stay_finite_for_degenerate_geometries() {
    let opposite = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| 2.0 * a[k] - b[k]) };
    for variant in VARIANTS {
        let (g, h) = (golden("propane"), golden("acetone"));
        let (ff, xyz) = (field(&g, variant), structure(&g).xyz);
        let mut collinear = xyz.clone();
        collinear[2] = opposite(xyz[1], xyz[0]);
        assert_finite("sp3 carbon chain made collinear", &ff, &collinear);
        let mut stacked = xyz.clone();
        stacked[ff.vdw[0].b] = xyz[ff.vdw[0].a];
        assert_finite("coincident non-bonded atoms", &ff, &stacked);

        let (ff, s) = (field(&h, variant), structure(&h));
        let t = &ff.torsions[0];
        let mut trans = s.xyz.clone();
        trans[t.l] = std::array::from_fn(|k| s.xyz[t.k][k] + s.xyz[t.j][k] - s.xyz[t.i][k]);
        let flat = Structure { xyz: trans.clone(), ..s.clone() };
        assert!(clavisxrd::molecule::dihedral(&flat, t.i, t.j, t.k, t.l).abs() > 179.999, "the torsion is 180 degrees");
        assert_finite("180 degree torsion", &ff, &trans);
        let o = &ff.oops[0];
        let mut planar = s.xyz.clone();
        planar[o.j] = std::array::from_fn(|k| (s.xyz[o.i][k] + s.xyz[o.k][k] + s.xyz[o.l][k]) / 3.0);
        assert_finite("planar out-of-plane centre", &ff, &planar);
        let mut parallel = s.xyz.clone();
        parallel[o.k] = opposite(s.xyz[o.j], s.xyz[o.i]);
        assert_finite("out-of-plane centre with its two bonds collinear", &ff, &parallel);
    }
    let co2 = golden("CO2");
    let mut line = structure(&co2).xyz;
    line[2] = opposite(line[1], line[0]);
    assert_finite("CO2 at exactly 180 degrees", &field(&co2, "MMFF94"), &line);
}

#[test]
#[should_panic(expected = "given 3 positions")]
fn a_force_field_given_the_wrong_number_of_positions_says_so() {
    let g = golden("CH4");
    field(&g, "MMFF94").energy(&structure(&g).xyz[..3]);
}

#[test]
fn the_force_field_refuses_what_it_cannot_take() {
    for el in ["Xe", "Fe"] {
        let lone = Structure { elements: vec![el.into()], xyz: vec![[0.0; 3]], bonds: vec![], charges: vec![] };
        let e = ForceField::new(&lone, Variant::Mmff94).unwrap_err();
        assert_eq!(e, format!("MMFF94 has no type for atom 0 ({el}); use UFF"));
    }
    let mut broken = structure(&golden("CH4"));
    broken.bonds.push(Bond { a: 0, b: 9, order: 1 });
    assert!(ForceField::new(&broken, Variant::Mmff94s).is_err());
    let mut stacked = structure(&golden("CH4"));
    stacked.xyz[2] = stacked.xyz[1];
    assert!(ForceField::new(&stacked, Variant::Mmff94).unwrap_err().contains("same place"));
}
