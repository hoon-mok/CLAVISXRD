// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Refinement recipes: an ordered list of stages, each one least-squares run with its blocks of
//! parameters varied. `hydrate_default` is the list `tools/golden/make_golden_refine.py` runs in
//! GSAS-II.

use serde::{Deserialize, Serialize};

use crate::refine::cages::{check_groups, guest_uiso, guests, host, occupancy, Occupancy};
use crate::refine::constraints::ConstraintMap;
use crate::refine::forward::Forward;
use crate::refine::lsq::{agreement, refine, Controls, Cycle, Fit, Observed};
use crate::refine::model::{laue_ties, CageGroup, Project};
use crate::refine::params::{site_basis, Inst, ParamId};
use crate::refine::quant::{weight_fractions, WeightRow};

/// Grid of the lattice scan: start cell × 0.980 to 1.020 in steps of 0.001.
const SCAN: std::ops::RangeInclusive<i32> = -20..=20;
/// Relative drop in Rwp that counts as a better cell, above rounding.
const BETTER: f64 = 1e-9;
const LATTICE_SCAN: &str = "lattice_scan";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub name: String,
    pub blocks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    /// Empty for a checked routine (`identify`, `quantify`, `structure`), which has its own order.
    #[serde(default)]
    pub stages: Vec<Stage>,
    pub max_cycles: usize,
    /// Settings of a checked routine; absent takes its defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<crate::refine::routines::Options>,
    /// The last stage repeats until Rwp moves by less than this (percentage points) twice in a row.
    #[serde(default = "stop_drwp")]
    pub stop_drwp: f64,
    /// Most runs of the last stage.
    #[serde(default = "max_loops")]
    pub max_loops: usize,
}

fn stop_drwp() -> f64 {
    0.002
}

fn max_loops() -> usize {
    12
}

pub fn hydrate_default() -> Recipe {
    let stage = |name: &str, blocks: &[&str]| Stage { name: name.into(), blocks: blocks.iter().map(|b| b.to_string()).collect() };
    let one = |name: &str| stage(name, &[name]);
    Recipe {
        name: "hydrate_default".into(),
        stages: vec![
            stage("background", &["background", "hist_scale"]),
            one("hist_scale"),
            one("phase_scales"),
            one(LATTICE_SCAN),
            // The lattice before Zero and the widths: with the cell still off they absorb the
            // peak-position error.
            stage("cells_start", &["cells"]),
            stage("zero", &["Zero"]),
            one("W"),
            one("X"),
            one("U"),
            one("Y"),
            one("V"),
            one("cells"),
            one("guest_occ"),
            one("guest_uiso"),
            one("host_o"),
            stage(
                "final",
                &["background", "phase_scales", "Zero", "U", "V", "W", "X", "Y", "cells", "guest_occ", "guest_uiso", "host_o"],
            ),
        ],
        max_cycles: 20,
        options: None,
        stop_drwp: stop_drwp(),
        max_loops: max_loops(),
    }
}

