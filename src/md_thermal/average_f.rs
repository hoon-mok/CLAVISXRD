// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The guest-on-host average follows the authors' EtOH60 study (see README "MD thermal link").

//! Method B: structure factors averaged over MD frames. Bragg intensity is |⟨F⟩|²; the rest of
//! ⟨|F|²⟩ is diffuse scattering.
//!
//! [`WholeBox`] averages every atom of the box. [`OnHost`] averages the guests only, in the frame of
//! their cages, and adds them to the fixed atoms of a refined model.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use serde::Serialize;

use super::{add, cartesian, dot, drift, mul, norm, sub, wrapped, GuestModel, Reference, Setup, Vec3};
use crate::cell::Cell;
use crate::gro::{MdAtom, MdFrame};
use crate::md::MdModel;
use crate::pattern::{Instrument, Radiation};
use crate::refine::forward::{d_from_a, instrument, Forward};
use crate::refine::lsq::{sym_eigen, Observed};
use crate::refine::model::{cell_to_a, Project};
use crate::refine::session::observed;
use crate::scatter::Species;
use crate::sf::UnitCell;
use crate::symmetry::{expand_site, SITE_TOL};
use crate::traj::topo::{Periodic, Topology};
use crate::traj::Frame;

type Complex = (f64, f64);

/// Scattering factor of each species at `sq` = 1/(2d)².
fn factors(inst: &Instrument, species: &[Species], sq: f64) -> Result<Vec<Complex>, String> {
    species
        .iter()
        .map(|e| match inst.radiation {
            Radiation::XRay => {
                let (fp, fpp) = e.fprime(inst.lam1);
                Ok((e.f0(sq) + fp, fpp))
            }
            Radiation::Neutron => e.b_neutron_complex(),
        })
        .collect()
}

/// ⅓ Σ U_ij a*_i a*_j a_i·a_j
fn equivalent_uiso(u: &[f64; 6], cell: &Cell) -> f64 {
    let (v, r) = (cell.vectors(), cell.reciprocal().map(norm));
    let m = [[u[0], u[3], u[4]], [u[3], u[1], u[5]], [u[4], u[5], u[2]]];
    (0..3).map(|i| (0..3).map(|j| m[i][j] * r[i] * r[j] * dot(v[i], v[j])).sum::<f64>()).sum::<f64>() / 3.0
}

/// Every scattering atom of the box, averaged as one P1 cell after removing the drift of the water
/// oxygens (of all atoms where there is no water).
pub struct WholeBox {
    topology: Topology,
    include_h: bool,
    d_min: f64,
    framework: Vec<usize>,
    start: Vec<Vec3>,
    model: Option<MdModel>,
    pub frames: usize,
}

impl WholeBox {
    pub fn new(topology: &Topology, include_h: bool, d_min: f64) -> Self {
        let mut framework = topology.water_oxygen();
        if framework.is_empty() {
            framework = (0..topology.atoms.len()).filter(|&i| topology.atoms[i].element.is_some()).collect();
        }
        Self { topology: topology.clone(), include_h, d_min, framework, start: Vec::new(), model: None, frames: 0 }
    }

    pub fn d_min(&self) -> f64 {
        self.d_min
    }

