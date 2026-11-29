// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The method is the one of the authors' EtOH60 study (see README "MD thermal link"); U_ij as in
// Hinuma (2025) and Wych et al. (2019), see NOTICE.

//! Method A: displacement parameters of guest sites from trajectories.
//!
//! Each guest is followed in the frame of its cage. A frame belongs to a group: the cage, the site
//! inside it (a lasting move starts a new one) and the equivalent reference pose nearest to the
//! molecule (for a symmetric linear molecule the nearest axis, either way round). U is the covariance
//! about the mean of the group, averaged over groups, molecules and replicates by frame count.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{add, cartesian, dot, matmul, mean, mul, norm, sub, transpose, GuestModel, Mat3, Setup, Vec3};
use crate::cell::Cell;
use crate::traj::Frame;

/// Largest time series kept for one replicate, bytes.
const MAX_SERIES: usize = 256 << 20;
/// Fewest frames on each side of a site move.
const MIN_SIDE: usize = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// ps
    pub start: f64,
    pub end: f64,
    /// Every how many-th frame.
    pub stride: usize,
    pub remove_drift: bool,
    /// A guest has moved to another site when its mean position on both sides of a time, over the
    /// whole stretch and over the nearest `move_ps`, differs by `move_distance` (Å).
    pub move_ps: f64,
    pub move_distance: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options { start: 0.0, end: f64::INFINITY, stride: 1, remove_drift: true, move_ps: 20.0, move_distance: 0.6 }
    }
}

impl Options {
    /// Whether the next frame, at `time`, is used; `seen` counts those inside the range.
    pub(crate) fn wants(&self, time: f64, seen: &mut usize) -> bool {
        if time < self.start - 1e-6 || time > self.end + 1e-6 {
            return false;
        }
        *seen += 1;
        (*seen - 1).is_multiple_of(self.stride.max(1))
    }
}

/// Positions of every guest over one replicate.
pub struct Collector {
    setup: Setup,
    options: Options,
    seen: usize,
    times: Vec<f64>,
    cell: Mat3,
    /// Per frame and guest: cage.
    cages: Vec<u32>,
    /// Per frame, guest and heavy atom: fractional, in the frame of the standard cage.
    x: Vec<[f32; 3]>,
    /// Per frame and guest: centroid from the tracked centre of the cage.
    centroid: Vec<[f32; 3]>,
    heavy: usize,
}

impl Collector {
    pub fn new(setup: &Setup, options: Options) -> Self {
        let heavy = setup.guests.iter().map(|g| g.atoms.len()).sum();
        Self { setup: setup.clone(), options, seen: 0, times: Vec::new(), cell: [[0.0; 3]; 3], cages: Vec::new(), x: Vec::new(), centroid: Vec::new(), heavy }
    }

    pub fn push(&mut self, frame: &Frame) -> Result<(), String> {
        if !self.options.wants(frame.time, &mut self.seen) {
            return Ok(());
        }
        if self.times.last().is_some_and(|t| frame.time <= *t) {
            return Err(format!("frame times do not ascend ({} ps after {})", frame.time, self.times[self.times.len() - 1]));
        }
        let bytes = (self.times.len() + 1) * (self.heavy * 12 + self.setup.guests.len() * 16);
        if bytes > MAX_SERIES {
            return Err(format!("{} frames of {} guest atoms are too many; use a longer stride", self.times.len() + 1, self.heavy));
        }
        let p = self.setup.place(frame, self.options.remove_drift)?;
        for g in &p.guests {
            let c = mean(g);
            let (cage, from_centre) = self.setup.cage_of(c);
            let r = &self.setup.cages[cage].to_standard;
            for a in g {
                self.x.push(mul(r, add(sub(*a, c), from_centre)).map(|v| v as f32));
            }
            let moved = sub(from_centre, self.setup.cage_offset(cage, &p.water));
            self.centroid.push(mul(r, moved).map(|v| v as f32));
            self.cages.push(cage as u32);
        }
        for (s, v) in self.cell.iter_mut().flatten().zip(p.cell.iter().flatten()) {
            *s += v;
        }
        self.times.push(frame.time);
        Ok(())
    }

