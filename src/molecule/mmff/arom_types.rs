// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Numeric MMFF types of atoms in aromatic five- and six-membered rings. The rules follow MMFF94
//! (Halgren 1996) as implemented in RDKit (BSD-3, commit 7b7a8a4e): a five-ring atom is typed by
//! the oxygen, sulfur or trivalent nitrogen in its own ring at the alpha (neighbour) and beta
//! (second neighbour) positions.

use super::graph::Graph;

/// The type of an aromatic atom, 0 when the aromatic rules give none and the aliphatic rules
/// have to decide.
pub fn aromatic_type(g: &Graph, i: usize) -> u8 {
    if g.in_arom_ring_size(i, 5) {
        let t = five_ring(g, i);
        if t != 0 {
            return t;
        }
    }
    if g.in_arom_ring_size(i, 6) {
        return match (g.z[i], g.is_n_oxide(i), g.deg(i)) {
            (6, _, _) => 37,
            (7, true, _) => 69,
            (7, false, 3) => 58,
            (7, false, _) => 38,
            _ => 0,
        };
    }
    0
}

/// A ring atom `other` of the same five-ring as `ipso` that is O, S or a trivalent N that is not
/// an N-oxide.
fn is_hetero(g: &Graph, ipso: usize, other: usize) -> bool {
    g.same_ring_size(5, &[ipso, other]) && (matches!(g.z[other], 8 | 16) || (g.z[other] == 7 && g.deg(other) == 3 && !g.is_n_oxide(other)))
}

/// Alpha and beta heteroatoms of a five-ring carbon or nitrogen (duplicates kept, as RDKit does).
fn hetero_positions(g: &Graph, i: usize) -> (Vec<usize>, Vec<usize>) {
    let (mut alpha, mut beta) = (Vec::new(), Vec::new());
    for &(nb, _) in &g.adj[i] {
        if !g.in_arom_ring_size(nb, 5) {
            continue;
        }
        if is_hetero(g, i, nb) {
            alpha.push(nb);
        }
        for &(nb2, _) in &g.adj[nb] {
            if nb2 != i && g.in_arom_ring_size(nb2, 5) && is_hetero(g, i, nb2) {
                beta.push(nb2);
            }
        }
    }
    (alpha, beta)
}

fn five_ring(g: &Graph, i: usize) -> u8 {
    match g.z[i] {
        8 => return 59,
        16 => return 44,
        6 | 7 => {}
        _ => return 0,
    }
    let (alpha, beta) = hetero_positions(g, i);
    let has_os = |v: &[usize]| v.iter().any(|&a| matches!(g.z[a], 8 | 16));
    let (alpha_os, beta_os) = (has_os(&alpha), has_os(&beta));
    let a_or_b_rings = alpha.iter().any(|&a| beta.iter().any(|&b| g.same_ring_size(5, &[a, b])));
    if g.z[i] == 6 {
        carbon(g, i, &alpha, &beta, alpha_os, beta_os, a_or_b_rings)
    } else {
        nitrogen(g, i, &alpha, &beta, alpha_os, beta_os)
    }
}

fn carbon(g: &Graph, i: usize, alpha: &[usize], beta: &[usize], alpha_os: bool, beta_os: bool, a_or_b_rings: bool) -> u8 {
    if beta.is_empty() {
        let (mut n, mut charged, mut in5, mut in6) = (0, 0, 0, 0);
        for &(nb, _) in g.adj[i].iter().filter(|&&(j, _)| g.z[j] == 7 && g.deg(j) == 3) {
            n += 1;
            charged += usize::from(g.chg(nb) > 0 && !g.is_n_oxide(nb));
            in5 += usize::from(g.in_arom_ring_size(nb, 5));
            in6 += usize::from(g.in_arom_ring_size(nb, 6));
        }
        if ((n == 2 && in5 > 0) || (n == 3 && in5 == 2)) && charged > 0 && in6 == 0 {
            return 80;
        }
    }
    if alpha.len() == beta.len() {
        let all_benzene_c = g.adj[i].iter().all(|&(j, _)| g.z[j] == 6 && g.in_ring_size(j, 6));
        let all_arom = g.adj[i].iter().all(|&(j, _)| !g.same_ring_size(5, &[i, j]) || g.atom_arom[j]);
        let general = (alpha.is_empty() && beta.is_empty() && !all_benzene_c && all_arom)
            || (!alpha.is_empty() && !beta.is_empty() && (!a_or_b_rings || (!alpha_os && !beta_os)));
        if general {
            return 78;
        }
    }
    if !alpha.is_empty() && (beta.is_empty() || alpha_os) {
        return 63;
    }
    if !beta.is_empty() && (alpha.is_empty() || beta_os) {
        return 64;
    }
    0
}

fn nitrogen(g: &Graph, i: usize, alpha: &[usize], beta: &[usize], alpha_os: bool, beta_os: bool) -> u8 {
    if g.is_n_oxide(i) {
        return 82;
    }
    if alpha.is_empty() && beta.is_empty() {
        return if g.deg(i) == 3 { 39 } else { 76 };
    }
    if g.deg(i) == 3 && alpha.len() != beta.len() {
        return 81;
    }
    if !alpha.is_empty() && (beta.is_empty() || alpha_os) {
        return 65;
    }
    if !beta.is_empty() && (alpha.is_empty() || beta_os) {
        return 66;
    }
    if !alpha.is_empty() && !beta.is_empty() {
        return 79;
    }
    0
}
