// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Pose search for guest molecules in their cages: Monte Carlo with simulated annealing
//! (Kirkpatrick, Gelatt and Vecchi 1983) over the offset from the cage centre and the orientation
//! of each searched guest, scored by Rwp with the profile, background and cells as they are and
//! the phase scales solved at every pose. The project is not changed; a found pose is applied with
//! `guests::apply_pose`.

use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::pattern::Radiation;
use crate::refine::cages::host;
use crate::refine::forward::{d_from_a, instrument, Forward};
use crate::refine::gates::{contact_limits, CONTACT_H, CONTACT_HEAVY};
use crate::refine::guests::{centre, pose_of, Pose};
use crate::refine::lsq::Observed;
use crate::refine::model::{cell_to_a, Project};
use crate::refine::nnls::nnls;
use crate::refine::rigid::{axis_angle, mul, orient_for, rotate, with_sym_axis};
use crate::scatter::Species;
use crate::sf::{Atom, UnitCell};
use crate::symmetry::{expand_site, space_group, SymOp, SITE_TOL};

/// Two poses whose atoms agree within this after the phase's operations are one pose, Å.
pub const MERGE: f64 = 0.05;
/// Final over start temperature of one restart.
const COOLING: f64 = 1e-3;
/// Origin step (Å) and turn (radians) at the start temperature; both shrink with √(T/T₀).
const ORIGIN_STEP: f64 = 0.3;
const TURN_STEP: f64 = 1.0;
const SHRINK_FLOOR: f64 = 0.03;
/// Trial moves that set the start temperature for an acceptance rate near one half.
const TRIALS: usize = 20;
const START_TRIES: usize = 200;

/// One guest to search, by its cage group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub phase: String,
    pub guest: String,
    pub cage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchOptions {
    /// The run repeats exactly with its seed.
    pub seed: u64,
    /// Moves per restart.
    pub steps: usize,
    pub restarts: usize,
    /// Where each restart begins.
    pub start: Start,
    /// Largest move of a molecule's centre from where it starts, Å; 0 keeps it there.
    pub radius: f64,
    /// Score these orientations of the first target at its cage centre instead of searching.
    pub orientations: Option<Vec<[f64; 4]>>,
}

impl Default for SearchOptions {
    fn default() -> Self {
        SearchOptions { seed: 1, steps: 300, restarts: 4, start: Start::Centre, radius: 0.8, orientations: None }
    }
}

/// Where the restarts of a search begin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    /// The cage centre in a random orientation.
    #[default]
    Centre,
    /// The pose the project has now, as MD or a fit left it.
    Current,
}

/// The pose of one searched guest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub guest: String,
    pub cage: String,
    pub pose: Pose,
}

/// One distinct result: the poses of the targets, their Rwp and how many restarts ended there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ranked {
    pub rwp: f64,
    pub poses: Vec<Found>,
    pub reached: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchEvent {
    Step { done: usize, of: usize, restart: usize, best_rwp: Option<f64> },
    Best { rwp: f64, poses: Vec<Found> },
}

/// xoshiro256** (Blackman and Vigna), seeded through SplitMix64.
pub(crate) struct Rng([u64; 4]);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        let mut z = seed;
        Rng(std::array::from_fn(|_| {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^ (x >> 31)
        }))
    }

    fn next(&mut self) -> u64 {
        let s = &mut self.0;
        let out = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// Uniform in [0, 1).
    fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.uniform() * n as f64) as usize).min(n - 1)
    }

    /// Standard normal (Box–Muller).
    fn gauss(&mut self) -> f64 {
        let u = 1.0 - self.uniform();
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * self.uniform()).cos()
    }

    fn direction(&mut self) -> [f64; 3] {
        loop {
            let v = [self.gauss(), self.gauss(), self.gauss()];
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if n > 1e-9 {
                return v.map(|x| x / n);
            }
        }
    }

    /// A rotation drawn uniformly, as a unit quaternion.
    pub(crate) fn rotation(&mut self) -> [f64; 4] {
        loop {
            let q = [self.gauss(), self.gauss(), self.gauss(), self.gauss()];
            let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            if n > 1e-9 {
                return q.map(|x| x / n);
            }
        }
    }
}