    /// Covariances of this replicate.
    pub fn finish(self) -> Result<Replicate, String> {
        let (frames, guests) = (self.times.len(), self.setup.guests.len());
        if frames < 2 {
            return Err(format!("{frames} frames in the chosen range; at least 2 are needed"));
        }
        let cell = self.cell.map(|r| r.map(|v| v / frames as f64));
        let side = move_frames(&self.times, self.options.move_ps);
        let mut out = Replicate {
            cell,
            frames,
            first: self.times[0],
            last: self.times[frames - 1],
            sites: BTreeMap::new(),
            site_moves: 0,
            cage_changes: 0,
            warnings: Vec::new(),
        };
        if side < MIN_SIDE {
            out.warnings.push(format!(
                "frames {:.3} ps apart are too far for the {} ps site-move test; one site per guest and cage is assumed",
                (out.last - out.first) / (frames - 1) as f64,
                self.options.move_ps
            ));
        }
        let mut atom0 = 0;
        for (g, guest) in self.setup.guests.iter().enumerate() {
            let n = guest.atoms.len();
            let series: Vec<Vec<Vec3>> = (0..frames)
                .map(|f| {
                    let at = f * self.heavy + atom0;
                    self.x[at..at + n].iter().map(|v| cartesian(&cell, v.map(f64::from))).collect()
                })
                .collect();
            atom0 += n;
            let cages: Vec<u32> = (0..frames).map(|f| self.cages[f * guests + g]).collect();
            out.cage_changes += cages.windows(2).filter(|w| w[0] != w[1]).count();
            let mut segment = vec![0; frames];
            if side >= MIN_SIDE {
                let path: Vec<Vec3> = (0..frames).map(|f| cartesian(&cell, self.centroid[f * guests + g].map(f64::from))).collect();
                segment = segments(&path, side, self.options.move_distance);
                out.site_moves += segment[frames - 1];
            }
            let mut kinds: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for (f, c) in cages.iter().enumerate() {
                kinds.entry(self.setup.cages[*c as usize].kind).or_default().push(f);
            }
            for (kind, members) in kinds {
                let shape = out.shape(&self.setup, g, kind, &series[members[0]]);
                shape.add(&series, &members, &cages, &segment, g);
            }
        }
        Ok(out)
    }
}

/// Frames in `ps`, from the mean spacing.
fn move_frames(times: &[f64], ps: f64) -> usize {
    let dt = (times[times.len() - 1] - times[0]) / (times.len() - 1) as f64;
    (ps / dt + 1e-6) as usize
}

/// Site number of every frame: the path is cut, again and again, where the mean positions of both
/// parts and of the `w` frames on both sides differ by `distance` at least, the widest first.
pub(crate) fn segments(path: &[Vec3], w: usize, distance: f64) -> Vec<usize> {
    let mut sums = vec![[0.0; 3]];
    for p in path {
        sums.push(add(sums[sums.len() - 1], *p));
    }
    let between = |a: usize, b: usize| sub(sums[b], sums[a]).map(|v| v / (b - a) as f64);
    let mut cuts = Vec::new();
    let mut todo = vec![(0, path.len())];
    while let Some((a, b)) = todo.pop() {
        if b - a < 2 * w {
            continue;
        }
        let mut best: Option<(f64, usize)> = None;
        for t in a + w..=b - w {
            let whole = norm(sub(between(a, t), between(t, b)));
            let near = norm(sub(between(t - w, t), between(t, t + w)));
            if whole >= distance && near >= distance && best.is_none_or(|x| near > x.0) {
                best = Some((near, t));
            }
        }
        if let Some((_, t)) = best {
            cuts.push(t);
            todo.extend([(a, t), (t, b)]);
        }
    }
    let mut out = vec![0; path.len()];
    for c in cuts {
        out[c..].iter_mut().for_each(|s| *s += 1);
    }
    out
}

