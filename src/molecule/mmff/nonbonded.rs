// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The non-bonded MMFF94 terms (Halgren 1996, as implemented in RDKit, BSD-3, commit 7b7a8a4e):
//! buffered 14-7 van der Waals with the MMFFVDW combination rules and donor/acceptor scaling, and
//! buffered Coulomb (delta 0.05, constant dielectric 1, 1-4 pairs scaled by 0.75). Pairs are the
//! atoms three or more bonds apart in one fragment, closer than `NON_BONDED_THRESH` at set-up.

use super::ctx::Ctx;
use super::kernels::{put, TINY};
use super::params::tables;
use crate::molecule::{norm, scale, sub};

/// RDKit's `nonBondedThresh` (Å).
pub const NON_BONDED_THRESH: f64 = 100.0;
const COULOMB: f64 = 332.0716;
const BUFFER: f64 = 0.05;
const SCALE_1_4: f64 = 0.75;
/// Partial charges below this count as zero.
const NO_CHARGE: f64 = 1e-10;

#[derive(Debug, Clone, PartialEq)]
pub struct VdwTerm {
    pub a: usize,
    pub b: usize,
    /// Minimum-energy distance R*ij (Å) after donor/acceptor scaling.
    pub rstar: f64,
    /// Well depth (kcal/mol) after donor/acceptor scaling.
    pub eps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EleTerm {
    pub a: usize,
    pub b: usize,
    /// Product of the two partial charges over the dielectric constant (1).
    pub charge_term: f64,
    pub is_1_4: bool,
}

/// Bonds between every atom and the others, `usize::MAX` for another fragment.
fn topological_distances(c: &Ctx, from: usize) -> Vec<usize> {
    let mut d = vec![usize::MAX; c.s.len()];
    d[from] = 0;
    let mut queue = std::collections::VecDeque::from([from]);
    while let Some(i) = queue.pop_front() {
        for j in c.nbrs(i) {
            if d[j] == usize::MAX {
                d[j] = d[i] + 1;
                queue.push_back(j);
            }
        }
    }
    d
}

fn vdw_params(ti: u8, tj: u8) -> Option<(f64, f64)> {
    let t = tables();
    let (vi, vj) = (t.vdw.get(&ti)?, t.vdw.get(&tj)?);
    let k = t.vdw_consts;
    let (ri, rj) = (vi.a * vi.alpha.powf(k.power), vj.a * vj.alpha.powf(k.power));
    let gamma = (ri - rj) / (ri + rj);
    let donor = vi.da == 'D' || vj.da == 'D';
    let mut rstar = 0.5 * (ri + rj) * (1.0 + if donor { 0.0 } else { k.b * (1.0 - (-k.beta * gamma * gamma).exp()) });
    let mut eps = 181.16 * vi.g * vj.g * vi.alpha * vj.alpha / (((vi.alpha / vi.n).sqrt() + (vj.alpha / vj.n).sqrt()) * rstar.powi(6));
    if matches!((vi.da, vj.da), ('D', 'A') | ('A', 'D')) {
        rstar *= k.darad;
        eps *= k.daeps;
    }
    Some((rstar, eps))
}

pub fn build(c: &Ctx) -> (Vec<VdwTerm>, Vec<EleTerm>) {
    let (mut vdw, mut ele) = (Vec::new(), Vec::new());
    let q = &c.typed.partial_charges;
    for a in 0..c.s.len() {
        let dist = topological_distances(c, a);
        for b in a + 1..c.s.len() {
            if dist[b] < 3 || dist[b] == usize::MAX || norm(sub(c.s.xyz[a], c.s.xyz[b])) > NON_BONDED_THRESH {
                continue;
            }
            if let Some((rstar, eps)) = vdw_params(c.ty(a), c.ty(b)) {
                vdw.push(VdwTerm { a, b, rstar, eps });
            }
            if q[a].abs() >= NO_CHARGE && q[b].abs() >= NO_CHARGE {
                ele.push(EleTerm { a, b, charge_term: q[a] * q[b], is_1_4: dist[b] == 3 });
            }
        }
    }
    (vdw, ele)
}

pub fn vdw(terms: &[VdwTerm], xyz: &[[f64; 3]], mut grad: Option<&mut [[f64; 3]]>) -> f64 {
    let mut e = 0.0;
    for t in terms {
        let r = sub(xyz[t.a], xyz[t.b]);
        let d = norm(r);
        let (r1, r7) = (t.rstar, t.rstar.powi(7));
        let shifted = d + 0.07 * r1;
        let a7 = (1.07 * r1 / shifted).powi(7);
        let denom = d.powi(7) + 0.12 * r7;
        let bracket = 1.12 * r7 / denom - 2.0;
        e += t.eps * a7 * bracket;
        if d > TINY {
            let db = -1.12 * r7 * 7.0 * d.powi(6) / (denom * denom);
            let de = t.eps * a7 * (-7.0 * bracket / shifted + db);
            let step = scale(r, de / d);
            put(&mut grad, t.a, step);
            put(&mut grad, t.b, scale(step, -1.0));
        }
    }
    e
}

pub fn electrostatics(terms: &[EleTerm], xyz: &[[f64; 3]], mut grad: Option<&mut [[f64; 3]]>) -> f64 {
    let mut e = 0.0;
    for t in terms {
        let r = sub(xyz[t.a], xyz[t.b]);
        let d = norm(r);
        let pair = COULOMB * t.charge_term / (d + BUFFER) * if t.is_1_4 { SCALE_1_4 } else { 1.0 };
        e += pair;
        if d > TINY {
            let step = scale(r, -pair / (d + BUFFER) / d);
            put(&mut grad, t.a, step);
            put(&mut grad, t.b, scale(step, -1.0));
        }
    }
    e
}