struct MovingAtom {
    /// Index into the searched atoms' element list.
    element: usize,
    /// Atoms per cell over the number of operations; it does not change with the position.
    weight: f64,
    u_iso: f64,
    /// The nearest it may come to a host oxygen, Å.
    contact: f64,
}

/// A searched guest: its cage centre, its body frame and its atoms.
struct Mover {
    guest: String,
    cage: String,
    centre: [f64; 3],
    /// Body-frame positions (Å) and the body's symmetry axis; one atom at the origin without a body.
    xyz: Vec<[f64; 3]>,
    sym_axis: [f64; 3],
    turns: bool,
    atoms: Vec<MovingAtom>,
    /// Where its restarts begin; the offset is also the centre of the sphere it moves in.
    from: State,
}

/// Offset from the cage centre (Cartesian Å) and the rotation of the body frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    offset: [f64; 3],
    rotation: [f64; 4],
}

struct Reflection {
    hkl: [i32; 3],
    sq: f64,
    /// Structure factor of everything that is not searched.
    fixed: (f64, f64),
    /// Scattering factor of each searched element.
    f: Vec<(f64, f64)>,
}

pub struct Search {
    work: Project,
    forward: Forward,
    obs: Observed,
    p: usize,
    cell: Cell,
    ops: Vec<SymOp>,
    reflections: Vec<Reflection>,
    moving: UnitCell,
    host_oxygens: Vec<[f64; 3]>,
    movers: Vec<Mover>,
    opts: SearchOptions,
    rng: Rng,
    sum_wy2: f64,
    done: usize,
    restart: usize,
    in_restart: usize,
    current: Vec<State>,
    cost: f64,
    start_temperature: f64,
    /// Best of the restart under way.
    leader: Option<(Vec<State>, f64)>,
    /// Best of each finished restart, or each listed orientation.
    ends: Vec<(Vec<State>, f64)>,
    best: Option<f64>,
}

fn scattering(elements: &[Species], radiation: Radiation, lam: f64) -> Result<Vec<(f64, f64)>, String> {
    match radiation {
        Radiation::XRay => Ok(elements.iter().map(|e| e.fprime(lam)).collect()),
        Radiation::Neutron => elements.iter().map(|e| e.b_neutron_complex()).collect(),
    }
}

fn at_s(elements: &[Species], radiation: Radiation, base: &[(f64, f64)], sq: f64) -> Vec<(f64, f64)> {
    match radiation {
        Radiation::XRay => elements.iter().zip(base).map(|(e, (fp, fpp))| (e.f0(sq) + fp, *fpp)).collect(),
        Radiation::Neutron => base.to_vec(),
    }
}