/// Covariance sums of the atoms of one kind of guest in one kind of cage.
#[derive(Debug, Clone)]
struct SiteSum {
    labels: Vec<String>,
    elements: Vec<String>,
    /// Σ over frames of (x − mean)(x − mean)ᵀ, Å², in the frame of the reference molecule.
    cov: Vec<Mat3>,
    samples: usize,
    molecules: Vec<usize>,
    /// Reference order of the atoms.
    order: Vec<usize>,
    rule: Rule,
    /// False when the reference has no such guest.
    mapped: bool,
}

/// How a frame is given to a pose.
#[derive(Debug, Clone)]
enum Rule {
    /// No reference: one pose.
    Single,
    /// Nearest equivalent pose, with the Cartesian rotations that make it from the reference.
    Pose(Vec<(Vec<Vec3>, Vec<Mat3>)>),
    /// Nearest equivalent axis of a linear molecule, ends swapped to point along it; `ends` are the
    /// outer atoms in reference order and `reverse` the order of the atoms turned round.
    Axis { axes: Vec<(Vec3, Vec<Mat3>)>, ends: (usize, usize), reverse: Vec<usize> },
}

impl SiteSum {
    fn add(&mut self, series: &[Vec<Vec3>], members: &[usize], cages: &[u32], segment: &[usize], guest: usize) {
        let n = self.order.len();
        let mut groups: BTreeMap<(u32, usize, usize), Vec<Vec<Vec3>>> = BTreeMap::new();
        for &f in members {
            let x: Vec<Vec3> = self.order.iter().map(|&i| series[f][i]).collect();
            let (pose, x) = match &self.rule {
                Rule::Single => (0, x),
                Rule::Pose(poses) => (nearest_pose(poses, &x), x),
                Rule::Axis { axes, ends, reverse } => {
                    let u = sub(x[ends.1], x[ends.0]);
                    let (k, d) = axes.iter().map(|a| dot(a.0, u)).enumerate().fold((0, 0.0f64), |b, (k, d)| if d.abs() > b.1.abs() { (k, d) } else { b });
                    (k, if d < 0.0 { reverse.iter().map(|&i| x[i]).collect() } else { x })
                }
            };
            groups.entry((cages[f], segment[f], pose)).or_default().push(x);
        }
        for ((_, _, pose), rows) in groups {
            let turns: Vec<Mat3> = match &self.rule {
                Rule::Single => Vec::new(),
                Rule::Pose(p) => p[pose].1.clone(),
                Rule::Axis { axes, .. } => axes[pose].1.clone(),
            };
            for a in 0..n {
                let m = mean(&rows.iter().map(|r| r[a]).collect::<Vec<_>>());
                let mut c = [[0.0; 3]; 3];
                for r in &rows {
                    let d = sub(r[a], m);
                    for i in 0..3 {
                        for j in 0..3 {
                            c[i][j] += d[i] * d[j];
                        }
                    }
                }
                // Back to the reference molecule: Rᵀ C R, averaged over the operators of the pose.
                let mut back = [[0.0; 3]; 3];
                for t in &turns {
                    let r = matmul(&matmul(&transpose(t), &c), t);
                    back.iter_mut().flatten().zip(r.iter().flatten()).for_each(|(s, v)| *s += v / turns.len() as f64);
                }
                let c = if turns.is_empty() { c } else { back };
                self.cov[a].iter_mut().flatten().zip(c.iter().flatten()).for_each(|(s, v)| *s += v);
            }
            self.samples += rows.len();
        }
        if !self.molecules.contains(&guest) {
            self.molecules.push(guest);
        }
    }
}

