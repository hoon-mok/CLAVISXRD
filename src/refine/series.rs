// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// A template refined on every pattern of a series, with a summary and a resume, follows the
// series runner of the lab's own GSAS-II driver script (J. Mok and co-workers).

//! A series: one template project refined on a list of patterns (in-situ frames) with a checked
//! routine. Every frame gives a summary row. The state is plain data, so a series can stop after
//! any frame and go on later from the saved state.

use serde::{Deserialize, Serialize};

use crate::refine::engine::Held;
use crate::refine::lsq::Observed;
use crate::refine::model::{ProfileSource, Project};
use crate::refine::recipe::{Progress, Run};
use crate::refine::routines::{run_routine, Checked, Options, Purpose, Status};

/// One pattern of the series. `sigma` empty means counts with Poisson weights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<f64>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sigma: Vec<f64>,
}

/// Where a frame starts from: the template as it is, or the template with scales, cells,
/// occupancies and Uiso of the last frame in which no value was refused by a gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Carry {
    #[default]
    Template,
    Previous,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeriesOptions {
    /// `quantify` or `structure`.
    pub routine: Purpose,
    pub carry: Carry,
    pub options: Options,
    /// Keep every frame's fitted project in the state.
    pub keep_projects: bool,
    /// `carry: previous` also starts from a pattern in which a stage stopped without an accepted
    /// step (`aborted`): such a stage changed no value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub carry_over_aborted: bool,
}

impl Default for SeriesOptions {
    fn default() -> Self {
        SeriesOptions { routine: Purpose::Quantify, carry: Carry::Template, options: Options::default(), keep_projects: false, carry_over_aborted: false }
    }
}

/// Whether the values of a pattern with these held entries may start the next one. A stage that
/// only did not settle, or a loop that ran out of rounds, left valid values; a value refused by a
/// gate did not. A stopped stage (`aborted`) counts as valid only when the series says so.
pub fn carries(held: &[Held], over_aborted: bool) -> bool {
    held.iter().all(|h| matches!(h.code.as_str(), "unstable" | "plateau" | "not_adopted" | "loop_limit") || (over_aborted && h.code == "aborted"))
}

/// The summary of one frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub index: usize,
    pub name: String,
    pub time: Option<f64>,
    /// `stable_candidate`, `needs_review` or `failed`.
    pub status: String,
    pub rwp: Option<f64>,
    pub gof: Option<f64>,
    pub held: usize,
    /// Why the frame failed.
    pub message: Option<String>,
    /// Weight fraction per phase, in the template's order.
    pub fractions: Vec<(String, f64)>,
    /// θ per `phase/cage/guest`, without the phases whose atoms the routine did not refine.
    pub theta: Vec<(String, f64)>,
    pub cells: Vec<(String, [f64; 6])>,
    /// Where the peak widths came from. `sample-derived`: from this pattern, so they are its own.
    #[serde(default)]
    pub profile_source: Option<ProfileSource>,
    /// Set by the caller that owns a clock.
    pub seconds: Option<f64>,
}

/// Everything a series needs to go on, as plain data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeriesState {
    pub template: String,
    /// One fingerprint per frame, in order.
    pub frames: Vec<String>,
    pub options: SeriesOptions,
    pub rows: Vec<Row>,
    /// The fitted project of each finished frame, when asked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Option<Project>>,
    /// The last frame's result that may be carried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried: Option<Project>,
}

/// A frame as the routine left it, for a caller that shows its fit.
pub struct Fitted {
    pub project: Project,
    pub run: Run,
    pub checked: Checked,
    pub obs: Observed,
}

pub struct Series {
    template: Project,
    frames: Vec<Frame>,
    state: SeriesState,
}

/// FNV-1a, 64 bit: a fingerprint that tells a changed input from the one a series started with.
fn fingerprint(bytes: impl Iterator<Item = u8>) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn of_template(p: &Project) -> Result<String, String> {
    Ok(fingerprint(serde_json::to_string(p).map_err(|e| format!("template: {e}"))?.bytes()))
}

