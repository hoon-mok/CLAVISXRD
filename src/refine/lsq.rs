// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Port of GSAS-II 5.10.3 `GSASIImath.HessianLSQ` and `pinv`, with the covariance and R values of
// `GSASIIstrMain.RefineCore` (UChicago Argonne, LLC; see NOTICE).

//! Levenberg–Marquardt least squares on the normal equations, as GSAS-II's "analytic Hessian"
//! refinement: λ starts at 0 and goes to 10^`lamda`, ×10 on divergence and ÷10 after an
//! accepted cycle; the normalised Hessian is inverted by SVD with small singular values dropped.

use crate::refine::constraints::ConstraintMap;
use crate::refine::forward::Forward;
use crate::refine::jacobian::jacobian;
use crate::refine::model::Project;
use crate::refine::params::ParamId;

/// Observed pattern on the fit grid. Weights are 1/σ².
#[derive(Debug, Clone)]
pub struct Observed {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub w: Vec<f64>,
}

impl Observed {
    pub fn from_sigma(x: Vec<f64>, y: Vec<f64>, sigma: &[f64]) -> Self {
        let w = sigma.iter().map(|s| 1.0 / (s * s)).collect();
        Observed { x, y, w }
    }
}

/// GSAS-II Controls: `max cyc`, `min dM/M` (ftol), `SVDtol` (xtol) and `Marquardt` (lamda).
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    pub max_cyc: usize,
    pub ftol: f64,
    pub xtol: f64,
    pub lamda: i32,
}

impl Default for Controls {
    fn default() -> Self {
        Controls { max_cyc: 20, ftol: 1e-3, xtol: 1e-6, lamda: -3 }
    }
}

/// What `hessian_lsq` needs from a model, as the `func` and `Hess` arguments of GSAS-II
/// `HessianLSQ`: χ² at `x` (plus whatever the caller keeps from that evaluation) and the
/// normal equations Yvec = Jᵀ W (y_obs − y_calc), Amat = Jᵀ W J at `x`.
pub trait Problem {
    type Eval;
    fn eval(&mut self, x: &[f64]) -> Result<(f64, Self::Eval), String>;
    fn normal(&mut self, x: &[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String>;
    /// Called after every accepted cycle; false stops the fit there.
    fn accepted(&mut self, _cycle: &LsqCycle<Self::Eval>) -> bool {
        true
    }
}

/// One accepted cycle of `hessian_lsq`.
#[derive(Debug, Clone)]
pub struct LsqCycle<E> {
    pub chisq: f64,
    /// Largest λ used so far.
    pub lambda: f64,
    /// Relative χ² change of this cycle.
    pub delta: f64,
    pub svd_zeros: usize,
    /// Terms with no derivative this cycle, held at their values (GSAS-II "ouch #1").
    pub dropped: usize,
    pub eval: E,
}

#[derive(Debug, Clone)]
pub struct Lsq<E> {
    pub x: Vec<f64>,
    /// (Jᵀ W J)⁺ from the Hessian at the start of the last cycle, zero for `no_effect` terms;
    /// multiply by GOF² for the covariance.
    pub bmat: Vec<Vec<f64>>,
    /// Terms without effect at the solution.
    pub no_effect: Vec<usize>,
    /// Terms that carry a singular direction of the final Hessian.
    pub singular: Vec<usize>,
    pub cycles: Vec<LsqCycle<E>>,
    pub converged: bool,
    /// λ passed 10 without an accepted step (GSAS-II "ouch #4"); `x` is the last accepted.
    pub aborted: bool,
    /// `Problem::accepted` asked to stop.
    pub cancelled: bool,
    /// Change of `x` in the last accepted cycle (GSAS-II `Lastshft`); empty when none was accepted.
    pub last_shift: Vec<f64>,
}

/// Eigen-decomposition of a symmetric matrix by cyclic Jacobi rotations: (values, vectors as
/// columns `v[i][k]`).
pub(crate) fn sym_eigen(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut m = a.to_vec();
    let mut v: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect()).collect();
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| m[i][j] * m[i][j]).sum();
        let diag: f64 = (0..n).map(|i| m[i][i] * m[i][i]).sum();
        if off <= 1e-30 * diag.max(f64::MIN_POSITIVE) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if m[p][q] == 0.0 {
                    continue;
                }
                let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in m.iter_mut() {
                    let (mkp, mkq) = (row[p], row[q]);
                    row[p] = c * mkp - s * mkq;
                    row[q] = s * mkp + c * mkq;
                }
                let (lo, hi) = m.split_at_mut(q);
                for (mpk, mqk) in lo[p].iter_mut().zip(hi[0].iter_mut()) {
                    let (a, b) = (*mpk, *mqk);
                    *mpk = c * a - s * b;
                    *mqk = s * a + c * b;
                }
                for row in v.iter_mut() {
                    let (vp, vq) = (row[p], row[q]);
                    row[p] = c * vp - s * vq;
                    row[q] = s * vp + c * vq;
                }
            }
        }
    }
    ((0..n).map(|i| m[i][i]).collect(), v)
}

