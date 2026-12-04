// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Smallest set of smallest rings, as the MMFF rules (MMFF94, Halgren 1996, as implemented in
//! RDKit, BSD-3, commit 7b7a8a4e) count rings. Candidates are the cycles of Horton's construction
//! (a shortest-path tree from each atom closed by one more bond); the shortest ones that are
//! independent over GF(2) form the set. RDKit also adds equal-size rings it calls symmetric;
//! that extension is left out.

use std::collections::HashSet;

use crate::molecule::Structure;

/// Rings as atom lists in ring order, shortest first.
pub fn sssr(s: &Structure) -> Vec<Vec<usize>> {
    let n = s.len();
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (k, b) in s.bonds.iter().enumerate() {
        adj[b.a].push((b.b, k));
        adj[b.b].push((b.a, k));
    }
    let core = two_core(&adj);
    let core_bonds: Vec<usize> = (0..s.bonds.len()).filter(|&k| core[s.bonds[k].a] && core[s.bonds[k].b]).collect();
    let rank = (core_bonds.len() + components(&adj, &core)).saturating_sub(core.iter().filter(|&&c| c).count());
    if rank == 0 {
        return Vec::new();
    }
    let mut candidates: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    for root in (0..n).filter(|&r| core[r]) {
        for (cycle, bonds) in cycles_through(s, &adj, &core, root) {
            let mut key = bonds.clone();
            key.sort_unstable();
            if seen.insert(key) {
                candidates.push((cycle, bonds));
            }
        }
    }
    candidates.sort_by_key(|(c, _)| c.len());
    let words = s.bonds.len().div_ceil(64);
    let mut basis: Vec<(usize, Vec<u64>)> = Vec::new();
    let mut rings = Vec::new();
    for (cycle, bonds) in candidates {
        let mut v = vec![0u64; words];
        for &b in &bonds {
            v[b / 64] |= 1 << (b % 64);
        }
        for (pivot, row) in &basis {
            if v[pivot / 64] >> (pivot % 64) & 1 == 1 {
                v.iter_mut().zip(row).for_each(|(x, y)| *x ^= y);
            }
        }
        if let Some(pivot) = (0..s.bonds.len()).find(|&b| v[b / 64] >> (b % 64) & 1 == 1) {
            basis.push((pivot, v));
            rings.push(cycle);
            if rings.len() == rank {
                break;
            }
        }
    }
    rings
}

/// Atoms that survive removing atoms with fewer than two remaining neighbours again and again.
fn two_core(adj: &[Vec<(usize, usize)>]) -> Vec<bool> {
    let mut alive = vec![true; adj.len()];
    loop {
        let mut changed = false;
        for i in 0..adj.len() {
            if alive[i] && adj[i].iter().filter(|&&(j, _)| alive[j]).count() < 2 {
                alive[i] = false;
                changed = true;
            }
        }
        if !changed {
            return alive;
        }
    }
}

fn components(adj: &[Vec<(usize, usize)>], core: &[bool]) -> usize {
    let mut seen = vec![false; adj.len()];
    let mut count = 0;
    for start in (0..adj.len()).filter(|&i| core[i]) {
        if seen[start] {
            continue;
        }
        count += 1;
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            for &(j, _) in &adj[i] {
                if core[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    count
}

/// The Horton cycles of one root: (atoms in ring order, bonds of the cycle).
fn cycles_through(s: &Structure, adj: &[Vec<(usize, usize)>], core: &[bool], root: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
    let n = adj.len();
    let mut parent = vec![(usize::MAX, usize::MAX); n];
    let mut branch = vec![usize::MAX; n];
    let mut reached = vec![false; n];
    reached[root] = true;
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(i) = queue.pop_front() {
        for &(j, k) in &adj[i] {
            if core[j] && !reached[j] {
                reached[j] = true;
                parent[j] = (i, k);
                branch[j] = if i == root { j } else { branch[i] };
                queue.push_back(j);
            }
        }
    }
    let up = |mut x: usize| {
        let mut atoms = vec![x];
        let mut bonds = Vec::new();
        while x != root {
            let (p, k) = parent[x];
            bonds.push(k);
            atoms.push(p);
            x = p;
        }
        (atoms, bonds)
    };
    let mut out = Vec::new();
    for (k, b) in s.bonds.iter().enumerate() {
        let (x, y) = (b.a, b.b);
        if !(core[x] && core[y] && reached[x] && reached[y] && x != root && y != root) {
            continue;
        }
        if parent[x].1 == k || parent[y].1 == k || branch[x] == branch[y] {
            continue;
        }
        let (mut ax, mut bx) = up(x);
        let (ay, by) = up(y);
        ax.reverse();
        ax.extend(ay.iter().take(ay.len() - 1));
        bx.extend(by);
        bx.push(k);
        out.push((ax, bx));
    }
    out
}
