// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! UFF atom types, following the rules of RDKit's UFF typer (`Tools::getAtomLabel`) and the atom
//! state it reads: hybridization from bonds and lone pairs, conjugation, and Hückel aromaticity of
//! rings of five to seven atoms (alone or fused in pairs). Written from those rules; no RDKit code.

use super::super::elements::{element, is_metal, is_noble, valences};
use super::super::Structure;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hyb {
    /// No hybridization: hydrogen, a free atom.
    None,
    Sp,
    Sp2,
    Sp3,
}

/// What the force field needs to know about the atoms and bonds of a molecule.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    pub labels: Vec<String>,
    pub hyb: Vec<Hyb>,
    pub aromatic: Vec<bool>,
    /// Bond orders as UFF uses them: 1.5 in an aromatic ring.
    pub orders: Vec<f64>,
    pub conjugated: Vec<bool>,
    /// Whether each atom is in a ring of three, and of four, atoms.
    pub ring3: Vec<bool>,
    pub ring4: Vec<bool>,
}

/// Valence electrons of the main-group elements of the builder.
fn outer(symbol: &str) -> i32 {
    match symbol {
        "H" => 1,
        "He" => 2,
        "B" => 3,
        "C" | "Si" => 4,
        "N" | "P" => 5,
        "O" | "S" => 6,
        "F" | "Cl" | "Br" | "I" => 7,
        _ => 8,
    }
}

/// Simple cycles of three to seven atoms, each as its atom list in ring order.
fn rings(s: &Structure) -> Vec<Vec<usize>> {
    let n = s.len();
    let nb: Vec<Vec<usize>> = (0..n).map(|i| s.neighbours(i)).collect();
    let mut found: Vec<Vec<usize>> = Vec::new();
    fn walk(path: &mut Vec<usize>, nb: &[Vec<usize>], found: &mut Vec<Vec<usize>>) {
        let start = path[0];
        let last = *path.last().unwrap();
        for &j in &nb[last] {
            if j == start && path.len() >= 3 {
                let mut key = path.clone();
                key.sort_unstable();
                if !found.iter().any(|r| {
                    let mut k = r.clone();
                    k.sort_unstable();
                    k == key
                }) {
                    found.push(path.clone());
                }
            } else if j > start && !path.contains(&j) && path.len() < 7 {
                path.push(j);
                walk(path, nb, found);
                path.pop();
            }
        }
    }
    for i in 0..n {
        walk(&mut vec![i], &nb, &mut found);
    }
    found
}

fn ring_bonds(s: &Structure, ring: &[usize]) -> Vec<usize> {
    (0..ring.len()).filter_map(|k| s.bond_between(ring[k], ring[(k + 1) % ring.len()])).collect()
}

/// π electrons a ring atom gives in a Hückel count, or None when it breaks aromaticity.
fn pi_electrons(s: &Structure, atom: usize, in_ring: &[usize]) -> Option<u32> {
    let el = s.elements[atom].as_str();
    if !matches!(el, "C" | "N" | "O" | "S" | "P" | "B") {
        return None;
    }
    let ring_double = in_ring.iter().filter(|&&b| s.bonds[b].order == 2 && (s.bonds[b].a == atom || s.bonds[b].b == atom)).count();
    let any_multiple = s.bonds.iter().any(|b| (b.a == atom || b.b == atom) && b.order >= 2);
    let degree = s.neighbours(atom).len();
    match (ring_double, any_multiple) {
        (1, _) => Some(1),
        (0, true) => {
            // An exocyclic double bond to a more electronegative atom: no π electron (C=O).
            (el == "C").then_some(0)
        }
        (0, false) => match el {
            "N" | "P" if degree == 3 => Some(2),
            "O" | "S" if degree == 2 => Some(2),
            "C" if s.charge(atom) == -1 => Some(2),
            "C" if s.charge(atom) == 1 => Some(0),
            _ => None,
        },
        _ => None,
    }
}

fn huckel(s: &Structure, atoms: &[usize], bonds: &[usize]) -> bool {
    let mut e = 0;
    for &a in atoms {
        match pi_electrons(s, a, bonds) {
            Some(x) => e += x,
            None => return false,
        }
    }
    e % 4 == 2
}

/// Aromatic atoms and bonds: rings of five to seven atoms with 4n+2 π electrons, alone or two
/// fused rings counted together.
fn aromaticity(s: &Structure, rings: &[Vec<usize>]) -> (Vec<bool>, Vec<bool>) {
    let mut atom = vec![false; s.len()];
    let mut bond = vec![false; s.bonds.len()];
    let candidates: Vec<&Vec<usize>> = rings.iter().filter(|r| (5..=7).contains(&r.len())).collect();
    let mut mark = |atoms: &[usize], bonds: &[usize]| {
        atoms.iter().for_each(|&a| atom[a] = true);
        bonds.iter().for_each(|&b| bond[b] = true);
    };
    for r in &candidates {
        let rb = ring_bonds(s, r);
        if huckel(s, r, &rb) {
            mark(r, &rb);
        }
    }
    for (x, r1) in candidates.iter().enumerate() {
        for r2 in &candidates[x + 1..] {
            let shared = r1.iter().filter(|a| r2.contains(a)).count();
            if shared != 2 {
                continue;
            }
            let b1 = ring_bonds(s, r1);
            let b2 = ring_bonds(s, r2);
            let fused_bond: Vec<usize> = b1.iter().filter(|b| b2.contains(b)).copied().collect();
            let atoms: Vec<usize> = r1.iter().chain(r2.iter().filter(|a| !r1.contains(a))).copied().collect();
            let mut bonds: Vec<usize> = b1.iter().chain(b2.iter()).copied().filter(|b| !fused_bond.contains(b)).collect();
            bonds.sort_unstable();
            bonds.dedup();
            // The perimeter decides; the fused bond's double, if any, counts for both of its atoms.
            let mut with_fused = bonds.clone();
            with_fused.extend(&fused_bond);
            if huckel(s, &atoms, &with_fused) {
                mark(&atoms, &b1);
                mark(&atoms, &b2);
            }
        }
    }
    (atom, bond)
}