/// GSAS-II `pinv`: Moore–Penrose inverse of a symmetric matrix, singular values below
/// `rcond` × the largest set to zero. Returns the inverse and the null-space vectors.
fn pinv(a: &[Vec<f64>], rcond: f64) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let n = a.len();
    let (vals, vecs) = sym_eigen(a);
    let cutoff = rcond * vals.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let mut inv = vec![vec![0.0; n]; n];
    let mut null = Vec::new();
    for (k, &l) in vals.iter().enumerate() {
        if l.abs() > cutoff {
            for i in 0..n {
                for j in 0..n {
                    inv[i][j] += vecs[i][k] * vecs[j][k] / l;
                }
            }
        } else {
            null.push((0..n).map(|i| vecs[i][k]).collect());
        }
    }
    (inv, null)
}

/// Rows and columns `keep` of `amat`, normalised by sqrt(diag), and their sqrt(diag).
fn normalised(amat: &[Vec<f64>], keep: &[usize]) -> (Vec<Vec<f64>>, Vec<f64>) {
    let adiag: Vec<f64> = keep.iter().map(|&i| amat[i][i].sqrt()).collect();
    let anorm = keep
        .iter()
        .enumerate()
        .map(|(a, &i)| keep.iter().enumerate().map(|(b, &j)| amat[i][j] / (adiag[a] * adiag[b])).collect())
        .collect();
    (anorm, adiag)
}

