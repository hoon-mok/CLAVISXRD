// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! What the term builders read about a typed molecule: neighbours with their bond indices, bond
//! kinds, and the MMFF angle, stretch-bend and torsion types (MMFF94, Halgren 1996, as implemented
//! in RDKit, BSD-3, commit 7b7a8a4e).

use super::graph::Kind;
use super::params::{tables, Prop};
use super::typing::MmffTyped;
use crate::molecule::elements::element;
use crate::molecule::Structure;

pub struct Ctx<'a> {
    pub s: &'a Structure,
    pub typed: &'a MmffTyped,
    pub z: Vec<u8>,
    /// Per atom: (neighbour, bond index), ascending by neighbour.
    pub adj: Vec<Vec<(usize, usize)>>,
}

/// Periodic-table row used by the stretch-bend defaults and the torsion rules: 0 for H (and
/// anything past iodine), 1 for Li to Ne, 2 for Na to Ar, 3 for K to Kr, 4 for Rb to Xe.
pub fn row(z: u8) -> u8 {
    match z {
        3..=10 => 1,
        11..=18 => 2,
        19..=36 => 3,
        37..=54 => 4,
        _ => 0,
    }
}

/// Row as the Herschbach-Laurie table counts it: helium is 1, H is 0.
pub fn row_hl(z: u8) -> u8 {
    let r = match z {
        2 => 1,
        3..=10 => 2,
        11..=18 => 3,
        19..=36 => 4,
        37..=54 => 5,
        _ => 0,
    };
    if matches!(z, 21..=30 | 39..=48) {
        r * 10
    } else {
        r
    }
}

/// Stretch-bend type from the angle type and the two bond types.
pub fn stretch_bend_type(angle_type: u8, bt1: u8, bt2: u8) -> u8 {
    let first = bt1 != 0 || bt1 == bt2;
    match angle_type {
        1 => if first { 1 } else { 2 },
        2 => 3,
        4 => 4,
        3 => 5,
        5 => if first { 6 } else { 7 },
        6 => 8,
        7 => if first { 9 } else { 10 },
        8 => 11,
        _ => 0,
    }
}

impl<'a> Ctx<'a> {
    pub fn new(s: &'a Structure, typed: &'a MmffTyped) -> Ctx<'a> {
        let mut adj = vec![Vec::new(); s.len()];
        for (k, b) in s.bonds.iter().enumerate() {
            adj[b.a].push((b.b, k));
            adj[b.b].push((b.a, k));
        }
        adj.iter_mut().for_each(|a| a.sort_unstable());
        let z = s.elements.iter().map(|e| element(e).map_or(0, |x| x.z)).collect();
        Ctx { s, typed, z, adj }
    }

    pub fn ty(&self, i: usize) -> u8 {
        self.typed.types[i]
    }

    /// MMFFPROP row of the atom's type; `type_atoms` only returns types that have one.
    pub fn prop(&self, i: usize) -> &'static Prop {
        &tables().prop[&self.ty(i)]
    }

    pub fn bond(&self, a: usize, b: usize) -> Option<usize> {
        self.adj[a].iter().find(|&&(j, _)| j == b).map(|&(_, k)| k)
    }

    pub fn nbrs(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        self.adj[i].iter().map(|&(j, _)| j)
    }

    /// Single, double, triple, or aromatic once MMFF aromaticity has marked the bond.
    pub fn kind(&self, bond: usize) -> Kind {
        match (self.typed.bond_aromatic[bond], self.s.bonds[bond].order) {
            (true, _) => Kind::Aromatic,
            (_, 1) => Kind::Single,
            (_, 2) => Kind::Double,
            _ => Kind::Triple,
        }
    }

    /// MMFF bond type (0 or 1) of the bond between two bonded atoms.
    pub fn bt(&self, a: usize, b: usize) -> u8 {
        self.bond(a, b).map_or(0, |k| self.typed.bond_types[k])
    }

    /// 3 or 4 when the angle i-j-k lies in a ring of that size, else 0.
    pub fn angle_ring(&self, i: usize, j: usize, k: usize) -> u8 {
        if self.bond(k, i).is_some() {
            3
        } else if self.nbrs(i).filter(|&x| x != j).any(|x| self.nbrs(k).any(|y| y != j && y == x)) {
            4
        } else {
            0
        }
    }

    /// 4 or 5 when the torsion i-j-k-l lies in a ring of that size, else 0.
    pub fn torsion_ring(&self, i: usize, j: usize, k: usize, l: usize) -> u8 {
        if self.bond(l, i).is_some() {
            4
        } else if self.nbrs(i).filter(|&x| x != j).any(|x| self.nbrs(l).any(|y| y != k && y == x)) {
            5
        } else {
            0
        }
    }

    /// MMFF angle type of i-j-k: the bond-type sum, or a ring code for 3- and 4-membered rings.
    pub fn angle_type(&self, i: usize, j: usize, k: usize) -> u8 {
        let sum = self.bt(i, j) + self.bt(j, k);
        match self.angle_ring(i, j, k) {
            0 => sum,
            size if sum == 0 => size,
            size => size + sum + size - 2,
        }
    }

    /// Principal torsion type and the secondary one tried when the principal finds no row.
    pub fn torsion_type(&self, i: usize, j: usize, k: usize, l: usize) -> (u8, u8) {
        let single_jk = self.bond(j, k).is_some_and(|b| self.kind(b) == Kind::Single);
        let bjk = self.bt(j, k);
        let mut tt = bjk;
        if bjk == 0 && single_jk && (self.bt(i, j) == 1 || self.bt(k, l) == 1) {
            tt = 2;
        }
        match self.torsion_ring(i, j, k, l) {
            4 if self.bond(i, k).is_none() && self.bond(j, l).is_none() => (4, tt),
            5 if [i, j, k, l].iter().any(|&a| self.ty(a) == 1) => (5, tt),
            _ => (tt, 0),
        }
    }
}
