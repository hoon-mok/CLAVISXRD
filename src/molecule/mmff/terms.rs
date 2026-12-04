// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The bonded terms of MMFF94 (Halgren 1996, as implemented in RDKit, BSD-3, commit 7b7a8a4e):
//! their parameters from the tables or, when a table has no row, from the empirical rules, and
//! the lists of terms a molecule has. Each term says whether its parameters were estimated.

use super::ctx::{row, stretch_bend_type, Ctx};
use super::params::tables;
use super::{lookup, rules};

/// Parameters below this are zero, as RDKit counts them.
const ZERO: f64 = 1e-10;

#[derive(Debug, Clone, PartialEq)]
pub struct BondTerm {
    pub a: usize,
    pub b: usize,
    pub bond_type: u8,
    pub kb: f64,
    pub r0: f64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AngleTerm {
    pub i: usize,
    pub j: usize,
    pub k: usize,
    pub angle_type: u8,
    pub ka: f64,
    /// Degrees.
    pub theta0: f64,
    /// The central atom is a linear one, so the angle takes the linear form.
    pub linear: bool,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchBendTerm {
    pub i: usize,
    pub j: usize,
    pub k: usize,
    pub sb_type: u8,
    pub kba_ijk: f64,
    pub kba_kji: f64,
    pub r0_ij: f64,
    pub r0_jk: f64,
    pub theta0: f64,
    /// The row came from the periodic-table defaults, not from the stretch-bend table.
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TorsionTerm {
    pub i: usize,
    pub j: usize,
    pub k: usize,
    pub l: usize,
    pub torsion_type: u8,
    pub v1: f64,
    pub v2: f64,
    pub v3: f64,
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OopTerm {
    pub i: usize,
    /// The central atom.
    pub j: usize,
    pub k: usize,
    pub l: usize,
    pub koop: f64,
}

pub fn bonds(c: &Ctx) -> Result<Vec<BondTerm>, String> {
    let t = tables();
    c.s.bonds
        .iter()
        .enumerate()
        .map(|(k, b)| {
            let (a, b) = (b.a.min(b.b), b.a.max(b.b));
            let bond_type = c.typed.bond_types[k];
            Ok(match lookup::bond(t, bond_type, c.ty(a), c.ty(b)) {
                Some((kb, r0)) => BondTerm { a, b, bond_type, kb, r0, estimated: false },
                None => {
                    let (kb, r0) = rules::bond(c, a, b)?;
                    BondTerm { a, b, bond_type, kb, r0, estimated: true }
                }
            })
        })
        .collect()
}

/// Angle terms and the stretch-bend terms on the same angles.
pub fn angles(c: &Ctx, bonds: &[BondTerm]) -> (Vec<AngleTerm>, Vec<StretchBendTerm>) {
    let t = tables();
    let (mut angles, mut stbns) = (Vec::new(), Vec::new());
    for j in 0..c.s.len() {
        let near = &c.adj[j];
        for x in 0..near.len() {
            for &(k, bjk) in &near[x + 1..] {
                let (i, bij) = near[x];
                let (r_ij, r_jk) = (bonds[bij].r0, bonds[bjk].r0);
                let angle_type = c.angle_type(i, j, k);
                let row_found = lookup::angle(t, angle_type, c.ty(i), c.ty(j), c.ty(k));
                let ((ka, theta0), estimated) = match row_found {
                    Some(r) if r.0.abs() >= ZERO => (r, false),
                    old => (rules::angle(c, old.map(|r| r.1), i, j, k, r_ij, r_jk), true),
                };
                let linear = c.prop(j).linh > 0;
                angles.push(AngleTerm { i, j, k, angle_type, ka, theta0, linear, estimated });
                if !linear {
                    if let Some(sb) = stretch_bend(c, (i, j, k), (bij, bjk), angle_type, (r_ij, r_jk), theta0) {
                        stbns.push(sb);
                    }
                }
            }
        }
    }
    (angles, stbns)
}

fn stretch_bend(c: &Ctx, (i, j, k): (usize, usize, usize), (bij, bjk): (usize, usize), angle_type: u8, (r0_ij, r0_jk): (f64, f64), theta0: f64) -> Option<StretchBendTerm> {
    let t = tables();
    let (ti, tj, tk) = (c.ty(i), c.ty(j), c.ty(k));
    let (b1, b2) = (c.typed.bond_types[bij], c.typed.bond_types[bjk]);
    let sb_type = stretch_bend_type(angle_type, if ti <= tk { b1 } else { b2 }, if ti < tk { b2 } else { b1 });
    let (mut swap, mut found) = lookup::stbn(t, sb_type, b1, b2, ti, tj, tk);
    let estimated = found.is_none();
    if estimated {
        (swap, found) = lookup::dfsb(t, row(c.z[i]), row(c.z[j]), row(c.z[k]));
    }
    let (p, q) = found.filter(|&(p, q)| p.abs() >= ZERO || q.abs() >= ZERO)?;
    let (kba_ijk, kba_kji) = if swap { (q, p) } else { (p, q) };
    Some(StretchBendTerm { i, j, k, sb_type, kba_ijk, kba_kji, r0_ij, r0_jk, theta0, estimated })
}

/// Whether a torsion can turn about an atom: RDKit leaves out carbon, nitrogen and oxygen it calls
/// sp (a triple bond or two double bonds), and any atom with five or more neighbours. Sulfur in
/// N=S=N or C=S=O stays sp2.
fn turns(c: &Ctx, i: usize) -> bool {
    let sum: u32 = c.adj[i].iter().map(|&(_, b)| c.s.bonds[b].order as u32).sum();
    let triple = c.adj[i].iter().any(|&(_, b)| c.s.bonds[b].order == 3);
    let sp = matches!(c.z[i], 6 | 7 | 8) && (triple || (c.adj[i].len() == 2 && sum == 4));
    !sp && c.adj[i].len() < 5
}

pub fn torsions(c: &Ctx, variant: usize) -> Result<Vec<TorsionTerm>, String> {
    let t = tables();
    let mut out = Vec::new();
    for bond in &c.s.bonds {
        let (j, k) = (bond.a.min(bond.b), bond.a.max(bond.b));
        if !turns(c, j) || !turns(c, k) {
            continue;
        }
        for i in c.nbrs(j).filter(|&i| i != k) {
            for l in c.nbrs(k).filter(|&l| l != j && l != i) {
                let tt = c.torsion_type(i, j, k, l);
                let (found_type, found) = lookup::torsion(t, variant, tt, [c.ty(i), c.ty(j), c.ty(k), c.ty(l)]);
                let (torsion_type, (v1, v2, v3), estimated) = match found {
                    Some(v) => (found_type, v, false),
                    None => (tt.0, rules::torsion(c, j, k)?, true),
                };
                if v1.abs() >= ZERO || v2.abs() >= ZERO || v3.abs() >= ZERO {
                    out.push(TorsionTerm { i, j, k, l, torsion_type, v1, v2, v3, estimated });
                }
            }
        }
    }
    Ok(out)
}

pub fn oops(c: &Ctx, variant: usize) -> Vec<OopTerm> {
    let t = tables();
    let mut out = Vec::new();
    for j in (0..c.s.len()).filter(|&j| c.adj[j].len() == 3) {
        let [a, b, d] = [c.adj[j][0].0, c.adj[j][1].0, c.adj[j][2].0];
        if let Some(koop) = lookup::oop(t, variant, c.ty(a), c.ty(j), c.ty(b), c.ty(d)) {
            for (i, k, l) in [(a, b, d), (a, d, b), (b, d, a)] {
                out.push(OopTerm { i, j, k, l, koop });
            }
        }
    }
    out
}
