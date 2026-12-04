// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Energies and analytic gradients of the five bonded MMFF94 terms (Halgren 1996, as implemented
//! in RDKit, BSD-3, commit 7b7a8a4e). Energies are kcal/mol, lengths Å, angles degrees in the
//! parameters. Each function adds its gradient to `grad` when one is given.

use super::terms::{AngleTerm, BondTerm, OopTerm, StretchBendTerm, TorsionTerm};
use crate::molecule::{add, cross, dot, norm, scale, sub};

/// mdyn·Å to kcal/mol.
pub const MDYNE_A: f64 = 143.9325;
/// Cubic stretch constant (Å⁻¹) and the quartic coefficient 7/12 of the bond form.
const CS: f64 = -2.0;
const C3: f64 = 7.0 / 12.0;
/// Cubic bend constant (per degree), as RDKit has it.
const CB: f64 = -0.006981317;
/// Shorter than this (Å), a vector has no direction and its term no gradient.
pub const TINY: f64 = 1e-8;
/// A cross product shorter than this fraction of the product of its two vectors' lengths is the
/// float noise of parallel vectors: the plane or the dihedral is undefined and the term is skipped.
const REL_TINY: f64 = 1e-8;

type Grad<'g> = Option<&'g mut [[f64; 3]]>;

pub fn put(grad: &mut Grad, i: usize, v: [f64; 3]) {
    if let Some(g) = grad.as_deref_mut() {
        g[i] = add(g[i], v);
    }
}

pub fn bonds(terms: &[BondTerm], xyz: &[[f64; 3]], mut grad: Grad) -> f64 {
    let mut e = 0.0;
    for t in terms {
        let r = sub(xyz[t.a], xyz[t.b]);
        let d = norm(r);
        let x = d - t.r0;
        e += 0.5 * MDYNE_A * t.kb * x * x * (1.0 + CS * x + C3 * CS * CS * x * x);
        if d > TINY {
            let de = MDYNE_A * t.kb * x * (1.0 + 1.5 * CS * x + 2.0 * C3 * CS * CS * x * x);
            let step = scale(r, de / d);
            put(&mut grad, t.a, step);
            put(&mut grad, t.b, scale(step, -1.0));
        }
    }
    e
}

/// cos and sin of the angle i-j-k with the derivatives of the cosine with respect to i and k, and
/// the unit vectors from the centre to those two atoms.
struct Bend {
    cos: f64,
    sin: f64,
    dci: [f64; 3],
    dck: [f64; 3],
    ui: [f64; 3],
    uk: [f64; 3],
}

/// None when an end sits on the centre.
fn bend(xyz: &[[f64; 3]], i: usize, j: usize, k: usize) -> Option<Bend> {
    let (u, w) = (sub(xyz[i], xyz[j]), sub(xyz[k], xyz[j]));
    let (lu, lw) = (norm(u), norm(w));
    if lu < TINY || lw < TINY {
        return None;
    }
    let (ui, uk) = (scale(u, 1.0 / lu), scale(w, 1.0 / lw));
    let cos = dot(ui, uk).clamp(-1.0, 1.0);
    let sin = (1.0 - cos * cos).max(0.0).sqrt().max(TINY);
    Some(Bend { cos, sin, dci: scale(sub(uk, scale(ui, cos)), 1.0 / lu), dck: scale(sub(ui, scale(uk, cos)), 1.0 / lw), ui, uk })
}

pub fn angles(terms: &[AngleTerm], xyz: &[[f64; 3]], mut grad: Grad) -> f64 {
    let c2 = MDYNE_A * 1f64.to_radians().powi(2);
    let mut e = 0.0;
    for t in terms {
        let Some(b) = bend(xyz, t.i, t.j, t.k) else { continue };
        let x = b.cos.acos().to_degrees() - t.theta0;
        let de_dcos = if t.linear {
            e += MDYNE_A * t.ka * (1.0 + b.cos);
            MDYNE_A * t.ka
        } else {
            e += 0.5 * c2 * t.ka * x * x * (1.0 + CB * x);
            -(1f64.to_radians().recip()) * c2 * t.ka * x * (1.0 + 1.5 * CB * x) / b.sin
        };
        let (gi, gk) = (scale(b.dci, de_dcos), scale(b.dck, de_dcos));
        put(&mut grad, t.i, gi);
        put(&mut grad, t.k, gk);
        put(&mut grad, t.j, scale(add(gi, gk), -1.0));
    }
    e
}

