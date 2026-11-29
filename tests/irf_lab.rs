// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-C Todo 3: the instrument profile from the lab's LaB6 patterns of three beamtimes, against
//! the profiles the lab accepted (`fixtures/golden/irf/lab_profiles.json`, derived numbers). The
//! patterns are local only; a case skips when its file is absent. One set of settings for all.

mod common;

use clavisxrd::refine::irf::fwhm_curve;
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose, Status};
use common::root;
use serde_json::Value;

/// The widths may differ from the lab's by this share, anywhere between the first and the last
/// reflection.
const FWHM: f64 = 0.10;
/// Rwp may be this many percentage points above the lab's.
const RWP_PP: f64 = 1.0;
/// LaB6 has its first reflection (100) here on the patterns' 2θ scale; below it no peak says
/// anything about the widths.
const FIRST_PEAK: f64 = 21.0;

fn json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(rel)).unwrap()).unwrap()
}

fn observed(path: &std::path::Path, [lo, hi]: [f64; 2]) -> Option<Observed> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        println!("skipped: {} not present", path.display());
        return None;
    };
    let (mut x, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for line in raw.lines() {
        let Ok(v) = line.split_whitespace().map(str::parse::<f64>).collect::<Result<Vec<_>, _>>() else { continue };
        if v.len() < 2 || v[0] < lo || v[0] > hi {
            continue;
        }
        x.push(v[0]);
        y.push(v[1]);
        // Two columns: counts with Poisson weights. More: the third is σ.
        s.push(if v.len() > 2 { v[2] } else { v[1].max(1.0).sqrt() });
    }
    Some(Observed::from_sigma(x, y, &s))
}

fn with_profile(p: &Project, values: &Value) -> Project {
    let mut q = p.clone();
    let i = &mut q.histogram.instrument;
    let get = |k: &str| values[k].as_f64().unwrap();
    (i.lam, i.zero, i.polariz, i.u, i.v, i.w, i.x, i.y, i.z, i.shl) = (get("Lam"), get("Zero"), get("Polariz."), get("U"), get("V"), get("W"), get("X"), get("Y"), get("Z"), get("SH/L"));
    q
}

/// Largest relative difference of the two width curves between `lo` and the end of the range.
fn width_gap(ours: &Project, theirs: &Project, lo: f64) -> (f64, f64) {
    let (mut a, mut b) = (ours.clone(), theirs.clone());
    a.histogram.limits[0] = lo;
    b.histogram.limits = a.histogram.limits;
    fwhm_curve(&a, 60).into_iter().zip(fwhm_curve(&b, 60)).map(|((x, f), (_, g))| ((f / g - 1.0).abs(), x)).fold((0.0, lo), |m, v| if v.0 > m.0 { v } else { m })
}

#[test]
fn irf_lab_three_beamtimes() {
    let lab = json("fixtures/golden/irf/lab_profiles.json");
    let range = [lab["range"][0].as_f64().unwrap(), lab["range"][1].as_f64().unwrap()];
    let mut base = Project::from_json(&std::fs::read_to_string(root().join("fixtures/golden/irf/start.json")).unwrap()).unwrap();
    base.histogram.limits = range;
    let start = with_profile(&base, &lab["cases"]["lab6_2019"]["start"]);
    println!("| pattern | Rwp | lab's Rwp | status | held | FWHM gap from the first reflection | at 2θ | gap over the whole range | Zero U V W X Y |");
    let (mut ran, mut gaps) = (0, Vec::new());
    for name in ["lab6_2019", "lab6_2022", "lab6_2025"] {
        let case = &lab["cases"][name];
        let path = root().join(".litclaude/local-data/clathriet").join(name).join(case["pattern"].as_str().unwrap());
        let Some(obs) = observed(&path, range) else { continue };
        ran += 1;
        let mut p = start.clone();
        let (run, checked) = match run_routine(&mut p, &obs, Purpose::Irf, &Options::default(), &mut |_| true) {
            Ok(out) => out,
            Err(e) => {
                println!("| {name} | failed: {e} |");
                gaps.push(format!("{name}: the routine failed: {e}"));
                continue;
            }
        };
        let theirs = with_profile(&base, &case["accepted"]);
        let (gap, at) = width_gap(&p, &theirs, FIRST_PEAK);
        let (whole, _) = width_gap(&p, &theirs, range[0]);
        let i = &p.histogram.instrument;
        let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
        let their_rwp = case["Rwp"].as_f64();
        println!(
            "| {name} | {:.3} | {} | {status} | {} | {:.1} % | {at:.1} | {:.1} % | {:.4} {:.2} {:.2} {:.2} {:.3} {:.3} |",
            run.fit.rwp,
            their_rwp.map_or("none".into(), |r| format!("{r:.3}")),
            checked.held.len(),
            100.0 * gap,
            100.0 * whole,
            i.zero,
            i.u,
            i.v,
            i.w,
            i.x,
            i.y
        );
        for h in &checked.held {
            println!("    {name}: held {} [{}]: {}", h.stage, h.code, h.reason);
        }
        for n in &checked.notes {
            println!("    {name}: note {n}");
        }
        // 2019 is a record: the lab's own extraction failed on it and the profile it kept has U −30.
        let Some(their_rwp) = their_rwp else {
            println!("    RECORDED {name}: no accepted fit of the lab to compare with");
            continue;
        };
        let mut why = Vec::new();
        if gap > FWHM {
            why.push(format!("FWHM {:.1} % from the lab's at {at:.1}°", 100.0 * gap));
        }
        if !(run.fit.rwp <= their_rwp + RWP_PP) {
            why.push(format!("Rwp {:.2} above {their_rwp:.2} + {RWP_PP}", run.fit.rwp));
        }
        if !why.is_empty() {
            gaps.push(format!("{name}: {}", why.join("; ")));
        }
    }
    if ran == 0 {
        return;
    }
    for g in &gaps {
        println!("KNOWN_GAP {g}");
    }
    assert!(gaps.len() <= 1, "{gaps:#?}");
}