impl Search {
    /// Prepare a search of `targets`, all in one phase. Each needs a rigid body, or is one atom.
    pub fn new(project: &Project, obs: &Observed, targets: &[Target], options: SearchOptions) -> Result<Self, String> {
        let first = targets.first().ok_or("the search needs at least one guest")?;
        if targets.iter().any(|t| t.phase != first.phase) {
            return Err("the searched guests must be in one phase".into());
        }
        if options.steps == 0 || options.restarts == 0 || !(options.radius.is_finite() && options.radius >= 0.0) {
            return Err("the search needs steps, restarts and a radius that is not negative".into());
        }
        let p = project.phases.iter().position(|ph| ph.name == first.phase).ok_or_else(|| format!("no phase {:?}", first.phase))?;
        let ph = &project.phases[p];
        let framework = ph.framework.as_deref().ok_or_else(|| format!("phase {}: no framework, so no cages", ph.name))?;
        let structure = ph.structure()?;
        let ops = space_group(&ph.space_group).ok_or_else(|| format!("phase {}: unknown space group {:?}", ph.name, ph.space_group))?.full_ops();
        let inst = instrument(&project.histogram);

        let mut elements: Vec<Species> = Vec::new();
        let mut movers = Vec::new();
        let mut searched: Vec<&str> = Vec::new();
        for t in targets {
            let named = format!("phase {}: guest {} in {}", ph.name, t.guest, t.cage);
            let group = project
                .cages
                .iter()
                .find(|g| g.phase == t.phase && g.cage == t.cage && g.guest.as_deref() == Some(t.guest.as_str()))
                .ok_or_else(|| format!("{named} is not there"))?;
            if group.atoms.iter().any(|a| searched.contains(&a.as_str())) {
                return Err(format!("{named} is named twice"));
            }
            let body = ph.bodies.iter().find(|b| b.atoms == group.atoms);
            if body.is_none() && group.atoms.len() != 1 {
                return Err(format!("{named} has no rigid body to search"));
            }
            let mut atoms = Vec::new();
            for label in &group.atoms {
                let site = structure.sites.iter().find(|s| s.label == *label).ok_or_else(|| format!("{named}: no atom {label}"))?;
                if site.u_aniso.is_some() {
                    return Err(format!("{named}: atom {label} is anisotropic; the search takes isotropic guests"));
                }
                let species = Species::resolve(&site.element).map_err(|e| format!("atom {label}: {e}"))?.0;
                let element = elements.iter().position(|e| *e == species).unwrap_or_else(|| {
                    elements.push(species);
                    elements.len() - 1
                });
                let mult = site.sites_per_cell.unwrap_or_else(|| expand_site(&ops, site.frac, SITE_TOL).len() as f64);
                atoms.push(MovingAtom { element, weight: site.occupancy * mult / ops.len() as f64, u_iso: site.u_iso, contact: CONTACT_HEAVY });
                searched.push(label);
            }
            if let Some(b) = body {
                let names: Vec<&str> = group.atoms.iter().filter_map(|l| structure.sites.iter().find(|s| s.label == *l)).map(|s| s.element.as_str()).collect();
                atoms.iter_mut().zip(contact_limits(&names, &b.xyz)).for_each(|(a, limit)| a.contact = limit);
            }
            let from = match options.start {
                Start::Centre => State { offset: [0.0; 3], rotation: [1.0, 0.0, 0.0, 0.0] },
                Start::Current => State {
                    offset: pose_of(project, &t.phase, &t.guest, &t.cage)?.offset,
                    rotation: body.map_or([1.0, 0.0, 0.0, 0.0], |b| b.orientation()),
                },
            };
            movers.push(Mover {
                guest: t.guest.clone(),
                cage: t.cage.clone(),
                centre: centre(framework, &t.cage).map_err(|e| format!("phase {}: {e}", ph.name))?,
                xyz: body.map_or_else(|| vec![[0.0; 3]], |b| b.xyz.clone()),
                sym_axis: body.map_or([0.0, 0.0, 1.0], |b| b.sym_axis),
                turns: body.is_some_and(|b| b.xyz.len() > 1),
                atoms,
                from,
            });
        }
        if options.orientations.is_none() && !movers.iter().any(|m| m.turns || options.radius > 0.0) {
            return Err("nothing to search: one atom at a cage centre with radius 0".into());
        }
        if options.orientations.is_some() && !movers[0].turns {
            return Err(format!("phase {}: guest {} in {} has no orientation to list", ph.name, movers[0].guest, movers[0].cage));
        }

        // The pattern is linear in each phase's scale: unit scales here, solved at every pose.
        let mut work = project.clone();
        work.histogram.scale = 1.0;
        work.phases.iter_mut().for_each(|ph| ph.scale = 1.0);
        let forward = Forward::new(&work, obs.x.clone())?;
        if obs.y.len() != obs.x.len() || obs.w.len() != obs.x.len() {
            return Err("the observed pattern does not fit its grid".into());
        }

        let mut rest = structure.clone();
        rest.sites.retain(|s| !searched.contains(&s.label.as_str()));
        let fixed = UnitCell::from_structure(&rest)?;
        let fixed_base = scattering(&fixed.elements, inst.radiation, inst.lam1)?;
        let moving_base = scattering(&elements, inst.radiation, inst.lam1)?;
        let a = cell_to_a(&ph.cell)?;
        let reflections = forward.reflections[p]
            .iter()
            .map(|r| {
                let sq = 1.0 / (2.0 * d_from_a(&a, r.hkl)).powi(2);
                Reflection {
                    hkl: r.hkl,
                    sq,
                    fixed: fixed.f_complex(r.hkl, sq, &at_s(&fixed.elements, inst.radiation, &fixed_base, sq)),
                    f: at_s(&elements, inst.radiation, &moving_base, sq),
                }
            })
            .collect();

        let (oxygens, _) = host(project, p)?;
        let host_oxygens = oxygens.iter().flat_map(|&i| expand_site(&ops, ph.atoms[i].xyz, SITE_TOL)).collect();
        let sum_wy2: f64 = obs.y.iter().zip(&obs.w).map(|(y, w)| w * y * y).sum();
        if !(sum_wy2 > 0.0) {
            return Err("the observed pattern has no weight".into());
        }
        let search = Search {
            work,
            forward,
            obs: obs.clone(),
            p,
            cell: structure.cell,
            ops,
            reflections,
            moving: UnitCell { atoms: Vec::new(), elements },
            host_oxygens,
            current: movers.iter().map(|_| State { offset: [0.0; 3], rotation: [1.0, 0.0, 0.0, 0.0] }).collect(),
            movers,
            rng: Rng::new(options.seed),
            opts: options.clone(),
            sum_wy2,
            done: 0,
            restart: 0,
            in_restart: 0,
            cost: f64::INFINITY,
            start_temperature: 0.0,
            leader: None,
            ends: Vec::new(),
            best: None,
        };
        if options.start == Start::Current {
            if let Some(m) = search.movers.iter().find(|m| search.mover_touches(m, &m.from)) {
                return Err(format!("phase {}: the current pose of {} in {} touches the host ({CONTACT_HEAVY} Å; {CONTACT_H} Å for a hydrogen on O or N); start it from the cage centre", ph.name, m.guest, m.cage));
            }
        }
        Ok(search)
    }

