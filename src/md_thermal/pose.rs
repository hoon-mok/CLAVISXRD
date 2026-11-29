// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The typical pose of a guest in its cage, from a trajectory: every molecule of every frame is
//! brought into the frame of the reference model's cage (as [`super::average_f`] does), and the
//! medoid of those poses by heavy-atom distance is the start pose for a refinement.

use serde::Serialize;

use super::average_f::{guests_on_models, horn, Matches};
use super::uiso::cartesian_rotation;
use super::{add, mean, mul, norm, rotation, sub, Mat3, Reference, Setup, Vec3};
use crate::refine::guests::Pose;
use crate::refine::model::Project;
use crate::refine::rigid::orient_for;
use crate::traj::Frame;

/// Poses kept per guest for the medoid; beyond it every second one is dropped and the stride
/// doubles, so the sample stays spread over the run and does not depend on anything but the frames.
pub const SAMPLE: usize = 2000;
/// A pose within this heavy-atom rms distance (Å) of the medoid counts as being in it.
pub const NEAR: f64 = 0.5;
/// Below this share of poses near the medoid the guest has no preferred pose.
pub const PREFERRED: f64 = 0.2;

/// The typical pose of one guest in one kind of cage.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MdPose {
    pub guest: String,
    pub cage: String,
    pub pose: Pose,
    /// Median heavy-atom rms distance (Å) of the sampled poses to this one.
    pub spread: f64,
    /// Share of the sampled poses within [`NEAR`] of it.
    pub share: f64,
    /// Poses met in the frames.
    pub n: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

struct Kind {
    model: usize,
    guest: String,
    cage: String,
    /// Cartesian rotations of the cage's site: poses that differ by one of them are the same.
    site: Vec<Mat3>,
    /// Body-frame positions of the model's heavy atoms, and the body's symmetry axis.
    body: Option<(Vec<Vec3>, [f64; 3])>,
    elements: Vec<String>,
    samples: Vec<Vec<Vec3>>,
    stride: usize,
    seen: usize,
}

/// Collects the guest poses of a trajectory, frame by frame.
pub struct Poses {
    kinds: Vec<Kind>,
    matched: Matches,
    pub frames: usize,
    pub warnings: Vec<String>,
}

/// Most atom orders tried per pose (7 atoms of one element).
const MAX_ORDERS: f64 = 5040.0;

/// How many orders keep each element in its places: the product of the factorials of the counts.
fn orders_of(elements: &[String]) -> f64 {
    let mut seen: Vec<&String> = Vec::new();
    let mut n = 1.0;
    for e in elements {
        seen.push(e);
        n *= seen.iter().filter(|s| **s == e).count() as f64;
    }
    n
}

fn rms(a: &[Vec3], b: &[Vec3], turn: &Mat3) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(x, y)| norm(sub(*x, mul(turn, *y))).powi(2)).sum();
    (sum / a.len() as f64).sqrt()
}

impl Kind {
    /// Heavy-atom rms distance of two poses, the nearer of the site's images taken.
    fn apart(&self, a: &[Vec3], b: &[Vec3]) -> f64 {
        self.site.iter().map(|g| rms(a, b, g)).fold(f64::INFINITY, f64::min)
    }

    /// The body pose that lays the model on `heavy`; atoms of one element may change places when
    /// that fits better (the two F of R22 cannot be told apart from distances alone).
    fn pose(&self, heavy: &[Vec3]) -> Option<Pose> {
        let Some((model, sym_axis)) = &self.body else {
            return (heavy.len() == 1).then(|| Pose { offset: heavy[0], quaternion: [1.0, 0.0, 0.0, 0.0] });
        };
        let mut best: Option<(f64, Pose)> = None;
        // A molecule with many atoms of one element has too many orders to try; it is fitted in
        // the order of the topology.
        let mut order: Vec<usize> = if orders_of(&self.elements) > MAX_ORDERS { (0..self.elements.len()).collect() } else { Vec::new() };
        self.orders(&mut order, &mut |order| {
            let target: Vec<Vec3> = order.iter().map(|&k| heavy[k]).collect();
            let (r, q) = horn(model, &target);
            let (c, t) = (mean(model), mean(&target));
            let offset = sub(t, mul(&r, c));
            let left: f64 = model.iter().zip(&target).map(|(m, y)| norm(sub(add(offset, mul(&r, *m)), *y)).powi(2)).sum();
            if best.as_ref().is_none_or(|b| left < b.0 - 1e-12) {
                best = Some((left, Pose { offset, quaternion: orient_for(q, *sym_axis) }));
            }
        });
        best.map(|b| b.1)
    }

    /// Every order of the atoms that keeps each element in its places.
    fn orders(&self, order: &mut Vec<usize>, visit: &mut dyn FnMut(&[usize])) {
        let n = self.elements.len();
        if order.len() == n {
            return visit(order);
        }
        for k in 0..n {
            if !order.contains(&k) && self.elements[k] == self.elements[order.len()] {
                order.push(k);
                self.orders(order, visit);
                order.pop();
            }
        }
    }
}