/// GSAS-II `HessianLSQ` on `prob` from `x0`. A non-finite derivative is an error naming the
/// parameter; terms without effect and a singular final Hessian are reported in the result.
pub fn hessian_lsq<P: Problem>(prob: &mut P, x0: Vec<f64>, names: &[String], c: &Controls) -> Result<Lsq<P::Eval>, String> {
    let n = x0.len();
    if n == 0 {
        return Err("empty vary list".into());
    }
    let mut x = x0;
    let mut chisq = prob.eval(&x)?.0;
    let (mut lam, mut lam_max) = (0.0_f64, 0.0_f64);
    let mut cycles = Vec::new();
    let (mut converged, mut aborted, mut cancelled) = (false, false, false);
    let mut last_amat: Option<Vec<Vec<f64>>> = None;
    let mut last_shift = Vec::new();
    let mut icycle = 0;
    while icycle < c.max_cyc {
        let chisq0 = chisq;
        let (yvec, amat) = prob.normal(&x)?;
        if let Some(i) = (0..n).position(|i| !amat[i][i].is_finite()) {
            return Err(format!("derivative of {} is not finite", names[i]));
        }
        // "ouch #1": terms with sqrt(Amat_ii) < 1e-14 sit out this cycle (shift 0).
        let keep: Vec<usize> = (0..n).filter(|&i| amat[i][i].sqrt() >= 1e-14).collect();
        if keep.is_empty() {
            return Err("no varied parameter has an effect".into());
        }
        let (anorm, adiag) = normalised(&amat, &keep);
        let ynorm: Vec<f64> = keep.iter().zip(&adiag).map(|(&i, d)| yvec[i] / d).collect();
        let dropped = n - keep.len();
        last_amat = Some(amat);
        let mut chitol = c.ftol;
        let accepted = loop {
            lam_max = lam_max.max(lam);
            let alam: Vec<Vec<f64>> = anorm
                .iter()
                .enumerate()
                .map(|(i, row)| row.iter().enumerate().map(|(j, v)| if i == j { v * (1.0 + lam) } else { *v }).collect())
                .collect();
            let (ainv, null) = pinv(&alam, c.xtol);
            let mut x1 = x.clone();
            for (a, &i) in keep.iter().enumerate() {
                x1[i] += ainv[a].iter().zip(&ynorm).map(|(p, q)| p * q).sum::<f64>() / adiag[a];
            }
            // A step to values without a pattern (a negative metric, say) is a divergent one.
            let trial = prob.eval(&x1).ok().filter(|(chisq1, _)| *chisq1 <= chisq0 * (1.0 + chitol));
            let Some((chisq1, eval)) = trial else {
                lam = if lam == 0.0 { 10f64.powi(c.lamda) } else { lam * 10.0 };
                if lam > 10.0 {
                    break None;
                }
                chitol *= 2.0;
                continue;
            };
            last_shift = x1.iter().zip(&x).map(|(a, b)| a - b).collect();
            x = x1;
            lam /= 10.0;
            break Some((chisq1, eval, null.len()));
        };
        let Some((chisq1, eval, svd_zeros)) = accepted else {
            aborted = true;
            break;
        };
        let delta = (chisq0 - chisq1) / chisq0;
        cycles.push(LsqCycle { chisq: chisq1, lambda: lam_max, delta, svd_zeros, dropped, eval });
        chisq = chisq1;
        if delta < c.ftol {
            converged = true;
            break;
        }
        if !prob.accepted(&cycles[cycles.len() - 1]) {
            cancelled = true;
            break;
        }
        icycle += 1;
    }
    // Covariance from the Hessian at the start of the last cycle (AmatAll), as HessianLSQ.
    let amat = match last_amat {
        Some(a) => a,
        None => prob.normal(&x)?.1,
    };
    if let Some(i) = (0..n).position(|i| !amat[i][i].is_finite()) {
        return Err(format!("derivative of {} is not finite", names[i]));
    }
    let (keep, no_effect): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| amat[i][i].sqrt() >= 1e-14);
    let (anorm, adiag) = normalised(&amat, &keep);
    let (binv, null) = pinv(&anorm, c.xtol);
    let singular = (0..keep.len()).filter(|&a| null.iter().any(|v| v[a].abs() > 0.1)).map(|a| keep[a]).collect();
    let mut bmat = vec![vec![0.0; n]; n];
    for (a, &i) in keep.iter().enumerate() {
        for (b, &j) in keep.iter().enumerate() {
            bmat[i][j] = binv[a][b] / (adiag[a] * adiag[b]);
        }
    }
    Ok(Lsq { x, bmat, no_effect, singular, cycles, converged, aborted, cancelled, last_shift })
}

/// Agreement after one accepted cycle.
#[derive(Debug, Clone)]
pub struct Cycle {
    pub cycle: usize,
    pub chisq: f64,
    pub rwp: f64,
    pub rp: f64,
    pub gof: f64,
    /// Largest λ used so far.
    pub lambda: f64,
    /// Relative χ² change of this cycle.
    pub delta: f64,
    pub svd_zeros: usize,
    /// Terms with no derivative this cycle, held at their values (GSAS-II "ouch #1").
    pub dropped: usize,
}

/// A parameter that followed from the refined values through the constraints.
#[derive(Debug, Clone)]
pub struct Dependent {
    pub name: String,
    pub value: f64,
    pub sigma: f64,
    /// ∂value/∂(refined value): (index into `Fit::names`, derivative).
    pub gradient: Vec<(usize, f64)>,
}

