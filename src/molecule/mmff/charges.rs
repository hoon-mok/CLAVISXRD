// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! MMFF94 formal and partial charges. The rules follow MMFF94 (Halgren 1996, part V) as
//! implemented in RDKit (BSD-3, commit 7b7a8a4e): formal charges come from the atom types (shared
//! over carboxylate-like groups and conjugated cations), partial charges from the bond charge
//! increments of MMFFCHG, with the difference of the partial bond charge increments (MMFFPBCI)
//! for a pair of types the table lacks.

use super::graph::Graph;
use super::params::tables;

/// (formal charges, partial charges); `bond_types` is the MMFF bond type of every bond.
pub fn compute(g: &Graph, types: &[u8], bond_types: &[u8]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let n = g.s.len();
    let formal: Vec<f64> = (0..n).map(|i| formal_charge(g, types, i)).collect();
    let t = tables();
    let mut partial = Vec::with_capacity(n);
    for i in 0..n {
        let (Some(prop), Some(me)) = (t.prop.get(&types[i]), t.pbci.get(&types[i])) else {
            return Err(format!("MMFF94 has no charge parameters for type {} of atom {i}", types[i]));
        };
        let mut q0 = formal[i];
        if me.fcadj.abs() < 1e-10 {
            for &(j, _) in &g.adj[i] {
                if formal[j] < 0.0 {
                    q0 += formal[j] / (2.0 * g.deg(j) as f64);
                }
            }
        }
        if types[i] == 62 {
            for &(j, _) in &g.adj[i] {
                if formal[j] > 0.0 {
                    q0 -= formal[j] / 2.0;
                }
            }
        }
        let (mut sum_partial, mut sum_formal) = (0.0, 0.0);
        for &(j, k) in &g.adj[i] {
            let (lo, hi, sign) = if types[i] > types[j] { (types[j], types[i], 1.0) } else { (types[i], types[j], -1.0) };
            sum_partial += match t.chg.get(&(bond_types[k], lo, hi)) {
                Some(bci) => sign * bci,
                None => {
                    let Some(other) = t.pbci.get(&types[j]) else {
                        return Err(format!("MMFF94 has no charge parameters for type {} of atom {j}", types[j]));
                    };
                    me.pbci - other.pbci
                }
            };
            sum_formal += formal[j];
        }
        partial.push((1.0 - f64::from(prop.crd) * me.fcadj) * q0 + me.fcadj * sum_formal + sum_partial);
    }
    Ok((formal, partial))
}

fn formal_charge(g: &Graph, types: &[u8], i: usize) -> f64 {
    match types[i] {
        32 | 72 => shared_anion_charge(g, types, i),
        76 => {
            let in_ring = g.rings.iter().find(|r| r.contains(&i));
            in_ring.map_or(0.0, |r| -1.0 / r.iter().filter(|&&a| types[a] == 76).count() as f64)
        }
        55 | 56 | 81 => conjugated_cation_charge(g, types, i),
        61 => {
            if g.adj[i].iter().any(|&(j, _)| types[j] == 42) {
                1.0
            } else {
                0.0
            }
        }
        34 | 49 | 51 | 54 | 58 | 92 | 93 | 94 | 97 => 1.0,
        87 | 95 | 96 | 98 | 99 => 2.0,
        88 => 3.0,
        35 | 62 | 89..=91 => -1.0,
        _ => 0.0,
    }
}

/// Charge of a terminal oxygen or sulfur shared with the other terminal atoms of its neighbour
/// (carboxylate, nitrate, phosphate, sulfonate, perchlorate).
fn shared_anion_charge(g: &Graph, types: &[u8], i: usize) -> f64 {
    let share = |terminal: i32| if terminal == 1 { 0.0 } else { -f64::from(terminal - 1) / f64::from(terminal) };
    for &(nb, _) in &g.adj[i] {
        let terminal = (g.count_nbrs(nb, 8, 1) + g.count_nbrs(nb, 16, 1)) as i32;
        let mut secondary = g.adj[nb].iter().filter(|&&(x, _)| g.z[x] == 7 && g.deg(x) == 2 && !g.atom_arom[x]).count() as i32;
        if g.z[nb] == 16 && terminal == 2 && secondary == 1 {
            secondary = 0;
        }
        if g.z[nb] == 6 && terminal > 0 {
            return if terminal == 1 { -1.0 } else { share(terminal) };
        }
        if types[nb] == 45 && terminal == 3 {
            return -1.0 / 3.0;
        }
        if matches!(types[nb], 25 | 73) && terminal > 0 {
            return share(terminal);
        }
        if types[nb] == 18 && terminal > 0 {
            let all = secondary + terminal;
            return if all == 2 { 0.0 } else { -f64::from(all - 2) / f64::from(terminal) };
        }
        if types[nb] == 77 && terminal > 0 {
            return -1.0 / f64::from(terminal);
        }
    }
    0.0
}

/// Formal charge of a cationic nitrogen of type 55, 56 or 81, averaged over the nitrogens of
/// those types joined to it through carbons of type 57 or 80.
fn conjugated_cation_charge(g: &Graph, types: &[u8], start: usize) -> f64 {
    let mut members = vec![start];
    let mut total = f64::from(g.chg(start));
    let mut at = 0;
    while at < members.len() {
        let a = members[at];
        at += 1;
        for &(c, _) in g.adj[a].iter().filter(|&&(c, _)| matches!(types[c], 57 | 80)) {
            for &(x, _) in g.adj[c].iter().filter(|&&(x, _)| matches!(types[x], 55 | 56 | 81)) {
                if !members.contains(&x) {
                    members.push(x);
                    total += f64::from(g.chg(x));
                }
            }
        }
    }
    total / members.len() as f64
}
