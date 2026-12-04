// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The empirical rules MMFF94 (Halgren 1996, part V, as implemented in RDKit, BSD-3, commit
//! 7b7a8a4e) falls back on when a table has no row: bond length and force constant from covalent
//! radii, electronegativities and Badger's rule; angle from the Z and C constants; torsion from the
//! rules (a) to (h). Every value they give marks its term as estimated.

use super::ctx::{row, row_hl, Ctx};
use super::graph::Kind;
use super::params::{is_aromatic_type, tables};

/// Bond (kb, r0) between atoms a and b.
pub fn bond(c: &Ctx, a: usize, b: usize) -> Result<(f64, f64), String> {
    let t = tables();
    let (za, zb) = (c.z[a], c.z[b]);
    let missing = |what: &str| format!("MMFF94 has no {what} for atoms {a} ({}) and {b} ({}); use UFF", c.s.elements[a], c.s.elements[b]);
    let (ra, rb) = (t.covrad.get(&za).ok_or_else(|| missing("covalent radius"))?, t.covrad.get(&zb).ok_or_else(|| missing("covalent radius"))?);
    let k = if za == 1 || zb == 1 { 0.050 } else { 0.085 };
    let r0 = ra.0 + rb.0 - k * (ra.1 - rb.1).abs().powf(1.4);
    if let Some(&(r_ref, kb_ref)) = t.bndk.get(&(za.min(zb), za.max(zb))) {
        return Ok((kb_ref * (r_ref / r0).powi(6), r0));
    }
    let (ha, hb) = (row_hl(za), row_hl(zb));
    let &(a_ij, d_ij, _) = t.hl.get(&(ha.min(hb), ha.max(hb))).ok_or_else(|| missing("bond rule"))?;
    Ok((10f64.powf(-(r0 - a_ij) / d_ij), r0))
}

/// Z and C constants of an element (Halgren 1996, table VI).
fn z_and_c(z: u8) -> (f64, f64) {
    match z {
        1 => (1.395, 0.0),
        6 => (2.494, 1.016),
        7 => (2.711, 1.113),
        8 => (3.045, 1.337),
        9 => (2.847, 0.0),
        14 => (2.350, 0.811),
        15 => (2.350, 1.068),
        16 => (2.980, 1.249),
        17 => (2.909, 1.078),
        35 => (3.017, 0.0),
        53 => (3.086, 0.0),
        _ => (0.0, 0.0),
    }
}

/// Angle (ka, theta0) of i-j-k from the two bond lengths. A theta0 from a table row with ka = 0
/// is kept (`old`); otherwise it comes from the central atom's coordination.
pub fn angle(c: &Ctx, old: Option<f64>, i: usize, j: usize, k: usize, r_ij: f64, r_jk: f64) -> (f64, f64) {
    let p = c.prop(j);
    let ring = c.angle_ring(i, j, k);
    let theta0 = old.unwrap_or_else(|| {
        if ring == 3 {
            return 60.0;
        }
        if ring == 4 {
            return 90.0;
        }
        match p.crd {
            4 => 109.45,
            2 if c.z[j] == 8 => 105.0,
            2 if p.linh == 1 => 180.0,
            3 if p.val == 3 && p.mltb == 0 => if c.z[j] == 7 { 107.0 } else { 92.0 },
            _ => 120.0,
        }
    });
    let beta = match ring {
        4 => 1.75 * 0.85,
        3 => 1.75 * 0.05,
        _ => 1.75,
    };
    let d = (r_ij - r_jk).powi(2) / (r_ij + r_jk).powi(2);
    let rad = theta0.to_radians();
    let ka = beta * z_and_c(c.z[i]).0 * z_and_c(c.z[j]).1 * z_and_c(c.z[k]).0 / ((r_ij + r_jk) * rad * rad * (2.0 * d).exp());
    (ka, theta0)
}

/// U, V and W of an element for the torsion rules.
fn uvw(z: u8) -> (f64, f64, f64) {
    match z {
        6 => (2.0, 2.12, 0.0),
        7 => (2.0, 1.5, 0.0),
        8 => (2.0, 0.2, 2.0),
        14 => (1.25, 1.22, 0.0),
        15 => (1.25, 2.40, 0.0),
        16 => (1.25, 0.49, 8.0),
        _ => (0.0, 0.0, 0.0),
    }
}