    pub fn push(&mut self, frame: &Frame) -> Result<(), String> {
        if frame.x.len() != self.topology.atoms.len() {
            return Err(format!("frame at step {} has {} atoms, the topology {}", frame.step, frame.x.len(), self.topology.atoms.len()));
        }
        let p = Periodic::new(frame.cell).map_err(|e| format!("frame at step {}: {e}", frame.step))?;
        let x: Vec<Vec3> = frame.x.iter().map(|x| p.fractional(x.map(f64::from))).collect();
        let now: Vec<Vec3> = self.framework.iter().map(|&i| x[i]).collect();
        if self.frames == 0 {
            self.start = now.clone();
        }
        let shift = drift(&now, &self.start);
        let atoms = self.topology.atoms.iter().zip(&x).filter_map(|(a, f)| a.element.map(|element| MdAtom { element, frac: sub(*f, shift) })).collect();
        let cell = Cell::from_vectors(frame.cell.map(|r| r.map(|v| 10.0 * v)))?;
        let md = MdFrame { atoms, cell, dropped_virtual: 0, names: BTreeMap::new() };
        self.frames += 1;
        match &mut self.model {
            None => self.model = Some(MdModel::new(&md, self.include_h, 0.99 * self.d_min)?),
            Some(m) => m.average(&md, self.include_h, self.frames)?,
        }
        Ok(())
    }

    /// The mean: its `peaks` are |⟨F⟩|² at the mean cell.
    pub fn finish(self) -> Result<MdModel, String> {
        let mut m = self.model.ok_or("no frame in the chosen range")?;
        m.settle();
        Ok(m)
    }
}

/// Atoms of one guest whose poses are averaged.
struct Body {
    name: String,
    centre: Vec3,
    /// Heavy atoms first, Cartesian (Å) around the cage centre.
    heavy: Vec<Vec3>,
    all: Vec<Vec3>,
    /// Per reflection and atom: f·T·weight.
    factors: Vec<Complex>,
    mean: Vec<Complex>,
    mean_square: Vec<f64>,
    poses: usize,
}

/// Averaged guests on the fixed atoms of a refined phase.
pub struct OnHost {
    phase: usize,
    reference: Reference,
    cell: Cell,
    hkl: Vec<[i32; 3]>,
    /// Images h R of every reflection with exp(2πi h·t).
    images: Vec<Vec<([i32; 3], Complex)>>,
    limit: [i32; 3],
    fixed: Vec<Complex>,
    bodies: Vec<Body>,
    matched: Matches,
    pub frames: usize,
    pub warnings: Vec<String>,
}

/// Model and atom order.
type Match = (usize, Vec<usize>);

/// Structure factors of the run reflections of the phase.
#[derive(Debug, Clone, Serialize)]
pub struct Factors {
    pub phase: usize,
    pub hkl: Vec<[i32; 3]>,
    pub fixed: Vec<Complex>,
    /// ⟨F⟩ of the averaged guests.
    pub guest: Vec<Complex>,
    /// |F_fixed + ⟨F_guest⟩|²
    pub f2: Vec<f64>,
    /// What ⟨|F|²⟩ has beyond `f2`, each pose on its own: diffuse scattering, not Bragg.
    pub diffuse: Vec<f64>,
    pub frames: usize,
    pub poses: usize,
    pub warnings: Vec<String>,
}

