// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-A Todo 12: the `structure` routine on the lab examples of the lab's GSAS-II driver script 0.2.0, against the numbers
//! of its docs/VALIDATION.md (fixtures/golden/lab/validation.json). The patterns are local
//! only; a case skips when its file is absent. One set of limits and settings for every case.

mod common;

use std::path::{Path, PathBuf};

use clavisxrd::refine::gates::warnings;
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose, Status};
use common::root;
use serde_json::Value;

/// Rwp may be this many percentage points above the lab script's.
const RWP_PP: f64 = 1.0;
/// The main phase's weight fraction may differ by this much.
const FRACTION: f64 = 0.03;
/// Cases outside the target after diagnosis, with the suspected cause. The plan allows two.
const KNOWN_GAPS: &[(&str, &str)] = &[
    (
        "08_insitu 30 min",
        "early sI peaks are very broad; the lab script keeps a narrow profile for them and reports less sI, here the fraction rises steadily from frame to frame at a lower Rwp",
    ),
    (
        "08_insitu 160 min",
        "weak pattern after dissociation; the sI microstrain is refused at the 30 000 limit and the profiles of the two programs differ, so the little intensity left is shared differently",
    ),
];

fn json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))).unwrap()
}

/// The points of `path` inside the 2θ range of the start model, weighted as its `data` says.
fn observed(data: &Value, path: &Path) -> Option<Observed> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        println!("skipped: {} not present", path.display());
        return None;
    };
    let cols: Vec<usize> = data["columns"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap() as usize - 1).collect();
    let (lo, hi) = (data["two_theta"][0].as_f64().unwrap(), data["two_theta"][1].as_f64().unwrap());
    let poisson = data["weight_mode"] == "poisson";
    let (mut x, mut y, mut s) = (Vec::new(), Vec::new(), Vec::new());
    for line in raw.lines() {
        let Ok(v) = line.split_whitespace().map(str::parse::<f64>).collect::<Result<Vec<_>, _>>() else { continue };
        if v.len() < cols.len() || v[cols[0]] < lo || v[cols[0]] > hi {
            continue;
        }
        x.push(v[cols[0]]);
        y.push(v[cols[1]]);
        s.push(if poisson { v[cols[1]].max(1.0).sqrt() } else { v[cols[2]] });
    }
    Some(Observed::from_sigma(x, y, &s))
}

struct Target<'a> {
    label: String,
    start: &'a str,
    /// Another pattern than the start model names (a frame of the in-situ series).
    pattern: Option<PathBuf>,
    theirs: &'a Value,
    /// The main phase must also be above this fraction.
    at_least: Option<f64>,
}