fn nearest_pose(poses: &[(Vec<Vec3>, Vec<Mat3>)], x: &[Vec3]) -> usize {
    let mut best = (0, f64::INFINITY);
    for (k, (p, _)) in poses.iter().enumerate() {
        let d: f64 = p.iter().zip(x).map(|(a, b)| dot(sub(*a, *b), sub(*a, *b))).sum();
        if d < best.1 {
            best = (k, d);
        }
    }
    best.0
}

/// Cartesian form of a fractional rotation.
pub(crate) fn cartesian_rotation(r: &Mat3, cell: &Cell) -> Mat3 {
    // x_cart = Aᵀ f with the cell vectors as rows of A; f = B x with the reciprocal rows B.
    matmul(&transpose(&cell.vectors()), &matmul(r, &cell.reciprocal()))
}

fn rule(model: &GuestModel, cell: &Cell) -> Rule {
    let m = cell.vectors();
    let images: Vec<(Vec<Vec3>, Mat3)> =
        model.onto.iter().map(|r| (model.x.iter().map(|x| cartesian(&m, mul(r, *x))).collect(), cartesian_rotation(r, cell))).collect();
    let x: Vec<Vec3> = model.x.iter().map(|f| cartesian(&m, *f)).collect();
    if let Some((ends, reverse)) = linear(&x, &model.elements) {
        let mut axes: Vec<(Vec3, Vec<Mat3>)> = Vec::new();
        for (p, r) in &images {
            let u = sub(p[ends.1], p[ends.0]);
            let u = u.map(|v| v / norm(u));
            match axes.iter_mut().find(|a| dot(a.0, u).abs() > 1.0 - 1e-6) {
                Some(a) if dot(a.0, u) > 0.0 => a.1.push(*r),
                Some(_) => {}
                None => axes.push((u, vec![*r])),
            }
        }
        return Rule::Axis { axes, ends, reverse };
    }
    let mut poses: Vec<(Vec<Vec3>, Vec<Mat3>)> = Vec::new();
    for (p, r) in images {
        let same = |q: &[Vec3]| q.iter().zip(&p).all(|(a, b)| norm(sub(*a, *b)) < 1e-3);
        match poses.iter_mut().find(|q| same(&q.0)) {
            Some(q) => q.1.push(r),
            None => poses.push((p, vec![r])),
        }
    }
    Rule::Pose(poses)
}

/// Outer atoms and reversed order of a linear molecule that looks the same from both ends.
fn linear(x: &[Vec3], elements: &[String]) -> Option<((usize, usize), Vec<usize>)> {
    let n = x.len();
    if n < 2 {
        return None;
    }
    let mut ends = (0, 1);
    for i in 0..n {
        for j in 0..i {
            if norm(sub(x[i], x[j])) > norm(sub(x[ends.0], x[ends.1])) {
                ends = (j, i);
            }
        }
    }
    let axis = sub(x[ends.1], x[ends.0]);
    let len = norm(axis);
    let along: Vec<f64> = x.iter().map(|p| dot(sub(*p, x[ends.0]), axis) / len).collect();
    let straight = x.iter().zip(&along).all(|(p, t)| norm(sub(sub(*p, x[ends.0]), axis.map(|v| v * t / len))) < 0.1);
    if !straight {
        return None;
    }
    let reverse: Vec<usize> = along
        .iter()
        .enumerate()
        .map(|(i, t)| (0..n).find(|&j| elements[j] == elements[i] && (along[j] - (len - t)).abs() < 0.1))
        .collect::<Option<_>>()?;
    Some((ends, reverse))
}

/// What one trajectory gives; [`table`] joins several.
#[derive(Debug, Clone)]
pub struct Replicate {
    /// Mean reference-cell vectors, Å.
    cell: Mat3,
    pub frames: usize,
    pub first: f64,
    pub last: f64,
    sites: BTreeMap<(usize, String), SiteSum>,
    pub site_moves: usize,
    pub cage_changes: usize,
    warnings: Vec<String>,
}