impl OnHost {
    /// `reference` is made from phase `phase` of `project`; `guests` names the guest models to average
    /// (all of them when empty).
    pub fn new(project: &Project, phase: usize, reference: &Reference, guests: &[String]) -> Result<Self, String> {
        let ph = project.phases.get(phase).ok_or("no such phase")?;
        if let Some(unknown) = guests.iter().find(|n| reference.guests.iter().all(|g| g.name != **n)) {
            return Err(format!("phase {}: no guest {unknown:?}", ph.name));
        }
        let chosen: Vec<&GuestModel> = reference.guests.iter().filter(|g| guests.is_empty() || guests.contains(&g.name)).collect();
        if chosen.is_empty() {
            return Err(format!("phase {}: no guest to average", ph.name));
        }
        let inst = instrument(&project.histogram);
        let a = cell_to_a(&ph.cell)?;
        let reflections = crate::refine::forward::run_reflections(project)?.swap_remove(phase);
        let hkl: Vec<[i32; 3]> = reflections.iter().map(|r| r.hkl).collect();
        let sq: Vec<f64> = hkl.iter().map(|h| 1.0 / (2.0 * d_from_a(&a, *h)).powi(2)).collect();

        let mut host = ph.structure()?;
        let of_guest = |label: &str| chosen.iter().any(|g| g.labels.iter().any(|l| l == label) || g.hydrogens.iter().any(|h| h.label == label));
        host.sites.retain(|s| !of_guest(&s.label));
        let unit = UnitCell::from_structure(&host)?;
        let fixed = hkl
            .iter()
            .zip(&sq)
            .map(|(h, sq)| Ok(unit.f_complex(*h, *sq, &factors(&inst, &unit.elements, *sq)?)))
            .collect::<Result<_, String>>()?;

        let nops = reference.ops.len() as f64;
        let mut warnings = Vec::new();
        let mut bodies = Vec::new();
        for g in chosen {
            let mut all = g.x.clone();
            all.extend(g.hydrogens.iter().map(|h| h.x));
            let labels = g.labels.iter().chain(g.hydrogens.iter().map(|h| &h.label));
            let atoms: Vec<_> = labels.map(|l| ph.atoms.iter().find(|a| a.label == *l).expect("an atom of the phase")).collect();
            if atoms.iter().any(|a| a.adp == "A") {
                warnings.push(format!("{}: anisotropic displacement is averaged to Uiso for the moving molecule", g.name));
            }
            let species = atoms.iter().map(|a| Ok(Species::resolve(&a.element)?.0)).collect::<Result<Vec<_>, String>>()?;
            let u: Vec<f64> = atoms
                .iter()
                .map(|a| match (a.adp.as_str(), a.uij) {
                    ("A", Some(u)) => equivalent_uiso(&u, &reference.cell),
                    _ => a.uiso.unwrap_or(0.0),
                })
                .collect();
            let weight: Vec<f64> = atoms.iter().map(|a| a.occ * expand_site(&reference.ops, a.xyz, SITE_TOL).len() as f64 / nops).collect();
            let mut f = Vec::with_capacity(hkl.len() * atoms.len());
            for sq in &sq {
                for (k, (re, im)) in factors(&inst, &species, *sq)?.into_iter().enumerate() {
                    let t = (-8.0 * std::f64::consts::PI.powi(2) * u[k] * sq).min(0.0).exp() * weight[k];
                    f.push((re * t, im * t));
                }
            }
            let m = reference.cell.vectors();
            let place = |v: &[Vec3]| v.iter().map(|x| cartesian(&m, *x)).collect::<Vec<_>>();
            bodies.push(Body {
                name: g.name.clone(),
                centre: g.centre,
                heavy: place(&g.x),
                all: place(&all),
                factors: f,
                mean: vec![(0.0, 0.0); hkl.len()],
                mean_square: vec![0.0; hkl.len()],
                poses: 0,
            });
        }
        let images: Vec<Vec<([i32; 3], Complex)>> = hkl
            .iter()
            .map(|h| {
                reference
                    .ops
                    .iter()
                    .map(|op| {
                        let (s, c) = (TAU * (0..3).map(|k| f64::from(h[k]) * op.trans[k]).sum::<f64>()).sin_cos();
                        (op.apply_hkl(*h), (c, s))
                    })
                    .collect()
            })
            .collect();
        let limit = images.iter().flatten().fold([0; 3], |m, (h, _)| [0, 1, 2].map(|k: usize| i32::max(m[k], h[k].abs())));
        Ok(Self {
            phase,
            reference: reference.clone(),
            cell: reference.cell,
            hkl,
            images,
            limit,
            fixed,
            bodies,
            matched: BTreeMap::new(),
            frames: 0,
            warnings,
        })
    }