/// Run one case and print its row. `Err` says why it is outside the target.
fn compare(t: &Target) -> Option<Result<(), String>> {
    let start = json(t.start);
    let data = &start["histogram"]["data"];
    let path = t.pattern.clone().unwrap_or_else(|| root().join(data["path"].as_str().unwrap()));
    let obs = observed(data, &path)?;
    let mut p = Project::from_json(&start.to_string()).unwrap();
    let clock = std::time::Instant::now();
    let (run, checked) = match run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true) {
        Ok(out) => out,
        Err(e) => {
            println!("| {} | failed: {e} |", t.label);
            return Some(Err(format!("the routine failed: {e}")));
        }
    };
    let (phase, their_fraction) = t.theirs["fraction"].as_object().unwrap().iter().next().map(|(k, v)| (k.as_str(), v.as_f64().unwrap())).unwrap();
    let ours = run.weight_fractions.iter().find(|w| w.phase == phase).map_or(f64::NAN, |w| w.fraction);
    let their_rwp = t.theirs["Rwp"].as_f64().unwrap();
    let outside: Vec<String> = warnings(&p).into_iter().filter(|w| w.contains("outside its limit")).collect();
    let mut why = Vec::new();
    if run.fit.rwp.is_nan() || run.fit.rwp > their_rwp + RWP_PP {
        why.push(format!("Rwp {:.2} above {their_rwp:.2} + {RWP_PP}", run.fit.rwp));
    }
    if ours.is_nan() || (ours - their_fraction).abs() > FRACTION {
        why.push(format!("{phase} {ours:.3} against {their_fraction:.3}"));
    }
    if t.at_least.is_some_and(|f| ours.is_nan() || ours <= f) {
        why.push(format!("{phase} {ours:.3} not above {}", t.at_least.unwrap()));
    }
    why.extend(outside);
    let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
    // What the structure stages changed: the fraction with the structures as given, after the scale part.
    let scales_only = {
        let mut q = Project::from_json(&start.to_string()).unwrap();
        run_routine(&mut q, &obs, Purpose::Quantify, &Options::default(), &mut |_| true).ok().and_then(|(r, _)| r.weight_fractions.iter().find(|w| w.phase == phase).map(|w| (w.fraction, r.fit.rwp)))
    };
    let widths: Vec<String> = p.phases.iter().map(|ph| format!("{} microstrain {:.0} size {:.3}", ph.name, ph.mustrain.value, ph.size.value)).collect();
    println!(
        "    {}: with the structures as given {phase} {:.3} at Rwp {:.2}; loops {} ({}); {}; share of the Le Bail intensity {:?}",
        t.label,
        scales_only.map_or(f64::NAN, |s| s.0),
        scales_only.map_or(f64::NAN, |s| s.1),
        checked.loops,
        checked.loop_end,
        widths.join(", "),
        checked.shares.iter().map(|s| (s * 1000.0).round() / 1000.0).collect::<Vec<_>>(),
    );
    for h in checked.held.iter().filter(|h| h.stage.starts_with("P_")) {
        println!("    with the structures held [{}] {}: {}", h.code, h.stage, h.reason);
    }
    println!(
        "| {} | {:.2} | {their_rwp:.2} | {phase} {ours:.3} | {their_fraction:.3} | {status} | {} held, {} warnings | {} stages, {:.0} s | {} |",
        t.label,
        run.fit.rwp,
        checked.held.len(),
        checked.warnings.len(),
        run.stages.len(),
        clock.elapsed().as_secs_f64(),
        if why.is_empty() { "inside".to_string() } else { why.join("; ") },
    );
    for h in &checked.held {
        println!("    held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    for w in checked.warnings.iter().chain(&checked.notes) {
        println!("    note {w}");
    }
    Some(if why.is_empty() { Ok(()) } else { Err(why.join("; ")) })
}

/// A case outside the target fails unless it is a recorded gap; a recorded gap that is inside fails too.
fn judge(label: &str, out: Option<Result<(), String>>, recorded_only: bool, failed: &mut Vec<String>) {
    let Some(out) = out else { return };
    let gap = KNOWN_GAPS.iter().find(|(c, _)| *c == label);
    match (out, gap) {
        (Err(why), _) if recorded_only => println!("    RECORDED ONLY {label}: {why}"),
        (Err(why), Some((_, cause))) => println!("    KNOWN_GAP {label}: {why}. Suspected cause: {cause}"),
        (Err(why), None) => failed.push(format!("{label}: {why}")),
        (Ok(()), Some(_)) => failed.push(format!("{label} is inside the target now; take it off KNOWN_GAPS")),
        (Ok(()), None) => {}
    }
}

const HEAD: &str = "| case | Rwp | script Rwp | main phase | script | status | checks | work | target |";

#[test]
fn single_patterns() {
    assert!(KNOWN_GAPS.len() <= 2);
    let v = json("fixtures/golden/lab/validation.json");
    let mut failed = Vec::new();
    println!("{HEAD}");
    for case in ["01_CH4", "02_THF", "07_TBPB"] {
        let theirs = &v["cases"][case];
        let t = Target { label: case.into(), start: theirs["start"].as_str().unwrap(), pattern: None, theirs, at_least: None };
        judge(case, compare(&t), false, &mut failed);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn in_situ_frames() {
    let v = json("fixtures/golden/lab/validation.json");
    let series = &v["cases"]["08_insitu"];
    let start = series["start"].as_str().unwrap();
    let dir = root().join(json(start)["histogram"]["data"]["path"].as_str().unwrap()).parent().unwrap().to_path_buf();
    let mut minutes: Vec<u32> = series["frames"].as_object().unwrap().keys().map(|k| k.parse().unwrap()).collect();
    minutes.sort();
    let mut failed = Vec::new();
    println!("{HEAD}");
    for min in minutes {
        let theirs = &series["frames"][min.to_string()];
        let label = format!("08_insitu {min} min");
        let pattern = std::fs::read_dir(&dir).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().contains(&format!("_{min}min_"))));
        let Some(pattern) = pattern else {
            println!("skipped: no frame of {min} min in {}", dir.display());
            continue;
        };
        let t = Target { label: label.clone(), start, pattern: Some(pattern), theirs, at_least: [128, 134].contains(&min).then_some(0.90) };
        judge(&label, compare(&t), theirs["unresolved"] == true, &mut failed);
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