fn of_frame(f: &Frame) -> String {
    let numbers = f.time.iter().chain(&f.x).chain(&f.y).chain(&f.sigma).flat_map(|v| v.to_le_bytes());
    format!("{}:{}:{}", f.name, f.x.len(), fingerprint(f.name.bytes().chain(numbers)))
}

/// The points of a frame inside the template's limits.
fn observed(template: &Project, f: &Frame) -> Result<Observed, String> {
    if f.y.len() != f.x.len() || !(f.sigma.is_empty() || f.sigma.len() == f.x.len()) {
        return Err(format!("{} positions, {} intensities and {} σ", f.x.len(), f.y.len(), f.sigma.len()));
    }
    let unreadable = || "a position or intensity is not a number, or a σ is not positive".to_string();
    // A position that is not a number is in no range: it is named before the limits drop it.
    if f.x.iter().any(|v| !v.is_finite()) {
        return Err(unreadable());
    }
    let [lo, hi] = template.histogram.limits;
    let keep: Vec<usize> = (0..f.x.len()).filter(|&i| (lo..=hi).contains(&f.x[i])).collect();
    let sigma: Vec<f64> = keep.iter().map(|&i| if f.sigma.is_empty() { f.y[i].max(1.0).sqrt() } else { f.sigma[i] }).collect();
    let (x, y): (Vec<f64>, Vec<f64>) = keep.iter().map(|&i| (f.x[i], f.y[i])).unzip();
    if x.len() < 20 {
        return Err(format!("{} points between {lo} and {hi}; a pattern needs at least 20", x.len()));
    }
    if y.iter().any(|v| !v.is_finite()) || sigma.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
        return Err(unreadable());
    }
    if x.windows(2).any(|w| w[1] <= w[0]) {
        return Err("the positions do not rise".into());
    }
    Ok(Observed::from_sigma(x, y, &sigma))
}

/// The template with what `Carry::Previous` takes from `last`.
fn carried(template: &Project, last: &Project) -> Project {
    let mut p = template.clone();
    p.histogram.scale = last.histogram.scale;
    for (ph, from) in p.phases.iter_mut().zip(&last.phases) {
        (ph.scale, ph.cell) = (from.scale, from.cell);
        for at in &mut ph.atoms {
            if let Some(src) = from.atoms.iter().find(|a| a.label == at.label) {
                (at.occ, at.uiso) = (src.occ, src.uiso);
            }
        }
    }
    p
}

impl Series {
    pub fn new(template: Project, frames: Vec<Frame>, options: SeriesOptions) -> Result<Self, String> {
        if !matches!(options.routine, Purpose::Quantify | Purpose::Structure) {
            return Err(format!("a series runs quantify or structure, not {}", options.routine.name()));
        }
        if frames.is_empty() {
            return Err("a series needs at least one pattern".into());
        }
        if let Some(i) = (1..frames.len()).find(|&i| frames[..i].iter().any(|f| f.name == frames[i].name)) {
            return Err(format!("pattern {} ({}) has the name of an earlier one", i + 1, frames[i].name));
        }
        let state = SeriesState { template: of_template(&template)?, frames: frames.iter().map(of_frame).collect(), options, rows: Vec::new(), projects: Vec::new(), carried: None };
        Ok(Series { template, frames, state })
    }

    /// Go on from a saved state. The template and the patterns must be the ones it was saved with.
    pub fn resume(state: SeriesState, template: Project, frames: Vec<Frame>) -> Result<Self, String> {
        if of_template(&template)? != state.template {
            return Err("the template is not the one this series was started with".into());
        }
        if frames.len() != state.frames.len() {
            return Err(format!("the series was started with {} patterns, {} given", state.frames.len(), frames.len()));
        }
        if let Some(i) = (0..frames.len()).find(|&i| of_frame(&frames[i]) != state.frames[i]) {
            return Err(format!("pattern {} ({}) is not the one this series was started with", i + 1, frames[i].name));
        }
        if state.rows.len() > frames.len() {
            return Err(format!("the state has {} rows for {} patterns", state.rows.len(), frames.len()));
        }
        Ok(Series { template, frames, state })
    }

    pub fn state(&self) -> &SeriesState {
        &self.state
    }

    pub fn total(&self) -> usize {
        self.frames.len()
    }