#[derive(Debug, Clone)]
pub struct Fit {
    /// The independent values: vary-list parameters and generated `::constr` terms.
    pub names: Vec<String>,
    pub values: Vec<f64>,
    pub sigma: Vec<f64>,
    pub covariance: Vec<Vec<f64>>,
    pub dependent: Vec<Dependent>,
    /// Constraints that were ignored, revised or converted.
    pub warnings: Vec<String>,
    /// Refined values without effect at the solution (σ 0) and those in a singular direction of
    /// the final Hessian (σ from the pseudo-inverse).
    pub no_effect: Vec<String>,
    pub singular: Vec<String>,
    pub cycles: Vec<Cycle>,
    pub chisq: f64,
    /// Rwp and Rp in percent.
    pub rwp: f64,
    pub rp: f64,
    pub gof: f64,
    pub converged: bool,
    /// λ passed 10 without an accepted step (GSAS-II "ouch #4"); values are the last accepted.
    pub aborted: bool,
    /// The cycle callback stopped the fit.
    pub cancelled: bool,
    pub nobs: usize,
    pub ycalc: Vec<f64>,
    /// Largest |shift|/σ of the last accepted cycle (GSAS-II "Max shft/sig"); NaN when no cycle was
    /// accepted.
    pub max_shift_esd: f64,
}

impl Fit {
    /// Derivative of parameter `name` with respect to the refined values; None when it did not
    /// move in this fit.
    pub fn gradient(&self, name: &str) -> Option<Vec<(usize, f64)>> {
        match self.names.iter().position(|n| n == name) {
            Some(i) => Some(vec![(i, 1.0)]),
            None => self.dependent.iter().find(|d| d.name == name).map(|d| d.gradient.clone()),
        }
    }

    /// σ of a quantity with derivatives `g` with respect to the refined values: sqrt(g·C·gᵀ).
    pub fn propagate(&self, g: &[(usize, f64)]) -> f64 {
        let var: f64 = g.iter().flat_map(|&(i, a)| g.iter().map(move |&(j, b)| a * b * self.covariance[i][j])).sum();
        var.max(0.0).sqrt()
    }
}

#[derive(Debug, Clone)]
pub struct Agreement {
    pub chisq: f64,
    pub rwp: f64,
    pub rp: f64,
    pub ycalc: Vec<f64>,
}

/// χ², Rwp = sqrt(χ²/Σw·yo²) and Rp = Σ|yo−yc|/Σyo (percent), as GSAS-II.
pub fn agreement(fwd: &mut Forward, project: &Project, obs: &Observed) -> Result<Agreement, String> {
    let ycalc = fwd.calc(project)?.ycalc;
    let (mut chisq, mut sum_wyo, mut abs_d, mut sum_yo) = (0.0, 0.0, 0.0, 0.0);
    for ((&yo, &w), &yc) in obs.y.iter().zip(&obs.w).zip(&ycalc) {
        let d = yo - yc;
        chisq += w * d * d;
        sum_wyo += w * yo * yo;
        abs_d += d.abs();
        sum_yo += yo;
    }
    if !chisq.is_finite() {
        return Err("χ² is not finite".into());
    }
    Ok(Agreement { chisq, rwp: 100.0 * (chisq / sum_wyo).sqrt(), rp: 100.0 * abs_d / sum_yo, ycalc })
}

/// A project, its constrained vary list and the observed pattern as a `Problem`.
struct ProjectProblem<'a> {
    base: &'a Project,
    map: &'a ConstraintMap,
    obs: &'a Observed,
    fwd: &'a mut Forward,
    /// Le Bail mode: the phases with fixed intensities get new ones at every Hessian, as GSAS-II
    /// calls `GetFobsSq` there.
    extract: bool,
    n: usize,
    done: usize,
    on_cycle: &'a mut dyn FnMut(&Cycle) -> bool,
}

impl ProjectProblem<'_> {
    fn at(&self, x: &[f64]) -> Result<Project, String> {
        let mut p = self.base.clone();
        self.map.apply(&mut p, x)?;
        Ok(p)
    }
}

