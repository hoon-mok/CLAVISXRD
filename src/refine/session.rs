// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Fits kept by handle for the browser: create from a project JSON, run a recipe, read the result.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::Serialize;

use crate::refine::cages::{occupancy, Occupancy};
use crate::refine::forward::{d_from_a, peak_position, run_reflections, Forward};
use crate::refine::lsq::{agreement, Fit, Observed};
use crate::refine::model::{cell_to_a, Histogram, LastFit, Project, RefinedValue};
use crate::refine::quant::{weight_fractions, WeightRow};
use crate::refine::recipe::{run, Accepted, Progress, Recipe, Run, StageCheck, StageRow};
use crate::refine::routines::{run_routine, Checked, Options, Purpose};

/// Largest number of fits kept; the oldest goes first.
pub const MAX_FITS: usize = 8;
/// Largest number of fitted points, and largest estimated reflection count of one phase.
pub(crate) const MAX_POINTS: usize = 200_000;
const MAX_REFL: f64 = 2.0e6;

struct Job {
    project: RefCell<Project>,
    obs: Observed,
    run: RefCell<Option<Run>>,
    /// What the last run reported, when it was a checked routine.
    checked: RefCell<Option<Checked>>,
    running: Cell<bool>,
    cancel: Cell<bool>,
}

type Fits = Vec<(u32, Rc<Job>)>;

thread_local! {
    /// (next handle, [(handle, fit)] with the newest last).
    static FITS: RefCell<(u32, Fits)> = const { RefCell::new((1, Vec::new())) };
}

fn job(handle: u32) -> Result<Rc<Job>, String> {
    FITS.with(|s| s.borrow().1.iter().find(|(h, _)| *h == handle).map(|(_, j)| j.clone()))
        .ok_or_else(|| format!("unknown fit handle {handle}"))
}

/// `e` with the JSON key it stopped at, unless serde names the field itself.
fn named(text: &str, e: &serde_json::Error) -> String {
    let before: usize = text.split_inclusive('\n').take(e.line().saturating_sub(1)).map(str::len).sum();
    let end = (before + e.column()).min(text.len());
    let seen = String::from_utf8_lossy(&text.as_bytes()[..end]);
    let mut key = None;
    let mut parts = seen.split('"').peekable();
    parts.next();
    while let Some(name) = parts.next() {
        if parts.next().is_some_and(|after| after.trim_start().starts_with(':')) {
            key = Some(name.to_string());
        }
    }
    match key {
        Some(k) if !e.to_string().contains('`') => format!("field {k:?}: {e}"),
        _ => e.to_string(),
    }
}