    /// The fitted project of a finished frame, when the series keeps them.
    pub fn project(&self, index: usize) -> Option<&Project> {
        self.state.projects.get(index).and_then(Option::as_ref)
    }

    /// The seconds frame `index` took, from the caller's clock.
    pub fn stamp(&mut self, index: usize, seconds: f64) {
        if let Some(row) = self.state.rows.get_mut(index) {
            row.seconds = Some(seconds);
        }
    }

    /// Refine the next frame. None when every frame has its row. A frame that cannot be refined
    /// is recorded as failed and the series goes on; a frame stopped through `progress` leaves no
    /// row, so that it runs again.
    pub fn advance(&mut self, progress: &mut dyn FnMut(&Progress) -> bool) -> Option<Row> {
        self.advance_fitted(progress).map(|(row, _)| row)
    }

    /// [`Series::advance`] with the frame's fit beside its row (None for a failed frame).
    pub fn advance_fitted(&mut self, progress: &mut dyn FnMut(&Progress) -> bool) -> Option<(Row, Option<Fitted>)> {
        let index = self.state.rows.len();
        let frame = self.frames.get(index)?;
        let o = &self.state.options;
        let mut project = match (o.carry, &self.state.carried) {
            (Carry::Previous, Some(last)) => carried(&self.template, last),
            _ => self.template.clone(),
        };
        let mut row = Row {
            index,
            name: frame.name.clone(),
            time: frame.time,
            status: "failed".into(),
            rwp: None,
            gof: None,
            held: 0,
            message: None,
            fractions: Vec::new(),
            theta: Vec::new(),
            cells: Vec::new(),
            profile_source: None,
            seconds: None,
        };
        let mut stopped = false;
        let mut watch = |p: &Progress| {
            let go = progress(p);
            stopped |= !go;
            go
        };
        let out = observed(&self.template, frame).and_then(|obs| run_routine(&mut project, &obs, o.routine, &o.options, &mut watch).map(|(run, checked)| (run, checked, obs)));
        if stopped {
            return None;
        }
        let (mut kept, mut fitted) = (None, None);
        match out {
            Ok((run, checked, obs)) => {
                row.status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" }.into();
                (row.rwp, row.gof, row.held) = (Some(run.fit.rwp), Some(run.fit.gof), checked.held.len());
                row.fractions = run.weight_fractions.iter().map(|w| (w.phase.clone(), w.fraction)).collect();
                row.theta = run.occupancy.cages.iter().filter(|c| !checked.minor_structure.contains(&c.phase)).map(|c| (format!("{}/{}/{}", c.phase, c.cage, c.guest.as_deref().unwrap_or("")), c.theta)).collect();
                row.cells = project.phases.iter().map(|ph| (ph.name.clone(), ph.cell)).collect();
                row.profile_source = Some(checked.profile_source);
                if carries(&checked.held, o.carry_over_aborted) {
                    self.state.carried = Some(project.clone());
                }
                kept = Some(project.clone());
                fitted = Some(Fitted { project, run, checked, obs });
            }
            Err(e) => row.message = Some(e),
        }
        if self.state.options.keep_projects {
            self.state.projects.push(kept);
        }
        self.state.rows.push(row.clone());
        Some((row, fitted))
    }