    /// Moves, or listed orientations, of the whole run.
    pub fn total(&self) -> usize {
        match &self.opts.orientations {
            Some(list) => list.len(),
            None => self.opts.steps * self.opts.restarts,
        }
    }

    pub fn done(&self) -> usize {
        self.done
    }

    pub fn best_rwp(&self) -> Option<f64> {
        self.best
    }

    /// Fractional positions of a mover's atoms.
    fn positions(&self, m: &Mover, s: &State) -> Vec<[f64; 3]> {
        let o = self.cell.fractional(s.offset);
        m.xyz
            .iter()
            .map(|&x| {
                let f = self.cell.fractional(rotate(s.rotation, x));
                std::array::from_fn(|k| m.centre[k] + o[k] + f[k])
            })
            .collect()
    }

    /// Cartesian length of a fractional difference, taken to the nearest image.
    fn separation(&self, a: [f64; 3], b: [f64; 3]) -> f64 {
        let v = self.cell.vectors();
        let d: [f64; 3] = std::array::from_fn(|k| {
            let d = a[k] - b[k];
            d - d.round()
        });
        let c: [f64; 3] = std::array::from_fn(|k| (0..3).map(|i| d[i] * v[i][k]).sum());
        (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()
    }

    fn host_distance(&self, states: &[State]) -> f64 {
        let mut least = f64::INFINITY;
        for (m, s) in self.movers.iter().zip(states) {
            for x in self.positions(m, s) {
                for o in &self.host_oxygens {
                    least = least.min(self.separation(x, *o));
                }
            }
        }
        least
    }

    /// Whether an atom of a target at `states` is nearer to a host oxygen than its kind may come.
    fn touches(&self, states: &[State]) -> bool {
        self.movers.iter().zip(states).any(|(m, s)| self.mover_touches(m, s))
    }

    fn mover_touches(&self, m: &Mover, s: &State) -> bool {
        let at = self.positions(m, s);
        m.atoms.iter().zip(at).any(|(a, x)| self.host_oxygens.iter().any(|o| self.separation(x, *o) < a.contact))
    }

    /// Rwp (%) of the pattern with the targets at `states`, or None when a guest atom touches the
    /// host.
    fn score(&mut self, states: &[State]) -> Result<Option<f64>, String> {
        if self.touches(states) {
            return Ok(None);
        }
        let mut atoms = std::mem::take(&mut self.moving.atoms);
        atoms.clear();
        for (m, s) in self.movers.iter().zip(states) {
            for (a, x) in m.atoms.iter().zip(self.positions(m, s)) {
                atoms.extend(self.ops.iter().map(|op| Atom { frac: op.apply(x), weight: a.weight, u_iso: a.u_iso, beta: None, element: a.element }));
            }
        }
        self.moving.atoms = atoms;
        let f2 = self
            .reflections
            .iter()
            .map(|r| {
                let (re, im) = self.moving.f_complex(r.hkl, r.sq, &r.f);
                (r.fixed.0 + re).powi(2) + (r.fixed.1 + im).powi(2)
            })
            .collect();
        self.forward.set_f_squared(&self.work, self.p, f2)?;
        let parts = self.forward.evaluate(&self.work, &mut [])?;
        let n = parts.phases.len();
        let w = &self.obs.w;
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).zip(w).map(|((p, q), w)| p * q * w).sum() };
        let target: Vec<f64> = self.obs.y.iter().zip(&parts.ybkg).map(|(y, b)| y - b).collect();
        let g: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| dot(&parts.phases[i], &parts.phases[j])).collect()).collect();
        let h: Vec<f64> = (0..n).map(|i| dot(&parts.phases[i], &target)).collect();
        if h.iter().chain(g.iter().flatten()).any(|v| !v.is_finite()) {
            return Err("the search met a pattern that is not finite".into());
        }
        let scales = nnls(&g, &h);
        let mut chi = 0.0;
        for k in 0..target.len() {
            let d = target[k] - (0..n).map(|i| scales[i] * parts.phases[i][k]).sum::<f64>();
            chi += w[k] * d * d;
        }
        Ok(Some(100.0 * (chi / self.sum_wy2).sqrt()))
    }

    /// `from` with one mover moved: its centre shifted or its body turned, by steps of `shrink`
    /// times the start sizes.
    fn propose(&mut self, from: &[State], shrink: f64) -> Vec<State> {
        let radius = self.opts.radius;
        let free: Vec<usize> = (0..self.movers.len()).filter(|&i| self.movers[i].turns || radius > 0.0).collect();
        let i = free[self.rng.below(free.len())];
        let mut to = from.to_vec();
        let turn = self.movers[i].turns && (radius == 0.0 || self.rng.uniform() < 0.5);
        if turn {
            let axis = self.rng.direction();
            let q = mul(axis_angle(TURN_STEP * shrink * self.rng.gauss(), axis), to[i].rotation);
            let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            to[i].rotation = q.map(|x| x / n);
        } else {
            // A step that would leave the sphere is drawn again; after eight the molecule stays.
            let from = self.movers[i].from.offset;
            for _ in 0..8 {
                let step: [f64; 3] = std::array::from_fn(|_| ORIGIN_STEP.min(radius) * shrink * self.rng.gauss());
                let moved: [f64; 3] = std::array::from_fn(|k| to[i].offset[k] + step[k]);
                let away: [f64; 3] = std::array::from_fn(|k| moved[k] - from[k]);
                if away.iter().map(|x| x * x).sum::<f64>().sqrt() <= radius {
                    to[i].offset = moved;
                    break;
                }
            }
        }
        to
    }

    /// Start a restart: every target at its cage centre in a random orientation, or at the pose
    /// it has now, and the start temperature from trial moves.
    fn begin(&mut self) -> Result<(), String> {
        let mut start = None;
        if self.opts.start == Start::Current {
            let states: Vec<State> = self.movers.iter().map(|m| m.from).collect();
            start = self.score(&states)?.map(|c| (states, c));
        }
        for _ in 0..if start.is_some() { 0 } else { START_TRIES } {
            let states: Vec<State> = self
                .movers
                .iter()
                .map(|m| m.turns)
                .collect::<Vec<_>>()
                .into_iter()
                .map(|turns| State { offset: [0.0; 3], rotation: if turns { self.rng.rotation() } else { [1.0, 0.0, 0.0, 0.0] } })
                .collect();
            if let Some(c) = self.score(&states)? {
                start = Some((states, c));
                break;
            }
        }
        let (states, cost) = start.ok_or_else(|| format!("no orientation at the cage centre keeps the guest off the host ({CONTACT_HEAVY} Å; {CONTACT_H} Å for a hydrogen on O or N)"))?;
        let mut rise = Vec::new();
        for _ in 0..TRIALS {
            let trial = self.propose(&states, 1.0);
            if let Some(c) = self.score(&trial)? {
                if c > cost {
                    rise.push(c - cost);
                }
            }
        }
        let mean = if rise.is_empty() { 1e-3 * cost.max(1e-6) } else { rise.iter().sum::<f64>() / rise.len() as f64 };
        self.start_temperature = mean / std::f64::consts::LN_2;
        self.leader = Some((states.clone(), cost));
        (self.current, self.cost) = (states, cost);
        self.note_best(cost);
        Ok(())
    }

    fn note_best(&mut self, cost: f64) {
        if self.best.is_none_or(|b| cost < b) {
            self.best = Some(cost);
        }
    }

    /// One move of the search (or one listed orientation). False when the run is over.
    pub fn step(&mut self) -> Result<bool, String> {
        if self.done >= self.total() {
            return Ok(false);
        }
        if let Some(list) = &self.opts.orientations {
            let q = list[self.done];
            let n = q.iter().map(|x| x * x).sum::<f64>().sqrt();
            if !(n.is_finite() && n > 1e-12) {
                return Err(format!("orientation {} is not a quaternion", self.done + 1));
            }
            let mut states = self.current.clone();
            states[0] = State { offset: [0.0; 3], rotation: with_sym_axis(q.map(|x| x / n), self.movers[0].sym_axis) };
            if let Some(c) = self.score(&states)? {
                self.ends.push((states, c));
                self.note_best(c);
            }
            self.done += 1;
            return Ok(self.done < self.total());
        }
        if self.in_restart == 0 {
            self.begin()?;
        }
        let ratio = COOLING.powf(self.in_restart as f64 / self.opts.steps as f64);
        let trial = self.propose(&self.current.clone(), ratio.sqrt().max(SHRINK_FLOOR));
        if let Some(c) = self.score(&trial)? {
            let rise = c - self.cost;
            if rise <= 0.0 || self.rng.uniform() < (-rise / (self.start_temperature * ratio)).exp() {
                (self.current, self.cost) = (trial, c);
                if self.leader.as_ref().is_none_or(|(_, best)| c < *best) {
                    self.leader = Some((self.current.clone(), c));
                    self.note_best(c);
                }
            }
        }
        self.in_restart += 1;
        self.done += 1;
        if self.in_restart == self.opts.steps {
            self.ends.extend(self.leader.take());
            self.in_restart = 0;
            self.restart += 1;
        }
        Ok(self.done < self.total())
    }

    /// Run to the end, or until `progress` returns false; either way the poses found so far come
    /// back ranked. An event every 10 moves, and one whenever the best Rwp improves.
    pub fn run(&mut self, progress: &mut dyn FnMut(&SearchEvent) -> bool) -> Result<Vec<Ranked>, String> {
        self.advance(usize::MAX, progress)?;
        Ok(self.ranked())
    }

    /// Up to `moves` moves, with the events of `run`. False when the run is over or `progress` returned false.
    pub fn advance(&mut self, moves: usize, progress: &mut dyn FnMut(&SearchEvent) -> bool) -> Result<bool, String> {
        for _ in 0..moves {
            let before = self.best;
            let more = self.step()?;
            let mut go = true;
            if self.best != before {
                if let Some(top) = self.ranked().into_iter().next() {
                    go &= progress(&SearchEvent::Best { rwp: top.rwp, poses: top.poses });
                }
            }
            if self.done % 10 == 0 || !more {
                go &= progress(&SearchEvent::Step { done: self.done, of: self.total(), restart: self.restart, best_rwp: self.best });
            }
            if !more || !go {
                return Ok(false);
            }
        }
        Ok(self.done < self.total())
    }

    fn found(&self, states: &[State]) -> Vec<Found> {
        self.movers
            .iter()
            .zip(states)
            .map(|(m, s)| Found { guest: m.guest.clone(), cage: m.cage.clone(), pose: Pose { offset: s.offset, quaternion: orient_for(s.rotation, m.sym_axis) } })
            .collect()
    }

    fn states(&self, poses: &[Pose]) -> Result<Vec<State>, String> {
        if poses.len() != self.movers.len() {
            return Err(format!("{} poses for {} searched guests", poses.len(), self.movers.len()));
        }
        Ok(self.movers.iter().zip(poses).map(|(m, p)| State { offset: p.offset, rotation: with_sym_axis(p.quaternion, m.sym_axis) }).collect())
    }

    /// How far the atoms of `a` are from those of `b` once the phase's operations are applied:
    /// each atom to the nearest image of an atom of the same element of the same guest, both
    /// ways. Returns the largest and the root-mean-square distance, Å.
    fn apart(&self, a: &[State], b: &[State]) -> (f64, f64) {
        let (mut largest, mut sum, mut n) = (0.0_f64, 0.0, 0usize);
        for (from, to) in [(a, b), (b, a)] {
            for (m, (sa, sb)) in self.movers.iter().zip(from.iter().zip(to)) {
                let images: Vec<Vec<[f64; 3]>> = self.positions(m, sb).into_iter().map(|x| self.ops.iter().map(|op| op.apply(x)).collect()).collect();
                for (k, x) in self.positions(m, sa).into_iter().enumerate() {
                    let mut least = f64::INFINITY;
                    for (j, list) in images.iter().enumerate() {
                        if m.atoms[j].element == m.atoms[k].element {
                            for y in list {
                                least = least.min(self.separation(x, *y));
                            }
                        }
                    }
                    largest = largest.max(least);
                    sum += least * least;
                    n += 1;
                }
            }
        }
        (largest, (sum / n.max(1) as f64).sqrt())
    }

    /// Largest and root-mean-square distance (Å) between the atoms of two sets of poses, one pose
    /// per target in the order given to `new`, after the phase's operations.
    pub fn distance(&self, a: &[Pose], b: &[Pose]) -> Result<(f64, f64), String> {
        Ok(self.apart(&self.states(a)?, &self.states(b)?))
    }

    /// Rwp (%) with the targets at `poses`; None when a guest atom would touch the host.
    pub fn rwp_at(&mut self, poses: &[Pose]) -> Result<Option<f64>, String> {
        let states = self.states(poses)?;
        self.score(&states)
    }

    /// Shortest distance (Å) from a guest atom at `poses` to a host oxygen.
    pub fn host_clearance(&self, poses: &[Pose]) -> Result<f64, String> {
        Ok(self.host_distance(&self.states(poses)?))
    }

    /// Whether a guest atom at `poses` is nearer to a host oxygen than its kind may come.
    pub fn touches_host(&self, poses: &[Pose]) -> Result<bool, String> {
        Ok(self.touches(&self.states(poses)?))
    }

    /// The ends of the restarts so far, the one under way included, best first; ends that are the
    /// same pose within [`MERGE`] are one row.
    pub fn ranked(&self) -> Vec<Ranked> {
        let mut ends: Vec<&(Vec<State>, f64)> = self.ends.iter().chain(&self.leader).collect();
        ends.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut kept: Vec<(&Vec<State>, f64, usize)> = Vec::new();
        for (states, cost) in ends {
            match kept.iter_mut().find(|(k, _, _)| self.apart(k, states).0 <= MERGE) {
                Some(row) => row.2 += 1,
                None => kept.push((states, *cost, 1)),
            }
        }
        kept.into_iter().map(|(states, rwp, reached)| Ranked { rwp, poses: self.found(states), reached }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_repeats_and_is_spread_evenly() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        let first: Vec<u64> = (0..4).map(|_| a.next()).collect();
        assert_eq!(first, (0..4).map(|_| b.next()).collect::<Vec<_>>());
        assert_ne!(first, { let mut c = Rng::new(8); (0..4).map(|_| c.next()).collect::<Vec<_>>() });
        let mut r = Rng::new(1);
        let mean = (0..20000).map(|_| r.uniform()).sum::<f64>() / 20000.0;
        assert!((mean - 0.5).abs() < 0.01, "{mean}");
        let var = (0..20000).map(|_| r.gauss().powi(2)).sum::<f64>() / 20000.0;
        assert!((var - 1.0).abs() < 0.05, "{var}");
    }

    #[test]
    fn splitmix_seeds_the_state() {
        // SplitMix64 from 0: the published first outputs.
        let s = Rng::new(0).0;
        assert_eq!(s[0], 0xE220_A839_7B1D_CDAF);
        assert_eq!(s[1], 0x6E78_9E6A_A1B9_65F4);
    }
}
