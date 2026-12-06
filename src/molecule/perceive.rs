// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Bonds from coordinates alone (an XYZ file, a PDB without CONECT, a built-in guest), then bond
//! orders that give every atom one of its valences.

use super::elements::{element, is_metal, is_noble, valences};
use super::{Bond, Structure};

/// Two atoms are bonded when they are closer than this factor times the sum of their covalent
/// radii, the factor RDKit's `DetermineConnectivity` uses.
const COVALENT_FACTOR: f64 = 1.3;
/// Search budget of the bond-order assignment.
const MAX_STEPS: usize = 2_000_000;

/// Replaces the bonds with single bonds between atoms closer than 1.3 times the sum of their
/// covalent radii. Noble gases and metals (read as ions) get no bond; a hydrogen keeps only its
/// nearest partner.
pub fn connect(s: &mut Structure) {
    let n = s.len();
    let radius: Vec<f64> = s.elements.iter().map(|e| element(e).map_or(0.0, |x| x.radius)).collect();
    let mut bonds = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            if [a, b].iter().any(|&i| is_noble(&s.elements[i]) || is_metal(&s.elements[i])) {
                continue;
            }
            if s.distance(a, b) < COVALENT_FACTOR * (radius[a] + radius[b]) {
                bonds.push(Bond { a, b, order: 1 });
            }
        }
    }
    for h in (0..n).filter(|&i| s.elements[i] == "H") {
        let mut mine: Vec<usize> = (0..bonds.len()).filter(|&k| bonds[k].a == h || bonds[k].b == h).collect();
        if mine.len() > 1 {
            mine.sort_by(|&x, &y| {
                let d = |k: usize| s.distance(bonds[k].a, bonds[k].b);
                d(x).total_cmp(&d(y))
            });
            let drop: Vec<usize> = mine[1..].to_vec();
            bonds = bonds.into_iter().enumerate().filter(|(k, _)| !drop.contains(k)).map(|(_, b)| b).collect();
        }
    }
    s.bonds = bonds;
}

/// Sets the bond orders so that every atom has one of its valences, keeping the bonds. Atoms take
/// their smallest valence first; sulfur and phosphorus may take a larger one when no assignment
/// exists otherwise. Returns false and leaves the orders as they were when there is none (a
/// radical, an unknown charge state).
pub fn assign_orders(s: &mut Structure) -> bool {
    let free = vec![true; s.bonds.len()];
    assign_free_orders(s, &free)
}

/// As `assign_orders`, for the bonds marked `free` only (set to single first); the others keep
/// their order. A MOL file's aromatic bonds are free, its double bonds are not.
pub fn assign_free_orders(s: &mut Structure, free: &[bool]) -> bool {
    let before: Vec<u8> = s.bonds.iter().map(|b| b.order).collect();
    for (b, &f) in s.bonds.iter_mut().zip(free) {
        if f {
            b.order = 1;
        }
    }
    let n = s.len();
    let degree: Vec<u32> = (0..n).map(|i| s.valence(i)).collect();
    let options: Vec<Vec<u32>> = (0..n)
        .map(|i| valences(&s.elements[i], s.charge(i)).into_iter().filter(|&v| v >= degree[i]).map(|v| v - degree[i]).collect())
        .collect();
    for widen in [false, true] {
        let allowed: Vec<Vec<u32>> = options
            .iter()
            .map(|o| match (o.first(), widen) {
                (None, _) => vec![0],
                (Some(&first), false) => vec![first],
                (Some(_), true) => o.clone(),
            })
            .collect();
        if let Some(extra) = search(s, &allowed, free) {
            for (b, e) in s.bonds.iter_mut().zip(extra) {
                b.order += e as u8;
            }
            return true;
        }
    }
    for (b, o) in s.bonds.iter_mut().zip(before) {
        b.order = o;
    }
    false
}

/// Extra order (0, 1 or 2) per free bond such that every atom's extra sum is one of `allowed`.
fn search(s: &Structure, allowed: &[Vec<u32>], free: &[bool]) -> Option<Vec<u32>> {
    let n = s.len();
    let m = s.bonds.len();
    let mut last_bond = vec![None; n];
    for (k, b) in s.bonds.iter().enumerate() {
        last_bond[b.a] = Some(k);
        last_bond[b.b] = Some(k);
    }
    // Atoms without bonds must need nothing.
    if (0..n).any(|i| last_bond[i].is_none() && !allowed[i].contains(&0)) {
        return None;
    }
    let max_need: Vec<u32> = allowed.iter().map(|a| *a.iter().max().unwrap_or(&0)).collect();
    let mut used = vec![0u32; n];
    let mut extra = vec![0u32; m];
    let mut steps = 0usize;

    #[allow(clippy::too_many_arguments)]
    fn go(
        k: usize,
        s: &Structure,
        free: &[bool],
        allowed: &[Vec<u32>],
        max_need: &[u32],
        last_bond: &[Option<usize>],
        used: &mut [u32],
        extra: &mut [u32],
        steps: &mut usize,
    ) -> bool {
        *steps += 1;
        if *steps > MAX_STEPS {
            return false;
        }
        if k == s.bonds.len() {
            return true;
        }
        let Bond { a, b, .. } = s.bonds[k];
        let room = if free[k] { max_need[a].saturating_sub(used[a]).min(max_need[b].saturating_sub(used[b])).min(2) } else { 0 };
        for e in (0..=room).rev() {
            used[a] += e;
            used[b] += e;
            extra[k] = e;
            let closes = |i: usize| last_bond[i] != Some(k) || allowed[i].contains(&used[i]);
            if closes(a) && closes(b) && go(k + 1, s, free, allowed, max_need, last_bond, used, extra, steps) {
                return true;
            }
            used[a] -= e;
            used[b] -= e;
        }
        extra[k] = 0;
        false
    }

    if go(0, s, free, allowed, &max_need, &last_bond, &mut used, &mut extra, &mut steps) {
        Some(extra)
    } else {
        None
    }
}

/// Bonds and orders from coordinates: `connect`, then `assign_orders`.
pub fn perceive(s: &mut Structure) -> bool {
    connect(s);
    assign_orders(s)
}
