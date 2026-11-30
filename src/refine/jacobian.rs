// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Column set and analytic terms after GSAS-II 5.10.3 `GSASIIstrMath.getPowderProfileDerv` and
// `GSASIIpwd.getBackgroundDerv` (UChicago Argonne, LLC; see NOTICE).

//! ∂y_calc/∂p for a vary list: analytic for scales, background and peak-position terms,
//! central differences for the rest.

use crate::prof::Part;
use crate::refine::forward::{background, Forward, PosParam, SCALE_FLOOR};
use crate::refine::model::Project;
use crate::refine::params::{Inst, ParamId};

/// y_calc at the current values and one ∂y_calc/∂p column per vary-list entry.
#[derive(Debug, Clone)]
pub struct Jacobian {
    pub ycalc: Vec<f64>,
    pub columns: Vec<Vec<f64>>,
}

/// Central-difference step for `id` at value `v`: lattice 1e-6 relative, xyz 1e-5,
/// occupancy 1e-4, U 1e-5, body rotation 0.01°, profile and sample-broadening terms 1e-6 relative.
///
/// Profile terms use 1e-6, not 1e-4: the pattern is piecewise in the widths (each peak's
/// window and quadrature order change in steps), and a 1e-4 step on ra01 crosses such a step
/// and puts the U column 33 % off GSAS-II's analytic value; at 1e-5 and below it agrees to 6e-4.
pub fn step(id: ParamId, v: f64) -> f64 {
    let rel = |r: f64| if v == 0.0 { r } else { r * v.abs() };
    match id {
        ParamId::A(..) => rel(1e-6),
        ParamId::Pos(..) | ParamId::RbOrigin(..) => 1e-5,
        ParamId::RbRot(..) => 0.01,
        ParamId::Frac(..) => 1e-4,
        ParamId::Uiso(..) | ParamId::Uij(..) => 1e-5,
        _ => rel(1e-6),
    }
}

fn pos_param(id: ParamId) -> Option<PosParam> {
    match id {
        ParamId::Inst(Inst::Zero) => Some(PosParam::Zero),
        ParamId::Shift => Some(PosParam::Shift),
        ParamId::DisplaceX => Some(PosParam::DisplaceX),
        ParamId::DisplaceY => Some(PosParam::DisplaceY),
        _ => None,
    }
}

/// Jacobian of the forward model for `vary`. Structure factors stay cached across columns that
/// do not touch a phase's cell or atoms.
pub fn jacobian(fwd: &mut Forward, project: &Project, vary: &[ParamId]) -> Result<Jacobian, String> {
    let _clock = crate::prof::span(Part::Jacobian);
    let n = fwd.x.len();
    let mut shift: Vec<(PosParam, Vec<f64>)> =
        vary.iter().filter_map(|&id| pos_param(id)).map(|p| (p, vec![0.0; n])).collect();
    let parts = fwd.evaluate(project, &mut shift)?;
    let mut ycalc = parts.ybkg.clone();
    for yp in &parts.phases {
        ycalc.iter_mut().zip(yp).for_each(|(a, b)| *a += b);
    }
    let h = &project.histogram;
    // A scale at its floor keeps a live column, so its phase can come back.
    let ratio = |y: &[f64], s: f64| -> Vec<f64> { y.iter().map(|v| v / s.max(SCALE_FLOOR)).collect() };
    let mut columns = Vec::with_capacity(vary.len());
    for &id in vary {
        project.get(id)?;
        let col = match id {
            ParamId::HistScale => ratio(&ycalc.iter().zip(&parts.ybkg).map(|(y, b)| y - b).collect::<Vec<_>>(), h.scale),
            ParamId::PhaseScale(p) => ratio(&parts.phases[p], project.phases[p].scale),
            ParamId::Back(k) => {
                let mut unit = vec![0.0; h.background.coeffs.len()];
                unit[k] = 1.0;
                background(&unit, &fwd.x)
            }
            _ => match pos_param(id) {
                Some(p) => shift.iter().find(|(q, _)| *q == p).expect("collected above").1.clone(),
                None => numeric(fwd, project, id)?,
            },
        };
        columns.push(col);
    }
    // Leave the structure-factor cache on the unperturbed model.
    fwd.calc(project)?;
    Ok(Jacobian { ycalc, columns })
}

/// Relative change of y_calc that is rounding, not effect.
const ROUNDING: f64 = 1e-12;