impl Problem for ProjectProblem<'_> {
    type Eval = Agreement;

    fn eval(&mut self, x: &[f64]) -> Result<(f64, Agreement), String> {
        let p = self.at(x)?;
        let a = agreement(self.fwd, &p, self.obs)?;
        Ok((a.chisq, a))
    }

    fn normal(&mut self, x: &[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
        let p = self.at(x)?;
        let jac = jacobian(self.fwd, &p, &self.map.parameters())?;
        if self.extract {
            reextract(self.fwd, &p, self.obs)?;
        }
        let _clock = crate::prof::span(crate::prof::Part::Normal);
        let columns = self.map.columns(&jac.columns);
        let obs = self.obs;
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
        let r: Vec<f64> = obs.y.iter().zip(&obs.w).zip(&jac.ycalc).map(|((yo, w), yc)| w * (yo - yc)).collect();
        let weighted: Vec<Vec<f64>> =
            columns.iter().map(|c| c.iter().zip(&obs.w).map(|(d, w)| d * w).collect()).collect();
        let yvec = columns.iter().map(|c| dot(c, &r)).collect();
        let amat = weighted.iter().map(|wc| columns.iter().map(|c| dot(wc, c)).collect()).collect();
        Ok((yvec, amat))
    }

    fn accepted(&mut self, cycle: &LsqCycle<Agreement>) -> bool {
        self.done += 1;
        (self.on_cycle)(&cycle_row(cycle, self.done - 1, self.obs.y.len(), self.n))
    }
}

/// One Le Bail extraction into the phases whose intensities are fixed.
pub(crate) fn reextract(fwd: &mut Forward, project: &Project, obs: &Observed) -> Result<(), String> {
    for (i, f2) in fwd.extract(project, &obs.y)?.into_iter().enumerate() {
        if fwd.is_fixed(i) {
            fwd.fix_intensities(i, Some(f2))?;
        }
    }
    Ok(())
}

fn gof(chisq: f64, nobs: usize, n: usize) -> f64 {
    (chisq / (nobs as f64 - n as f64)).sqrt()
}

fn cycle_row(c: &LsqCycle<Agreement>, cycle: usize, nobs: usize, n: usize) -> Cycle {
    Cycle {
        cycle,
        chisq: c.chisq,
        rwp: c.eval.rwp,
        rp: c.eval.rp,
        gof: gof(c.chisq, nobs, n),
        lambda: c.lambda,
        delta: c.delta,
        svd_zeros: c.svd_zeros,
        dropped: c.dropped,
    }
}

/// [`refine`] that fails, naming the parameters, when a refined value has no effect or the final
/// Hessian is singular. `project` is unchanged on an error.
pub fn fit(project: &mut Project, obs: &Observed, vary: &[ParamId], c: &Controls) -> Result<Fit, String> {
    let mut p = project.clone();
    let f = refine(&mut p, obs, vary, c, &mut |_| true)?;
    if !f.no_effect.is_empty() {
        return Err(format!("{} has no effect at the solution", f.no_effect.join(", ")));
    }
    if !f.singular.is_empty() {
        return Err(format!("singular vary list: no unique solution for {}", f.singular.join(", ")));
    }
    *project = p;
    Ok(f)
}

/// Refine `vary` on `project` under its constraints against `obs`, as GSAS-II `HessianLSQ` with
/// `Controls`, and return the independent values, σ = sqrt(diag(B))·GOF, the covariance B·GOF²
/// (RefineCore l.402-403) and the dependent parameters. As in GSAS-II, values without effect and
/// singular directions do not fail the fit; they are listed in the result. `on_cycle` sees every
/// accepted cycle but the converging one and stops the fit with false.
/// On return `project` holds the last accepted values; on an error it is unchanged.
pub fn refine(
    project: &mut Project,
    obs: &Observed,
    vary: &[ParamId],
    c: &Controls,
    on_cycle: &mut dyn FnMut(&Cycle) -> bool,
) -> Result<Fit, String> {
    let mut fwd = Forward::new(project, obs.x.clone())?;
    refine_in(&mut fwd, project, obs, vary, c, false, on_cycle)
}

