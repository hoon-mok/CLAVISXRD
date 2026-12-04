// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The molecule as the MMFF rules read it (MMFF94, Halgren 1996, as implemented in RDKit, BSD-3,
//! commit 7b7a8a4e): neighbours, Kekulé bond orders, the smallest rings, and the aromatic flags
//! MMFF's own perception sets. Hydrogens are atoms, so an atom's degree counts them.

use super::rings::sssr;
use crate::molecule::elements::element;
use crate::molecule::Structure;

/// What a bond is for the typing rules: the Kekulé order, or aromatic once MMFF aromaticity
/// has marked it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Single,
    Double,
    Triple,
    Aromatic,
}

pub struct Graph<'a> {
    pub s: &'a Structure,
    /// Per atom: (neighbour, bond index).
    pub adj: Vec<Vec<(usize, usize)>>,
    pub z: Vec<u8>,
    /// Smallest rings, atoms in ring order.
    pub rings: Vec<Vec<usize>>,
    pub atom_arom: Vec<bool>,
    pub bond_arom: Vec<bool>,
}

impl<'a> Graph<'a> {
    pub fn new(s: &'a Structure) -> Graph<'a> {
        let mut adj = vec![Vec::new(); s.len()];
        for (k, b) in s.bonds.iter().enumerate() {
            adj[b.a].push((b.b, k));
            adj[b.b].push((b.a, k));
        }
        let z = s.elements.iter().map(|e| element(e).map_or(0, |x| x.z)).collect();
        Graph { s, adj, z, rings: sssr(s), atom_arom: vec![false; s.len()], bond_arom: vec![false; s.bonds.len()] }
    }

    pub fn deg(&self, i: usize) -> usize {
        self.adj[i].len()
    }

    pub fn chg(&self, i: usize) -> i32 {
        self.s.charge(i) as i32
    }

    /// Sum of the Kekulé bond orders.
    pub fn val(&self, i: usize) -> u32 {
        self.s.valence(i)
    }

    pub fn order(&self, bond: usize) -> u8 {
        self.s.bonds[bond].order
    }

    pub fn kind(&self, bond: usize) -> Kind {
        match (self.bond_arom[bond], self.order(bond)) {
            (true, _) => Kind::Aromatic,
            (_, 1) => Kind::Single,
            (_, 2) => Kind::Double,
            _ => Kind::Triple,
        }
    }

    /// The kind of the bond between two bonded atoms.
    pub fn kind_between(&self, a: usize, b: usize) -> Kind {
        self.s.bond_between(a, b).map_or(Kind::Single, |k| self.kind(k))
    }

    pub fn in_ring(&self, i: usize) -> bool {
        self.rings.iter().any(|r| r.contains(&i))
    }

    pub fn n_rings(&self, i: usize) -> usize {
        self.rings.iter().filter(|r| r.contains(&i)).count()
    }

    pub fn in_ring_size(&self, i: usize, size: usize) -> bool {
        self.rings.iter().any(|r| r.len() == size && r.contains(&i))
    }

    /// RDKit's test for an aromatic ring: its consecutive bonds, the closing one not included,
    /// are aromatic.
    fn ring_is_aromatic(&self, ring: &[usize]) -> bool {
        ring.windows(2).all(|w| self.kind_between(w[0], w[1]) == Kind::Aromatic)
    }

    pub fn in_arom_ring_size(&self, i: usize, size: usize) -> bool {
        self.rings.iter().any(|r| r.len() == size && r.contains(&i) && self.ring_is_aromatic(r))
    }

    /// Whether all the atoms lie in one ring of the given size.
    pub fn same_ring_size(&self, size: usize, atoms: &[usize]) -> bool {
        self.rings.iter().any(|r| r.len() == size && atoms.iter().all(|a| r.contains(a)))
    }

    /// An N with three or more neighbours, one of them a terminal O.
    pub fn is_n_oxide(&self, i: usize) -> bool {
        self.z[i] == 7 && self.deg(i) >= 3 && self.adj[i].iter().any(|&(j, _)| self.z[j] == 8 && self.deg(j) == 1)
    }

    /// Neighbours of `i` of element `z` with exactly `degree` neighbours of their own.
    pub fn count_nbrs(&self, i: usize, z: u8, degree: usize) -> usize {
        self.adj[i].iter().filter(|&&(j, _)| self.z[j] == z && self.deg(j) == degree).count()
    }
}
