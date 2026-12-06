// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Numeric MMFF types of the heavy atoms: carbon, oxygen, phosphorus, sulfur and the halogens
//! here, nitrogen and the aromatic ring atoms in their own modules. The rules follow MMFF94
//! (Halgren 1996) as implemented in RDKit (BSD-3, commit 7b7a8a4e): an atom's type comes from its
//! element, its number of neighbours, the bond kinds and what the neighbours carry.

use super::arom_types::aromatic_type;
use super::graph::{Graph, Kind};
use super::nitrogen::nitrogen_type;

/// The numeric type of a heavy atom, 0 when no rule matches.
pub fn heavy_type(g: &Graph, i: usize) -> u8 {
    if g.atom_arom[i] {
        let t = aromatic_type(g, i);
        if t != 0 {
            return t;
        }
    }
    match g.z[i] {
        6 => carbon(g, i),
        7 => nitrogen_type(g, i),
        8 => oxygen(g, i),
        9 => match g.deg(i) {
            1 => 11,
            0 => 89,
            _ => 0,
        },
        15 => match g.deg(i) {
            4 => 25,
            3 => 26,
            2 => 75,
            _ => 0,
        },
        16 => sulfur(g, i),
        17 => chlorine(g, i),
        35 => match g.deg(i) {
            1 => 13,
            0 => 91,
            _ => 0,
        },
        53 if g.deg(i) == 1 => 14,
        14 => 19,
        // Ions: a metal on its own, with the type's charge; any other metal has no type.
        3 if g.deg(i) == 0 && g.chg(i) == 1 => 92,
        11 if g.deg(i) == 0 && g.chg(i) == 1 => 93,
        19 if g.deg(i) == 0 && g.chg(i) == 1 => 94,
        12 if g.deg(i) == 0 && g.chg(i) == 2 => 99,
        20 if g.deg(i) == 0 && g.chg(i) == 2 => 96,
        30 if g.deg(i) == 0 && g.chg(i) == 2 => 95,
        26 if g.deg(i) == 0 => match g.chg(i) {
            2 => 87,
            3 => 88,
            _ => 0,
        },
        29 if g.deg(i) == 0 => match g.chg(i) {
            1 => 97,
            2 => 98,
            _ => 0,
        },
        _ => 0,
    }
}

fn carbon(g: &Graph, i: usize) -> u8 {
    if g.chg(i) != 0 {
        // MMFF94 types no carbocation or carbanion; only the isonitrile carbon is charged.
        return if g.chg(i) == -1 && g.deg(i) == 1 { 60 } else { 0 };
    }
    match g.deg(i) {
        4 if g.in_ring_size(i, 3) => 22,
        4 if g.in_ring_size(i, 4) => 20,
        4 => 1,
        3 => {
            let (mut n2, mut n3, mut o, mut s, mut double_to) = (0, 0, 0, 0, 0);
            for &(nb, k) in &g.adj[i] {
                if g.kind(k) == Kind::Double {
                    double_to = g.z[nb];
                }
                if g.deg(nb) == 1 {
                    o += usize::from(g.z[nb] == 8);
                    s += usize::from(g.z[nb] == 16);
                } else if g.z[nb] == 7 {
                    n3 += usize::from(g.deg(nb) == 3);
                    n2 += usize::from(g.deg(nb) == 2 && g.kind(k) == Kind::Double);
                }
            }
            if n3 >= 2 && n2 == 0 && double_to == 7 {
                57
            } else if o == 2 || s == 2 {
                41
            } else if g.in_ring_size(i, 4) && double_to == 6 {
                30
            } else if matches!(double_to, 7 | 8 | 15 | 16) {
                3
            } else {
                2
            }
        }
        2 => 4,
        1 => 60,
        _ => 0,
    }
}

fn oxygen(g: &Graph, i: usize) -> u8 {
    match g.deg(i) {
        3 => 49,
        2 if g.val(i) == 3 => 51,
        2 if g.adj[i].iter().filter(|&&(j, _)| g.z[j] == 1).count() == 2 => 70,
        2 => 6,
        0 | 1 => terminal_oxygen(g, i),
        _ => 0,
    }
}

/// Oxygen with at most one neighbour: oxide, carboxylate-like, or carbonyl-like.
fn terminal_oxygen(g: &Graph, i: usize) -> u8 {
    let Some(&(nb, k)) = g.adj[i].first() else { return 0 };
    let kind = g.kind(k);
    let count = |z: u8, degree: usize| g.count_nbrs(nb, z, degree);
    let (n_n, n_o, n_s) = if matches!(g.z[nb], 6 | 7 | 16) { (count(7, 2), count(8, 1), count(16, 1)) } else { (0, 0, 0) };
    let (single, double) = (kind == Kind::Single, kind == Kind::Double);
    let (mut oxide, mut anion_like, mut carbonyl_like) = (g.z[nb] == 1, matches!(g.z[nb], 15 | 17), false);
    match g.z[nb] {
        6 => {
            anion_like |= n_o == 2;
            carbonyl_like |= double;
            oxide |= single && n_o == 1;
        }
        7 => {
            carbonyl_like |= double;
            if single && n_o == 1 {
                oxide |= g.deg(nb) == 2 || g.val(nb) == 3;
                anion_like |= g.val(nb) == 4;
            }
            anion_like |= n_o >= 2;
        }
        16 => {
            anion_like |= n_s == 1 || single || (double && n_o + n_n > 1);
            carbonyl_like |= double && n_o + n_n == 1;
        }
        _ => {}
    }
    if oxide {
        35
    } else if anion_like {
        32
    } else if carbonyl_like {
        7
    } else {
        0
    }
}

fn sulfur(g: &Graph, i: usize) -> u8 {
    match g.deg(i) {
        3 | 4 => {
            let (mut o_or_n, mut s_term, mut double_c) = (0, 0, false);
            for &(nb, k) in &g.adj[i] {
                double_c |= g.z[nb] == 6 && g.kind(k) == Kind::Double;
                o_or_n += usize::from((g.deg(nb) == 1 && g.z[nb] == 8) || (g.deg(nb) == 2 && g.z[nb] == 7));
                s_term += usize::from(g.deg(nb) == 1 && g.z[nb] == 16);
            }
            if (g.deg(i) == 3 && o_or_n == 2 && double_c) || g.deg(i) == 4 {
                18
            } else if (o_or_n > 0 && s_term > 0) || (o_or_n == 2 && !double_c) {
                73
            } else {
                17
            }
        }
        2 if g.adj[i].iter().any(|&(nb, k)| g.z[nb] == 8 && g.kind(k) == Kind::Double) => 74,
        2 => 15,
        1 => {
            let (nb, k) = g.adj[i][0];
            if g.z[nb] == 6 && g.kind(k) == Kind::Double && g.count_nbrs(nb, 16, 1) != 2 {
                16
            } else {
                72
            }
        }
        _ => 0,
    }
}

fn chlorine(g: &Graph, i: usize) -> u8 {
    match g.deg(i) {
        4 if g.adj[i].iter().filter(|&&(j, _)| g.z[j] == 8).count() == 4 => 77,
        1 => 12,
        0 => 90,
        _ => 0,
    }
}