pub fn stretch_bends(terms: &[StretchBendTerm], xyz: &[[f64; 3]], mut grad: Grad) -> f64 {
    let c5 = MDYNE_A * 1f64.to_radians();
    let mut e = 0.0;
    for t in terms {
        let Some(b) = bend(xyz, t.i, t.j, t.k) else { continue };
        let (d1, d2) = (norm(sub(xyz[t.i], xyz[t.j])), norm(sub(xyz[t.k], xyz[t.j])));
        let dtheta = b.cos.acos().to_degrees() - t.theta0;
        let stretch = t.kba_ijk * (d1 - t.r0_ij) + t.kba_kji * (d2 - t.r0_jk);
        e += c5 * dtheta * stretch;
        let de_dcos = -c5 * stretch * 1f64.to_radians().recip() / b.sin;
        let gi = add(scale(b.dci, de_dcos), scale(b.ui, c5 * dtheta * t.kba_ijk));
        let gk = add(scale(b.dck, de_dcos), scale(b.uk, c5 * dtheta * t.kba_kji));
        put(&mut grad, t.i, gi);
        put(&mut grad, t.k, gk);
        put(&mut grad, t.j, scale(add(gi, gk), -1.0));
    }
    e
}

/// Wilson out-of-plane term: the angle chi between the bond j-l and the plane of i, j, k.
pub fn oops(terms: &[OopTerm], xyz: &[[f64; 3]], mut grad: Grad) -> f64 {
    let c2 = MDYNE_A * 1f64.to_radians().powi(2);
    let mut e = 0.0;
    for t in terms {
        let (a, b, l) = (sub(xyz[t.i], xyz[t.j]), sub(xyz[t.k], xyz[t.j]), sub(xyz[t.l], xyz[t.j]));
        let n = cross(a, b);
        let (ln, ll) = (norm(n), norm(l));
        if ln <= REL_TINY * norm(a) * norm(b) || ll < TINY {
            continue;
        }
        let (nh, lh) = (scale(n, 1.0 / ln), scale(l, 1.0 / ll));
        let s = dot(nh, lh).clamp(-1.0, 1.0);
        let chi = s.asin().to_degrees();
        e += 0.5 * c2 * t.koop * chi * chi;
        let cos_chi = (1.0 - s * s).max(0.0).sqrt().max(TINY);
        let de_ds = c2 * t.koop * chi * 1f64.to_radians().recip() / cos_chi;
        let gn = scale(sub(lh, scale(nh, s)), 1.0 / ln);
        let (gi, gk) = (scale(cross(b, gn), de_ds), scale(cross(gn, a), de_ds));
        let gl = scale(scale(sub(nh, scale(lh, s)), 1.0 / ll), de_ds);
        put(&mut grad, t.i, gi);
        put(&mut grad, t.k, gk);
        put(&mut grad, t.l, gl);
        put(&mut grad, t.j, scale(add(add(gi, gk), gl), -1.0));
    }
    e
}

/// Three-term torsion as a polynomial in cos φ, so no sin φ appears in the energy or its slope.
pub fn torsions(terms: &[TorsionTerm], xyz: &[[f64; 3]], mut grad: Grad) -> f64 {
    let mut e = 0.0;
    for t in terms {
        let (a, b) = (sub(xyz[t.i], xyz[t.j]), sub(xyz[t.k], xyz[t.j]));
        let (c1, d1) = (scale(b, -1.0), sub(xyz[t.l], xyz[t.k]));
        let (t1, t2) = (cross(a, b), cross(c1, d1));
        let (l1, l2) = (norm(t1), norm(t2));
        if l1 <= REL_TINY * norm(a) * norm(b) || l2 <= REL_TINY * norm(c1) * norm(d1) {
            continue;
        }
        let c = (dot(t1, t2) / (l1 * l2)).clamp(-1.0, 1.0);
        e += 0.5 * (t.v1 * (1.0 + c) + t.v2 * (2.0 - 2.0 * c * c) + t.v3 * (1.0 + 4.0 * c * c * c - 3.0 * c));
        let de_dc = 0.5 * (t.v1 - 4.0 * t.v2 * c + t.v3 * (12.0 * c * c - 3.0));
        let (h1, h2) = (scale(t1, 1.0 / l1), scale(t2, 1.0 / l2));
        let g1 = scale(sub(h2, scale(h1, c)), de_dc / l1);
        let g2 = scale(sub(h1, scale(h2, c)), de_dc / l2);
        let (gi, gk1) = (cross(b, g1), cross(g1, a));
        let (gj2, gl) = (cross(d1, g2), cross(g2, c1));
        put(&mut grad, t.i, gi);
        put(&mut grad, t.l, gl);
        put(&mut grad, t.k, sub(gk1, add(gj2, gl)));
        put(&mut grad, t.j, sub(gj2, add(gi, gk1)));
    }
    e
}
