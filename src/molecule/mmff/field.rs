// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The MMFF94 and MMFF94s force fields (Halgren 1996, J. Comput. Chem. 17, 490-641; MMFF94s:
//! 20, 720) as implemented in RDKit (BSD-3, commit 7b7a8a4e): bond stretch, angle bend,
//! stretch-bend, out-of-plane, torsion, buffered 14-7 van der Waals and buffered Coulomb.
//! Energies in kcal/mol, lengths in Å. `tests/mmff_golden.rs` checks every term against RDKit
//! 2026.03.1.

use super::ctx::Ctx;
use super::kernels::{angles, bonds, oops, stretch_bends, torsions};
use super::nonbonded::{self, EleTerm, VdwTerm};
use super::terms::{self, AngleTerm, BondTerm, OopTerm, StretchBendTerm, TorsionTerm};
use super::typing::{type_atoms, MmffTyped};
use crate::molecule::elements::element;
use crate::molecule::Structure;

/// Atoms closer than this (Å) are refused as one on top of the other.
pub const MIN_SEPARATION: f64 = 0.01;
/// The elements MMFF94 has atom types for. Checked before validation, so an element the
/// builder does not know at all (Fe) still gets the pointer to UFF.
const COVERED: [&str; 10] = ["H", "C", "N", "O", "F", "P", "S", "Cl", "Br", "I"];

/// MMFF94s takes its out-of-plane and torsion parameters from the MMFF94s tables; everything
/// else is MMFF94.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Mmff94,
    Mmff94s,
}

/// The force field of one molecule: its types and charges, and every term.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceField {
    pub variant: Variant,
    pub typed: MmffTyped,
    pub bonds: Vec<BondTerm>,
    pub angles: Vec<AngleTerm>,
    pub stretch_bends: Vec<StretchBendTerm>,
    pub oops: Vec<OopTerm>,
    pub torsions: Vec<TorsionTerm>,
    pub vdw: Vec<VdwTerm>,
    pub ele: Vec<EleTerm>,
}

impl ForceField {
    /// Types the molecule and sets up every term. The structure is validated first; an atom
    /// MMFF has no type for is refused with a pointer to UFF. Hydrogens must be atoms.
    pub fn new(s: &Structure, variant: Variant) -> Result<ForceField, String> {
        let symbol = |e: &str| element(e).map_or(e.to_string(), |x| x.symbol.to_string());
        if let Some((i, el)) = s.elements.iter().map(|e| symbol(e)).enumerate().find(|(_, el)| !COVERED.contains(&el.as_str())) {
            return Err(format!("MMFF94 has no type for atom {i} ({el}); use UFF"));
        }
        let mut s = s.clone();
        s.validate()?;
        let typed = type_atoms(&s)?;
        for a in 0..s.len() {
            if let Some(b) = (a + 1..s.len()).find(|&b| s.distance(a, b) < MIN_SEPARATION) {
                return Err(format!("atoms {a} and {b} are at the same place"));
            }
        }
        let index = variant as usize;
        let c = Ctx::new(&s, &typed);
        let bond_terms = terms::bonds(&c)?;
        let (angle_terms, stretch_bend_terms) = terms::angles(&c, &bond_terms);
        let (vdw, ele) = nonbonded::build(&c);
        let (oop_terms, torsion_terms) = (terms::oops(&c, index), terms::torsions(&c, index)?);
        Ok(ForceField { variant, bonds: bond_terms, angles: angle_terms, stretch_bends: stretch_bend_terms, oops: oop_terms, torsions: torsion_terms, vdw, ele, typed })
    }

    fn check_lengths(&self, xyz: &[[f64; 3]], grad: Option<&[[f64; 3]]>) {
        let n = self.typed.types.len();
        assert_eq!(xyz.len(), n, "MMFF94 force field of {n} atoms given {} positions", xyz.len());
        if let Some(g) = grad {
            assert_eq!(g.len(), n, "MMFF94 force field of {n} atoms given a gradient of {} entries", g.len());
        }
    }

    /// Energy (kcal/mol) at positions `xyz`.
    pub fn energy(&self, xyz: &[[f64; 3]]) -> f64 {
        self.energy_and_gradient(xyz, None)
    }

    /// Energy, adding its gradient (kcal/mol/Å) to `grad` when given. The positions and the
    /// gradient must hold one entry per atom of the molecule the field was built from.
    pub fn energy_and_gradient(&self, xyz: &[[f64; 3]], mut grad: Option<&mut [[f64; 3]]>) -> f64 {
        self.check_lengths(xyz, grad.as_deref());
        bonds(&self.bonds, xyz, grad.as_deref_mut())
            + angles(&self.angles, xyz, grad.as_deref_mut())
            + stretch_bends(&self.stretch_bends, xyz, grad.as_deref_mut())
            + oops(&self.oops, xyz, grad.as_deref_mut())
            + torsions(&self.torsions, xyz, grad.as_deref_mut())
            + nonbonded::vdw(&self.vdw, xyz, grad.as_deref_mut())
            + nonbonded::electrostatics(&self.ele, xyz, grad)
    }

    /// The energy of each term family alone, in the order bond, angle, stretch-bend,
    /// out-of-plane, torsion, van der Waals, electrostatic.
    pub fn term_energies(&self, xyz: &[[f64; 3]]) -> [f64; 7] {
        self.check_lengths(xyz, None);
        [
            bonds(&self.bonds, xyz, None),
            angles(&self.angles, xyz, None),
            stretch_bends(&self.stretch_bends, xyz, None),
            oops(&self.oops, xyz, None),
            torsions(&self.torsions, xyz, None),
            nonbonded::vdw(&self.vdw, xyz, None),
            nonbonded::electrostatics(&self.ele, xyz, None),
        ]
    }

    /// The atoms of every bond, angle, stretch-bend and torsion whose parameters came from a
    /// fallback rule, each in the term's own order with its first atom the lower end, sorted and
    /// without repeats.
    pub fn estimated(&self) -> Vec<Vec<usize>> {
        let ends = |mut atoms: Vec<usize>| {
            if atoms.first() > atoms.last() {
                atoms.reverse();
            }
            atoms
        };
        let mut out: Vec<Vec<usize>> = Vec::new();
        out.extend(self.bonds.iter().filter(|t| t.estimated).map(|t| vec![t.a, t.b]));
        out.extend(self.angles.iter().filter(|t| t.estimated).map(|t| ends(vec![t.i, t.j, t.k])));
        out.extend(self.stretch_bends.iter().filter(|t| t.estimated).map(|t| ends(vec![t.i, t.j, t.k])));
        out.extend(self.torsions.iter().filter(|t| t.estimated).map(|t| ends(vec![t.i, t.j, t.k, t.l])));
        out.sort();
        out.dedup();
        out
    }
}
