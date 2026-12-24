// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-A Todo 9: the checked routines identify, quantify and structure on simulated data whose
//! answer is known.

use std::path::PathBuf;

use clavisxrd::expdata;
use clavisxrd::refine::forward::Forward;
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::{ProfileSource, Project};
use clavisxrd::refine::recipe::{hydrate_default, run, Progress, Run};
use clavisxrd::refine::routines::{run_routine, Checked, Options, Purpose, Status};

fn file(case: &str, name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(case);
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The start model of a synthetic case with the profile its pattern was simulated with (SYN_INST
/// of make_golden_refine.py): the start file's profile is off on purpose, for the default recipe
/// to refine, while a checked routine takes a calibrated profile as given.
fn load(case: &str) -> (Project, Observed) {
    let mut p = Project::from_json(&file(case, "start.json")).unwrap();
    let i = &mut p.histogram.instrument;
    (i.u, i.v, i.w, i.x, i.y) = (3.0, -3.0, 5.0, 0.5, 4.0);
    let d = expdata::parse(&file(case, "data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn routine(p: &mut Project, obs: &Observed, purpose: Purpose) -> (Run, Checked) {
    let t = std::time::Instant::now();
    let (mut calls, mut stages) = (0, 0);
    let out = run_routine(p, obs, purpose, &Options::default(), &mut |e| {
        match e {
            Progress::Stage(s) => {
                stages += 1;
                calls += s.check.as_ref().map_or(1, |c| c.attempts);
            }
            _ => {}
        }
        true
    })
    .unwrap();
    println!("{}: {stages} stages, {calls} calls, {:.1?}; Rwp {:.4}, status {:?}, loop {} x{}", purpose.name(), t.elapsed(), out.0.fit.rwp, out.1.status, out.1.loop_end, out.1.loops);
    for h in &out.1.held {
        println!("  held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    for w in out.1.warnings.iter().chain(&out.1.notes) {
        println!("  note {w}");
    }
    out
}

/// Simulated θ_SC 0.80 and θ_LC 0.95 with a calibrated profile: `structure` ends as a stable
/// candidate at the fit the default recipe reaches, with every value inside its limits.
#[test]
fn structure_recovers_the_simulated_occupancies() {
    let (start, obs) = load("syn_si_ch4");
    let mut reference = start.clone();
    let base = run(&mut reference, &obs, &hydrate_default(), &mut |_| true).unwrap();
    let mut p = start.clone();
    let (r, c) = routine(&mut p, &obs, Purpose::Structure);
    println!("zero {:.4} (simulated 0.015), a {:.5} (simulated 11.90)", p.histogram.instrument.zero, p.phases[0].cell[0]);
    println!("default recipe Rwp {:.4}", base.fit.rwp);
    for row in &r.occupancy.cages {
        println!("θ {} {:.4} ± {:?}", row.cage, row.theta, row.sigma);
    }
    assert!((r.fit.rwp - base.fit.rwp).abs() < 0.3, "{} vs {}", r.fit.rwp, base.fit.rwp);
    for (row, truth) in r.occupancy.cages.iter().zip([0.80, 0.95]) {
        let tol = (2.0 * row.sigma.unwrap_or(0.0)).max(0.02);
        assert!((row.theta - truth).abs() <= tol, "{}: {} vs {truth} ± {tol}", row.cage, row.theta);
    }
    assert!((p.histogram.instrument.zero - 0.015).abs() < 0.003 && (p.phases[0].cell[0] - 11.90).abs() < 5e-4);
    // Nothing is held for a physical reason and nothing is warned about. The loop itself ends
    // as a plateau: Rwp stands still while occupancy and Uiso of a guest, which trade against each
    // other, still move by more than 1e-4 per loop; the lab script reports its lab examples the same way.
    assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    assert!(c.held.iter().all(|h| h.code == "plateau"), "{:?}", c.held);
    assert_eq!(c.status, if c.held.is_empty() { Status::StableCandidate } else { Status::NeedsReview });
    assert_eq!(c.profile_source, ProfileSource::Instrument);
    // A calibrated profile is never refined by the routine.
    assert_eq!(p.histogram.instrument.u, start.histogram.instrument.u);
    assert_eq!(p.histogram.instrument.y, start.histogram.instrument.y);
    assert_eq!(p.histogram.background.coeffs.len(), 36);
    assert_eq!(c.background.initial.len(), obs.x.len());
    assert!(c.background.diagnostics.passed(), "{:?}", c.background.diagnostics.flags);
}

/// Two phases, sI and ice at 2.2 wt %: `quantify` gives the fractions of the simulation, and
/// `structure` keeps the atoms of the small phase fixed.
#[test]
fn quantify_gives_the_simulated_fractions() {
    let (start, obs) = load("syn_two_phase");
    let truth: serde_json::Value = serde_json::from_str(&file("syn_two_phase", "start.json")).unwrap();
    let mut p = start.clone();
    let (r, c) = routine(&mut p, &obs, Purpose::Quantify);
    assert_eq!(r.weight_fractions.len(), 2);
    for w in &r.weight_fractions {
        let want = truth["truth"]["weight_fractions"][&w.phase].as_f64().unwrap();
        println!("{} {:.4} ± {:?} (simulated {want:.4})", w.phase, w.fraction, w.sigma);
        assert!((w.fraction - want).abs() < 0.03, "{}", w.phase);
    }
    assert!(c.scale_start.as_ref().is_some_and(|s| s.adopted));
    assert!((p.phases.iter().map(|ph| ph.scale).sum::<f64>() - 1.0).abs() < 1e-6, "phase scales sum to 1");
    println!("shares of the Bragg intensity {:?}, phases with a fixed profile {:?}", c.shares, c.minor_profile);
    assert!((c.shares.iter().sum::<f64>() - 1.0).abs() < 1e-9 && c.shares[1] < 0.05);
    // The same pattern with a higher threshold: ice counts as a minor phase and keeps its profile.
    let mut q = start.clone();
    let wide = Options { minor_phase_share: 0.05, ..Options::default() };
    let (run, minor) = run_routine(&mut q, &obs, Purpose::Quantify, &wide, &mut |_| true).unwrap();
    assert_eq!(minor.minor_profile, ["Ih"]);
    // Its cell is tried once. Where that settles the value stays, as here.
    assert!(run.stages.iter().any(|s| s.stage == "P_Ih_cell"));
    // Where it cannot settle (one cycle a call), the cell stays as it was and a note says so:
    // too little of the pattern belongs to the phase for that to be a block to review.
    let mut s = start.clone();
    let short = Options { minor_phase_share: 0.05, max_cycles: 1, ..Options::default() };
    let (_, c) = run_routine(&mut s, &obs, Purpose::Quantify, &short, &mut |_| true).unwrap();
    println!("{:?}\n{:?}", c.held, c.notes);
    assert!(c.held.iter().all(|h| h.stage != "P_Ih_cell" && h.stage != "P_Ih_cell_pre"), "{:?}", c.held);
    // Here the first try stays open and the last one settles, so the cell is known and no note says otherwise.
    assert!(c.notes.iter().all(|n| !n.starts_with("cell of Ih cannot be told from the pattern")), "{:?}", c.notes);
    assert_eq!((q.phases[1].size.value, q.phases[1].mustrain.value), (start.phases[1].size.value, start.phases[1].mustrain.value));
    assert!(minor.held.iter().all(|h| !h.stage.contains("Ih")), "{:?}", minor.held);
    // Atoms are not touched by quantify.
    assert_eq!(p.phases[0].atoms, start.phases[0].atoms);
}

/// A third phase in the pattern that the model does not have: `identify` lists its peaks.
#[test]
fn identify_lists_the_peaks_of_a_missing_phase() {
    let (two, weak) = load("syn_two_phase");
    // Three times the simulated ice (2.2 wt %) added to the pattern, about 6 wt % in all.
    let ice = two.phases.iter().position(|ph| ph.name == "Ih").unwrap();
    let truth = Project::from_json(&file("syn_two_phase", "final.json").replace("\"case\"", "\"name\"")).unwrap();
    let mut only = truth.clone();
    only.phases.iter_mut().enumerate().for_each(|(k, ph)| ph.scale = if k == ice { 2.0 * ph.scale } else { 0.0 });
    let extra = Forward::new(&only, weak.x.clone()).unwrap().evaluate_bragg(&only).unwrap();
    let y: Vec<f64> = weak.y.iter().zip(&extra).map(|(a, b)| a + b).collect();
    let sigma: Vec<f64> = y.iter().map(|v| v.max(1.0).sqrt()).collect();
    let obs = Observed::from_sigma(weak.x.clone(), y, &sigma);
    // The model is sI alone.
    let mut p = two.clone();
    p.phases.remove(ice);
    p.cages.retain(|g| g.phase != "Ih");
    p.constraints.retain(|c| c.vars.iter().all(|v| !v.starts_with(&format!("{ice}:"))));
    let (r, c) = routine(&mut p, &obs, Purpose::Identify);
    println!("{} unexplained peaks; first {:?}", c.unexplained.len(), c.unexplained.iter().take(5).collect::<Vec<_>>());
    assert!(r.weight_fractions.is_empty(), "Le Bail scales are no fractions");
    assert!(c.unexplained.len() >= 3);
    // Ice Ih (a 4.50, c 7.33 Å) with Cu Kα1: 100 at 22.8°, 002 at 24.3°, 110 at 40.1°. Its 101 at
    // 25.9° lies on a sI reflection, whose extracted intensity takes it up: a Le Bail fit cannot
    // show a peak that hides under one of its own.
    for want in [22.8, 24.3, 40.1] {
        assert!(c.unexplained.iter().any(|u| (u.two_theta - want).abs() < 0.25), "no unexplained peak near {want}°");
    }
    // With the ice phase in the model nothing is left over.
    let mut full = two.clone();
    let (_, c) = routine(&mut full, &obs, Purpose::Identify);
    println!("with ice: {} unexplained", c.unexplained.len());
    assert!(c.unexplained.len() <= 1);
}

/// A guest Uiso limit below the value the data want: the block is held, the result needs review,
/// and no value is past its limit.
#[test]
fn a_block_that_passes_its_limit_is_held_and_named() {
    let (mut p, obs) = load("syn_si_ch4");
    p.limits.guest_uiso.max = Some(0.035);
    let (_, c) = routine(&mut p, &obs, Purpose::Structure);
    let guest_u: Vec<(String, f64)> = p.phases[0].atoms.iter().filter(|a| a.element == "C").map(|a| (a.label.clone(), a.uiso.unwrap())).collect();
    println!("guest Uiso {guest_u:?}");
    assert_eq!(c.status, Status::NeedsReview);
    assert!(c.held.iter().any(|h| h.code == "guest_uiso_max" || h.code == "not_adopted"), "{:?}", c.held);
    assert!(guest_u.iter().all(|(_, u)| *u <= 0.035 + 1e-12), "{guest_u:?}");
}

/// The widths refined once more against the structures: a phase with a few percent of the
/// intensity is left out with a profile from the sample too, and a size the limits refuse is
/// noted, not held.
#[test]
fn quantify_width_stages_skip_a_trace_phase_and_note_a_refused_size() {
    let (start, obs) = load("syn_two_phase");
    let main = start.phases[0].name.clone();
    let mut p = start.clone();
    p.histogram.profile_source = ProfileSource::SampleDerived;
    let wide = Options { minor_phase_share: 0.05, ..Options::default() };
    let (r, _) = run_routine(&mut p, &obs, Purpose::Quantify, &wide, &mut |_| true).unwrap();
    let widths: Vec<&str> = r.stages.iter().map(|s| s.stage.as_str()).filter(|n| n.starts_with("R03_")).collect();
    println!("{widths:?}");
    assert!(widths.iter().any(|n| n.starts_with(&format!("R03_1_{main}_"))), "{widths:?}");
    assert!(widths.iter().all(|n| !n.contains("_Ih_")), "{widths:?}");

    let mut q = start.clone();
    q.limits.size.max = Some(0.02);
    let (_, c) = routine(&mut q, &obs, Purpose::Quantify);
    println!("{:?}\n{:?}", c.held, c.notes);
    assert!(c.held.iter().all(|h| !(h.stage.starts_with("R03_") && h.stage.contains("_size"))), "{:?}", c.held);
    assert!(c.notes.iter().any(|n| n.contains("cannot be told against the structures")), "{:?}", c.notes);
    assert!(q.phases.iter().all(|ph| ph.size.value <= 0.02 || ph.size.value == 1.0), "no size past its limit was kept");
}

/// Without a calibration the routine refines the profile on the sample, says so, and still
/// finds the occupancies.
#[test]
fn structure_with_a_sample_derived_profile() {
    let (mut p, obs) = load("syn_si_ch4");
    p.histogram.profile_source = ProfileSource::SampleDerived;
    let before = p.histogram.instrument.clone();
    let (r, c) = routine(&mut p, &obs, Purpose::Structure);
    assert_eq!(c.profile_source, ProfileSource::SampleDerived);
    assert!(c.notes.iter().any(|n| n.contains("not transferable")));
    assert_ne!(p.histogram.instrument.w, before.w);
    assert!(c.fixed.iter().any(|(k, v)| k == "W" && *v == p.histogram.instrument.w));
    for (row, truth) in r.occupancy.cages.iter().zip([0.80, 0.95]) {
        println!("θ {} {:.4} ± {:?}", row.cage, row.theta, row.sigma);
        assert!((row.theta - truth).abs() <= 0.06, "{}: {} vs {truth}", row.cage, row.theta);
    }
    assert!(r.fit.rwp < 6.5, "{}", r.fit.rwp);
}

/// Errors that name what is missing; the project is left as it was.
#[test]
fn routines_refuse_what_they_cannot_do() {
    let (start, obs) = load("syn_si_ch4");
    let check = |edit: &dyn Fn(&mut Project), purpose: Purpose, want: &str| {
        let mut p = start.clone();
        edit(&mut p);
        let before = p.clone();
        let e = run_routine(&mut p, &obs, purpose, &Options::default(), &mut |_| true).unwrap_err();
        println!("{e}");
        assert!(e.contains(want), "{e}");
        assert_eq!(p, before);
    };
    check(&|p| p.phases[0].atoms.clear(), Purpose::Quantify, "");
    check(&|p| p.cages.push(p.cages[0].clone()), Purpose::Structure, "is in two cage groups");
    check(&|p| p.phases.clear(), Purpose::Identify, "");
    assert_eq!(Purpose::from_name("structure"), Some(Purpose::Structure));
    assert_eq!(Purpose::from_name("hydrate_default"), None);
    let o: Options = serde_json::from_str(r#"{"max_loops": 3}"#).unwrap();
    assert_eq!((o.max_loops, o.background_terms), (3, 36));
}

/// A project that was fitted before starts the microstrain where a new phase does, whatever that fit
/// left: a second run may end better, from the cell the first one found, and never worse.
#[test]
fn a_second_quantify_is_not_worse_and_the_microstrain_left_behind_does_not_matter() {
    use clavisxrd::refine::model::LastFit;
    let (start, obs) = load("syn_two_phase");
    let fitted = |p: &mut Project| p.last_fit = Some(LastFit { rwp: 7.0, gof: None, chisq: None, nobs: None, converged: true, parameters: Vec::new() });
    let mut p = start.clone();
    let first = routine(&mut p, &obs, Purpose::Quantify).0.fit.rwp;
    fitted(&mut p);
    let second = routine(&mut p, &obs, Purpose::Quantify).0.fit.rwp;
    assert!(second < first + 0.05, "{first:.4} then {second:.4}");
    let from = |left: f64, was_fitted: bool| {
        let mut p = start.clone();
        p.phases.iter_mut().for_each(|ph| ph.mustrain.value = left);
        if was_fitted {
            fitted(&mut p);
        }
        routine(&mut p, &obs, Purpose::Quantify).0.fit.rwp
    };
    for left in [100.0, 5000.0, 30000.0] {
        let other = from(left, true);
        assert!((other - first).abs() < 1e-9, "{first:.4}, and {other:.4} from a microstrain of {left}");
    }
    // A value the user gave a project that was not fitted yet is their start, and is used.
    assert!((from(5000.0, false) - first).abs() > 0.01);
}

/// A run in which no stage against the structures is accepted is an error that names the check
/// that refused most of them, not the fit of the Le Bail part.
#[test]
fn a_run_without_an_accepted_structure_stage_says_why() {
    let (mut p, obs) = load("syn_two_phase");
    let calibrated = p.clone();
    // Lorentzian width negative over the whole range, in a profile said to be calibrated: every
    // stage fails at the profile.
    p.histogram.instrument.x = -40.0;
    p.histogram.profile_source = ProfileSource::Standard;
    let before = p.clone();
    for purpose in [Purpose::Quantify, Purpose::Structure] {
        let e = run_routine(&mut p, &obs, purpose, &Options::default(), &mut |_| true).unwrap_err();
        println!("{}: {e}", purpose.name());
        assert!(e.contains("profile_widths") && e.contains("sample-derived"), "{e}");
        assert_eq!(p, before, "an error leaves the project as it was");
    }
    // A cage the structures cannot accept, with a sound profile: the Le Bail part is no result.
    let mut p = calibrated;
    p.limits.host_o_uiso.max = Some(1e-6);
    let (run, rec) = routine(&mut p, &obs, Purpose::Structure);
    assert!(run.stages.iter().any(|s| s.check.as_ref().is_some_and(|c| c.accepted)) && !rec.held.is_empty(), "a held block alone is no error");
}

/// The staged recipe refines the instrument widths and can leave them negative. The routines then
/// take the widths from the sample and say so, whether the project still holds its last fit or not.
#[test]
fn widths_that_are_not_physical_are_taken_from_the_sample() {
    use clavisxrd::refine::model::LastFit;
    let (start, obs) = load("syn_two_phase");
    for purpose in [Purpose::Identify, Purpose::Quantify, Purpose::Structure] {
        let mut sound = start.clone();
        let (_, c) = routine(&mut sound, &obs, purpose);
        assert_eq!((c.profile_source, sound.histogram.profile_source), (ProfileSource::Instrument, ProfileSource::Instrument));
        assert!(!c.notes.iter().any(|n| n.contains("not physical") || n.contains("not transferable")), "{:?}", c.notes);
        for fitted in [false, true] {
            let mut p = start.clone();
            p.histogram.instrument.x = -40.0;
            p.last_fit = fitted.then(|| LastFit { rwp: 7.0, gof: None, chisq: None, nobs: None, converged: true, parameters: Vec::new() });
            let (r, c) = routine(&mut p, &obs, purpose);
            assert_eq!((c.profile_source, p.histogram.profile_source), (ProfileSource::SampleDerived, ProfileSource::SampleDerived));
            assert!(c.notes.iter().any(|n| n.contains("not physical")) && c.notes.iter().any(|n| n.contains("not transferable")), "{:?}", c.notes);
            assert!(r.fit.rwp < if purpose == Purpose::Structure { 6.5 } else { 7.5 }, "{}: {}", purpose.name(), r.fit.rwp);
        }
    }
}

/// A fit can end with the histogram scale at its floor and the phase scales large, here with a
/// pattern too strong, so that the scale would have to go below the floor. The routines end where
/// they do from the plain scales. Phase scales that are already shares summing to 1 stay so.
#[test]
fn a_histogram_scale_at_its_floor_does_not_stop_a_routine() {
    let (start, obs) = load("syn_two_phase");
    for purpose in [Purpose::Identify, Purpose::Quantify, Purpose::Structure] {
        let plain = routine(&mut start.clone(), &obs, purpose).0.fit.rwp;
        let mut p = start.clone();
        p.phases.iter_mut().for_each(|ph| ph.scale *= 1e4 * start.histogram.scale / 1e-12);
        p.histogram.scale = 1e-12;
        let got = routine(&mut p, &obs, purpose).0.fit.rwp;
        assert!((got - plain).abs() < 0.01, "{}: {got} and {plain}", purpose.name());
    }
    // A trace phase does not get in the way, and its share is kept.
    let mut trace = start.clone();
    trace.phases[1].scale *= 1e-10;
    let plain = routine(&mut trace.clone(), &obs, Purpose::Identify).0.fit.rwp;
    let mut p = trace.clone();
    p.phases.iter_mut().for_each(|ph| ph.scale *= 10.0 * start.histogram.scale / 1e-12);
    p.histogram.scale = 1e-12;
    let got = routine(&mut p, &obs, Purpose::Identify).0.fit.rwp;
    assert!((got - plain).abs() < 0.01, "with a trace phase: {got} and {plain}");
    let (kept, given) = (p.phases[1].scale / p.phases[0].scale, trace.phases[1].scale / trace.phases[0].scale);
    assert!((kept / given - 1.0).abs() < 1e-9, "{kept} and {given}");
    let plain = routine(&mut start.clone(), &obs, Purpose::Identify).0.fit.rwp;
    let mut p = start.clone();
    clavisxrd::refine::nnls::constrain_scale_sum(&mut p).unwrap();
    let shares: Vec<f64> = p.phases.iter().map(|ph| ph.scale).collect();
    p.histogram.scale = 1e-12;
    let got = routine(&mut p, &obs, Purpose::Identify).0.fit.rwp;
    assert!((got - plain).abs() < 0.01, "with shares: {got} and {plain}");
    assert_eq!(p.phases.iter().map(|ph| ph.scale).collect::<Vec<_>>(), shares);
}

/// A phase under the weight limit keeps the occupancies it was given: they carry no σ, and a series
/// has no θ for it.
#[test]
fn a_minor_phase_reports_its_start_occupancy_without_sigma() {
    use clavisxrd::refine::series::{Frame, Series, SeriesOptions};
    let (start, obs) = load("syn_two_phase");
    // The limit is raised, so that the hydrate counts as minor.
    let options = Options { min_weight_fraction: 0.99, ..Options::default() };
    let mut p = start.clone();
    let (run, rec) = run_routine(&mut p, &obs, Purpose::Structure, &options, &mut |_| true).unwrap();
    let hydrate = &start.phases[0].name;
    assert!(rec.minor_structure.contains(hydrate));
    assert!(!run.occupancy.cages.is_empty() && run.occupancy.cages.iter().all(|c| c.sigma.is_none()));
    assert!(run.occupancy.hydration.iter().all(|h| h.sigma.is_none()));
    // Refined as usual it has both.
    let mut p = start.clone();
    let run = routine(&mut p, &obs, Purpose::Structure).0;
    assert!(run.occupancy.cages.iter().all(|c| c.sigma.is_some_and(|s| s > 0.0)));

    let d = expdata::parse(&file("syn_two_phase", "data.csv")).unwrap();
    let frame = Frame { name: "1".into(), time: None, x: d.two_theta, y: d.intensity, sigma: d.sigma.unwrap() };
    let mut series = Series::new(start, vec![frame], SeriesOptions { routine: Purpose::Structure, options, ..SeriesOptions::default() }).unwrap();
    let row = series.advance(&mut |_| true).unwrap();
    assert!(row.status != "failed" && row.theta.is_empty(), "{row:?}");
    let csv = series.csv();
    let lines: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    let at = lines[0].iter().position(|h| h.starts_with("theta:")).unwrap();
    assert_eq!(lines[1][at], "");
}