    /// Add one pose of guest `name`: its heavy atoms in the order of the model, Cartesian (Å) around
    /// the centre of the model's cage. The model molecule is laid on them as a rigid body.
    pub fn add_pose(&mut self, name: &str, heavy: &[Vec3]) -> Result<(), String> {
        let b = self.bodies.iter().position(|b| b.name == name).ok_or_else(|| format!("guest {name:?} is not averaged"))?;
        let body = &self.bodies[b];
        if heavy.len() != body.heavy.len() {
            return Err(format!("{name}: {} heavy atoms, the model has {}", heavy.len(), body.heavy.len()));
        }
        let x: Vec<Vec3> = lay(&body.heavy, &body.all, heavy).into_iter().map(|c| add(body.centre, self.cell.fractional(c))).collect();
        let f = self.pose_factors(body, &x);
        let body = &mut self.bodies[b];
        body.poses += 1;
        let n = body.poses as f64;
        for (r, v) in f.into_iter().enumerate() {
            let m = &mut body.mean[r];
            m.0 += (v.0 - m.0) / n;
            m.1 += (v.1 - m.1) / n;
            body.mean_square[r] += (v.0 * v.0 + v.1 * v.1 - body.mean_square[r]) / n;
        }
        Ok(())
    }

    /// F of one molecule and all its symmetry images.
    fn pose_factors(&self, body: &Body, x: &[Vec3]) -> Vec<Complex> {
        let n = x.len();
        let mut out = vec![(0.0, 0.0); self.hkl.len()];
        let mut tables: [Vec<Complex>; 3] = self.limit.map(|l| vec![(0.0, 0.0); 2 * l as usize + 1]);
        for (k, x) in x.iter().enumerate() {
            for (axis, table) in tables.iter_mut().enumerate() {
                let l = self.limit[axis];
                for (m, slot) in (-l..=l).zip(table.iter_mut()) {
                    let (s, c) = (TAU * f64::from(m) * x[axis]).sin_cos();
                    *slot = (c, s);
                }
            }
            for (r, images) in self.images.iter().enumerate() {
                let mut sum = (0.0, 0.0);
                for (h, t) in images {
                    let [a, b, c] = [0, 1, 2].map(|i: usize| tables[i][(h[i] + self.limit[i]) as usize]);
                    let ab = (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
                    let e = (ab.0 * c.0 - ab.1 * c.1, ab.0 * c.1 + ab.1 * c.0);
                    sum.0 += e.0 * t.0 - e.1 * t.1;
                    sum.1 += e.0 * t.1 + e.1 * t.0;
                }
                let f = body.factors[r * n + k];
                out[r].0 += f.0 * sum.0 - f.1 * sum.1;
                out[r].1 += f.0 * sum.1 + f.1 * sum.0;
            }
        }
        out
    }

    /// Add the guests of a frame, each around the tracked centre of its cage.
    pub fn add_frame(&mut self, setup: &Setup, frame: &Frame) -> Result<(), String> {
        for (i, heavy) in guests_on_models(setup, frame, &mut self.matched, &mut self.warnings)? {
            let name = self.reference.guests[i].name.clone();
            if self.bodies.iter().any(|b| b.name == name) {
                self.add_pose(&name, &heavy)?;
            }
        }
        self.frames += 1;
        Ok(())
    }

    pub fn finish(&self) -> Result<Factors, String> {
        let mut warnings = self.warnings.clone();
        if self.bodies.iter().all(|b| b.poses == 0) {
            return Err("no guest pose was averaged".into());
        }
        let empty: Vec<&str> = self.bodies.iter().filter(|b| b.poses == 0).map(|b| b.name.as_str()).collect();
        if !empty.is_empty() {
            warnings.push(format!("{}: not in the trajectory, so it is missing from the pattern", empty.join(", ")));
        }
        let n = self.hkl.len();
        let guest: Vec<Complex> = (0..n).map(|r| self.bodies.iter().fold((0.0, 0.0), |s, b| (s.0 + b.mean[r].0, s.1 + b.mean[r].1))).collect();
        let f2 = guest.iter().zip(&self.fixed).map(|(g, f)| (g.0 + f.0).powi(2) + (g.1 + f.1).powi(2)).collect();
        let diffuse = (0..n)
            .map(|r| self.bodies.iter().map(|b| b.mean_square[r] - b.mean[r].0.powi(2) - b.mean[r].1.powi(2)).sum())
            .collect();
        Ok(Factors {
            phase: self.phase,
            hkl: self.hkl.clone(),
            fixed: self.fixed.clone(),
            guest,
            f2,
            diffuse,
            frames: self.frames,
            poses: self.bodies.iter().map(|b| b.poses).sum(),
            warnings,
        })
    }
}

/// What each (guest residue, cage kind) met so far is matched to.
pub(crate) type Matches = BTreeMap<(String, usize), Option<Match>>;

/// The guest molecules of a frame that have a model in the reference: the model's index and the
/// molecule's heavy atoms in the model's order, Cartesian (Å) around the centre of the model's
/// cage, each taken around the tracked centre of its own cage.
pub(crate) fn guests_on_models(setup: &Setup, frame: &Frame, matched: &mut Matches, warnings: &mut Vec<String>) -> Result<Vec<(usize, Vec<Vec3>)>, String> {
    let p = setup.place(frame, true)?;
    let mut out = Vec::new();
    for (g, x) in p.guests.iter().enumerate() {
        let (cage, _) = setup.cage_of(super::mean(x));
        let c = &setup.cages[cage];
        let offset = add(c.centre, setup.cage_offset(cage, &p.water));
        let first = wrapped(sub(x[0], offset), setup.repeat);
        let local: Vec<Vec3> = x.iter().map(|v| mul(&c.to_standard, add(first, sub(*v, x[0])))).collect();
        let key = (setup.guests[g].residue.clone(), c.kind);
        if !matched.contains_key(&key) {
            let at: Vec<Vec3> = local.iter().map(|f| cartesian(&p.cell, *f)).collect();
            let found = setup.model_of(g, c.kind, &at);
            let kind = &setup.reference.kinds[c.kind].cage;
            if found.is_none() {
                warnings.push(format!("{} in {kind}: no such guest in the reference; left out", key.0));
            }
            matched.insert(key.clone(), found);
        }
        let Some((i, order)) = matched[&key].clone() else { continue };
        let back = setup.reference.guests[i].back;
        out.push((i, order.iter().map(|&k| cartesian(&p.cell, mul(&back, local[k]))).collect()));
    }
    Ok(out)
}

/// The rotation (as a matrix and as the unit quaternion r, i, j, k) that lays `model` on `target`
/// about their centroids, by least squares after Horn (1987).
pub(crate) fn horn(model: &[Vec3], target: &[Vec3]) -> (super::Mat3, [f64; 4]) {
    let (c, t) = (super::mean(model), super::mean(target));
    let mut s = [[0.0; 3]; 3];
    for (m, y) in model.iter().zip(target) {
        let (m, y) = (sub(*m, c), sub(*y, t));
        for a in 0..3 {
            for b in 0..3 {
                s[a][b] += m[a] * y[b];
            }
        }
    }
    let n = vec![
        vec![s[0][0] + s[1][1] + s[2][2], s[1][2] - s[2][1], s[2][0] - s[0][2], s[0][1] - s[1][0]],
        vec![s[1][2] - s[2][1], s[0][0] - s[1][1] - s[2][2], s[0][1] + s[1][0], s[2][0] + s[0][2]],
        vec![s[2][0] - s[0][2], s[0][1] + s[1][0], s[1][1] - s[0][0] - s[2][2], s[1][2] + s[2][1]],
        vec![s[0][1] - s[1][0], s[2][0] + s[0][2], s[1][2] + s[2][1], s[2][2] - s[0][0] - s[1][1]],
    ];
    let (values, vectors) = sym_eigen(&n);
    let k = (0..4).max_by(|a, b| values[*a].total_cmp(&values[*b])).expect("four values");
    let [w, x, y, z] = [0, 1, 2, 3].map(|i: usize| vectors[i][k]);
    let r = [
        [w * w + x * x - y * y - z * z, 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), w * w - x * x + y * y - z * z, 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), w * w - x * x - y * y + z * z],
    ];
    (r, [w, x, y, z])
}

