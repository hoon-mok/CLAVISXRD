// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The Universal Force Field (Rappé et al., J. Am. Chem. Soc. 114, 10024 (1992)) in the form RDKit
//! uses for geometry optimization: bond stretch, angle bend, torsion, inversion and 12-6 van der
//! Waals between atoms three or more bonds apart in one fragment; no electrostatics. Energies in
//! kcal/mol, lengths in Å. `tests/uff_golden.rs` checks it against RDKit 2026.03.1.

pub mod params;
pub mod typing;

use super::{add, cross, dot, norm, scale, sub, Structure};
use params::{AtomParams, G, LAMBDA};
use typing::{type_atoms, Hyb, Typed};

/// RDKit's default van der Waals cutoff, in units of the pair's x_ij.
pub const VDW_THRESH: f64 = 10.0;
/// More bonds than this on one atom cannot be typed (and would make the ring search explode).
pub const MAX_NEIGHBOURS: usize = 6;
/// Atoms closer than this (Å) are refused as one on top of the other.
pub const MIN_SEPARATION: f64 = 0.01;
/// cos 30°: an angle below 30° (its cosine above this) gets RDKit's extra wall in a Fourier angle term.
const SMALL_ANGLE_COS: f64 = 0.8660;

#[derive(Debug, Clone, PartialEq)]
pub struct BondTerm {
    pub a: usize,
    pub b: usize,
    pub kb: f64,
    pub r0: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AngleTerm {
    pub a: usize,
    pub centre: usize,
    pub c: usize,
    pub ka: f64,
    /// Natural angle (radians).
    pub theta0: f64,
    /// 0: general cosine form; 1 to 4: linear, (unused), trigonal, square-planar Fourier forms.
    pub order: u8,
    c0: f64,
    c1: f64,
    c2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TorsionTerm {
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub d: usize,
    /// Barrier before it is shared among the torsions about the same bond.
    pub v: f64,
    pub share: usize,
    order: u8,
    cos_term: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InversionTerm {
    pub a: usize,
    pub centre: usize,
    pub c: usize,
    pub d: usize,
    pub k: f64,
    c0: f64,
    c1: f64,
    c2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VdwTerm {
    pub a: usize,
    pub b: usize,
    pub x: f64,
    pub d: f64,
    thresh: f64,
}

/// The force field of one molecule: its types and terms.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceField {
    pub typed: Typed,
    pub bonds: Vec<BondTerm>,
    pub angles: Vec<AngleTerm>,
    pub torsions: Vec<TorsionTerm>,
    pub inversions: Vec<InversionTerm>,
    pub vdw: Vec<VdwTerm>,
}

fn rest_length(order: f64, i: &AtomParams, j: &AtomParams) -> f64 {
    let (ri, rj) = (i.r1, j.r1);
    let r_bo = -LAMBDA * (ri + rj) * order.ln();
    let (xi, xj) = (i.xi, j.xi);
    let r_en = ri * rj * (xi.sqrt() - xj.sqrt()).powi(2) / (xi * ri + xj * rj);
    ri + rj + r_bo - r_en
}

fn angle_force_constant(theta0: f64, o12: f64, o23: f64, a: &AtomParams, b: &AtomParams, c: &AtomParams) -> f64 {
    let cos0 = theta0.cos();
    let r12 = rest_length(o12, a, b);
    let r23 = rest_length(o23, b, c);
    let r13 = (r12 * r12 + r23 * r23 - 2.0 * r12 * r23 * cos0).sqrt();
    let beta = 2.0 * G / (r12 * r23);
    let pre = beta * a.z1 * c.z1 / r13.powi(5);
    let rterm = r12 * r23;
    pre * rterm * (3.0 * rterm * (1.0 - cos0 * cos0) - r13 * r13 * cos0)
}

fn is_group6(z: u8) -> bool {
    matches!(z, 8 | 16 | 34 | 52 | 84)
}

fn equation17(order: f64, a: &AtomParams, b: &AtomParams) -> f64 {
    5.0 * (a.u1 * b.u1).sqrt() * (1.0 + 4.18 * order.ln())
}

/// Barrier, periodicity and phase of the torsion about a bond between atoms of hybridizations
/// h2 and h3; `end_sp2` when an outer atom is sp2. None when the bond has no torsion term.
fn torsion_params(order: f64, z2: u8, z3: u8, h2: Hyb, h3: Hyb, p2: &AtomParams, p3: &AtomParams, end_sp2: bool) -> Option<(f64, u8, f64)> {
    use Hyb::{Sp2, Sp3};
    match (h2, h3) {
        (Sp3, Sp3) => {
            if order == 1.0 && is_group6(z2) && is_group6(z3) {
                let v2: f64 = if z2 == 8 { 2.0 } else { 6.8 };
                let v3 = if z3 == 8 { 2.0 } else { 6.8 };
                Some(((v2 * v3).sqrt(), 2, -1.0))
            } else {
                Some(((p2.v1 * p3.v1).sqrt(), 3, -1.0))
            }
        }
        (Sp2, Sp2) => Some((equation17(order, p2, p3), 2, 1.0)),
        (Sp2, Sp3) | (Sp3, Sp2) => {
            if order == 1.0 {
                if (h2 == Sp3 && is_group6(z2) && !is_group6(z3)) || (h3 == Sp3 && is_group6(z3) && !is_group6(z2)) {
                    return Some((equation17(order, p2, p3), 2, -1.0));
                }
                if end_sp2 {
                    return Some((2.0, 3, -1.0));
                }
            }
            Some((1.0, 6, 1.0))
        }
        _ => None,
    }
}

/// Force constant and coefficients of the inversion about a centre of atomic number `z`.
fn inversion_params(z: u8, c_bound_to_sp2_o: bool) -> (f64, f64, f64, f64) {
    if matches!(z, 6..=8) {
        let k = if c_bound_to_sp2_o { 50.0 } else { 6.0 };
        (k / 3.0, 1.0, -1.0, 0.0)
    } else {
        let w0 = match z {
            15 => 84.4339_f64,
            _ => 90.0,
        }
        .to_radians();
        let c2 = 1.0;
        let c1 = -4.0 * w0.cos();
        let c0 = -(c1 * w0.cos() + c2 * (2.0 * w0).cos());
        (22.0 / (c0 + c1 + c2) / 3.0, c0, c1, c2)
    }
}

impl ForceField {
    /// Types the molecule and sets up every term. The van der Waals pairs are those within
    /// `VDW_THRESH`·x_ij at the current geometry, as RDKit chooses them.
    pub fn new(s: &Structure) -> Result<ForceField, String> {
        s.clone().validate()?;
        let n = s.len();
        if let Some(i) = (0..n).find(|&i| s.neighbours(i).len() > MAX_NEIGHBOURS) {
            return Err(format!("atom {} has {} bonds; UFF types atoms with at most {MAX_NEIGHBOURS}", i + 1, s.neighbours(i).len()));
        }
        for a in 0..n {
            if let Some(b) = (a + 1..n).find(|&b| s.distance(a, b) < MIN_SEPARATION) {
                return Err(format!("atoms {} and {} are at the same place", a + 1, b + 1));
            }
        }
        let typed = type_atoms(s)?;
        let prm: Vec<&AtomParams> = typed.labels.iter().map(|l| params::get(l).expect("typed")).collect();
        let z: Vec<u8> = s.elements.iter().map(|e| super::elements::element(e).map_or(0, |x| x.z)).collect();
        let nb: Vec<Vec<usize>> = (0..n).map(|i| s.neighbours(i)).collect();
        let order_of = |a: usize, b: usize| typed.orders[s.bond_between(a, b).expect("bonded")];

        let bonds = s
            .bonds
            .iter()
            .zip(&typed.orders)
            .map(|(b, &o)| {
                let r0 = rest_length(o, prm[b.a], prm[b.b]);
                BondTerm { a: b.a, b: b.b, kb: 2.0 * G * prm[b.a].z1 * prm[b.b].z1 / r0.powi(3), r0 }
            })
            .collect();

        let mut angles = Vec::new();
        for j in 0..n {
            if nb[j].len() < 2 {
                continue;
            }
            for x in 0..nb[j].len() {
                for y in x + 1..nb[j].len() {
                    let (i, k) = (nb[j][x], nb[j][y]);
                    let mut order: u8 = match typed.hyb[j] {
                        Hyb::Sp => 1,
                        Hyb::Sp2 => 3,
                        _ => 0,
                    };
                    let mut theta0 = prm[j].theta0.to_radians();
                    if typed.hyb[j] == Hyb::Sp2 {
                        let special = if typed.ring3[j] {
                            match (typed.ring3[i], typed.ring3[k]) {
                                (a, b) if a != b => Some(150.0),
                                (true, true) => Some(60.0),
                                _ => None,
                            }
                        } else if typed.ring4[j] {
                            match (typed.ring4[i], typed.ring4[k]) {
                                (a, b) if a != b => Some(135.0),
                                (true, true) => Some(90.0),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        if let Some(t) = special {
                            theta0 = f64::to_radians(t);
                            order = 0;
                        }
                    }
                    let ka = angle_force_constant(theta0, order_of(i, j), order_of(k, j), prm[i], prm[j], prm[k]);
                    let (mut c0, mut c1, mut c2) = (0.0, 0.0, 0.0);
                    if order == 0 {
                        let (s0, k0) = (theta0.sin(), theta0.cos());
                        c2 = 1.0 / (4.0 * (s0 * s0).max(1e-8));
                        c1 = -4.0 * c2 * k0;
                        c0 = c2 * (2.0 * k0 * k0 + 1.0);
                    }
                    angles.push(AngleTerm { a: i, centre: j, c: k, ka, theta0, order, c0, c1, c2 });
                }
            }
        }

        let in_triple = |i: usize| s.bonds.iter().any(|b| (b.a == i || b.b == i) && b.order == 3);
        let mut torsions = Vec::new();
        for (bi, bond) in s.bonds.iter().enumerate() {
            let (j, k) = (bond.a, bond.b);
            if in_triple(j) || in_triple(k) || nb[j].len() < 2 || nb[k].len() < 2 {
                continue;
            }
            let ok = |h: Hyb| matches!(h, Hyb::Sp2 | Hyb::Sp3);
            if !ok(typed.hyb[j]) || !ok(typed.hyb[k]) {
                continue;
            }
            let start = torsions.len();
            for &i in nb[j].iter().filter(|&&i| i != k) {
                for &l in nb[k].iter().filter(|&&l| l != j && l != i) {
                    let end_sp2 = typed.hyb[i] == Hyb::Sp2 || typed.hyb[l] == Hyb::Sp2;
                    let order = typed.orders[bi];
                    if let Some((v, per, cos_term)) = torsion_params(order, z[j], z[k], typed.hyb[j], typed.hyb[k], prm[j], prm[k], end_sp2) {
                        torsions.push(TorsionTerm { a: i, b: j, c: k, d: l, v, share: 1, order: per, cos_term });
                    }
                }
            }
            let count = torsions.len() - start;
            for t in &mut torsions[start..] {
                t.share = count;
            }
        }

        let mut inversions = Vec::new();
        for j in 0..n {
            if nb[j].len() != 3 || !matches!(z[j], 6 | 7 | 8 | 15) {
                continue;
            }
            if matches!(z[j], 6..=8) && typed.hyb[j] != Hyb::Sp2 {
                continue;
            }
            let bound_o = z[j] == 6 && nb[j].iter().any(|&i| z[i] == 8 && typed.hyb[i] == Hyb::Sp2);
            let (k, c0, c1, c2) = inversion_params(z[j], bound_o);
            let [x, y, w] = [nb[j][0], nb[j][1], nb[j][2]];
            for (a, c, d) in [(x, y, w), (x, w, y), (y, w, x)] {
                inversions.push(InversionTerm { a, centre: j, c, d, k, c0, c1, c2 });
            }
        }

        let fragment = fragments(s);
        let mut vdw = Vec::new();
        for a in 0..n {
            for b in a + 1..n {
                if fragment[a] != fragment[b] || nb[a].contains(&b) || nb[a].iter().any(|&m| nb[m].contains(&b)) {
                    continue;
                }
                let x = (prm[a].x1 * prm[b].x1).sqrt();
                if s.distance(a, b) < VDW_THRESH * x {
                    vdw.push(VdwTerm { a, b, x, d: (prm[a].d1 * prm[b].d1).sqrt(), thresh: VDW_THRESH * x });
                }
            }
        }
        Ok(ForceField { typed, bonds, angles, torsions, inversions, vdw })
    }

    /// Energy (kcal/mol) at positions `xyz`.
    pub fn energy(&self, xyz: &[[f64; 3]]) -> f64 {
        self.energy_and_gradient(xyz, None)
    }

    /// Energy, adding its gradient (kcal/mol/Å) to `grad` when given.
    pub fn energy_and_gradient(&self, xyz: &[[f64; 3]], mut grad: Option<&mut [[f64; 3]]>) -> f64 {
        let mut e = 0.0;
        for t in &self.bonds {
            let r = sub(xyz[t.a], xyz[t.b]);
            let d = norm(r);
            e += 0.5 * t.kb * (d - t.r0).powi(2);
            if let Some(g) = grad.as_deref_mut() {
                let pre = t.kb * (d - t.r0);
                if d > TINY {
                    let step = scale(r, pre / d);
                    g[t.a] = add(g[t.a], step);
                    g[t.b] = sub(g[t.b], step);
                }
            }
        }
        for t in &self.angles {
            e += angle(t, xyz, grad.as_deref_mut());
        }
        for t in &self.torsions {
            e += torsion(t, xyz, grad.as_deref_mut());
        }
        for t in &self.inversions {
            e += inversion(t, xyz, grad.as_deref_mut());
        }
        for t in &self.vdw {
            let r = sub(xyz[t.a], xyz[t.b]);
            let d = norm(r);
            if d > t.thresh || d < TINY {
                continue;
            }
            let q = t.x / d;
            let q6 = q.powi(6);
            e += t.d * (q6 * q6 - 2.0 * q6);
            if let Some(g) = grad.as_deref_mut() {
                let pre = 12.0 * t.d / t.x * (q.powi(7) - q.powi(13));
                let step = scale(r, pre / d);
                g[t.a] = add(g[t.a], step);
                g[t.b] = sub(g[t.b], step);
            }
        }
        e
    }
}

/// Connected fragment of each atom.
fn fragments(s: &Structure) -> Vec<usize> {
    let n = s.len();
    let mut f = vec![usize::MAX; n];
    let mut next = 0;
    for start in 0..n {
        if f[start] != usize::MAX {
            continue;
        }
        let mut stack = vec![start];
        f[start] = next;
        while let Some(i) = stack.pop() {
            for j in s.neighbours(i) {
                if f[j] == usize::MAX {
                    f[j] = next;
                    stack.push(j);
                }
            }
        }
        next += 1;
    }
    f
}

/// Shorter than this (Å), a vector has no direction and its term no gradient.
const TINY: f64 = 1e-8;

/// Gradient of cos θ = û·ŵ with respect to u (`u_len` = |u|).
fn dcos(u_hat: [f64; 3], w_hat: [f64; 3], cos: f64, u_len: f64) -> [f64; 3] {
    scale(sub(w_hat, scale(u_hat, cos)), 1.0 / u_len)
}

/// Angle bend as a function of cos θ, and dE/d(cos θ). The Fourier forms of the linear,
/// trigonal and square-planar centres are 1 - cos(nθ) over n², written as polynomials in cos θ.
fn angle(t: &AngleTerm, xyz: &[[f64; 3]], grad: Option<&mut [[f64; 3]]>) -> f64 {
    let u = sub(xyz[t.a], xyz[t.centre]);
    let w = sub(xyz[t.c], xyz[t.centre]);
    let (lu, lw) = (norm(u), norm(w));
    if lu < TINY || lw < TINY {
        return 0.0;
    }
    let (uh, wh) = (scale(u, 1.0 / lu), scale(w, 1.0 / lw));
    let c = dot(uh, wh).clamp(-1.0, 1.0);
    let (term, slope) = match t.order {
        0 => (t.c0 + t.c1 * c + t.c2 * (2.0 * c * c - 1.0), t.c1 + 4.0 * t.c2 * c),
        1 => (1.0 + c, 1.0),
        2 => ((1.0 - (2.0 * c * c - 1.0)) / 4.0, -c),
        3 => ((1.0 - (4.0 * c * c * c - 3.0 * c)) / 9.0, -(12.0 * c * c - 3.0) / 9.0),
        _ => ((1.0 - (8.0 * c.powi(4) - 8.0 * c * c + 1.0)) / 16.0, -(32.0 * c.powi(3) - 16.0 * c) / 16.0),
    };
    let mut e = t.ka * term;
    let mut de_dcos = t.ka * slope;
    // Fourier angles folded below 30° get RDKit's extra wall, exp(-20 (θ - θ0 + 0.25)).
    if t.order >= 1 && c > SMALL_ANGLE_COS {
        let wall = (-20.0 * (c.acos() - t.theta0 + 0.25)).exp();
        e += wall;
        de_dcos += 20.0 * wall / (1.0 - c * c).sqrt().max(TINY);
    }
    if let Some(g) = grad {
        let ga = scale(dcos(uh, wh, c, lu), de_dcos);
        let gc = scale(dcos(wh, uh, c, lw), de_dcos);
        g[t.a] = add(g[t.a], ga);
        g[t.c] = add(g[t.c], gc);
        g[t.centre] = sub(g[t.centre], add(ga, gc));
    }
    e
}

/// Torsion V/2·(1 - cos(nφ0)·cos(nφ)) with φ from atan2 and its gradient after Blondel and
/// Karplus, J. Comput. Chem. 17, 1132 (1996). A collinear end counts as φ = 90°.
fn torsion(t: &TorsionTerm, xyz: &[[f64; 3]], grad: Option<&mut [[f64; 3]]>) -> f64 {
    let v = t.v / t.share as f64;
    let n = t.order as f64;
    let b1 = sub(xyz[t.b], xyz[t.a]);
    let b2 = sub(xyz[t.c], xyz[t.b]);
    let b3 = sub(xyz[t.d], xyz[t.c]);
    let m = cross(b1, b2);
    let p = cross(b2, b3);
    let (mm, pp, lb2) = (dot(m, m), dot(p, p), norm(b2));
    if mm < TINY * TINY || pp < TINY * TINY || lb2 < TINY {
        return v / 2.0 * (1.0 - t.cos_term * (n * std::f64::consts::FRAC_PI_2).cos());
    }
    let phi = (lb2 * dot(b1, p)).atan2(dot(m, p));
    let e = v / 2.0 * (1.0 - t.cos_term * (n * phi).cos());
    if let Some(g) = grad {
        let de = v / 2.0 * t.cos_term * n * (n * phi).sin();
        let fa = scale(m, -lb2 / mm);
        let fd = scale(p, lb2 / pp);
        let (r1, r3) = (dot(b1, b2) / (lb2 * lb2), dot(b3, b2) / (lb2 * lb2));
        let fb = sub(scale(fd, r3), scale(fa, 1.0 + r1));
        let fc = sub(scale(fa, r1), scale(fd, 1.0 + r3));
        g[t.a] = add(g[t.a], scale(fa, de));
        g[t.b] = add(g[t.b], scale(fb, de));
        g[t.c] = add(g[t.c], scale(fc, de));
        g[t.d] = add(g[t.d], scale(fd, de));
    }
    e
}

/// Inversion K·(c0 + c1·sin Y + c2·cos 2Y'), with s = cos Y the cosine between the bond to the
/// fourth atom and the normal of the plane of the other two bonds: E = K·(c0 + c1·√(1-s²) +
/// c2·(1-2s²)).
fn inversion(t: &InversionTerm, xyz: &[[f64; 3]], grad: Option<&mut [[f64; 3]]>) -> f64 {
    let ri = sub(xyz[t.a], xyz[t.centre]);
    let rk = sub(xyz[t.c], xyz[t.centre]);
    let rl = sub(xyz[t.d], xyz[t.centre]);
    let nrm = cross(ri, rk);
    let (ln, ll) = (norm(nrm), norm(rl));
    let degenerate = ln < TINY || ll < TINY || norm(ri) < TINY || norm(rk) < TINY;
    let s = if degenerate { 0.0 } else { (dot(nrm, rl) / (ln * ll)).clamp(-1.0, 1.0) };
    let root = (1.0 - s * s).max(0.0).sqrt();
    let e = t.k * (t.c0 + t.c1 * root + t.c2 * (1.0 - 2.0 * s * s));
    if let (Some(g), false) = (grad, degenerate) {
        let de_ds = t.k * (-t.c1 * s / root.max(TINY) - 4.0 * t.c2 * s);
        let (nh, lh) = (scale(nrm, 1.0 / ln), scale(rl, 1.0 / ll));
        let q = dcos(nh, lh, s, ln);
        let gi = scale(cross(rk, q), de_ds);
        let gk = scale(cross(q, ri), de_ds);
        let gl = scale(dcos(lh, nh, s, ll), de_ds);
        g[t.a] = add(g[t.a], gi);
        g[t.c] = add(g[t.c], gk);
        g[t.d] = add(g[t.d], gl);
        g[t.centre] = sub(g[t.centre], add(add(gi, gk), gl));
    }
    e
}