/// The points of `histogram.data.points` inside the limits. Without σ the weights are Poisson,
/// σ = sqrt(max(I, 1)).
pub(crate) fn observed(h: &Histogram) -> Result<Observed, String> {
    let p = h.data.points.as_ref().ok_or("histogram.data.points is missing: the fit needs two_theta and intensity")?;
    let n = p.two_theta.len();
    if p.intensity.len() != n || p.sigma.as_ref().is_some_and(|s| s.len() != n) {
        return Err("histogram.data.points: two_theta, intensity and sigma differ in length".into());
    }
    let (mut x, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for i in (0..n).filter(|&i| (h.limits[0]..=h.limits[1]).contains(&p.two_theta[i])) {
        let sigma = p.sigma.as_ref().map_or(p.intensity[i].max(1.0).sqrt(), |s| s[i]);
        if sigma.is_nan() || sigma <= 0.0 {
            return Err(format!("histogram.data.points.sigma must be positive (point {})", i + 1));
        }
        x.push(p.two_theta[i]);
        y.push(p.intensity[i]);
        s.push(sigma);
    }
    if x.len() < 2 || x.len() > MAX_POINTS {
        return Err(format!("histogram.limits hold {} points of histogram.data.points; 2 to {MAX_POINTS} can be fitted", x.len()));
    }
    Ok(Observed::from_sigma(x, y, &s))
}

/// Keep the fit described by a `clavisxrd.project/v1` JSON with its pattern in
/// `histogram.data.points`, after one evaluation of its model.
pub fn create(project_json: &str) -> Result<u32, String> {
    let (project, obs) = load(project_json)?;
    agreement(&mut Forward::new(&project, obs.x.clone())?, &project, &obs)?;
    let job = Job {
        project: RefCell::new(project),
        obs,
        run: RefCell::new(None),
        checked: RefCell::new(None),
        running: Cell::new(false),
        cancel: Cell::new(false),
    };
    Ok(FITS.with(|store| {
        let mut store = store.borrow_mut();
        let handle = store.0;
        store.0 = store.0.wrapping_add(1).max(1);
        if store.1.len() >= MAX_FITS {
            store.1.remove(0);
        }
        store.1.push((handle, Rc::new(job)));
        handle
    }))
}

/// The project of a `clavisxrd.project/v1` JSON and its pattern, checked as a session needs them.
pub(crate) fn load(project_json: &str) -> Result<(Project, Observed), String> {
    let project = project(project_json)?;
    let obs = observed(&project.histogram)?;
    Ok((project, obs))
}

/// The project of a `clavisxrd.project/v1` JSON, checked as a session needs it, without its pattern.
pub(crate) fn project(project_json: &str) -> Result<Project, String> {
    if let Err(e) = serde_json::from_str::<Project>(project_json) {
        return Err(format!("project JSON: {}", named(project_json, &e)));
    }
    let project = Project::from_json(project_json)?;
    let h = &project.histogram;
    let (lam, tof) = (h.instrument.lam, h.instrument.tof.is_some());
    if !tof && !(0.1..5.0).contains(&lam) {
        return Err(format!("histogram.instrument.lam {lam} Å is out of range"));
    }
    if !(0.0 < h.limits[0] && h.limits[0] < h.limits[1] && (tof || h.limits[1] < 180.0)) {
        return Err(format!("histogram.limits must satisfy 0 < low < high{}", if tof { "" } else { " < 180" }));
    }
    let d_min = h.d_min();
    for ph in &project.phases {
        let n = 4.0 / 3.0 * std::f64::consts::PI * ph.structure()?.cell.volume() / d_min.powi(3);
        if n > MAX_REFL {
            return Err(format!("phase {}: cell of about {n:.1e} reflections (limit {MAX_REFL:.0e})", ph.name));
        }
    }
    Ok(project)
}

/// One accepted cycle, scan point or stage, as the progress callback receives it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Cycle { stage: String, cycle: usize, rwp: f64, gof: f64 },
    Scan { phase: String, factor: f64, rwp: f64 },
    Stage {
        stage: String,
        rwp: f64,
        gof: f64,
        cycles: usize,
        converged: bool,
        /// Checked routines: whether the stage was kept, whether it settled, and its calls.
        #[serde(skip_serializing_if = "Option::is_none")]
        check: Option<StageCheck>,
    },
    /// A checked routine starts part `index` of `of`.
    Step { name: String, index: usize, of: usize },
    /// What a checked routine has accepted so far, as a result; sent after a `step`.
    Curves { result: Box<FitResult> },
}

impl From<&Progress<'_>> for Event {
    fn from(p: &Progress) -> Self {
        match *p {
            Progress::Cycle { stage, cycle } => {
                Event::Cycle { stage: stage.into(), cycle: cycle.cycle, rwp: cycle.rwp, gof: cycle.gof }
            }
            Progress::Scan { phase, factor, rwp } => Event::Scan { phase: phase.into(), factor, rwp },
            Progress::Stage(r) => Event::Stage {
                stage: r.stage.clone(),
                rwp: r.rwp,
                gof: r.gof,
                cycles: r.cycles,
                converged: r.converged,
                check: r.check.clone(),
            },
            Progress::Step { name, index, of, .. } => Event::Step { name: name.into(), index, of },
            // Sent as `curves` by `start`, which builds the result.
            Progress::Kept(a) => Event::Step { name: "kept".into(), index: a.stages.len(), of: 0 },
        }
    }
}