/// The parameters of `blocks`, as the golden generator's flags. `name@p` keeps a per-phase block
/// to phase index p, `guest_occ@p/SC` or `guest_uiso@p/SC` a guest block to one cage, and
/// `guest_occ@p/LC/N2` to one guest of a cage that several share. `guest_origin` and `guest_rot`
/// (same forms) are the place and the turn of the guests' rigid bodies.
pub fn vary_list(project: &Project, blocks: &[String]) -> Result<Vec<ParamId>, String> {
    let mut v = Vec::new();
    for block in blocks {
        let (base, only, cage) = match block.split_once('@') {
            Some((b, rest)) => {
                let (p, cage) = match rest.split_once('/') {
                    Some((p, c)) => (p, Some(c)),
                    None => (rest, None),
                };
                let p: usize = p.parse().ok().filter(|p| *p < project.phases.len()).ok_or_else(|| format!("block {block:?}: no such phase"))?;
                (b, Some(p), cage)
            }
            None => (block.as_str(), None, None),
        };
        let target = cage.map(|c| c.split_once('/').map_or((c, None), |(c, g)| (c, Some(g))));
        let named = |g: &CageGroup, p: usize| target.is_some_and(|(c, guest)| g.phase == project.phases[p].name && g.cage == c && guest.is_none_or(|n| g.guest.as_deref() == Some(n)));
        if target.is_some() && !(only.is_some_and(|p| project.cages.iter().any(|g| named(g, p))) && matches!(base, "guest_occ" | "guest_uiso" | "guest_origin" | "guest_rot")) {
            return Err(format!("block {block:?}: no such cage group"));
        }
        // Atoms of the cage (and guest) the block names, or every atom when it names none.
        let in_cage = |p: usize, i: usize| -> bool {
            target.is_none() || project.cages.iter().any(|g| named(g, p) && g.atoms.contains(&project.phases[p].atoms[i].label))
        };
        // A cage marked full with one guest alone in it holds θ = 1: its occupancy is not refined.
        let filled = |p: usize, i: usize| -> bool {
            let ph = &project.phases[p];
            project.cages.iter().any(|g| {
                g.full && g.phase == ph.name && g.atoms.contains(&ph.atoms[i].label) && !project.cages.iter().any(|o| !std::ptr::eq(o, g) && o.phase == g.phase && o.cage == g.cage)
            })
        };
        let phases = || project.phases.iter().enumerate().filter(move |(p, _)| only.is_none_or(|o| o == *p));
        match base {
            "background" | "hist_scale" | "bkg_peaks" if only.is_some() => return Err(format!("block {block:?} is not per phase")),
            "background" => v.extend((0..project.histogram.background.coeffs.len()).map(ParamId::Back)),
            "bkg_peaks" => {
                v.extend((0..project.histogram.background.peaks.len()).flat_map(|n| (0..4).map(move |k| ParamId::BkPk(n, k))))
            }
            "hist_scale" => v.push(ParamId::HistScale),
            "phase_scales" | LATTICE_SCAN => v.extend(phases().map(|(p, _)| ParamId::PhaseScale(p))),
            "size" => v.extend(phases().map(|(p, _)| ParamId::Size(p))),
            "mustrain" => v.extend(phases().map(|(p, _)| ParamId::Mustrain(p))),
            "lgmix" => v.extend(phases().map(|(p, _)| ParamId::MustrainMix(p))),
            "size_mix" => v.extend(phases().map(|(p, _)| ParamId::SizeMix(p))),
            "cells" => {
                for (p, ph) in phases() {
                    v.extend(laue_ties(ph.laue()?, &ph.cell).free.into_iter().map(|i| ParamId::A(p, i)));
                }
            }
            // host_o is host_x and host_u together.
            "guest_occ" | "guest_uiso" | "host_o" | "host_x" | "host_u" => {
                for (p, ph) in phases() {
                    let iso = |i: &usize| ph.atoms[*i].adp == "I";
                    match base {
                        "guest_occ" => v.extend(guests(project, p)?.into_iter().filter(|&i| in_cage(p, i) && !filled(p, i)).map(|i| ParamId::Frac(p, i))),
                        "guest_uiso" => v.extend(guest_uiso(project, p)?.into_iter().filter(|&i| in_cage(p, i)).map(|i| ParamId::Uiso(p, i))),
                        _ => {
                            let (o, h) = host(project, p)?;
                            if base != "host_u" {
                                for &i in &o {
                                    v.extend(project.free_coordinates(p, i)?.into_iter().map(|k| ParamId::Pos(p, i, k)));
                                }
                            }
                            if base != "host_x" && o.iter().any(iso) {
                                v.extend(o.into_iter().chain(h).filter(iso).map(|i| ParamId::Uiso(p, i)));
                            }
                        }
                    }
                }
            }
            // The rigid bodies of guests: every atom of the body lies in a cage group the block names.
            "guest_origin" | "guest_rot" => {
                for (p, ph) in phases() {
                    let ops = crate::symmetry::space_group(&ph.space_group).ok_or_else(|| format!("phase {}: unknown space group", ph.name))?.full_ops();
                    for (b, body) in ph.bodies.iter().enumerate() {
                        let grouped = |l: &String| project.cages.iter().any(|g| g.phase == ph.name && g.atoms.contains(l) && (target.is_none() || named(g, p)));
                        if !body.atoms.iter().all(grouped) {
                            continue;
                        }
                        let special = site_basis(&ops, body.origin).len() < 3;
                        let axes = body.turn_axes();
                        if base == "guest_rot" {
                            // A linear molecule on a special position: its symmetry copies make the
                            // two turns one, and no pattern tells them apart. It stays.
                            if !(special && axes.len() < 3) {
                                v.extend(axes.into_iter().map(|k| ParamId::RbRot(p, b, k)));
                            }
                        } else if !special {
                            // On a special position the symmetry copies cancel the slope: it stays.
                            v.extend((0..3).map(|k| ParamId::RbOrigin(p, b, k)));
                        }
                    }
                }
            }
            other => match Inst::from_key(other).filter(|_| only.is_none()) {
                Some(k) => v.push(ParamId::Inst(k)),
                None => return Err(format!("unknown block {block:?}")),
            },
        }
    }
    Ok(v)
}

