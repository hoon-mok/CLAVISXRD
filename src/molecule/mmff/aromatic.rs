// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! MMFF aromaticity: the rings of the smallest set that hold 4n+2 pi electrons, found by the rules
//! of MMFF94 (Halgren 1996) as implemented in RDKit (BSD-3, commit 7b7a8a4e). A ring is judged
//! once the rings it touches through exocyclic double bonds are; the pass repeats until no more
//! atoms get judged. Carbon and nitrogen in the ring must be sp2, taken from the bonds and lone
//! pairs as RDKit's sanitization does, with a conjugated bond lowering sp3 to sp2.

use super::graph::Graph;

/// (aromatic atoms, aromatic bonds).
pub fn perceive(g: &Graph) -> (Vec<bool>, Vec<bool>) {
    let n = g.s.len();
    let rings = &g.rings;
    let conj = conjugated_atoms(g);
    let mut judged = vec![false; n];
    let mut flag = vec![false; n];
    let mut ring_arom = vec![false; rings.len()];
    let (mut done, mut before) = (0i64, -1i64);
    let mut all_judged = false;
    while !all_judged && !rings.is_empty() && done > before {
        for (ri, ring) in rings.iter().enumerate() {
            let (mut pi, mut nos, mut exo) = (0u32, false, false);
            let mut defer = false;
            for (j, &a) in ring.iter().enumerate() {
                let next = ring[(j + 1) % ring.len()];
                if matches!(g.z[a], 7 | 8) || (g.z[a] == 16 && g.deg(a) == 2) {
                    nos = true;
                }
                if g.s.bond_between(a, next).is_some_and(|k| g.order(k) == 2) {
                    pi += 2;
                    continue;
                }
                if !(g.z[a] == 6 || (g.z[a] == 7 && g.val(a) == 4)) {
                    continue;
                }
                for &(nb, k) in &g.adj[a] {
                    if ring.contains(&nb) || g.order(k) == 1 {
                        continue;
                    }
                    if g.in_ring(nb) && !judged[nb] {
                        defer = true;
                        break;
                    }
                    if g.order(k) == 2 {
                        if flag[nb] {
                            pi += 1;
                        } else {
                            exo = true;
                        }
                    }
                }
                if defer {
                    break;
                }
            }
            if defer {
                continue;
            }
            let mut sp2 = true;
            for &a in ring {
                judged[a] = true;
                if matches!(g.z[a], 6 | 7) && !is_sp2(g, a, &conj) {
                    sp2 = false;
                }
            }
            if !sp2 {
                continue;
            }
            if nos && !exo && ring.len() % 2 == 1 {
                pi += 2;
            }
            if pi > 2 && (pi - 2) % 4 == 0 {
                ring_arom[ri] = true;
                ring.iter().for_each(|&a| flag[a] = true);
            }
        }
        before = done;
        done = rings.iter().flatten().filter(|&&a| judged[a]).count() as i64;
        all_judged = rings.iter().flatten().all(|&a| judged[a]);
    }
    let mut bond = vec![false; g.s.bonds.len()];
    for (ring, _) in rings.iter().zip(&ring_arom).filter(|(_, aromatic)| **aromatic) {
        for (j, &a) in ring.iter().enumerate() {
            if let Some(k) = g.s.bond_between(a, ring[(j + 1) % ring.len()]) {
                bond[k] = true;
            }
        }
    }
    (flag, bond)
}

fn outer_electrons(z: u8) -> i32 {
    match z {
        1 => 1,
        6 => 4,
        7 | 15 => 5,
        8 | 16 => 6,
        _ => 7,
    }
}

/// RDKit's count of electrons an atom can give to a pi system, -1 when it cannot take part.
fn pi_donation(g: &Graph, a: usize) -> i32 {
    let default_valence = match g.z[a] {
        6 => 4,
        7 | 15 => 3,
        8 | 16 => 2,
        _ => return -1,
    };
    let degree = g.deg(a) as i32;
    if degree > 3 {
        return -1;
    }
    let lone = (outer_electrons(g.z[a]) - default_valence - g.chg(a)).max(0);
    let res = (default_valence - degree) + lone;
    if res > 1 && g.val(a) as i32 - degree > 1 {
        1
    } else {
        res
    }
}

/// Atoms with a conjugated bond: a double bond next to an atom that has electrons to give.
fn conjugated_atoms(g: &Graph) -> Vec<bool> {
    let mut conj = vec![false; g.s.len()];
    for at in 0..g.s.len() {
        if !(2..=3).contains(&g.deg(at)) {
            continue;
        }
        for &(n1, k1) in &g.adj[at] {
            if g.order(k1) < 2 {
                continue;
            }
            for &(n2, k2) in &g.adj[at] {
                if k1 != k2 && g.deg(n2) <= 3 && pi_donation(g, n2) > 0 {
                    for x in [at, n1, n2] {
                        conj[x] = true;
                    }
                }
            }
        }
    }
    conj
}

/// RDKit's sp2 test for a ring carbon or nitrogen: three bonds plus lone pairs, or four with a
/// conjugated bond on an atom of at most three neighbours.
fn is_sp2(g: &Graph, a: usize, conj: &[bool]) -> bool {
    let free = outer_electrons(g.z[a]) - (g.val(a) as i32 + g.chg(a));
    match g.deg(a) as i32 + free / 2 {
        3 => true,
        4 => g.deg(a) <= 3 && conj[a],
        _ => false,
    }
}