impl Poses {
    /// `reference` is made from phase `phase` of `project`; `guests` names the guests to follow, by
    /// the guest of their cage group (all of them when empty).
    pub fn new(project: &Project, phase: usize, reference: &Reference, guests: &[String]) -> Result<Self, String> {
        let ph = project.phases.get(phase).ok_or("no such phase")?;
        let mut kinds = Vec::new();
        for (i, model) in reference.guests.iter().enumerate() {
            let group = project.cages.iter().find(|g| g.phase == ph.name && model.labels.iter().any(|l| g.atoms.contains(l)));
            let guest = group.and_then(|g| g.guest.clone()).unwrap_or_else(|| model.name.clone());
            if !(guests.is_empty() || guests.contains(&guest)) {
                continue;
            }
            let cage = group.map_or_else(|| reference.kinds[model.kind].cage.clone(), |g| g.cage.clone());
            let site = reference
                .ops
                .iter()
                .filter(|op| reference.same_site(op.apply(model.centre), model.centre))
                .map(|op| cartesian_rotation(&rotation(op), &reference.cell))
                .collect();
            let body = ph.bodies.iter().find(|b| model.labels.iter().any(|l| b.atoms.contains(l))).and_then(|b| {
                let xyz = model.labels.iter().map(|l| b.atoms.iter().position(|a| a == l).map(|k| b.xyz[k])).collect::<Option<Vec<Vec3>>>()?;
                Some((xyz, b.sym_axis))
            });
            kinds.push(Kind { model: i, guest, cage, site, body, elements: model.elements.clone(), samples: Vec::new(), stride: 1, seen: 0 });
        }
        if let Some(unknown) = guests.iter().find(|n| kinds.iter().all(|k| k.guest != **n)) {
            return Err(format!("phase {}: no guest {unknown:?}", ph.name));
        }
        if kinds.is_empty() {
            return Err(format!("phase {}: no guest to follow", ph.name));
        }
        Ok(Self { kinds, matched: Matches::new(), frames: 0, warnings: Vec::new() })
    }

    /// Add the guests of a frame.
    pub fn add_frame(&mut self, setup: &Setup, frame: &Frame) -> Result<(), String> {
        for (i, heavy) in guests_on_models(setup, frame, &mut self.matched, &mut self.warnings)? {
            let Some(kind) = self.kinds.iter_mut().find(|k| k.model == i) else { continue };
            if kind.seen % kind.stride == 0 {
                kind.samples.push(heavy);
                if kind.samples.len() > SAMPLE {
                    let mut n = 0;
                    kind.samples.retain(|_| {
                        n += 1;
                        n % 2 == 1
                    });
                    kind.stride *= 2;
                }
            }
            kind.seen += 1;
        }
        self.frames += 1;
        Ok(())
    }

    /// The medoid pose of every followed guest that was met. A guest of several atoms without a
    /// rigid body in the phase has no pose to give: that is an error naming it.
    pub fn finish(&self) -> Result<Vec<MdPose>, String> {
        let mut out = Vec::new();
        for kind in self.kinds.iter().filter(|k| !k.samples.is_empty()) {
            let s = &kind.samples;
            let mut total = vec![0.0; s.len()];
            for i in 0..s.len() {
                for j in 0..i {
                    let d = kind.apart(&s[i], &s[j]);
                    total[i] += d;
                    total[j] += d;
                }
            }
            let medoid = (0..s.len()).min_by(|a, b| total[*a].total_cmp(&total[*b])).expect("a sample");
            let mut d: Vec<f64> = s.iter().map(|x| kind.apart(&s[medoid], x)).collect();
            d.sort_by(f64::total_cmp);
            let share = d.iter().filter(|v| **v <= NEAR).count() as f64 / d.len() as f64;
            let Some(pose) = kind.pose(&s[medoid]) else {
                return Err(format!("guest {} in {} has no rigid body in the phase, so no pose to set", kind.guest, kind.cage));
            };
            out.push(MdPose {
                guest: kind.guest.clone(),
                cage: kind.cage.clone(),
                pose,
                spread: d[d.len() / 2],
                share,
                n: kind.seen,
                warning: (share < PREFERRED).then(|| "rotates freely; the cage centre is as good a start".to_string()),
            });
        }
        if out.is_empty() {
            return Err("no guest pose was met in the frames".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_orders_of_a_molecule_are_counted_and_capped() {
        let of = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(orders_of(&of("C F F Cl")), 2.0);
        assert_eq!(orders_of(&of("C C C C C C")), 720.0);
        assert!(orders_of(&of("C C C C C C C C O")) > MAX_ORDERS);
    }
}