/// A routine sends its accepted values as `curves` with every part and with every this many
/// accepted stages, so that a page that ends its worker to stop a run loses little.
const SNAPSHOT_EVERY: usize = 4;

/// Run a recipe from the fit's current values. `progress` sees every event and may call [`cancel`];
/// an error from it ends the run with that error. A cancelled run keeps its last accepted values, a
/// failed one those before it.
pub fn start(handle: u32, recipe_json: &str, progress: &mut dyn FnMut(Event) -> Result<(), String>) -> Result<FitResult, String> {
    let recipe: Recipe = serde_json::from_str(recipe_json).map_err(|e| format!("recipe JSON: {}", named(recipe_json, &e)))?;
    let job = job(handle)?;
    if job.running.replace(true) {
        return Err(format!("fit {handle} is already running"));
    }
    job.cancel.set(false);
    let mut project = job.project.borrow().clone();
    let mut failed = None;
    let mut kept = 0;
    let mut on_event = |p: &Progress| {
        // The first error of the callback ends the run; nothing is sent after it.
        if failed.is_some() {
            return false;
        }
        let state = match p {
            Progress::Kept(a) => {
                kept += 1;
                (kept % SNAPSHOT_EVERY == 1).then_some(a)
            }
            Progress::Step { accepted, .. } => {
                failed = progress(p.into()).err();
                accepted.as_ref()
            }
            _ => {
                failed = progress(p.into()).err();
                None
            }
        };
        if let (None, Some(a)) = (&failed, state) {
            // A snapshot that cannot be built is left out; the run goes on.
            if let Ok(result) = snapshot(a, &job.obs) {
                failed = progress(Event::Curves { result: Box::new(result) }).err();
            }
        }
        failed.is_none() && !job.cancel.get()
    };
    // A routine name with no stages of its own is a checked routine.
    let out = match Purpose::from_name(&recipe.name).filter(|_| recipe.stages.is_empty()) {
        Some(purpose) => {
            let options = Options { max_cycles: recipe.max_cycles, ..recipe.options.clone().unwrap_or_default() };
            run_routine(&mut project, &job.obs, purpose, &options, &mut on_event).map(|(run, checked)| (run, Some(checked)))
        }
        None => run(&mut project, &job.obs, &recipe, &mut on_event).map(|run| (run, None)),
    };
    job.running.set(false);
    if let Some(e) = failed {
        return Err(e);
    }
    let (out, checked) = out?;
    *job.project.borrow_mut() = project;
    *job.run.borrow_mut() = Some(out);
    *job.checked.borrow_mut() = checked;
    result(handle)
}