/// `all` moved as a rigid body so that `model` (its first atoms) lies on `target`.
fn lay(model: &[Vec3], all: &[Vec3], target: &[Vec3]) -> Vec<Vec3> {
    let (c, t) = (super::mean(model), super::mean(target));
    let (r, _) = horn(model, target);
    all.iter().map(|p| add(t, mul(&r, sub(*p, c)))).collect()
}

/// Pattern of a project with the averaged phase, against the observed points when there are any.
#[derive(Debug, Clone, Serialize)]
pub struct Pattern {
    pub x: Vec<f64>,
    pub ycalc: Vec<f64>,
    pub ybkg: Vec<f64>,
    pub yobs: Vec<f64>,
    /// Percent.
    pub rwp: f64,
    #[serde(skip)]
    weights: Vec<f64>,
}

impl Pattern {
    /// Rwp (percent) of the points in `lo..=hi`.
    pub fn rwp_in(&self, lo: f64, hi: f64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for i in (0..self.x.len()).filter(|&i| (lo..=hi).contains(&self.x[i])) {
            num += self.weights[i] * (self.yobs[i] - self.ycalc[i]).powi(2);
            den += self.weights[i] * self.yobs[i].powi(2);
        }
        100.0 * (num / den).sqrt()
    }
}

/// The whole pattern with profile, background and scales of the project and `f2` in place of the
/// phase's own |F|².
pub fn pattern(project: &Project, phase: usize, f2: &[f64]) -> Result<Pattern, String> {
    let Observed { x, y, w } = observed(&project.histogram)?;
    let mut fwd = Forward::new(project, x.clone())?;
    fwd.set_f_squared(project, phase, f2.to_vec())?;
    let c = fwd.calc(project)?;
    let mut p = Pattern { x, ycalc: c.ycalc, ybkg: c.ybkg, yobs: y, rwp: 0.0, weights: w };
    p.rwp = p.rwp_in(f64::NEG_INFINITY, f64::INFINITY);
    if !p.rwp.is_finite() {
        return Err("the averaged pattern is not finite".into());
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rigid_bodies_are_laid_on_their_targets() {
        let body = [[0.0, 0.0, 0.0], [1.5, 0.0, 0.0], [2.0, 1.3, 0.0], [0.3, -0.5, 0.9]];
        let (s, c) = 0.7f64.sin_cos();
        let turn = |p: Vec3| [c * p[0] - s * p[1] + 3.0, s * p[0] + c * p[1] - 1.0, p[2] + 0.5];
        let target: Vec<Vec3> = body[..3].iter().map(|p| turn(*p)).collect();
        for (got, want) in lay(&body[..3], &body, &target).iter().zip(body.map(turn)) {
            assert!((0..3).all(|k| (got[k] - want[k]).abs() < 1e-9), "{got:?} {want:?}");
        }
        // A linear and a single-atom molecule.
        let line = [[0.0, 0.0, 0.0], [1.16, 0.0, 0.0], [-1.16, 0.0, 0.0]];
        let target = [[1.0, 1.0, 1.0], [1.0, 2.16, 1.0], [1.0, -0.16, 1.0]];
        for (got, want) in lay(&line, &line, &target).iter().zip(target) {
            assert!((0..3).all(|k| (got[k] - want[k]).abs() < 1e-9), "{got:?}");
        }
        assert_eq!(lay(&[[0.5, 0.0, 0.0]], &[[0.5, 0.0, 0.0]], &[[1.0, 2.0, 3.0]]), [[1.0, 2.0, 3.0]]);
    }
}
