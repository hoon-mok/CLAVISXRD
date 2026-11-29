// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Water hydrogens that follow their oxygen.
//!
//! When a host oxygen moves in a refinement, its hydrogens are moved by the same shift, so that
//! each water keeps its shape. The lab script rebuilds the hydrogen positions from the oxygen network
//! with its GSAS-II plugin; this simpler rule is a difference of method and is named in the result.

use crate::cell::Cell;
use crate::refine::cages::host;
use crate::refine::model::Project;
use crate::refine::params::site_basis;
use crate::symmetry::space_group;

/// Longest O–H distance of a pair, Å.
pub const PAIR_MAX: f64 = 1.3;

/// One host hydrogen and the oxygen it rides on: the oxygen's image under operator `op` is the one
/// nearest to the hydrogen.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    pub h: usize,
    pub o: usize,
    pub op: usize,
}

/// The pairing of a project and the oxygen positions at the last update.
#[derive(Debug, Clone, Default)]
pub struct Riding {
    /// Per phase.
    pub pairs: Vec<Vec<Pair>>,
    last: Vec<Vec<[f64; 3]>>,
    /// Host hydrogens with no oxygen within 1.3 Å: they stay where they are.
    pub unpaired: Vec<String>,
}

fn wrapped(d: [f64; 3]) -> [f64; 3] {
    d.map(|v| v - v.round())
}

impl Riding {
    /// Pair every host hydrogen with its nearest host oxygen (any symmetry image, minimum image).
    pub fn of(project: &Project) -> Result<Self, String> {
        let mut out = Riding::default();
        for (p, ph) in project.phases.iter().enumerate() {
            let (os, hs) = host(project, p)?;
            let sg = space_group(&ph.space_group).ok_or_else(|| format!("phase {}: unknown space group", ph.name))?;
            let ops = sg.full_ops();
            let cell = Cell::from_parameters(ph.cell[0], ph.cell[1], ph.cell[2], ph.cell[3], ph.cell[4], ph.cell[5])?;
            let v = cell.vectors();
            let length = |d: [f64; 3]| (0..3).map(|k| d[0] * v[0][k] + d[1] * v[1][k] + d[2] * v[2][k]).map(|c| c * c).sum::<f64>().sqrt();
            let mut pairs = Vec::new();
            for &h in &hs {
                let at = ph.atoms[h].xyz;
                let mut best: Option<(f64, usize, usize)> = None;
                for &o in &os {
                    for (k, op) in ops.iter().enumerate() {
                        let image = op.apply(ph.atoms[o].xyz);
                        let d = length(wrapped([at[0] - image[0], at[1] - image[1], at[2] - image[2]]));
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, o, k));
                        }
                    }
                }
                match best.filter(|b| b.0 <= PAIR_MAX) {
                    Some((_, o, op)) => pairs.push(Pair { h, o, op }),
                    None => out.unpaired.push(format!("{}/{}", ph.name, ph.atoms[h].label)),
                }
            }
            out.pairs.push(pairs);
            out.last.push(ph.atoms.iter().map(|a| a.xyz).collect());
        }
        Ok(out)
    }

    /// Move every paired hydrogen by the shift of its oxygen since the last update, as far as the
    /// hydrogen's own site allows. Returns the largest hydrogen shift in fractional units.
    pub fn follow(&mut self, project: &mut Project) -> Result<f64, String> {
        let mut largest = 0.0_f64;
        for (p, ph) in project.phases.iter_mut().enumerate() {
            let sg = space_group(&ph.space_group).ok_or_else(|| format!("phase {}: unknown space group", ph.name))?;
            let ops = sg.full_ops();
            for pair in &self.pairs[p] {
                let (now, before) = (ph.atoms[pair.o].xyz, self.last[p][pair.o]);
                let d = [now[0] - before[0], now[1] - before[1], now[2] - before[2]];
                let rot = ops[pair.op].rot;
                let shift = [0, 1, 2].map(|i| (0..3).map(|k| rot[i][k] as f64 * d[k]).sum::<f64>());
                let at = &mut ph.atoms[pair.h];
                // Only the directions the hydrogen's site leaves free: it stays on its site.
                let mut moved = at.xyz;
                for (free, dir) in site_basis(&ops, at.xyz) {
                    for k in 0..3 {
                        moved[k] += shift[free] * dir[k];
                    }
                }
                largest = (0..3).map(|k| (moved[k] - at.xyz[k]).abs()).fold(largest, f64::max);
                at.xyz = moved;
            }
            self.last[p] = ph.atoms.iter().map(|a| a.xyz).collect();
        }
        Ok(largest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symmetry::expand_site;
    use std::path::PathBuf;

    fn start() -> Project {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine/syn_two_phase/start.json");
        Project::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn riding_hydrogens_follow_their_oxygen_and_stay_on_their_sites() {
        let mut p = start();
        let mut r = Riding::of(&p).unwrap();
        let (os, hs) = host(&p, 0).unwrap();
        println!("sI: {} O, {} H, {} pairs, unpaired {:?}", os.len(), hs.len(), r.pairs[0].len(), r.unpaired);
        assert_eq!(r.pairs[0].len(), hs.len());
        assert!(r.unpaired.is_empty());
        assert!(r.follow(&mut p).unwrap() == 0.0, "nothing moved yet");

        let ops = space_group(&p.phases[0].space_group).unwrap().full_ops();
        let mult = |q: &Project, i: usize| expand_site(&ops, q.phases[0].atoms[i].xyz, 1e-4).len();
        let before = p.clone();
        // Move every host O along the first direction its site leaves free.
        for &o in &os {
            if let Some((_, dir)) = site_basis(&ops, p.phases[0].atoms[o].xyz).first().copied() {
                (0..3).for_each(|k| p.phases[0].atoms[o].xyz[k] += 0.004 * dir[k]);
            }
        }
        let largest = r.follow(&mut p).unwrap();
        println!("largest H shift {largest:.5}");
        assert!(largest > 0.003 && largest < 0.02);
        for &h in &hs {
            assert_eq!(mult(&p, h), mult(&before, h), "{} kept its site", p.phases[0].atoms[h].label);
        }
        // A general-position hydrogen moved by exactly its oxygen's image shift: the O–H vector is kept.
        let cell = Cell::from_parameters(11.88, 11.88, 11.88, 90.0, 90.0, 90.0).unwrap();
        let v = cell.vectors();
        let dist = |q: &Project, pair: &Pair| {
            let image = ops[pair.op].apply(q.phases[0].atoms[pair.o].xyz);
            let d = wrapped([0, 1, 2].map(|k| q.phases[0].atoms[pair.h].xyz[k] - image[k]));
            (0..3).map(|k| d[0] * v[0][k] + d[1] * v[1][k] + d[2] * v[2][k]).map(|c| c * c).sum::<f64>().sqrt()
        };
        let general = r.pairs[0].iter().find(|pair| site_basis(&ops, before.phases[0].atoms[pair.h].xyz).len() == 3).unwrap();
        assert!((dist(&p, general) - dist(&before, general)).abs() < 1e-9);
        // A second call without a new oxygen shift moves nothing.
        assert!(r.follow(&mut p).unwrap() == 0.0);
    }
}
