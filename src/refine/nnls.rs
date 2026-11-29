// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The scale start and the Σ = 1 constraint follow the lab's GSAS-II driver script 0.2.0 (`steps.py` `_nnls_scales`,
// `_phase_scale_sum`; J. Mok and co-workers). The solver is the active-set method of Lawson and
// Hanson, Solving Least Squares Problems (1974), chapter 23.

//! Start values of the phase scales by weighted non-negative least squares.
//!
//! Le Bail scales carry no phase ratio, and a wrong ratio can trap the scale refinement: the lab script
//! reports a sH : ice ratio of 1 : 7 where the data say 1 : 85. The observation minus the background
//! is therefore fitted by each phase's pattern at unit scale, with no scale allowed below zero.

use serde::Serialize;

use crate::refine::forward::Forward;
use crate::refine::lsq::Observed;
use crate::refine::model::{Constraint, Project};
use crate::refine::params::ParamId;

/// Smallest phase scale the start leaves, so that an absent phase can still come back.
pub const SCALE_START_FLOOR: f64 = 1e-6;

/// Solve the dense system `a·x = b` by elimination with partial pivoting; None when singular.
pub(crate) fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[p][k].abs() < 1e-300 {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        for i in k + 1..n {
            let f = a[i][k] / a[k][k];
            for j in k..n {
                a[i][j] -= f * a[k][j];
            }
            b[i] -= f * b[k];
        }
    }
    for k in (0..n).rev() {
        b[k] = (b[k] - (k + 1..n).map(|j| a[k][j] * b[j]).sum::<f64>()) / a[k][k];
    }
    Some(b)
}

/// The x ≥ 0 that minimises |A x − b|², from the normal equations G = AᵀA and h = Aᵀb.
pub fn nnls(g: &[Vec<f64>], h: &[f64]) -> Vec<f64> {
    let n = h.len();
    let mut x = vec![0.0; n];
    let mut free = vec![false; n];
    let scale = h.iter().fold(0.0_f64, |m, v| m.max(v.abs())).max(f64::MIN_POSITIVE);
    for _ in 0..3 * n.max(1) {
        let w: Vec<f64> = (0..n).map(|i| h[i] - (0..n).map(|j| g[i][j] * x[j]).sum::<f64>()).collect();
        let Some(j) = (0..n).filter(|&i| !free[i] && w[i] > 1e-12 * scale).max_by(|&a, &b| w[a].total_cmp(&w[b])) else {
            break;
        };
        free[j] = true;
        loop {
            let idx: Vec<usize> = (0..n).filter(|&i| free[i]).collect();
            let sub = idx.iter().map(|&i| idx.iter().map(|&k| g[i][k]).collect()).collect();
            let Some(s) = solve(sub, idx.iter().map(|&i| h[i]).collect()) else {
                // The new column adds nothing the others do not: leave it out.
                free[j] = false;
                break;
            };
            if s.iter().all(|v| *v > 0.0) {
                idx.iter().zip(&s).for_each(|(&i, v)| x[i] = *v);
                break;
            }
            let alpha = idx.iter().zip(&s).filter(|(_, v)| **v <= 0.0).map(|(&i, v)| x[i] / (x[i] - v)).fold(f64::INFINITY, f64::min);
            for (&i, v) in idx.iter().zip(&s) {
                x[i] += alpha * (v - x[i]);
                if x[i] <= 1e-14 * scale {
                    x[i] = 0.0;
                    free[i] = false;
                }
            }
        }
    }
    x
}

/// What the scale start found and did.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ScaleStart {
    /// Scale of each phase's unit pattern from the fit, before normalisation.
    pub raw: Vec<f64>,
    /// False when the fit found no positive scale; the project is then unchanged.
    pub adopted: bool,
    pub hist_scale: f64,
    pub phase_scales: Vec<f64>,
}

/// Add Σ (phase scales) = 1 when the project has several phases and no such equation yet, after
/// moving the sum of the scales into the histogram scale. With it the histogram scale and the
/// phase scales can be refined together.
pub fn constrain_scale_sum(project: &mut Project) -> Result<bool, String> {
    let vars: Vec<String> = (0..project.phases.len()).map(|p| ParamId::PhaseScale(p).name()).collect();
    if vars.len() < 2 || project.constraints.iter().any(|c| c.kind == "equation" && vars.iter().all(|v| c.vars.contains(v))) {
        return Ok(false);
    }
    let total: f64 = project.phases.iter().map(|ph| ph.scale).sum();
    if !(total > 0.0) {
        return Err("no positive phase scale to start from".into());
    }
    project.phases.iter_mut().for_each(|ph| ph.scale /= total);
    project.histogram.scale *= total;
    project.constraints.push(Constraint { kind: "equation".into(), mults: vec![1.0; vars.len()], vars, total: Some(1.0) });
    Ok(true)
}

