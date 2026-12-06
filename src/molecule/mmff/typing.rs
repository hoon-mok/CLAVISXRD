// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! MMFF94 atom types and charges of a molecule. The rules follow MMFF94 (Halgren 1996) as
//! implemented in RDKit (BSD-3, commit 7b7a8a4e): MMFF aromaticity from the Kekulé bonds and the
//! smallest rings, numeric types for the heavy atoms from their element, neighbours and bond
//! kinds, hydrogens typed by the atom they sit on, then formal and partial charges.

use super::aromatic;
use super::charges;
use super::graph::{Graph, Kind};
use super::heavy::heavy_type;
use super::params::tables;
use super::valence::{self, no_type};
use crate::molecule::Structure;

/// The MMFF view of a molecule, one entry per atom, bond or ring as named.
#[derive(Debug, Clone, PartialEq)]
pub struct MmffTyped {
    /// Numeric MMFF atom type.
    pub types: Vec<u8>,
    pub formal_charges: Vec<f64>,
    pub partial_charges: Vec<f64>,
    /// MMFF aromatic flag of each atom.
    pub aromatic: Vec<bool>,
    /// MMFF aromatic flag of each bond; such a bond is not a single or double bond for the rules.
    pub bond_aromatic: Vec<bool>,
    /// MMFF bond type of each bond: 1 for a single bond between two atoms that are both sbmb or
    /// both aromatic types, 0 otherwise.
    pub bond_types: Vec<u8>,
    /// The smallest rings, atoms in ring order, shortest first.
    pub rings: Vec<Vec<usize>>,
}

/// The elements MMFF94 has atom types for: the metals only as ions, on their own.
pub const SUPPORTED: [&str; 19] = ["H", "Li", "C", "N", "O", "F", "Na", "Mg", "Si", "P", "S", "Cl", "K", "Ca", "Fe", "Cu", "Zn", "Br", "I"];

/// Types every atom and computes the charges; an atom the rules do not cover is an error naming
/// it (0-based) and pointing to UFF, and so is a structure whose MMFF formal charges do not add up
/// to its own.
pub fn type_atoms(s: &Structure) -> Result<MmffTyped, String> {
    if let Some(i) = (0..s.len()).find(|&i| !SUPPORTED.contains(&s.elements[i].as_str())) {
        return Err(no_type(i, &s.elements[i]));
    }
    valence::check(s)?;
    let mut g = Graph::new(s);
    (g.atom_arom, g.bond_arom) = aromatic::perceive(&g);
    let mut types = vec![0u8; s.len()];
    for i in (0..s.len()).filter(|&i| g.z[i] != 1) {
        types[i] = heavy_type(&g, i);
    }
    for i in (0..s.len()).filter(|&i| g.z[i] == 1) {
        types[i] = hydrogen_type(&g, &types, i);
    }
    if let Some(i) = types.iter().position(|&t| t == 0 || !tables().prop.contains_key(&t)) {
        return Err(no_type(i, &s.elements[i]));
    }
    let bond_types: Vec<u8> = (0..s.bonds.len()).map(|k| bond_type(&g, &types, k)).collect();
    let (formal_charges, partial_charges) = charges::compute(&g, &types, &bond_types)?;
    let mmff: f64 = (0..s.len()).filter(|&i| !shared_in_neutral_pair(&g, i)).map(|i| formal_charges[i]).sum();
    let own: f64 = (0..s.len()).map(|i| f64::from(s.charge(i))).sum();
    if (mmff - own).abs() > 1e-6 {
        return Err(format!("MMFF94 formal charges add up to {mmff:.3} but the structure carries {own}; use UFF"));
    }
    Ok(MmffTyped { types, formal_charges, partial_charges, aromatic: g.atom_arom, bond_aromatic: g.bond_arom, bond_types, rings: g.rings })
}

/// A terminal oxygen of a carbon whose terminal oxygens are all neutral. RDKit shares a carboxylate
/// charge over such a pair, so the two oxygens of CO2 get -1/2 each although the molecule is
/// neutral; its values are the reference, so these atoms stay out of the charge sum.
fn shared_in_neutral_pair(g: &Graph, i: usize) -> bool {
    let &[(c, _)] = g.adj[i].as_slice() else { return false };
    let terminal_o = |&&(j, _): &&(usize, usize)| g.z[j] == 8 && g.deg(j) == 1;
    g.z[i] == 8 && g.z[c] == 6 && g.adj[c].iter().filter(terminal_o).count() == 2 && g.adj[c].iter().filter(terminal_o).all(|&(j, _)| g.chg(j) == 0)
}

/// MMFF bond type: 1 for a single bond whose two atom types both have the sbmb property or both
/// the arom property, else 0.
fn bond_type(g: &Graph, types: &[u8], bond: usize) -> u8 {
    let b = g.s.bonds[bond];
    let t = tables();
    match (t.prop.get(&types[b.a]), t.prop.get(&types[b.b])) {
        (Some(p), Some(q)) if g.kind(bond) == Kind::Single && ((p.sbmb == 1 && q.sbmb == 1) || (p.arom == 1 && q.arom == 1)) => 1,
        _ => 0,
    }
}

fn hydrogen_type(g: &Graph, types: &[u8], h: usize) -> u8 {
    let Some(&(nb, _)) = g.adj[h].first() else { return 0 };
    match g.z[nb] {
        6 | 14 => 5,
        7 => match types[nb] {
            8 | 39 | 62 | 67 | 68 => 23,
            34 | 54 | 55 | 56 | 58 | 81 => 36,
            9 => 27,
            _ => 28,
        },
        8 => match types[nb] {
            49 => 50,
            51 => 52,
            70 => 31,
            6 => hydroxyl_hydrogen(g, nb),
            _ => 21,
        },
        15 | 16 => 71,
        _ => 0,
    }
}

/// Hydrogen on a divalent oxygen: acid, enol or phenol, sulfur-bound, or an alcohol.
fn hydroxyl_hydrogen(g: &Graph, o: usize) -> u8 {
    let (mut acid, mut enol, mut on_sulfur) = (false, false, false);
    for &(c, _) in &g.adj[o] {
        match g.z[c] {
            6 => {
                for &(x, k) in g.adj[c].iter().filter(|&&(x, _)| x != o) {
                    let kind = g.kind(k);
                    enol |= matches!(g.z[x], 6 | 7) && matches!(kind, Kind::Double | Kind::Aromatic);
                    acid |= g.z[x] == 8 && kind == Kind::Double;
                }
            }
            15 => acid = true,
            16 => on_sulfur = true,
            _ => {}
        }
    }
    if acid {
        24
    } else if enol {
        29
    } else if on_sulfur {
        33
    } else {
        21
    }
}