/// Torsion (V1, V2, V3) about the bond j-k.
pub fn torsion(c: &Ctx, j: usize, k: usize) -> Result<(f64, f64, f64), String> {
    if (c.prop(j).crd as f64 - 1.0) * (c.prop(k).crd as f64 - 1.0) == 0.0 {
        return Err(format!("MMFF94 has no torsion rule for atoms {j} ({}) and {k} ({}); use UFF", c.s.elements[j], c.s.elements[k]));
    }
    Ok(torsion_values(c, j, k))
}

fn torsion_values(c: &Ctx, j: usize, k: usize) -> (f64, f64, f64) {
    let (pj, pk) = (c.prop(j), c.prop(k));
    let (tj, tk) = (c.ty(j), c.ty(k));
    let kind = c.bond(j, k).map_or(Kind::Single, |b| c.kind(b));
    let (u, v, w) = (uvw(c.z[j]), uvw(c.z[k]), (uvw(c.z[j]).2, uvw(c.z[k]).2));
    let n_jk = ((pj.crd as f64) - 1.0) * ((pk.crd as f64) - 1.0);
    let v2 = |beta: f64, pi: f64| (0.0, beta * pi * (u.0 * v.0).sqrt(), 0.0);
    let v3 = || (0.0, 0.0, (u.1 * v.1).sqrt() / n_jk);
    let (r_j, r_k) = (row(c.z[j]), row(c.z[k]));
    // How far a double-bonded or lone-pair atom conjugates into its partner, rule (g) cases 2 and 3.
    let pi_conj = |mltb: u8| if mltb == 1 { 0.5 } else if r_j == 2 && r_k == 2 { 0.3 } else { 0.15 };
    let crd4_end = |p: &super::params::Prop| (p.crd == 3 && (p.val == 4 || p.val == 34 || p.mltb != 0)) || (p.crd == 2 && (p.val == 3 || p.mltb != 0));
    if pj.linh != 0 || pk.linh != 0 {
        (0.0, 0.0, 0.0)
    } else if is_aromatic_type(tj) && is_aromatic_type(tk) && c.bond(j, k).is_some_and(|b| c.typed.bond_aromatic[b]) {
        let beta = if (pj.val == 3 && pk.val == 4) || (pj.val == 4 && pk.val == 3) { 3.0 } else { 6.0 };
        v2(beta, if pj.pilp == 0 && pk.pilp == 0 { 0.5 } else { 0.3 })
    } else if kind == Kind::Double {
        v2(6.0, if pj.mltb == 2 && pk.mltb == 2 { 1.0 } else { 0.4 })
    } else if pj.crd == 4 && pk.crd == 4 {
        v3()
    } else if pj.crd == 4 {
        if crd4_end(pk) { (0.0, 0.0, 0.0) } else { v3() }
    } else if pk.crd == 4 {
        if crd4_end(pj) { (0.0, 0.0, 0.0) } else { v3() }
    } else if (kind == Kind::Single && pj.mltb != 0 && pk.mltb != 0) || (pj.mltb != 0 && pk.pilp != 0) || (pj.pilp != 0 && pk.mltb != 0) {
        if pj.pilp != 0 && pk.pilp != 0 {
            (0.0, 0.0, 0.0)
        } else if pj.pilp != 0 && pk.mltb != 0 {
            v2(6.0, pi_conj(pj.mltb))
        } else if pk.pilp != 0 && pj.mltb != 0 {
            v2(6.0, pi_conj(pk.mltb))
        } else if (pj.mltb == 1 || pk.mltb == 1) && (c.z[j] != 6 || c.z[k] != 6) {
            v2(6.0, 0.4)
        } else {
            v2(6.0, 0.15)
        }
    } else if matches!(c.z[j], 8 | 16) && matches!(c.z[k], 8 | 16) {
        (0.0, -(w.0 * w.1).sqrt(), 0.0)
    } else {
        v3()
    }
}