impl Replicate {
    fn shape(&mut self, setup: &Setup, g: usize, kind: usize, first: &[Vec3]) -> &mut SiteSum {
        let guest = &setup.guests[g];
        let warnings = &mut self.warnings;
        self.sites.entry((kind, guest.residue.clone())).or_insert_with(|| {
            let r = &setup.reference;
            let n = guest.atoms.len();
            let (labels, elements, order, rule, mapped) = match setup.model_of(g, kind, first) {
                Some((i, order)) => {
                    let model = &r.guests[i];
                    (model.labels.clone(), model.elements.clone(), order, rule(model, &r.cell), true)
                }
                None => {
                    warnings.push(format!(
                        "{} in {}: no such guest in the reference; its orientations are not told apart",
                        guest.residue, r.kinds[kind].cage
                    ));
                    (guest.names.clone(), guest.elements.iter().map(|e| e.to_string()).collect(), (0..n).collect(), Rule::Single, false)
                }
            };
            SiteSum { labels, elements, cov: vec![[[0.0; 3]; 3]; n], samples: 0, molecules: Vec::new(), order, rule, mapped }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Reference atom, or the MD atom name when the reference has no such guest.
    pub site: String,
    pub cage: String,
    pub residue: String,
    pub element: String,
    /// Å²
    pub uiso: f64,
    /// U11, U22, U33, U12, U13, U23 (Å²) at the reference atom.
    pub uij: [f64; 6],
    /// 8π² Uiso
    pub biso: f64,
    /// Frames × molecules.
    pub n: usize,
    pub molecules: usize,
    /// Uiso of each replicate; None where the replicate has no such guest.
    pub replicates: Vec<Option<f64>>,
    /// Whether `site` is an atom of the reference.
    pub mapped: bool,
}

/// Displacement parameters of the guest sites of a framework.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub space_group: String,
    /// Reference cell the MD box was placed on.
    pub cell: [f64; 6],
    /// Mean MD cell.
    pub md_cell: [f64; 6],
    pub rows: Vec<Row>,
    pub frames: Vec<usize>,
    pub site_moves: Vec<usize>,
    pub cage_changes: Vec<usize>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
}

const QUANTUM_NOTE: &str = "Classical MD: zero-point motion is not included. For a harmonic mode of frequency ω the quantum value is \
U = ħ/(2mω)·coth(ħω/2kT) against the classical kT/(mω²); no correction is applied.";

pub fn table(setup: &Setup, replicates: &[Replicate]) -> Result<Table, String> {
    if replicates.is_empty() {
        return Err("no trajectory was read".into());
    }
    let total: usize = replicates.iter().map(|r| r.frames).sum();
    let mut cell = [[0.0; 3]; 3];
    for r in replicates {
        cell.iter_mut().flatten().zip(r.cell.iter().flatten()).for_each(|(s, v)| *s += v * r.frames as f64 / total as f64);
    }
    let cell = Cell::from_vectors(cell)?;
    let rec = cell.reciprocal();
    let mut keys: Vec<&(usize, String)> = replicates.iter().flat_map(|r| r.sites.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut rows = Vec::new();
    let mut warnings: Vec<String> = setup.warnings.clone();
    for r in replicates {
        warnings.extend(r.warnings.iter().filter(|w| !warnings.contains(w)).cloned().collect::<Vec<_>>());
    }
    for key in keys {
        let parts: Vec<Option<&SiteSum>> = replicates.iter().map(|r| r.sites.get(key)).collect();
        let first = parts.iter().flatten().next().expect("a key of some replicate");
        let samples: usize = parts.iter().flatten().map(|p| p.samples).sum();
        for a in 0..first.labels.len() {
            let mut c = [[0.0; 3]; 3];
            for p in parts.iter().flatten() {
                c.iter_mut().flatten().zip(p.cov[a].iter().flatten()).for_each(|(s, v)| *s += v / samples as f64);
            }
            let u = |i: usize, j: usize| dot(rec[i], mul(&c, rec[j])) / (norm(rec[i]) * norm(rec[j]));
            let trace = |m: &Mat3| (m[0][0] + m[1][1] + m[2][2]) / 3.0;
            let uiso = trace(&c);
            rows.push(Row {
                site: first.labels[a].clone(),
                cage: setup.reference.kinds[key.0].cage.clone(),
                residue: key.1.clone(),
                element: first.elements[a].clone(),
                uiso,
                uij: [u(0, 0), u(1, 1), u(2, 2), u(0, 1), u(0, 2), u(1, 2)],
                biso: 8.0 * std::f64::consts::PI.powi(2) * uiso,
                n: samples,
                molecules: parts.iter().flatten().map(|p| p.molecules.len()).max().unwrap_or(0),
                replicates: parts.iter().map(|p| p.map(|p| trace(&p.cov[a]) / p.samples as f64)).collect(),
                mapped: first.mapped,
            });
        }
    }
    let changes: usize = replicates.iter().map(|r| r.cage_changes).sum();
    if changes > 0 {
        warnings.push(format!("guests changed cage {changes} times; each cage counts on its own"));
    }
    Ok(Table {
        space_group: setup.reference.space_group.clone(),
        cell: setup.reference.cell.parameters(),
        md_cell: cell.parameters(),
        rows,
        frames: replicates.iter().map(|r| r.frames).collect(),
        site_moves: replicates.iter().map(|r| r.site_moves).collect(),
        cage_changes: replicates.iter().map(|r| r.cage_changes).collect(),
        warnings,
        notes: vec![QUANTUM_NOTE.into()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_cut_lasting_moves_only() {
        let noise = |i: usize| ((i * 7919) % 101) as f64 / 101.0 * 0.2 - 0.1;
        let step: Vec<Vec3> = (0..300).map(|i| [noise(i) + if i >= 130 { 1.0 } else { 0.0 }, noise(i + 3), 0.0]).collect();
        let s = segments(&step, 20, 0.6);
        assert_eq!((s[0], s[299]), (0, 1));
        assert_eq!(s.iter().position(|v| *v == 1), Some(130));
        let blip: Vec<Vec3> = (0..300).map(|i| [noise(i) + if (130..140).contains(&i) { 1.0 } else { 0.0 }, 0.0, 0.0]).collect();
        assert!(segments(&blip, 20, 0.6).iter().all(|v| *v == 0));
        let there_and_back: Vec<Vec3> = (0..300).map(|i| [noise(i) + if (100..200).contains(&i) { 1.0 } else { 0.0 }, 0.0, 0.0]).collect();
        assert_eq!(segments(&there_and_back, 20, 0.6)[299], 0, "the whole-stretch means differ by less than 0.6 Å");
    }

    #[test]
    fn linear_molecules_are_recognised() {
        let el = |s: &[&str]| s.iter().map(|e| e.to_string()).collect::<Vec<_>>();
        let co2 = [[0.0, 0.0, 0.0], [1.15, 0.0, 0.0], [-1.15, 0.01, 0.0]];
        assert_eq!(linear(&co2, &el(&["C", "O", "O"])).unwrap().1, [0, 2, 1]);
        assert!(linear(&co2, &el(&["C", "O", "N"])).is_none());
        assert!(linear(&[[0.0; 3], [1.5, 0.0, 0.0], [2.0, 1.3, 0.0]], &el(&["C", "C", "O"])).is_none());
        assert!(linear(&[[0.0; 3]], &el(&["C"])).is_none());
        assert_eq!(linear(&[[0.0; 3], [1.1, 0.0, 0.0]], &el(&["N", "N"])).unwrap().1, [1, 0]);
    }
}