/// [`refine`] on a forward model that the caller keeps: its reflection lists and any intensities
/// fixed by a Le Bail extraction stay. With `extract` those intensities are extracted again at
/// every cycle and once more at the end, as GSAS-II does in a refinement with Le Bail phases; the
/// agreement reported is that of the last pattern calculated before the final extraction.
pub fn refine_in(
    fwd: &mut Forward,
    project: &mut Project,
    obs: &Observed,
    vary: &[ParamId],
    c: &Controls,
    extract: bool,
    on_cycle: &mut dyn FnMut(&Cycle) -> bool,
) -> Result<Fit, String> {
    let _clock = crate::prof::span(crate::prof::Part::Refine);
    let map = ConstraintMap::new(project, vary)?;
    let names: Vec<String> = map.independent.iter().map(|i| i.name.clone()).collect();
    let n = names.len();
    let nobs = obs.y.len();
    let mut prob = ProjectProblem { base: project, map: &map, obs, fwd: &mut *fwd, extract, n, done: 0, on_cycle };
    let out = hessian_lsq(&mut prob, map.start(), &names, c)?;
    let mut fitted = project.clone();
    map.apply(&mut fitted, &out.x)?;
    let current = agreement(fwd, &fitted, obs)?;
    if extract {
        reextract(fwd, &fitted, obs)?;
    }
    let g = gof(current.chisq, nobs, n);
    let covariance: Vec<Vec<f64>> = out.bmat.iter().map(|row| row.iter().map(|b| b * g * g).collect()).collect();
    let sigma: Vec<f64> = (0..n).map(|i| covariance[i][i].sqrt()).collect();
    if let Some(i) = sigma.iter().position(|s| !s.is_finite()) {
        return Err(format!("σ of {} is not finite", names[i]));
    }
    let dependent = map.dependents(&out.x, &covariance);
    *project = fitted;
    let cycles = out.cycles.iter().enumerate().map(|(i, c)| cycle_row(c, i, nobs, n)).collect();
    let named = |idx: &[usize]| idx.iter().map(|&i| names[i].clone()).collect::<Vec<_>>();
    let (no_effect, singular) = (named(&out.no_effect), named(&out.singular));
    let max_shift_esd = match out.last_shift.is_empty() {
        true => f64::NAN,
        false => out.last_shift.iter().zip(&sigma).filter(|(_, s)| **s > 0.0).map(|(d, s)| (d / s).abs()).fold(0.0, f64::max),
    };
    Ok(Fit {
        max_shift_esd,
        names,
        values: out.x,
        sigma,
        covariance,
        dependent,
        warnings: map.warnings,
        no_effect,
        singular,
        cycles,
        chisq: current.chisq,
        rwp: current.rwp,
        rp: current.rp,
        gof: g,
        converged: out.converged,
        aborted: out.aborted,
        cancelled: out.cancelled,
        nobs,
        ycalc: current.ycalc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinv_inverts_and_finds_the_null_space() {
        let a = vec![vec![4.0, 1.0, 0.5], vec![1.0, 3.0, 0.2], vec![0.5, 0.2, 2.0]];
        let (inv, null) = pinv(&a, 1e-6);
        assert!(null.is_empty());
        for (i, row) in a.iter().enumerate() {
            for j in 0..3 {
                let e: f64 = row.iter().zip(&inv).map(|(x, r)| x * r[j]).sum();
                assert!((e - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12, "A·A⁺ [{i}][{j}] = {e}");
            }
        }
        let s = vec![vec![1.0, 1.0], vec![1.0, 1.0]];
        let (_, null) = pinv(&s, 1e-6);
        assert_eq!(null.len(), 1);
        assert!((null[0][0].abs() - 0.5f64.sqrt()).abs() < 1e-12);
    }

    /// Rosenbrock residuals r = (10 (x₂ − x₁²), 1 − x₁, 0.1) as y_obs − y_calc with unit
    /// weights; the constant third residual keeps χ²_min = 0.01 > 0, as with real data, so the
    /// relative-change test can converge. From (−1.2, 1) the full Gauss–Newton step lands at
    /// (1, −3.84) with χ² 2343 > 24.2.
    struct Rosenbrock {
        flip: bool,
    }

    impl Problem for Rosenbrock {
        type Eval = ();

        fn eval(&mut self, x: &[f64]) -> Result<(f64, ()), String> {
            let r = [10.0 * (x[1] - x[0] * x[0]), 1.0 - x[0]];
            Ok((r[0] * r[0] + r[1] * r[1] + 0.01, ()))
        }

        fn normal(&mut self, x: &[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
            let r = [10.0 * (x[1] - x[0] * x[0]), 1.0 - x[0]];
            // ∂y_calc/∂x = −∂r/∂x.
            let j = [[20.0 * x[0], -10.0], [1.0, 0.0]];
            let sign = if self.flip { -1.0 } else { 1.0 };
            let yvec = (0..2).map(|k| sign * (j[0][k] * r[0] + j[1][k] * r[1])).collect();
            let amat = (0..2).map(|a| (0..2).map(|b| j[0][a] * j[0][b] + j[1][a] * j[1][b]).collect()).collect();
            Ok((yvec, amat))
        }
    }

    fn names() -> Vec<String> {
        vec!["x1".into(), "x2".into()]
    }

    #[test]
    fn lambda_rises_after_a_divergent_step_and_falls_after_success() {
        let c = Controls { max_cyc: 50, ftol: 1e-8, ..Controls::default() };
        let out = hessian_lsq(&mut Rosenbrock { flip: false }, vec![-1.2, 1.0], &names(), &c).unwrap();
        let first = &out.cycles[0];
        assert!(first.lambda >= 1e-3, "first step must be damped, λ = {}", first.lambda);
        assert!(first.chisq < 24.21, "damped step accepted with lower χ²: {}", first.chisq);
        assert!(out.converged && !out.aborted);
        assert!((out.x[0] - 1.0).abs() < 1e-6 && (out.x[1] - 1.0).abs() < 1e-6, "minimum (1, 1): {:?}", out.x);
    }

    /// Rosenbrock whose pattern does not exist below x₂ = 0, where the first full step lands.
    struct Bounded(Rosenbrock);

    impl Problem for Bounded {
        type Eval = ();

        fn eval(&mut self, x: &[f64]) -> Result<(f64, ()), String> {
            if x[1] < 0.0 {
                return Err("no pattern".into());
            }
            self.0.eval(x)
        }

        fn normal(&mut self, x: &[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
            self.0.normal(x)
        }
    }

    #[test]
    fn step_without_a_pattern_is_damped() {
        let c = Controls { max_cyc: 50, ftol: 1e-8, ..Controls::default() };
        let out = hessian_lsq(&mut Bounded(Rosenbrock { flip: false }), vec![-1.2, 1.0], &names(), &c).unwrap();
        assert!(out.converged && (out.x[0] - 1.0).abs() < 1e-6 && (out.x[1] - 1.0).abs() < 1e-6, "{:?}", out.x);
        let e = hessian_lsq(&mut Bounded(Rosenbrock { flip: false }), vec![-1.2, -1.0], &names(), &c).unwrap_err();
        assert_eq!(e, "no pattern", "a start without a pattern is an error");
    }

    #[test]
    fn uphill_normal_equations_abort_with_the_start_values() {
        let c = Controls { max_cyc: 5, ..Controls::default() };
        let out = hessian_lsq(&mut Rosenbrock { flip: true }, vec![-1.2, 1.0], &names(), &c).unwrap();
        assert!(out.aborted && out.cycles.is_empty(), "every step goes uphill: {} cycles", out.cycles.len());
        assert_eq!(out.x, vec![-1.2, 1.0]);
    }
}