    /// The rows as CSV: fixed columns, then one weight fraction per phase, one θ per cage group
    /// and a, b, c per phase, all in the template's order; last where the peak widths came from.
    pub fn csv(&self) -> String {
        let quote = csv_text;
        let number = |v: Option<f64>| v.map_or(String::new(), |v| v.to_string());
        let phases: Vec<&String> = self.template.phases.iter().map(|ph| &ph.name).collect();
        let groups: Vec<String> = self.template.cages.iter().map(|g| format!("{}/{}/{}", g.phase, g.cage, g.guest.as_deref().unwrap_or(""))).collect();
        let mut head: Vec<String> = ["index", "name", "time", "status", "Rwp", "GOF", "held", "seconds", "message"].map(String::from).to_vec();
        head.extend(phases.iter().map(|p| quote(&format!("wfrac:{p}"))));
        head.extend(groups.iter().map(|g| quote(&format!("theta:{g}"))));
        head.extend(phases.iter().flat_map(|p| ["a", "b", "c"].map(|k| quote(&format!("{k}:{p}")))));
        head.push("profile_source".into());
        let mut out = head.join(",") + "\n";
        for r in &self.state.rows {
            let mut cols = vec![(r.index + 1).to_string(), quote(&r.name), number(r.time), r.status.clone(), number(r.rwp), number(r.gof), r.held.to_string(), number(r.seconds), quote(r.message.as_deref().unwrap_or(""))];
            cols.extend(phases.iter().map(|p| number(r.fractions.iter().find(|f| f.0 == **p).map(|f| f.1))));
            cols.extend(groups.iter().map(|g| number(r.theta.iter().find(|t| t.0 == *g).map(|t| t.1))));
            for p in &phases {
                let cell = r.cells.iter().find(|c| c.0 == **p).map(|c| c.1);
                cols.extend((0..3).map(|k| number(cell.map(|c| c[k]))));
            }
            cols.push(match r.profile_source {
                Some(ProfileSource::Instrument) => "instrument",
                Some(ProfileSource::SampleDerived) => "sample-derived",
                Some(ProfileSource::Standard) => "standard",
                None => "",
            }.into());
            out += &(cols.join(",") + "\n");
        }
        out
    }
}

