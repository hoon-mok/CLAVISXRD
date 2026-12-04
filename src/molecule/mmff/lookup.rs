// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Table lookups of MMFF94 (Halgren 1996, as implemented in RDKit, BSD-3, commit 7b7a8a4e): the
//! exact bond key, the equivalence-level searches for angles, out-of-plane terms and torsions,
//! and the stretch-bend rows with their swap flag.

use super::params::Tables;

/// The four equivalence levels (2 to 5) of an atom type.
fn eq(t: &Tables, ty: u8) -> [u8; 4] {
    t.def.get(&ty).copied().unwrap_or([ty; 4])
}

pub fn bond(t: &Tables, bt: u8, a: u8, b: u8) -> Option<(f64, f64)> {
    t.bond.get(&(bt, a.min(b), a.max(b))).copied()
}

/// Angle (ka, theta0): levels 2 to 5 of the outer types, until a row is found.
pub fn angle(t: &Tables, at: u8, i: u8, j: u8, k: u8) -> Option<(f64, f64)> {
    (0..4).find_map(|lv| {
        let (a, c) = (eq(t, i)[lv], eq(t, k)[lv]);
        t.ang.get(&(at, a.min(c), j, a.max(c))).copied()
    })
}

/// Exact stretch-bend row; the flag says the outer atoms are to be read the other way round.
pub fn stbn(t: &Tables, sbt: u8, bt1: u8, bt2: u8, i: u8, j: u8, k: u8) -> (bool, Option<(f64, f64)>) {
    let swap = i > k || (i == k && bt1 < bt2);
    (swap, t.stbn.get(&(sbt, i.min(k), j, i.max(k))).copied())
}

/// Default stretch-bend row from the periodic-table rows of the three atoms.
pub fn dfsb(t: &Tables, r1: u8, r2: u8, r3: u8) -> (bool, Option<(f64, f64)>) {
    (r1 > r3, t.dfsb.get(&(r1.min(r3), r2, r1.max(r3))).copied())
}

/// Out-of-plane koop of the centre `j` with outer types i, k, l, searched through the levels.
pub fn oop(t: &Tables, variant: usize, i: u8, j: u8, k: u8, l: u8) -> Option<f64> {
    (0..4).find_map(|lv| {
        let mut o = [eq(t, i)[lv], eq(t, k)[lv], eq(t, l)[lv]];
        o.sort_unstable();
        t.oop[variant].get(&(o[0], j, o[1], o[2])).copied()
    })
}

/// A level of an atom type as the torsion search reads it. Level index 4 does not exist; RDKit's
/// search can read one past the four levels, which is the first level of the next type.
fn level(t: &Tables, ty: u8, w: usize) -> u8 {
    if w < 4 {
        eq(t, ty)[w]
    } else {
        t.def.get(&ty.saturating_add(1)).map_or(0, |d| d[0])
    }
}

/// Torsion (V1, V2, V3) and the torsion type that found it. The principal type is tried through
/// five stages (all levels equal, then the two half-wildcard stages, then both ends wildcards);
/// when it finds nothing the secondary type is tried through the same stages, and a type-5 torsion
/// with a secondary type gets one more stage after that.
pub fn torsion(t: &Tables, variant: usize, tt: (u8, u8), ty: [u8; 4]) -> (u8, Option<(f64, f64, f64)>) {
    let (first, second) = tt;
    let (mut max_iter, mut iter, mut can_type, mut found) = (5, 0, first, None);
    while (iter < max_iter && (found.is_none() || max_iter == 4)) || (iter == 4 && first == 5 && second != 0) {
        if max_iter == 5 && iter == 4 {
            (max_iter, iter, can_type) = (4, 0, second);
        }
        let (iw, lw) = match iter {
            1 => (1, 3),
            2 => (3, 1),
            n => (n, n),
        };
        let (mut a, mut b, mut c, mut d) = (level(t, ty[0], iw), ty[1], ty[2], level(t, ty[3], lw));
        if b > c {
            (b, c, a, d) = (c, b, d, a);
        } else if b == c && a > d {
            (a, d) = (d, a);
        }
        if let Some(&row) = t.tor[variant].get(&(can_type, a, b, c, d)) {
            found = Some(row);
            if max_iter == 4 {
                break;
            }
        }
        iter += 1;
    }
    (can_type, found)
}
