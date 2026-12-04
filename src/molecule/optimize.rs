// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Geometry optimization with UFF, MMFF94 or MMFF94s: limited-memory BFGS with a backtracking line search, frozen
//! atoms and a step budget. A run continues from its own output, which is how the builder's
//! Auto-optimize works: it asks for a few steps at a time and shows each result.

use serde::{Deserialize, Serialize};

use super::mmff::{self, Variant};
use super::uff;
use super::Structure;

/// Steps kept in the L-BFGS memory.
const MEMORY: usize = 8;
/// Largest move of any atom in one step (Å).
const MAX_MOVE: f64 = 0.3;
/// A stop on a flat energy counts as converged only below this gradient (kcal/mol/Å).
const ENERGY_STOP_GRADIENT: f64 = 0.01;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub max_steps: usize,
    /// Converged when no free coordinate has a larger gradient (kcal/mol/Å).
    pub grad_tol: f64,
    /// Converged when a step lowers the energy by less than this, relative to |E| + 1.
    pub energy_tol: f64,
    /// Atoms that do not move; empty for none.
    pub frozen: Vec<bool>,
    /// `uff`, `mmff94` or `mmff94s`.
    pub force_field: String,
}

impl Default for Options {
    fn default() -> Self {
        Options { max_steps: 500, grad_tol: 1e-4, energy_tol: 1e-10, frozen: Vec::new(), force_field: "uff".into() }
    }
}

/// The force field an optimization runs on.
pub(super) enum Field {
    Uff(uff::ForceField),
    Mmff(mmff::ForceField),
}

impl Field {
    /// The force field named `name` (`uff`, `mmff94` or `mmff94s`) for a molecule.
    pub(super) fn new(s: &Structure, name: &str) -> Result<Field, String> {
        match name {
            "uff" => Ok(Field::Uff(uff::ForceField::new(s)?)),
            "mmff94" => Ok(Field::Mmff(mmff::ForceField::new(s, Variant::Mmff94)?)),
            "mmff94s" => Ok(Field::Mmff(mmff::ForceField::new(s, Variant::Mmff94s)?)),
            other => Err(format!("unknown force field \"{other}\"; use uff, mmff94 or mmff94s")),
        }
    }

    pub(super) fn energy_and_gradient(&self, xyz: &[[f64; 3]], grad: Option<&mut [[f64; 3]]>) -> f64 {
        match self {
            Field::Uff(f) => f.energy_and_gradient(xyz, grad),
            Field::Mmff(f) => f.energy_and_gradient(xyz, grad),
        }
    }