/// Central difference; zero when the whole pattern moves by rounding only, as for the terms of a
/// phase whose scale is at its floor.
fn numeric(fwd: &mut Forward, project: &Project, id: ParamId) -> Result<Vec<f64>, String> {
    let _clock = crate::prof::span(match id {
        ParamId::Pos(..) => Part::NumPos,
        ParamId::Frac(..) => Part::NumFrac,
        ParamId::Uiso(..) => Part::NumUiso,
        ParamId::Uij(..) => Part::NumUij,
        ParamId::A(..) => Part::NumCell,
        ParamId::Size(_) | ParamId::Mustrain(_) | ParamId::SizeMix(_) | ParamId::MustrainMix(_) => Part::NumSample,
        ParamId::BkPk(..) => Part::NumBkPk,
        ParamId::RbOrigin(..) | ParamId::RbRot(..) => Part::NumBody,
        _ => Part::NumInst,
    });
    let v = project.get(id)?;
    let dv = step(id, v);
    let mut p = project.clone();
    p.set(id, v + dv)?;
    let up = fwd.calc(&p)?.ycalc;
    p.set(id, v - dv)?;
    let down = fwd.calc(&p)?.ycalc;
    if up.iter().zip(&down).all(|(a, b)| (a - b).abs() <= ROUNDING * a.abs().max(b.abs())) {
        return Ok(vec![0.0; up.len()]);
    }
    Ok(up.iter().zip(&down).map(|(a, b)| (a - b) / (2.0 * dv)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn fixture(case: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(case)
    }

    fn project(case: &str) -> Project {
        Project::from_json(&std::fs::read_to_string(fixture(case).join("start.json")).unwrap()).unwrap()
    }

    /// Header and columns of a CSV.
    fn csv(path: &Path) -> (Vec<String>, Vec<Vec<f64>>) {
        let text = std::fs::read_to_string(path).unwrap();
        let mut lines = text.lines();
        let head: Vec<String> = lines.next().unwrap().split(',').map(str::to_string).collect();
        let mut cols = vec![Vec::new(); head.len()];
        for line in lines.filter(|l| !l.is_empty()) {
            for (c, v) in cols.iter_mut().zip(line.split(',')) {
                c.push(v.parse::<f64>().unwrap());
            }
        }
        (head, cols)
    }

    fn grid(p: &Project, case: &str) -> Vec<f64> {
        let (_, cols) = csv(&fixture(case).join("forward.csv"));
        let [lo, hi] = p.histogram.limits;
        cols[0].iter().copied().filter(|&x| x >= lo && x <= hi).collect()
    }

    /// ‖a − b‖ / ‖b‖.
    fn rel(a: &[f64], b: &[f64]) -> f64 {
        let num: f64 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
        let den: f64 = b.iter().map(|y| y * y).sum();
        (num / den).sqrt()
    }

    /// Plain central difference over the whole pattern with step `dv`.
    fn fd(fwd: &mut Forward, p: &Project, id: ParamId, dv: f64) -> Vec<f64> {
        let v = p.get(id).unwrap();
        let mut q = p.clone();
        q.set(id, v + dv).unwrap();
        let up = fwd.calc(&q).unwrap().ycalc;
        q.set(id, v - dv).unwrap();
        let down = fwd.calc(&q).unwrap().ycalc;
        up.iter().zip(&down).map(|(a, b)| (a - b) / (2.0 * dv)).collect()
    }

    #[test]
    fn analytic_columns_match_finite_differences() {
        let mut p = project("syn_si_ch4");
        // Non-zero displacement so its column is not trivially zero.
        if p.histogram.bragg_brentano() {
            p.histogram.displacement.shift = 30.0;
        } else {
            p.histogram.displacement.displace_x = 30.0;
        }
        let x = grid(&p, "syn_si_ch4");
        let mut fwd = Forward::new(&p, x).unwrap();
        let disp = if p.histogram.bragg_brentano() { ParamId::Shift } else { ParamId::DisplaceX };
        let checks = [
            (ParamId::HistScale, 1e-6 * p.histogram.scale),
            (ParamId::PhaseScale(0), 1e-6 * p.phases[0].scale),
            (ParamId::Back(0), 1.0),
            (ParamId::Back(3), 1.0),
            (ParamId::Inst(Inst::Zero), 1e-5),
            (disp, 1e-2),
        ];
        let vary: Vec<ParamId> = checks.iter().map(|c| c.0).collect();
        let j = jacobian(&mut fwd, &p, &vary).unwrap();
        for ((id, dv), col) in checks.iter().zip(&j.columns) {
            let r = rel(col, &fd(&mut fwd, &p, *id, *dv));
            println!("{:12} analytic vs FD rel = {r:.2e}", id.name());
            assert!(r < 1e-5, "{}: analytic vs finite difference {r:e}", id.name());
        }
    }

    #[test]
    fn wrong_sign_fails() {
        let p = project("syn_si_ch4");
        let mut fwd = Forward::new(&p, grid(&p, "syn_si_ch4")).unwrap();
        let j = jacobian(&mut fwd, &p, &[ParamId::Inst(Inst::Zero)]).unwrap();
        let flipped: Vec<f64> = j.columns[0].iter().map(|v| -v).collect();
        assert!(rel(&flipped, &fd(&mut fwd, &p, ParamId::Inst(Inst::Zero), 1e-5)) > 1.0);
    }

    /// GSAS-II `dervRefine` columns that are approximations, so the Jacobian is checked against
    /// GSAS-II's own central difference instead: cubic and hexagonal A0 keep only the h² term
    /// (`cellVaryDerv`, GSASIIstrMath.py:4280), and Zero and displacement leave out how the
    /// corrections and widths move with 2θ (0.35 % on ra01).
    fn approximate_in_gsas(name: &str) -> bool {
        cell_term(name) || name.ends_with("Zero") || name.contains("Displace") || name.ends_with("Shift")
    }

    /// `p::A0` .. `p::A5`.
    fn cell_term(name: &str) -> bool {
        name.split("::").nth(1).is_some_and(|k| k.len() == 2 && k.starts_with('A') && k[1..].parse::<u8>().is_ok())
    }

    /// The step `make_golden_refine.py` used for GSAS-II's central difference of `name`.
    fn gsas_step(name: &str, v: f64) -> f64 {
        let rel = |r: f64| if v == 0.0 { r } else { r * v.abs() };
        if cell_term(name) {
            rel(1e-3)
        } else if name.contains("::dA") || name.contains("AU") {
            1e-4
        } else if name.contains("Afrac") {
            1e-3
        } else if name.ends_with("Zero") {
            1e-2
        } else if name.contains("Displace") || name.ends_with("Shift") {
            100.0
        } else if name.contains(":Back;") {
            1.0
        } else {
            rel(1e-2)
        }
    }

    #[test]
    fn spot_columns_match_gsas() {
        let dir = fixture("ra01_ch4");
        if !dir.join("derv.csv").is_file() {
            eprintln!("skipped: {} absent", dir.join("derv.csv").display());
            return;
        }
        let (head, analytic) = csv(&dir.join("derv.csv"));
        let (fd_head, fd_cols) = csv(&dir.join("derv_fd.csv"));
        let p = project("ra01_ch4");
        let mut fwd = Forward::new(&p, analytic[0].clone()).unwrap();
        let vary: Vec<ParamId> = head[1..].iter().map(|n| ParamId::parse(n).unwrap()).collect();
        let j = jacobian(&mut fwd, &p, &vary).unwrap();
        let mut off: Vec<(String, f64)> = Vec::new();
        for (k, name) in head[1..].iter().enumerate() {
            let r_an = rel(&j.columns[k], &analytic[k + 1]);
            // Same model, same step: our difference against GSAS-II's. A Laue-tied A0 moves its
            // ties in both (`set` here, the `+tied` column there).
            let fd_name = if fd_head.contains(&format!("{name}+tied")) { format!("{name}+tied") } else { name.clone() };
            let gsas_fd = &fd_cols[fd_head.iter().position(|h| *h == fd_name).unwrap()];
            let id = vary[k];
            let ours_fd = fd(&mut fwd, &p, id, gsas_step(name, p.get(id).unwrap()));
            let r_fd = rel(&ours_fd, gsas_fd);
            let approx = approximate_in_gsas(name);
            // Where dervRefine cannot judge the Jacobian, it must equal a small-step difference of
            // the model that the line above ties to GSAS-II's.
            let r_self = if approx {
                let small = match id {
                    ParamId::Inst(Inst::Zero) => 1e-5,
                    ParamId::Shift | ParamId::DisplaceX | ParamId::DisplaceY => 1e-2,
                    _ => step(id, p.get(id).unwrap()),
                };
                rel(&j.columns[k], &fd(&mut fwd, &p, id, small))
            } else {
                0.0
            };
            println!(
                "{name:18} J vs dervRefine {r_an:.2e}{}  same-step difference {r_fd:.2e}  J vs small-step difference {r_self:.2e}",
                if approx { " (approx)" } else { "         " }
            );
            if r_fd > 1e-3 || r_self > 1e-4 || (!approx && r_an > 1e-3) {
                off.push((name.clone(), r_fd.max(r_self).max(if approx { 0.0 } else { r_an })));
            }
        }
        assert!(off.is_empty(), "columns off GSAS-II by more than 1e-3: {off:?}");
    }
}