/// Stop the fit's run at its next cycle; callable from its progress callback.
pub fn cancel(handle: u32) -> Result<(), String> {
    job(handle)?.cancel.set(true);
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Parameter {
    pub name: String,
    pub value: f64,
    pub sigma: f64,
    /// False when it follows from the refined values through the constraints.
    pub refined: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Curves {
    pub two_theta: Vec<f64>,
    pub y_obs: Vec<f64>,
    pub y_calc: Vec<f64>,
    pub y_bkg: Vec<f64>,
    pub diff: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FitTick {
    pub hkl: [i32; 3],
    pub two_theta: f64,
    pub d: f64,
    pub mult: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PhaseTicks {
    pub phase: String,
    pub ticks: Vec<FitTick>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FitResult {
    /// The refined project without its observed points, with the last stage as `refine` and `last_fit`.
    pub project: Project,
    /// Values of the last stage.
    pub parameters: Vec<Parameter>,
    pub rwp: f64,
    pub rp: f64,
    pub gof: f64,
    /// Rwp / GOF, in percent: the Rwp a model without systematic error would reach.
    pub r_exp: f64,
    /// GOF², the reduced χ².
    pub chi2: f64,
    pub chisq: f64,
    pub nobs: usize,
    pub converged: bool,
    pub cancelled: bool,
    pub warnings: Vec<String>,
    /// Correlations of the values the last stage refined.
    pub correlation: Correlation,
    pub stages: Vec<StageRow>,
    pub occupancy: Occupancy,
    pub weight_fractions: Vec<WeightRow>,
    pub curves: Curves,
    pub ticks: Vec<PhaseTicks>,
    /// Status, held blocks, warnings and the background check of a checked routine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
}

/// The covariance of a stage scaled by its σ: 1 on the diagonal, between -1 and 1 elsewhere.
#[derive(Debug, Clone, Serialize)]
pub struct Correlation {
    pub names: Vec<String>,
    pub values: Vec<f64>,
    pub sigma: Vec<f64>,
    pub matrix: Vec<Vec<f64>>,
    /// How many values the stage refined; more than `names` when the matrix was cut.
    pub total: usize,
}

/// The largest correlation matrix a result carries.
pub const CORRELATION_MAX: usize = 200;

fn correlation(fit: &Fit) -> Correlation {
    let n = fit.names.len().min(CORRELATION_MAX);
    let matrix = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    let s = fit.sigma[i] * fit.sigma[j];
                    if i == j {
                        1.0
                    } else if s > 0.0 {
                        fit.covariance[i.min(j)][i.max(j)] / s
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    Correlation { names: fit.names[..n].to_vec(), values: fit.values[..n].to_vec(), sigma: fit.sigma[..n].to_vec(), matrix, total: fit.names.len() }
}

/// The result of the fit's last finished run.
pub fn result(handle: u32) -> Result<FitResult, String> {
    let job = job(handle)?;
    let run = job.run.borrow();
    let run = run.as_ref().ok_or_else(|| format!("fit {handle} has no finished run"))?;
    let checked = job.checked.borrow().clone();
    let project = job.project.borrow();
    build(&project, run, &job.obs, checked)
}

/// The accepted values of a running routine as a result that is neither converged nor checked.
fn snapshot(a: &Accepted, obs: &Observed) -> Result<FitResult, String> {
    let run = Run {
        stages: a.stages.to_vec(),
        fit: a.fit.clone(),
        occupancy: occupancy(a.project, Some(a.fit))?,
        weight_fractions: weight_fractions(a.project, Some(a.fit)).unwrap_or_default(),
        converged: false,
        cancelled: false,
    };
    build(a.project, &run, obs, None)
}

pub(crate) fn build(project: &Project, run: &Run, obs: &Observed, checked: Option<Checked>) -> Result<FitResult, String> {
    let fit = &run.fit;
    let mut project = project.clone();
    project.histogram.data.points = None;
    let refined = fit.names.iter().zip(&fit.values).zip(&fit.sigma).map(|((n, &value), &sigma)| Parameter {
        name: n.clone(),
        value,
        sigma,
        refined: true,
    });
    let tied = fit.dependent.iter().map(|d| Parameter { name: d.name.clone(), value: d.value, sigma: d.sigma, refined: false });
    let parameters: Vec<Parameter> = refined.chain(tied).collect();
    project.refine = run.stages.last().map(|s| s.vary.clone()).unwrap_or_default();
    project.last_fit = Some(LastFit {
        rwp: fit.rwp,
        gof: Some(fit.gof),
        chisq: Some(fit.chisq),
        nobs: Some(fit.nobs),
        converged: run.converged,
        parameters: parameters.iter().map(|p| RefinedValue { name: p.name.clone(), value: p.value, sigma: p.sigma }).collect(),
    });
    // Chebyshev terms and background peaks.
    let y_bkg = Forward::new(&project, obs.x.clone())?.calc(&project)?.ybkg;
    let h = &project.histogram;
    let mut ticks = Vec::new();
    for (ph, list) in project.phases.iter().zip(run_reflections(&project)?) {
        let a = cell_to_a(&ph.cell)?;
        let ticks_of = list.into_iter().map(|r| {
            let d = d_from_a(&a, r.hkl);
            FitTick { hkl: r.hkl, two_theta: peak_position(h, d), d, mult: r.mult }
        });
        ticks.push(PhaseTicks { phase: ph.name.clone(), ticks: ticks_of.collect() });
    }
    Ok(FitResult {
        parameters,
        rwp: fit.rwp,
        rp: fit.rp,
        gof: fit.gof,
        r_exp: if fit.gof > 0.0 { fit.rwp / fit.gof } else { 0.0 },
        chi2: fit.gof * fit.gof,
        chisq: fit.chisq,
        nobs: fit.nobs,
        correlation: correlation(fit),
        converged: run.converged,
        cancelled: run.cancelled,
        warnings: project.warnings.iter().chain(&fit.warnings).cloned().collect(),
        stages: run.stages.clone(),
        occupancy: run.occupancy.clone(),
        weight_fractions: run.weight_fractions.clone(),
        curves: Curves {
            two_theta: obs.x.clone(),
            y_obs: obs.y.clone(),
            y_calc: fit.ycalc.clone(),
            y_bkg,
            diff: obs.y.iter().zip(&fit.ycalc).map(|(o, c)| o - c).collect(),
        },
        ticks,
        checked,
        project,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use crate::refine::recipe::hydrate_default;
    use serde_json::{json, Value};

    /// `syn_si_ch4` with its pattern inside, every `every`th point.
    fn project_json(every: usize) -> Value {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine/syn_si_ch4");
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("start.json")).unwrap()).unwrap();
        let d = expdata::parse(&std::fs::read_to_string(dir.join("data.csv")).unwrap()).unwrap();
        let take = |c: &[f64]| -> Vec<f64> { c.iter().copied().step_by(every).collect() };
        v["histogram"]["data"]["points"] =
            json!({ "two_theta": take(&d.two_theta), "intensity": take(&d.intensity), "sigma": take(&d.sigma.unwrap()) });
        v
    }

    fn recipe() -> String {
        serde_json::to_string(&hydrate_default()).unwrap()
    }

    #[test]
    fn create_run_result() {
        let h = create(&project_json(1).to_string()).unwrap();
        assert!(result(h).unwrap_err().contains("no finished run"));
        let mut events = 0;
        let r = start(h, &recipe(), &mut |_| {
            events += 1;
            Ok(())
        })
        .unwrap();
        assert!(events > r.stages.len() && r.converged && !r.cancelled);
        assert!((r.rwp - 4.7338).abs() < 1e-3, "{}", r.rwp);
        assert!((r.occupancy.cages[0].theta - 0.8060).abs() < 1e-3);
        let c = &r.curves;
        assert!([&c.y_obs, &c.y_calc, &c.y_bkg, &c.diff].iter().all(|v| v.len() == c.two_theta.len() && v.len() == r.nobs));
        assert!(r.ticks[0].ticks.len() > 50 && r.parameters.iter().any(|p| !p.refined));
        assert!(r.project.histogram.data.points.is_none());
        // The stored values are the refined ones.
        let again = start(h, r#"{"name":"scale","stages":[{"name":"s","blocks":["phase_scales"]}],"max_cycles":5}"#, &mut |_| Ok(()));
        assert!((again.unwrap().rwp - r.rwp).abs() < 1e-6);
    }

    /// A checked routine by name: its result carries the status, the held blocks and the
    /// background check, the events name its parts, and a cancelled run keeps what was accepted.
    #[test]
    fn checked_routine_through_the_session() {
        let mut v = project_json(2);
        // The profile the pattern was simulated with: a routine takes a calibrated profile as given.
        for (k, x) in [("U", 3.0), ("V", -3.0), ("W", 5.0), ("X", 0.5), ("Y", 4.0)] {
            v["histogram"]["instrument"][k] = json!(x);
        }
        let h = create(&v.to_string()).unwrap();
        let mut steps = Vec::new();
        let mut checks = 0;
        let mut snapshots = Vec::new();
        let r = start(h, r#"{"name":"quantify","max_cycles":30}"#, &mut |e| {
            match e {
                Event::Step { name, index, of } => steps.push(format!("{name} {index}/{of}")),
                Event::Curves { result } => snapshots.push((result.stages.len(), result.curves.y_calc.len(), result.checked.is_some())),
                Event::Stage { check: Some(_), .. } => checks += 1,
                _ => {}
            }
            Ok(())
        })
        .unwrap();
        let c = r.checked.as_ref().expect("a checked result");
        println!("{steps:?}, {checks} checked stages, status {:?}, Rwp {:.3}", c.status, r.rwp);
        assert_eq!(steps, ["lebail 1/2", "scales 2/2"]);
        // What the routine has accepted comes with every part and every few accepted stages.
        assert!(snapshots.len() >= 3 && snapshots.len() < r.stages.len(), "{snapshots:?}");
        assert!(snapshots.windows(2).all(|w| w[0].0 <= w[1].0));
        assert!(snapshots.iter().all(|s| s.1 == r.nobs && !s.2));
        assert!(checks > 5 && checks == r.stages.len());
        assert_eq!(c.background.initial.len(), r.nobs);
        assert_eq!(r.project.histogram.background.coeffs.len(), 36);
        let text = serde_json::to_string(&r).unwrap();
        assert!(text.contains("\"status\":\"") && text.contains("\"held\":[") && text.contains("\"check\":{\"accepted\":true"));
        // The staged recipe afterwards has no checked part.
        let plain = start(h, r#"{"name":"scale","stages":[{"name":"s","blocks":["hist_scale"]}],"max_cycles":5}"#, &mut |_| Ok(())).unwrap();
        assert!(plain.checked.is_none() && !serde_json::to_string(&plain).unwrap().contains("\"checked\""));

        // Cancelled in the scale part: the Le Bail part's cell and background stay.
        let h = create(&v.to_string()).unwrap();
        let before = result_project(h);
        let mut seen: Option<Project> = None;
        let r = start(h, r#"{"name":"structure","max_cycles":30}"#, &mut |e| {
            match e {
                Event::Step { index: 2, .. } => cancel(h).unwrap(),
                Event::Curves { result } => seen = Some(result.project.clone()),
                _ => {}
            }
            Ok(())
        })
        .unwrap();
        assert!(r.cancelled && !r.converged);
        // Nothing after the last accepted call is in the result: no scale start, no new equation,
        // and the curves belong to the returned values.
        let seen = seen.expect("a snapshot before the stop");
        assert_eq!(r.project.phases, seen.phases);
        assert_eq!(r.project.histogram.scale, seen.histogram.scale);
        assert_eq!(r.project.constraints.len(), before.constraints.len());
        assert_eq!(r.checked.as_ref().unwrap().loops, 0);
        assert_ne!(r.project.phases[0].cell, before.phases[0].cell);
        assert_eq!(r.project.histogram.background.coeffs.len(), 36);
        let names: Vec<String> = serde_json::from_value::<Vec<Recipe>>(serde_json::to_value(crate::refine::routines::recipes()).unwrap()).unwrap().into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["identify", "quantify", "structure", "irf"]);
    }

    fn result_project(h: u32) -> Project {
        job(h).unwrap().project.borrow().clone()
    }

    #[test]
    fn cancel_between_cycles() {
        let h = create(&project_json(4).to_string()).unwrap();
        let mut seen = 0;
        let r = start(h, &recipe(), &mut |e| {
            if matches!(&e, Event::Cycle { stage, .. } if stage.as_str() == "W") {
                seen += 1;
                cancel(h).unwrap();
                assert!(start(h, "{}", &mut |_| Ok(())).is_err());
                assert!(start(h, &recipe(), &mut |_| Ok(())).unwrap_err().contains("already running"));
            }
            Ok(())
        })
        .unwrap();
        assert!(r.cancelled && !r.converged && seen == 1);
        assert_eq!(r.stages.last().unwrap().stage, "W");
        let e = start(h, &recipe(), &mut |_| Err("callback broke".into())).unwrap_err();
        assert_eq!(e, "callback broke");
        assert!(start(h, &recipe(), &mut |_| Ok(())).is_ok(), "a failed run frees the handle");
    }

    #[test]
    fn errors_name_the_field() {
        let cases: [(&str, Value, &str); 8] = [
            ("/histogram/scale", json!("one"), "\"scale\""),
            ("/phases/0/cell", json!([1.0, 2.0]), "\"cell\""),
            ("/phases/0/atoms/3/occ", json!(null), "\"occ\""),
            ("/histogram/limits", json!([50.0, 10.0]), "histogram.limits"),
            ("/histogram/instrument/lam", json!(0.0), "histogram.instrument.lam"),
            ("/histogram/data/points/sigma/7", json!(0.0), "points.sigma"),
            ("/histogram/data/points/intensity", json!([1.0]), "points: two_theta"),
            ("/phases/0/space_group", json!("X"), "space group"),
        ];
        for (at, bad, want) in cases {
            let mut v = project_json(4);
            *v.pointer_mut(at).unwrap() = bad;
            for text in [v.to_string(), serde_json::to_string_pretty(&v).unwrap()] {
                let e = create(&text).unwrap_err();
                assert!(e.contains(want), "{at}: {e}");
            }
        }
        let mut v = project_json(4);
        v["phases"][0].as_object_mut().unwrap().remove("cell");
        assert!(create(&v.to_string()).unwrap_err().contains("`cell`"));
        v = project_json(4);
        v["histogram"]["data"].as_object_mut().unwrap().remove("points");
        assert!(create(&v.to_string()).unwrap_err().contains("histogram.data.points"));
        let h = create(&project_json(4).to_string()).unwrap();
        let e = start(h, r#"{"name":"x","stages":[],"max_cycles":"many"}"#, &mut |_| Ok(())).unwrap_err();
        assert!(e.contains("max_cycles"), "{e}");
        assert!(start(h, r#"{"name":"x","stages":[{"name":"s","blocks":["nope"]}],"max_cycles":3}"#, &mut |_| Ok(())).unwrap_err().contains("nope"));
        assert!(result(9999).unwrap_err().contains("9999"));
    }

    /// Every leaf of the project replaced by odd values: an error or a handle, never a panic, also
    /// through a short run.
    #[test]
    fn malformed_projects_do_not_panic() {
        fn leaves(v: &Value, at: String, out: &mut Vec<String>) {
            match v {
                Value::Object(m) => m.iter().for_each(|(k, v)| leaves(v, format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")), out)),
                Value::Array(a) => a.iter().take(3).enumerate().for_each(|(i, v)| leaves(v, format!("{at}/{i}"), out)),
                _ => out.push(at),
            }
        }
        let base = project_json(40);
        let mut paths = Vec::new();
        leaves(&base, String::new(), &mut paths);
        let short = r#"{"name":"s","stages":[{"name":"a","blocks":["phase_scales","cells","guest_occ","host_o"]}],"max_cycles":1,"max_loops":1}"#;
        let (mut kept, mut refused) = (0, 0);
        for p in &paths {
            for bad in [json!("x"), json!(0), json!(-1.0), json!(1e300)] {
                let mut v = base.clone();
                *v.pointer_mut(p).unwrap() = bad;
                match create(&v.to_string()) {
                    Ok(h) => {
                        kept += 1;
                        let _ = start(h, short, &mut |_| Ok(()));
                    }
                    Err(_) => refused += 1,
                }
            }
        }
        println!("{} leaves: {kept} kept, {refused} refused", paths.len());
    }

    #[test]
    fn store_is_bounded() {
        let first = create(&project_json(40).to_string()).unwrap();
        for _ in 0..MAX_FITS {
            create(&project_json(40).to_string()).unwrap();
        }
        assert!(result(first).unwrap_err().contains("unknown fit handle"));
    }
}