/// Fit the observation minus the background by the phases' patterns at unit scale, and set the
/// histogram scale to the sum and the phase scales to their shares (at least 1e-6).
pub fn scale_start(project: &mut Project, obs: &Observed) -> Result<ScaleStart, String> {
    let mut unit = project.clone();
    unit.histogram.scale = 1.0;
    unit.phases.iter_mut().for_each(|ph| ph.scale = 1.0);
    let parts = Forward::new(&unit, obs.x.clone())?.evaluate(&unit, &mut [])?;
    let n = parts.phases.len();
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).zip(&obs.w).map(|((p, q), w)| p * q * w).sum() };
    let target: Vec<f64> = obs.y.iter().zip(&parts.ybkg).map(|(y, b)| y - b).collect();
    let g: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| dot(&parts.phases[i], &parts.phases[j])).collect()).collect();
    let h: Vec<f64> = (0..n).map(|i| dot(&parts.phases[i], &target)).collect();
    if h.iter().chain(g.iter().flatten()).any(|v| !v.is_finite()) {
        return Err("the scale start met a pattern that is not finite".into());
    }
    let raw = nnls(&g, &h);
    let total: f64 = raw.iter().sum();
    if !(total > 0.0) {
        return Ok(ScaleStart { raw, ..ScaleStart::default() });
    }
    let phase_scales: Vec<f64> = raw.iter().map(|s| (s / total).max(SCALE_START_FLOOR)).collect();
    project.histogram.scale = total;
    project.phases.iter_mut().zip(&phase_scales).for_each(|(ph, s)| ph.scale = *s);
    Ok(ScaleStart { raw, adopted: true, hist_scale: total, phase_scales })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use std::path::PathBuf;

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/robust").join(name)).unwrap()
    }

    fn truth() -> (Project, Observed) {
        let p = Project::from_json(&file("truth.json")).unwrap();
        let d = expdata::parse(&file("data.csv")).unwrap();
        let sigma = d.sigma.unwrap();
        (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
    }

    #[test]
    fn nnls_matches_the_free_solution_and_clamps_at_zero() {
        // A = [[1, 0], [0, 1], [1, 1]]: G = AᵀA, h = Aᵀb.
        let g = vec![vec![2.0, 1.0], vec![1.0, 2.0]];
        let free = nnls(&g, &[4.0, 5.0]);
        assert!((free[0] - 1.0).abs() < 1e-12 && (free[1] - 2.0).abs() < 1e-12, "{free:?}");
        // b = (-1, 2, 0): the free solution has x0 < 0, so x0 = 0 and x1 = h1/G11.
        let clamped = nnls(&g, &[-1.0, 2.0]);
        assert_eq!(clamped[0], 0.0);
        assert!((clamped[1] - 1.0).abs() < 1e-12, "{clamped:?}");
        // Two equal columns: one of them carries the fit, the other stays at zero.
        let twin = nnls(&[vec![1.0, 1.0], vec![1.0, 1.0]], &[3.0, 3.0]);
        assert!((twin[0] + twin[1] - 3.0).abs() < 1e-12 && twin.iter().all(|v| *v >= 0.0), "{twin:?}");
        assert_eq!(nnls(&g, &[-1.0, -2.0]), [0.0, 0.0]);
    }

    /// Phase scales 100 times off in opposite directions are back within 5 % before any
    /// least-squares cycle, and a phase that is not in the pattern ends at the floor.
    #[test]
    fn nnls_scale_start_recovers_a_mix_from_scales_far_off() {
        let (truth, obs) = truth();
        let want: Vec<f64> = truth.phases.iter().map(|ph| ph.scale * truth.histogram.scale).collect();
        let mut p = truth.clone();
        p.phases[0].scale *= 100.0;
        p.phases[1].scale /= 100.0;
        p.histogram.scale = 1.0;
        let s = scale_start(&mut p, &obs).unwrap();
        let got: Vec<f64> = p.phases.iter().map(|ph| ph.scale * p.histogram.scale).collect();
        println!("raw {:?}, products {got:?}, simulated {want:?}", s.raw);
        assert!(s.adopted && (p.phases.iter().map(|ph| ph.scale).sum::<f64>() - 1.0).abs() < 1e-9);
        for (g, w) in got.iter().zip(&want) {
            assert!((g / w - 1.0).abs() < 0.05, "{g} vs {w}");
        }
        assert!(constrain_scale_sum(&mut p).unwrap());
        assert!(!constrain_scale_sum(&mut p).unwrap(), "added once");
        let eq = p.constraints.last().unwrap();
        assert_eq!((eq.vars.as_slice(), eq.total), (["0:0:Scale".to_string(), "1:0:Scale".to_string()].as_slice(), Some(1.0)));

        // The pattern of the first phase alone: the second phase gets the floor.
        let mut alone = truth.clone();
        alone.phases[1].scale = 0.0;
        let y = Forward::new(&alone, obs.x.clone()).unwrap().calc(&alone).unwrap().ycalc;
        let single = Observed::from_sigma(obs.x.clone(), y.clone(), &y.iter().map(|v| v.max(1.0).sqrt()).collect::<Vec<_>>());
        let mut q = truth.clone();
        let s = scale_start(&mut q, &single).unwrap();
        println!("absent phase: raw {:?}", s.raw);
        assert_eq!(q.phases[1].scale, SCALE_START_FLOOR);
        assert!((q.phases[0].scale * q.histogram.scale / want[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn nnls_scale_start_leaves_the_project_when_nothing_fits() {
        let (truth, obs) = truth();
        let bkg = Forward::new(&truth, obs.x.clone()).unwrap().calc(&truth).unwrap().ybkg;
        // Below the background everywhere: no positive scale helps.
        let below: Vec<f64> = bkg.iter().map(|b| b - 50.0).collect();
        let none = Observed::from_sigma(obs.x.clone(), below, &vec![1.0; obs.x.len()]);
        let mut p = truth.clone();
        let s = scale_start(&mut p, &none).unwrap();
        assert!(!s.adopted && p == truth);
        let mut one = truth.clone();
        one.phases.truncate(1);
        one.cages.retain(|c| c.phase == one.phases[0].name);
        assert!(!constrain_scale_sum(&mut one).unwrap(), "one phase needs no equation");
    }
}