/// A text cell of the CSV: quoted when it holds a comma, a quote or a line end. A name that a
/// spreadsheet would run as a formula (it begins with = + - @, a tab or a return) gets a leading
/// apostrophe, which makes it text there.
fn csv_text(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::forward::Forward;
    use crate::refine::quant::weight_fractions;
    use std::path::PathBuf;

    /// The two-phase model (sI and ice) the robust goldens were simulated with.
    fn template() -> Project {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/robust/truth.json");
        Project::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Five frames with the ice scale rising: the pattern of the model plus seeded counting noise.
    /// Returns the frames and the sI weight fraction of each.
    fn ramp() -> (Vec<Frame>, Vec<f64>) {
        // Ice from 1.5 to 10 wt %.
        frames_of(&[0.2, 0.4, 0.7, 1.0, 1.5])
    }

    /// One frame per ice scale (relative to an sI scale of 1), with the sI weight fraction of each.
    fn frames_of(ice_scales: &[f64]) -> (Vec<Frame>, Vec<f64>) {
        let base = template();
        let [lo, hi] = base.histogram.limits;
        let x: Vec<f64> = (0..).map(|i| lo + 0.02 * i as f64).take_while(|v| *v <= hi).collect();
        let mut seed: u64 = 20261129;
        let mut uniform = move || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        };
        let mut frames = Vec::new();
        let mut truth = Vec::new();
        for (k, ice) in ice_scales.iter().copied().enumerate() {
            let mut model = base.clone();
            let total = 1.0 + ice;
            (model.phases[0].scale, model.phases[1].scale) = (1.0 / total, ice / total);
            truth.push(weight_fractions(&model, None).unwrap()[0].fraction);
            let calc = Forward::new(&model, x.clone()).unwrap().calc(&model).unwrap().ycalc;
            let y: Vec<f64> = calc.iter().map(|c| c + c.max(1.0).sqrt() * (-2.0 * uniform().ln()).sqrt() * (std::f64::consts::TAU * uniform()).cos()).collect();
            let sigma = calc.iter().map(|c| c.max(1.0).sqrt()).collect();
            frames.push(Frame { name: format!("frame_{:02}", k + 1), time: Some(10.0 * k as f64), x: x.clone(), y, sigma });
        }
        (frames, truth)
    }

    fn all(mut s: Series) -> Series {
        while s.advance(&mut |_| true).is_some() {}
        s
    }

    fn options(carry: Carry) -> SeriesOptions {
        SeriesOptions { carry, ..SeriesOptions::default() }
    }

    #[test]
    fn series_recovers_a_known_ramp_with_both_carries() {
        let (frames, truth) = ramp();
        let by_template = all(Series::new(template(), frames.clone(), options(Carry::Template)).unwrap());
        let by_previous = all(Series::new(template(), frames.clone(), options(Carry::Previous)).unwrap());
        println!("| frame | sI simulated | carry template | Rwp | carry previous | Rwp | status |");
        for (k, want) in truth.iter().enumerate() {
            let (a, b) = (&by_template.state().rows[k], &by_previous.state().rows[k]);
            println!("| {} | {want:.4} | {:.4} | {:.3} | {:.4} | {:.3} | {} / {} |", a.name, a.fractions[0].1, a.rwp.unwrap(), b.fractions[0].1, b.rwp.unwrap(), a.status, b.status);
            for r in [a, b] {
                assert!((r.fractions[0].1 - want).abs() < 0.02, "{}: {} against {want}", r.name, r.fractions[0].1);
            }
        }
        // With the template as the start, a frame is one run of the routine on that pattern.
        for (k, f) in frames.iter().enumerate() {
            let mut p = template();
            let (run, checked) = run_routine(&mut p, &observed(&template(), f).unwrap(), Purpose::Quantify, &Options::default(), &mut |_| true).unwrap();
            let row = &by_template.state().rows[k];
            assert_eq!((row.rwp, row.gof, row.held), (Some(run.fit.rwp), Some(run.fit.gof), checked.held.len()));
            assert_eq!(row.fractions, run.weight_fractions.iter().map(|w| (w.phase.clone(), w.fraction)).collect::<Vec<_>>());
            assert_eq!(row.cells[0].1, p.phases[0].cell);
        }
        assert!(by_template.state().projects.is_empty() && by_template.project(0).is_none());
        // The other mode started its later frames from an earlier result.
        assert!(by_template.state().carried.is_some());
        assert!((1..5).any(|k| by_previous.state().rows[k].rwp != by_template.state().rows[k].rwp));
        let last = by_previous.state().carried.as_ref().unwrap();
        let start = carried(&template(), last);
        assert_eq!((start.phases[1].scale, start.phases[0].cell, start.histogram.scale), (last.phases[1].scale, last.phases[0].cell, last.histogram.scale));
        assert_eq!((&start.histogram.background, &start.phases[0].size), (&template().histogram.background, &template().phases[0].size));
    }

    /// Much ice under the sI peaks: the fraction has to come out although the two phases overlap.
    /// With the sample broadening of the Le Bail part alone the errors were 0.029, 0.017 and 0.196:
    /// extracted intensities fit almost any width there, and with the model's own widths the
    /// fractions are right to 0.01.
    #[test]
    fn quantify_reads_strongly_overlapped_phases() {
        // Ice at 18, 27 and 37 wt %.
        let (frames, truth) = frames_of(&[3.0, 5.0, 8.0]);
        assert!((truth[1] - 0.73).abs() < 0.02, "{}", truth[1]);
        let mut worst: f64 = 0.0;
        for (f, want) in frames.iter().zip(&truth) {
            let mut p = template();
            let (run, checked) = run_routine(&mut p, &observed(&template(), f).unwrap(), Purpose::Quantify, &Options::default(), &mut |_| true).unwrap();
            let got = run.weight_fractions[0].fraction;
            println!("sI simulated {want:.4}, quantify {got:.4}, Rwp {:.3}, held {:?}, notes {:?}", run.fit.rwp, checked.held.iter().map(|h| (&h.stage, &h.code)).collect::<Vec<_>>(), checked.notes);
            worst = worst.max((got - want).abs());
        }
        assert!(worst < 0.02, "largest error {worst}");
    }

    /// What may start the next pattern: a run that ended at the loop limit may, a run with a
    /// value refused by a gate may not.
    #[test]
    fn a_stopped_stage_carries_only_when_the_series_says_so() {
        let held = |code: &str| Held { stage: "R06_sI_lgmix".into(), blocks: vec!["lgmix@0".into()], code: code.into(), reason: String::new() };
        assert!(carries(&[], false));
        assert!(!carries(&[held("unstable"), held("aborted")], false));
        assert!(carries(&[held("unstable"), held("aborted")], true));
        assert!(!carries(&[held("aborted"), held("cage_theta")], true), "a gate refusal blocks the carry in both cases");
    }

    #[test]
    fn carry_takes_a_loop_limit_and_no_gate_refusal() {
        let (frames, _) = frames_of(&[0.2, 0.4]);
        let one_loop = Options { max_loops: 1, ..Options::default() };
        let o = SeriesOptions { routine: Purpose::Structure, carry: Carry::Previous, options: one_loop, ..SeriesOptions::default() };
        let mut s = Series::new(template(), frames.clone(), o.clone()).unwrap();
        let (_, first) = s.advance_fitted(&mut |_| true).unwrap();
        let codes: Vec<String> = first.unwrap().checked.held.iter().map(|h| h.code.clone()).collect();
        println!("held after one loop: {codes:?}");
        assert!(codes.contains(&"loop_limit".to_string()) && codes.iter().all(|c| ["unstable", "plateau", "not_adopted", "loop_limit"].contains(&c.as_str())), "{codes:?}");
        assert!(s.state().carried.is_some(), "a run at the loop limit is a start");
        let template_row = all(Series::new(template(), frames.clone(), SeriesOptions { carry: Carry::Template, ..o.clone() }).unwrap());
        let (second, _) = s.advance_fitted(&mut |_| true).unwrap();
        assert_ne!(second.rwp, template_row.state().rows[1].rwp, "the second pattern started from the first");

        // The same series with a limit the fit runs into: nothing to carry.
        let mut tight = template();
        tight.limits.guest_uiso.max = Some(0.035);
        let mut refused = Series::new(tight, frames, o).unwrap();
        let (_, fit) = refused.advance_fitted(&mut |_| true).unwrap();
        let codes: Vec<String> = fit.unwrap().checked.held.iter().map(|h| h.code.clone()).collect();
        assert!(codes.contains(&"guest_uiso_max".to_string()), "{codes:?}");
        assert!(refused.state().carried.is_none());
    }

    #[test]
    fn series_stops_and_resumes_with_the_same_rows() {
        let (frames, _) = ramp();
        let o = SeriesOptions { carry: Carry::Previous, keep_projects: true, ..SeriesOptions::default() };
        let whole = all(Series::new(template(), frames.clone(), o.clone()).unwrap());
        let mut first = Series::new(template(), frames.clone(), o).unwrap();
        first.advance(&mut |_| true).unwrap();
        first.advance(&mut |_| true).unwrap();
        // A frame stopped inside leaves no row and runs again after the resume.
        assert!(first.advance(&mut |_| false).is_none());
        assert_eq!(first.state().rows.len(), 2);
        let saved = serde_json::to_string(first.state()).unwrap();
        let resumed = all(Series::resume(serde_json::from_str(&saved).unwrap(), template(), frames.clone()).unwrap());
        assert_eq!(resumed.state().rows, whole.state().rows);
        assert_eq!(resumed.csv(), whole.csv());
        assert!(resumed.project(4).is_some());

        let state = || serde_json::from_str::<SeriesState>(&saved).unwrap();
        let err = |r: Result<Series, String>| r.map(|_| ()).unwrap_err();
        let mut other = template();
        other.phases[0].cell[0] += 0.01;
        let changed_template = err(Series::resume(state(), other, frames.clone()));
        let mut moved = frames.clone();
        moved[3].y[100] += 1.0;
        let changed_frame = err(Series::resume(state(), template(), moved));
        let fewer = err(Series::resume(state(), template(), frames[..4].to_vec()));
        let mut later = frames.clone();
        later[3].time = Some(99.0);
        assert_eq!(err(Series::resume(state(), template(), later)), changed_frame);
        println!("template: {changed_template}\nframe: {changed_frame}\ncount: {fewer}");
        assert_eq!(changed_template, "the template is not the one this series was started with");
        assert_eq!(changed_frame, "pattern 4 (frame_04) is not the one this series was started with");
        assert_eq!(fewer, "the series was started with 5 patterns, 4 given");
    }

    #[test]
    fn series_records_a_bad_frame_and_goes_on() {
        let (mut frames, _) = ramp();
        frames.truncate(3);
        frames[1].y.iter_mut().for_each(|v| *v = f64::NAN);
        let mut s = Series::new(template(), frames, options(Carry::Previous)).unwrap();
        let rows: Vec<Row> = std::iter::from_fn(|| s.advance(&mut |_| true)).collect();
        s.stamp(0, 1.5);
        println!("{}", s.csv());
        assert_eq!(rows.iter().map(|r| r.status.as_str() != "failed").collect::<Vec<_>>(), [true, false, true]);
        assert_eq!(rows[1].message.as_deref(), Some("a position or intensity is not a number, or a σ is not positive"));
        // The failed frame gave nothing to carry: frame 3 starts from frame 1.
        assert!(rows[2].rwp.is_some());
        let csv = s.csv();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], "index,name,time,status,Rwp,GOF,held,seconds,message,wfrac:sI-CH4,wfrac:Ih,theta:sI-CH4/SC/,theta:sI-CH4/LC/,a:sI-CH4,b:sI-CH4,c:sI-CH4,a:Ih,b:Ih,c:Ih,profile_source");
        assert!(lines[1].starts_with("1,frame_01,0,") && lines[1].contains(",1.5,"));
        assert!(lines[2].starts_with("2,frame_02,10,failed,,,0,,\"a position or intensity is not a number, or a σ is not positive\","));
    }

    /// Every pattern then has its own widths, so the rows and the CSV have to say so.
    #[test]
    fn a_row_says_where_the_peak_widths_came_from() {
        let (frames, _) = frames_of(&[0.4]);
        let mut unusable = template();
        unusable.histogram.instrument.x = -40.0;
        for (start, source, name) in [(template(), ProfileSource::Instrument, "instrument"), (unusable, ProfileSource::SampleDerived, "sample-derived")] {
            let s = all(Series::new(start, frames.clone(), options(Carry::Template)).unwrap());
            assert_eq!(s.state().rows[0].profile_source, Some(source));
            let csv = s.csv();
            let lines: Vec<&str> = csv.lines().collect();
            assert!(lines[0].ends_with(",profile_source") && lines[1].ends_with(&format!(",{name}")), "{csv}");
        }
        // A state saved before the rows had it still opens.
        let mut old = serde_json::to_value(all(Series::new(template(), frames, options(Carry::Template)).unwrap()).state()).unwrap();
        old["rows"][0].as_object_mut().unwrap().remove("profile_source");
        assert_eq!(serde_json::from_value::<SeriesState>(old).unwrap().rows[0].profile_source, None);
    }

    #[test]
    fn series_names_a_position_that_is_not_a_number() {
        let (mut frames, _) = ramp();
        frames[0].x[40] = f64::NAN;
        assert_eq!(observed(&template(), &frames[0]).map(|_| ()).unwrap_err(), "a position or intensity is not a number, or a σ is not positive");
    }

    #[test]
    fn csv_text_is_never_read_as_a_formula() {
        assert_eq!(csv_text("frame_01"), "frame_01");
        assert_eq!(csv_text("a,b"), "\"a,b\"");
        // A spreadsheet runs a cell that begins with one of these; a leading apostrophe makes it text.
        assert_eq!(csv_text("=cmd|'/C calc'!A0"), "'=cmd|'/C calc'!A0");
        for name in ["+1", "-x", "@sum", "\tx", "\rx"] {
            assert_eq!(csv_text(name), format!("'{name}"));
        }
        assert_eq!(csv_text("=a,\"b\""), "\"'=a,\"\"b\"\"\"");
    }

    #[test]
    fn series_refuses_what_it_cannot_run() {
        let (frames, _) = ramp();
        let err = |r: Result<Series, String>| r.map(|_| ()).unwrap_err();
        let routine = err(Series::new(template(), frames.clone(), SeriesOptions { routine: Purpose::Identify, ..SeriesOptions::default() }));
        let none = err(Series::new(template(), Vec::new(), SeriesOptions::default()));
        let twice = err(Series::new(template(), vec![frames[0].clone(), frames[0].clone()], SeriesOptions::default()));
        println!("{routine}\n{none}\n{twice}");
        assert!(routine.contains("quantify or structure, not identify"));
        assert!(none.contains("at least one pattern"));
        assert!(twice.contains("pattern 2 (frame_01) has the name of an earlier one"));
    }
}