    /// Atoms of the terms whose parameters were estimated by rule; always empty for UFF.
    fn estimated(&self) -> Vec<Vec<usize>> {
        match self {
            Field::Uff(_) => Vec::new(),
            Field::Mmff(f) => f.estimated(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Optimized {
    pub structure: Structure,
    /// kcal/mol.
    pub energy: f64,
    pub steps: usize,
    pub converged: bool,
    /// `gradient`, `energy`, `steps` (budget used up) or `line search`.
    pub reason: String,
    /// Largest gradient component of a free atom (kcal/mol/Å).
    pub max_gradient: f64,
    /// The force field of the run: `uff`, `mmff94` or `mmff94s`.
    pub force_field: String,
    /// Atoms of every MMFF term whose parameter came from an empirical rule instead of a table;
    /// empty for UFF and for molecules the MMFF tables cover fully.
    pub estimated: Vec<Vec<usize>>,
}

fn flat(xyz: &[[f64; 3]]) -> Vec<f64> {
    xyz.iter().flatten().copied().collect()
}

fn unflat(x: &[f64]) -> Vec<[f64; 3]> {
    x.chunks(3).map(|c| [c[0], c[1], c[2]]).collect()
}

fn dotv(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn max_abs(g: &[f64]) -> f64 {
    g.iter().fold(0.0f64, |m, v| if v.is_nan() || m.is_nan() { f64::NAN } else { m.max(v.abs()) })
}

/// Minimizes the energy of a molecule from its current geometry in the chosen force field.
pub fn optimize(s: &Structure, options: &Options) -> Result<Optimized, String> {
    let mut d = Descent::new(s, options)?;
    Ok(d.run(options.max_steps))
}

/// One L-BFGS descent that can be stepped a few steps at a time: its memory of past steps is kept
/// between calls, so stepping it in slices walks exactly the path of one uninterrupted run.
pub struct Descent {
    base: Structure,
    ff: Field,
    options: Options,
    x: Vec<f64>,
    e: f64,
    g: Vec<f64>,
    s_mem: Vec<Vec<f64>>,
    y_mem: Vec<Vec<f64>>,
    steps: usize,
    /// Why the descent ended; `None` while it can go on.
    reason: Option<&'static str>,
}

impl Descent {
    pub fn new(s: &Structure, options: &Options) -> Result<Descent, String> {
        let n = s.len();
        if !options.frozen.is_empty() && options.frozen.len() != n {
            return Err(format!("{} frozen flags for {n} atoms", options.frozen.len()));
        }
        let ff = Field::new(s, &options.force_field)?;
        let mut d = Descent {
            base: s.clone(),
            ff,
            options: options.clone(),
            x: flat(&s.xyz),
            e: 0.0,
            g: Vec::new(),
            s_mem: Vec::new(),
            y_mem: Vec::new(),
            steps: 0,
            reason: None,
        };
        let (e, g) = d.eval(&d.x.clone());
        if !e.is_finite() || !max_abs(&g).is_finite() {
            let label = match options.force_field.as_str() {
                "mmff94" => "MMFF94",
                "mmff94s" => "MMFF94s",
                _ => "UFF",
            };
            return Err(format!("the {label} energy of this geometry is not finite"));
        }
        d.e = e;
        d.g = g;
        Ok(d)
    }

    /// Whether the descent has ended: converged, stalled or out of its step budget.
    pub fn done(&self) -> bool {
        self.reason.is_some() || self.steps >= self.options.max_steps
    }

    fn frozen(&self, k: usize) -> bool {
        self.options.frozen.get(k / 3).copied().unwrap_or(false)
    }

    fn eval(&self, x: &[f64]) -> (f64, Vec<f64>) {
        let mut g = vec![[0.0; 3]; self.base.len()];
        let e = self.ff.energy_and_gradient(&unflat(x), Some(&mut g));
        let mut g = flat(&g);
        for (k, v) in g.iter_mut().enumerate() {
            if self.frozen(k) {
                *v = 0.0;
            }
        }
        (e, g)
    }

    /// Takes up to `more` steps and returns where the descent stands.
    pub fn run(&mut self, more: usize) -> Optimized {
        let stop = self.steps.saturating_add(more).min(self.options.max_steps);
        while self.reason.is_none() && self.steps < stop {
            self.step();
        }
        if self.reason.is_none() && self.steps >= self.options.max_steps {
            self.reason = Some("steps");
        }
        self.snapshot()
    }

    /// One accepted step, or a reset of the memory after a failed line search, or the end.
    fn step(&mut self) {
        let g = &self.g;
        if max_abs(g) < self.options.grad_tol {
            self.reason = Some("gradient");
            return;
        }
        // Two-loop recursion: d = -H g.
        let (s_mem, y_mem) = (&self.s_mem, &self.y_mem);
        let mut q: Vec<f64> = g.clone();
        let mut alpha = vec![0.0; s_mem.len()];
        for k in (0..s_mem.len()).rev() {
            let rho = 1.0 / dotv(&y_mem[k], &s_mem[k]);
            alpha[k] = rho * dotv(&s_mem[k], &q);
            q.iter_mut().zip(&y_mem[k]).for_each(|(qi, yi)| *qi -= alpha[k] * yi);
        }
        if let (Some(sl), Some(yl)) = (s_mem.last(), y_mem.last()) {
            let gamma = dotv(sl, yl) / dotv(yl, yl);
            q.iter_mut().for_each(|v| *v *= gamma);
        } else {
            // First step: a steepest-descent step of at most 0.1 Å.
            let m = max_abs(&q).max(1e-12);
            q.iter_mut().for_each(|v| *v *= (0.1 / m).min(1.0));
        }
        for k in 0..s_mem.len() {
            let rho = 1.0 / dotv(&y_mem[k], &s_mem[k]);
            let beta = rho * dotv(&y_mem[k], &q);
            q.iter_mut().zip(&s_mem[k]).for_each(|(qi, si)| *qi += (alpha[k] - beta) * si);
        }
        let mut d: Vec<f64> = q.iter().map(|v| -v).collect();
        for (k, v) in d.iter_mut().enumerate() {
            if self.frozen(k) {
                *v = 0.0;
            }
        }
        let mut slope = dotv(&d, g);
        if slope >= 0.0 {
            self.s_mem.clear();
            self.y_mem.clear();
            d = self.g.iter().map(|v| -v).collect();
            slope = dotv(&d, &self.g);
        }
        let longest = d.chunks(3).map(|c| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()).fold(0.0, f64::max);
        if longest > MAX_MOVE {
            let f = MAX_MOVE / longest;
            d.iter_mut().for_each(|v| *v *= f);
            slope *= f;
        }
        // Backtracking with the Armijo condition.
        let mut t = 1.0;
        let mut accepted = None;
        for _ in 0..40 {
            let xn: Vec<f64> = self.x.iter().zip(&d).map(|(a, b)| a + t * b).collect();
            let (en, gn) = self.eval(&xn);
            if en.is_finite() && max_abs(&gn).is_finite() && en <= self.e + 1e-4 * t * slope {
                accepted = Some((xn, en, gn));
                break;
            }
            t *= 0.5;
        }
        let Some((xn, en, gn)) = accepted else {
            if self.s_mem.is_empty() {
                self.reason = Some("line search");
            }
            self.s_mem.clear();
            self.y_mem.clear();
            return;
        };
        self.steps += 1;
        let sk: Vec<f64> = xn.iter().zip(&self.x).map(|(a, b)| a - b).collect();
        let yk: Vec<f64> = gn.iter().zip(&self.g).map(|(a, b)| a - b).collect();
        if dotv(&sk, &yk) > 1e-12 {
            self.s_mem.push(sk);
            self.y_mem.push(yk);
            if self.s_mem.len() > MEMORY {
                self.s_mem.remove(0);
                self.y_mem.remove(0);
            }
        }
        let drop = self.e - en;
        self.x = xn;
        self.e = en;
        self.g = gn;
        if drop.abs() <= self.options.energy_tol * (self.e.abs() + 1.0) {
            self.reason = Some("energy");
        }
    }

    /// The geometry and state so far, in the form `optimize` returns.
    fn snapshot(&self) -> Optimized {
        let max_gradient = max_abs(&self.g);
        let mut reason = self.reason.unwrap_or("steps");
        if reason == "steps" && max_gradient < self.options.grad_tol {
            reason = "gradient";
        }
        let mut out = self.base.clone();
        out.xyz = unflat(&self.x);
        // A flat energy with a steep gradient is a stalled line search, not a minimum.
        let converged = reason == "gradient" || (reason == "energy" && max_gradient < ENERGY_STOP_GRADIENT);
        Optimized {
            structure: out,
            energy: self.e,
            steps: self.steps,
            converged,
            reason: reason.into(),
            max_gradient,
            force_field: self.options.force_field.clone(),
            estimated: self.ff.estimated(),
        }
    }
}