/// Bonds in a conjugated system, after RDKit's rule: an unsaturated bond of an atom with two or
/// three neighbours and the other bonds of that atom to C, N, O or S atoms with at most three
/// neighbours; aromatic bonds always.
fn conjugation(s: &Structure, aromatic_bond: &[bool]) -> Vec<bool> {
    let mut conj = aromatic_bond.to_vec();
    let candidate = |i: usize| {
        let el = s.elements[i].as_str();
        let z = element(el).map_or(0, |e| e.z);
        (z <= 10 || el == "S") && matches!(outer(el), 4..=6)
    };
    for at in 0..s.len() {
        let mine: Vec<usize> = (0..s.bonds.len()).filter(|&k| s.bonds[k].a == at || s.bonds[k].b == at).collect();
        if !(2..=3).contains(&mine.len()) {
            continue;
        }
        for &b1 in &mine {
            if s.bonds[b1].order < 2 && !aromatic_bond[b1] {
                continue;
            }
            for &b2 in &mine {
                if b1 == b2 {
                    continue;
                }
                let other = if s.bonds[b2].a == at { s.bonds[b2].b } else { s.bonds[b2].a };
                if s.neighbours(other).len() > 3 || !candidate(other) {
                    continue;
                }
                conj[b1] = true;
                conj[b2] = true;
            }
        }
    }
    conj
}

/// Types every atom; an atom without UFF parameters is an error naming it.
pub fn type_atoms(s: &Structure) -> Result<Typed, String> {
    let n = s.len();
    let all_rings = rings(s);
    let (aromatic, aromatic_bond) = aromaticity(s, &all_rings);
    let conj_bond = conjugation(s, &aromatic_bond);
    let has_conj = |i: usize| (0..s.bonds.len()).any(|k| conj_bond[k] && (s.bonds[k].a == i || s.bonds[k].b == i));
    let in_ring_of = |size: usize| {
        let mut v = vec![false; n];
        all_rings.iter().filter(|r| r.len() == size).flatten().for_each(|&a| v[a] = true);
        v
    };
    let (ring3, ring4) = (in_ring_of(3), in_ring_of(4));
    let orders: Vec<f64> = s.bonds.iter().zip(&aromatic_bond).map(|(b, &ar)| if ar { 1.5 } else { b.order as f64 }).collect();
    let mut hyb = vec![Hyb::None; n];
    let mut labels = Vec::with_capacity(n);
    for i in 0..n {
        let el = s.elements[i].as_str();
        if let Some(&least) = valences(el, s.charge(i)).first() {
            if s.valence(i) < least {
                return Err(format!("atom {} ({el}) has {} of its {least} bonds; add hydrogens first", i + 1, s.valence(i)));
            }
        }
        let degree = s.neighbours(i).len() as i32;
        let valence: f64 = s.bonds.iter().zip(&orders).filter(|(b, _)| b.a == i || b.b == i).map(|(_, o)| o).sum();
        let valence = valence.round() as i32;
        if el != "H" && !is_noble(el) && degree > 0 {
            let free = outer(el) - valence - s.charge(i) as i32;
            let mut orbitals = degree + (free.max(0) / 2);
            if aromatic[i] {
                orbitals = orbitals.min(3);
            }
            if orbitals == 4 && has_conj(i) {
                orbitals = 3;
            }
            hyb[i] = match orbitals {
                2 => Hyb::Sp,
                3 => Hyb::Sp2,
                4 => Hyb::Sp3,
                _ => Hyb::None,
            };
        }
        let mut key = el.to_string();
        if key.len() == 1 {
            key.push('_');
        }
        match el {
            "H" | "F" | "Cl" | "Br" | "I" => {}
            "He" | "Ne" | "Ar" | "Kr" | "Xe" => key.push_str("4+4"),
            "Si" => key.push('3'),
            // One label per metal: the ions carry no bonded terms (plan P3-J).
            "Mg" => key.push_str("3+2"),
            "Ca" => key.push_str("6+2"),
            "Fe" => key.push_str("6+2"),
            "Cu" => key.push_str("3+1"),
            "Zn" => key.push_str("3+2"),
            _ if is_metal(el) => {}
            _ => match hyb[i] {
                Hyb::Sp => key.push('1'),
                Hyb::Sp2 => key.push(if (aromatic[i] || has_conj(i)) && matches!(el, "C" | "N" | "O" | "S") { 'R' } else { '2' }),
                Hyb::Sp3 => key.push('3'),
                Hyb::None => {}
            },
        }
        // An unusual valence gets no suffix, so the label has no parameters, as in RDKit.
        match (el, valence) {
            ("P", 3) => key.push_str("+3"),
            ("P", 5) => key.push_str("+5"),
            ("S", 2 | 4 | 6) if hyb[i] != Hyb::Sp2 => key.push_str(&format!("+{valence}")),
            _ => {}
        }
        if super::params::get(&key).is_none() {
            return Err(format!("atom {} ({el}) has no UFF type {key:?}", i + 1));
        }
        labels.push(key);
    }
    Ok(Typed { labels, hyb, aromatic, orders, conjugated: conj_bond, ring3, ring4 })
}