/// What the progress callback sees; returning false stops the run there.
#[derive(Debug)]
pub enum Progress<'a> {
    Cycle { stage: &'a str, cycle: &'a Cycle },
    /// A point of the lattice scan was fitted.
    Scan { phase: &'a str, factor: f64, rwp: f64 },
    Stage(&'a StageRow),
    /// A checked routine starts part `index` of `of` (from 1); `accepted` is what it has so far.
    Step { name: &'a str, index: usize, of: usize, accepted: Option<Accepted<'a>> },
    /// A stage of a checked routine was accepted: the values the routine now stands on.
    Kept(Accepted<'a>),
}

/// The values a checked routine has accepted so far, with the fit of its last accepted call.
#[derive(Debug, Clone, Copy)]
pub struct Accepted<'a> {
    pub project: &'a Project,
    pub fit: &'a Fit,
    pub stages: &'a [StageRow],
}

#[derive(Debug, Clone, Serialize)]
pub struct StageRow {
    pub stage: String,
    pub blocks: Vec<String>,
    /// Refined values: vary-list parameters and generated `::constr` terms.
    pub vary: Vec<String>,
    pub rwp: f64,
    pub gof: f64,
    pub chisq: f64,
    pub cycles: usize,
    pub converged: bool,
    pub aborted: bool,
    pub no_effect: Vec<String>,
    pub singular: Vec<String>,
    /// Lattice scan only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scan: Vec<ScanRow>,
    /// Checked routines only: what the acceptance gates made of the stage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check: Option<StageCheck>,
}

/// Outcome of a stage that ran as a transaction (see `engine`).
#[derive(Debug, Clone, Serialize)]
pub struct StageCheck {
    /// At least one call passed the gates; its values are kept.
    pub accepted: bool,
    /// Two consecutive calls changed nothing: the stage has settled.
    pub strict: bool,
    /// Least-squares calls made.
    pub attempts: usize,
    /// Why the last call was undone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<crate::refine::gates::Reject>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanRow {
    pub phase: String,
    /// Factor on a, b and c with the lowest Rwp.
    pub best: f64,
    pub factors: Vec<f64>,
    /// Infinite where the fit failed.
    pub rwp: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct Run {
    pub stages: Vec<StageRow>,
    /// The last stage's fit.
    pub fit: Fit,
    pub occupancy: Occupancy,
    pub weight_fractions: Vec<WeightRow>,
    /// The last stage converged with every refined value determined, and the stop rule was met.
    pub converged: bool,
    pub cancelled: bool,
}

struct Runner<'a, 'b> {
    project: Project,
    obs: &'a Observed,
    controls: Controls,
    stages: Vec<StageRow>,
    last: Option<Fit>,
    cancelled: bool,
    progress: &'a mut (dyn FnMut(&Progress) -> bool + 'b),
}

impl Runner<'_, '_> {
    /// Whether `vary` has anything left to refine under the constraints.
    fn refinable(&self, vary: &[ParamId]) -> Result<bool, String> {
        Ok(!ConstraintMap::new(&self.project, vary)?.independent.is_empty())
    }

    /// One stage; false when nothing can be refined in this project.
    fn stage(&mut self, name: &str, blocks: &[String], scan: Vec<ScanRow>) -> Result<bool, String> {
        let vary = vary_list(&self.project, blocks)?;
        if !self.refinable(&vary).map_err(|e| format!("stage {name}: {e}"))? {
            return Ok(false);
        }
        let progress = &mut *self.progress;
        let fit = refine(&mut self.project, self.obs, &vary, &self.controls, &mut |cycle| {
            progress(&Progress::Cycle { stage: name, cycle })
        })
        .map_err(|e| format!("stage {name}: {e}"))?;
        let row = StageRow {
            stage: name.into(),
            blocks: blocks.to_vec(),
            vary: fit.names.clone(),
            rwp: fit.rwp,
            gof: fit.gof,
            chisq: fit.chisq,
            cycles: fit.cycles.len(),
            converged: fit.converged,
            aborted: fit.aborted,
            no_effect: fit.no_effect.clone(),
            singular: fit.singular.clone(),
            scan,
            check: None,
        };
        self.cancelled |= fit.cancelled;
        self.cancelled |= !(self.progress)(&Progress::Stage(&row));
        self.stages.push(row);
        self.last = Some(fit);
        Ok(true)
    }

    /// One phase at a time, in order: scale its start cell over the grid, refine the phase scales
    /// from their values before the scan, keep the factor with the lowest Rwp. The start cell stays
    /// unless another is better; with every scale held Rwp is taken without a fit.
    fn scan(&mut self) -> Result<Vec<ScanRow>, String> {
        let scales: Vec<ParamId> = (0..self.project.phases.len()).map(ParamId::PhaseScale).collect();
        let fit_scales = self.refinable(&scales)?;
        let mut rows = Vec::new();
        for p in 0..self.project.phases.len() {
            let scaled = |s: f64| -> Result<Project, String> {
                let mut q = self.project.clone();
                q.phases[p].cell[..3].iter_mut().for_each(|v| *v *= s);
                q.phases[p].place_bodies()?;
                Ok(q)
            };
            let (mut factors, mut rwp) = (Vec::new(), Vec::new());
            for k in SCAN {
                let factor = 1.0 + 0.001 * k as f64;
                let mut q = scaled(factor)?;
                let r = if fit_scales {
                    refine(&mut q, self.obs, &scales, &self.controls, &mut |_| true).map(|f| f.rwp)
                } else {
                    Forward::new(&q, self.obs.x.clone()).and_then(|mut f| agreement(&mut f, &q, self.obs)).map(|a| a.rwp)
                }
                .unwrap_or(f64::INFINITY);
                factors.push(factor);
                rwp.push(r);
                let phase = &self.project.phases[p].name;
                if !(self.progress)(&Progress::Scan { phase, factor, rwp: r }) {
                    self.cancelled = true;
                    return Ok(rows);
                }
            }
            let mut best = rwp.len() / 2;
            for i in 0..rwp.len() {
                if rwp[i] < rwp[best] * (1.0 - BETTER) {
                    best = i;
                }
            }
            if !rwp[best].is_finite() {
                return Err(format!("stage {LATTICE_SCAN}: no cell of phase {} could be fitted", self.project.phases[p].name));
            }
            let chosen = scaled(factors[best])?;
            rows.push(ScanRow { phase: self.project.phases[p].name.clone(), best: factors[best], factors, rwp });
            self.project = chosen;
        }
        Ok(rows)
    }
}

/// Run `recipe` on `project`, which must carry its constraints. `project` holds the refined values
/// on return, those of the last accepted cycle when the callback stopped the run; on an error it
/// is unchanged.
pub fn run(
    project: &mut Project,
    obs: &Observed,
    recipe: &Recipe,
    progress: &mut dyn FnMut(&Progress) -> bool,
) -> Result<Run, String> {
    check_groups(project)?;
    for s in &recipe.stages {
        vary_list(project, &s.blocks).map_err(|e| format!("stage {}: {e}", s.name))?;
    }
    let Some((last, first)) = recipe.stages.split_last() else {
        return Err("recipe without stages".into());
    };
    let controls = Controls { max_cyc: recipe.max_cycles, ..Controls::default() };
    let mut r = Runner { project: project.clone(), obs, controls, stages: Vec::new(), last: None, cancelled: false, progress };
    for s in first {
        let scan = if s.name == LATTICE_SCAN { r.scan()? } else { Vec::new() };
        if r.cancelled {
            break;
        }
        r.stage(&s.name, &s.blocks, scan)?;
        if r.cancelled {
            break;
        }
    }
    let (mut hits, mut prev) = (0, f64::NAN);
    for i in 1..=recipe.max_loops {
        if r.cancelled || hits >= 2 {
            break;
        }
        let name = if i == 1 { last.name.clone() } else { format!("{}#{i}", last.name) };
        if !r.stage(&name, &last.blocks, Vec::new())? {
            break;
        }
        let rwp = r.stages[r.stages.len() - 1].rwp;
        hits = if (prev - rwp).abs() < recipe.stop_drwp { hits + 1 } else { 0 };
        prev = rwp;
    }
    let cancelled = r.cancelled;
    let Some(fit) = r.last else {
        return Err(if cancelled { "cancelled before the first stage" } else { "nothing to refine" }.into());
    };
    let converged = !cancelled && hits >= 2 && fit.converged && fit.no_effect.is_empty() && fit.singular.is_empty();
    let occupancy = occupancy(&r.project, Some(&fit))?;
    let weight_fractions = weight_fractions(&r.project, Some(&fit))?;
    *project = r.project;
    Ok(Run { stages: r.stages, fit, occupancy, weight_fractions, converged, cancelled })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use crate::refine::constraints::ConstraintMap;
    use serde_json::Value;
    use std::path::PathBuf;

    const CASES: [&str; 8] = [
        "syn_si_ch4",
        "syn_two_phase",
        "ra01_ch4",
        "ra02_thf",
        "ra03_r22n2_si",
        "ra04_r22n2_sii",
        "ra05_xe_nh_sh",
        "tbpb_v1",
    ];

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(name)).unwrap()
    }

    fn json(name: &str) -> Value {
        serde_json::from_str(&file(name)).unwrap()
    }

    fn syn() -> (Project, Observed) {
        let p = Project::from_json(&file("syn_si_ch4/start.json")).unwrap();
        let d = expdata::parse(&file("syn_si_ch4/data.csv")).unwrap();
        let sigma = d.sigma.unwrap();
        (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
    }

    /// Stage list, cycles and every stage's refined values as GSAS-II ran them.
    #[test]
    fn stages_vary_what_gsas_varied() {
        for case in CASES {
            let start = json(&format!("{case}/start.json"));
            let r: Recipe = serde_json::from_value(start["recipe"].clone()).unwrap();
            assert_eq!(r, hydrate_default(), "{case}");
            let p = Project::from_json(&start.to_string()).unwrap();
            let golden = json(&format!("{case}/stages.json"));
            let mut compared = 0;
            for g in golden.as_array().unwrap() {
                let name = g["stage"].as_str().unwrap().split('#').next().unwrap();
                let s = r.stages.iter().find(|s| s.name == name).unwrap();
                let vary = vary_list(&p, &s.blocks).unwrap();
                let mut ours: Vec<String> = match vary.is_empty() {
                    true => vec![],
                    false => ConstraintMap::new(&p, &vary).unwrap().independent.into_iter().map(|i| i.name).collect(),
                };
                let mut theirs: Vec<String> =
                    g["vary"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().replace("::dA", "::A")).collect();
                ours.sort();
                theirs.sort();
                assert_eq!(ours, theirs, "{case} {name}");
                compared += 1;
            }
            println!("{case}: {compared} stages");
        }
    }

    /// True θ_SC = 0.80 and θ_LC = 0.95.
    #[test]
    fn synthetic_si_recovers_the_occupancies() {
        let (mut p, obs) = syn();
        let t = std::time::Instant::now();
        let mut cycles = 0;
        let run = run(&mut p, &obs, &hydrate_default(), &mut |e| {
            cycles += matches!(e, Progress::Cycle { .. }) as usize;
            true
        })
        .unwrap();
        println!("{:.1?}, {cycles} cycles reported", t.elapsed());
        let golden = json("syn_si_ch4/stages.json");
        for (s, g) in run.stages.iter().zip(golden.as_array().unwrap()) {
            println!("{:13} Rwp {:8.4} GSAS-II {:8.4}  GOF {:.3} cycles {} vary {}", s.stage, s.rwp, g["Rwp"].as_f64().unwrap(), s.gof, s.cycles, s.vary.len());
        }
        for c in &run.occupancy.cages {
            println!("{} θ = {:.4} ± {:.4}", c.cage, c.theta, c.sigma.unwrap());
        }
        let h = &run.occupancy.hydration[0];
        println!("hydration number {:.3} ± {:.3}", h.number, h.sigma.unwrap());
        assert!(run.converged && !run.cancelled);
        for (c, truth) in run.occupancy.cages.iter().zip([0.80, 0.95]) {
            let (d, s) = (c.theta - truth, c.sigma.unwrap());
            assert!(d.abs() <= 2.0 * s, "{}: {} ± {s}, true {truth}", c.cage, c.theta);
        }
        let truth = 46.0 / (2.0 * 0.8 + 6.0 * 0.95);
        assert!((h.number - truth).abs() <= 2.0 * h.sigma.unwrap(), "{h:?}");
    }

    /// The run stops at the cycle or stage the callback says, keeps the values reached and reports
    /// cancelled.
    #[test]
    fn cancel_stops_between_cycles_and_stages() {
        let (start, obs) = syn();
        let mut p = start.clone();
        let r = run(&mut p, &obs, &hydrate_default(), &mut |e| !matches!(e, Progress::Stage(s) if s.stage == "hist_scale")).unwrap();
        assert!(r.cancelled && !r.converged);
        assert_eq!(r.stages.len(), 2);
        assert_ne!(p.histogram.scale, start.histogram.scale);

        let mut p = start.clone();
        let mut seen = 0;
        let r = run(&mut p, &obs, &hydrate_default(), &mut |e| {
            seen += matches!(e, Progress::Cycle { .. }) as usize;
            seen == 0
        })
        .unwrap();
        assert!(r.cancelled && r.stages.len() == 1 && r.stages[0].cycles == 1 && !r.stages[0].converged, "{:?}", r.stages);

        let mut p = start.clone();
        let r = run(&mut p, &obs, &hydrate_default(), &mut |e| !matches!(e, Progress::Scan { .. })).unwrap();
        assert!(r.cancelled);
        assert_eq!(r.stages.last().unwrap().stage, "phase_scales");
        assert_eq!(p.phases[0].cell, start.phases[0].cell);
    }

    /// The stop rule counts two small steps in a row and never passes max_loops.
    #[test]
    fn last_stage_repeats_until_rwp_settles() {
        let (start, obs) = syn();
        let last = |drwp: f64, loops: usize| {
            let mut p = start.clone();
            let recipe = Recipe {
                stages: vec![Stage { name: "final".into(), blocks: vec!["background".into(), "hist_scale".into()] }],
                stop_drwp: drwp,
                max_loops: loops,
                ..hydrate_default()
            };
            run(&mut p, &obs, &recipe, &mut |_| true).unwrap()
        };
        let r = last(0.002, 12);
        assert_eq!(r.stages.iter().map(|s| s.stage.as_str()).collect::<Vec<_>>(), ["final", "final#2", "final#3"]);
        assert!(r.converged);
        let r = last(0.0, 4);
        assert_eq!(r.stages.len(), 4);
        assert!(!r.converged);
    }

    #[test]
    fn bad_recipes_are_errors_and_leave_the_project() {
        let (start, obs) = syn();
        let check = |edit: &dyn Fn(&mut Project, &mut Recipe), want: &str| {
            let (mut p, mut r) = (start.clone(), hydrate_default());
            edit(&mut p, &mut r);
            // As text: NaN is not equal to itself.
            let before = format!("{p:?}");
            let e = run(&mut p, &obs, &r, &mut |_| true).expect_err(want);
            println!("{e}");
            assert!(e.contains(want), "{e}");
            assert_eq!(format!("{p:?}"), before);
        };
        check(&|_, r| r.stages.clear(), "without stages");
        check(&|_, r| r.stages[3].blocks = vec!["nope".into()], "stage lattice_scan: unknown block \"nope\"");
        check(&|p, _| p.phases[0].framework = Some("sX".into()), "unknown framework \"sX\"");
        check(&|p, _| p.histogram.instrument.zero = f64::NAN, "stage hist_scale: no varied parameter has an effect");
    }
}
