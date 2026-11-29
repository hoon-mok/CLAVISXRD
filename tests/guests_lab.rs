// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 10: the lab examples with guest molecules of the lab's GSAS-II driver script 0.2.0 (03 R22 + N2 in sI,
//! 04 R22 + N2 in sII, 05 Xe + neohexane in sH) against the numbers of its docs/VALIDATION.md
//! (fixtures/golden/lab/validation.json). 03 and 04 are built from the framework with the
//! `SC_only` model; R22 starts at the cage centre in the best of the lab script's three orientations,
//! or where the pose search puts it. The patterns are local only; a case skips when its file is
//! absent. One set of limits and settings for every case.

mod common;

use std::path::Path;

use clavisxrd::refine::cages::hydrate_constraints;
use clavisxrd::refine::gates::warnings;
use clavisxrd::refine::guests::{apply_pose, hypothesis, Molecule};
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose, Status};
use clavisxrd::refine::search::{Search, SearchOptions, Target};
use common::root;
use serde_json::Value;

/// Rwp may be this many percentage points above the lab script's.
const RWP_PP: f64 = 1.0;
/// The main phase's weight fraction may differ by this much.
const FRACTION: f64 = 0.03;
/// A refined cage occupancy may differ by this much from the lab script's or the lab reference's.
const THETA: f64 = 0.10;
/// Rows outside the target after diagnosis, with the suspected cause. The plan allows one case.
const KNOWN_GAPS: &[(&str, &str)] = &[
    ("03_R22_N2_sI centre, best of three orientations", GAP_03),
    ("03_R22_N2_sI search, seed 1", GAP_03),
];
const GAP_03: &str = "The lab script's own run stops at Rwp 11.42 with sI 0.434, while the lab's reference refinement of this pattern (Rwp 8.63) has sI 0.392; the fraction here lies within 0.01 of the reference at a lower Rwp than both";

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

/// Unit quaternion r, i, j, k of a rotation matrix.
fn quaternion(m: &[[f64; 3]; 3]) -> [f64; 4] {
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace > 0.0 {
        let s = 2.0 * (trace + 1.0).sqrt();
        return [s / 4.0, (m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s];
    }
    let i = (0..3).max_by(|&a, &b| m[a][a].total_cmp(&m[b][b])).unwrap();
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let s = 2.0 * (1.0 + m[i][i] - m[j][j] - m[k][k]).sqrt();
    let mut q = [0.0; 4];
    q[0] = (m[k][j] - m[j][k]) / s;
    q[1 + i] = s / 4.0;
    q[1 + j] = (m[j][i] + m[i][j]) / s;
    q[1 + k] = (m[k][i] + m[i][k]) / s;
    q
}

struct Case {
    label: &'static str,
    theirs: Value,
    start: Project,
    obs: Observed,
    /// The hydrate phase.
    phase: String,
}

fn case(label: &'static str, validation: &Value) -> Option<Case> {
    let theirs = validation["cases"][label].clone();
    let start = json(theirs["start"].as_str().unwrap());
    let data = &start["histogram"]["data"];
    let obs = observed(data, &root().join(data["path"].as_str().unwrap()))?;
    let phase = theirs["fraction"].as_object().unwrap().keys().next().unwrap().clone();
    Some(Case { label, theirs, start: Project::from_json(&start.to_string()).unwrap(), obs, phase })
}

/// Hold the occupancies the lab script holds: their cages are full.
fn hold_fixed(p: &mut Project, theirs: &Value) {
    for key in theirs["fixed_theta"].as_array().unwrap() {
        let cage = key.as_str().unwrap().split('/').nth(1).unwrap();
        p.cages.iter_mut().filter(|g| g.cage == cage).for_each(|g| g.full = true);
    }
    for row in hydrate_constraints(p).unwrap() {
        if !p.constraints.iter().any(|c| c.kind == row.kind && c.vars == row.vars) {
            p.constraints.push(row);
        }
    }
}

/// Fit `p` with the structure routine and print its row. `Err` says why it is outside the target.
fn fit(c: &Case, start: &str, p: &mut Project, orientation: bool, extra: f64) -> Result<(), String> {
    let label = format!("{} {start}", c.label);
    let clock = std::time::Instant::now();
    let options = Options { refine_orientation: orientation, ..Options::default() };
    let (run, checked) = match run_routine(p, &c.obs, Purpose::Structure, &options, &mut |_| true) {
        Ok(out) => out,
        Err(e) => {
            println!("| {label} | failed: {e} |");
            return Err(format!("the routine failed: {e}"));
        }
    };
    let their_rwp = c.theirs["Rwp"].as_f64().unwrap();
    let their_fraction = c.theirs["fraction"][&c.phase].as_f64().unwrap();
    let ours = run.weight_fractions.iter().find(|w| w.phase == c.phase).map_or(f64::NAN, |w| w.fraction);
    let mut why = Vec::new();
    if run.fit.rwp.is_nan() || run.fit.rwp > their_rwp + RWP_PP {
        why.push(format!("Rwp {:.2} above {their_rwp:.2} + {RWP_PP}", run.fit.rwp));
    }
    if ours.is_nan() || (ours - their_fraction).abs() > FRACTION {
        why.push(format!("{} {ours:.3} against {their_fraction:.3}", c.phase));
    }
    let fixed: Vec<&str> = c.theirs["fixed_theta"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let mut thetas = Vec::new();
    for (key, theirs) in c.theirs["theta"].as_object().unwrap() {
        let cage = key.split('/').nth(1).unwrap();
        let theirs = theirs.as_f64().unwrap();
        let lab = c.theirs["reference_theta"][key].as_f64();
        let row = run.occupancy.cages.iter().find(|r| r.phase == c.phase && r.cage == cage).unwrap_or_else(|| panic!("{label}: no cage {cage}"));
        let sigma = row.sigma.map_or(String::new(), |s| format!(" ± {s:.3}"));
        thetas.push(format!("{key} {:.3}{sigma} ({theirs:.3}{})", row.theta, lab.map_or(String::new(), |l| format!(", lab {l:.3}"))));
        if fixed.contains(&key.as_str()) {
            if (row.theta - theirs).abs() > 1e-9 {
                why.push(format!("{key} {:.3} is not held at {theirs}", row.theta));
            }
        } else if !((row.theta - theirs).abs() <= THETA || lab.is_some_and(|l| (row.theta - l).abs() <= THETA)) {
            why.push(format!("θ {key} {:.3} against {theirs:.3}", row.theta));
        }
    }
    why.extend(warnings(p).into_iter().filter(|w| w.contains("outside its limit")));
    let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
    println!(
        "| {label} | {:.2} | {their_rwp:.2}, lab {:.2} | {} {ours:.3} | {their_fraction:.3}, lab {:.3} | {} | {status}, {} held | {:.0} s | {} |",
        run.fit.rwp,
        c.theirs["reference_Rwp"].as_f64().unwrap(),
        c.phase,
        c.theirs["reference_fraction"][&c.phase].as_f64().unwrap(),
        thetas.join("; "),
        checked.held.len(),
        clock.elapsed().as_secs_f64() + extra,
        if why.is_empty() { "inside".to_string() } else { why.join("; ") },
    );
    for h in &checked.held {
        println!("    {label}: held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    for w in checked.warnings.iter().chain(&checked.notes) {
        println!("    {label}: note {w}");
    }
    if why.is_empty() {
        Ok(())
    } else {
        Err(why.join("; "))
    }
}

/// A row outside the target fails unless it is a recorded gap; a recorded gap that is inside fails too.
fn judge(label: String, out: Result<(), String>, failed: &mut Vec<String>) {
    let gap = KNOWN_GAPS.iter().find(|(c, _)| *c == label);
    match (out, gap) {
        (Err(why), Some((_, cause))) => println!("    KNOWN_GAP {label}: {why}. Suspected cause: {cause}"),
        (Err(why), None) => failed.push(format!("{label}: {why}")),
        (Ok(()), Some(_)) => failed.push(format!("{label} is inside the target now; take it off KNOWN_GAPS")),
        (Ok(()), None) => {}
    }
}

const HEAD: &str = "| case and start | Rwp | script Rwp, lab | main phase | script, lab | θ (script, lab) | status | work | target |";

/// 03 and 04: the framework with stand-in atoms becomes the `SC_only` model.
fn mixed(label: &'static str) {
    let v = json("fixtures/golden/lab/validation.json");
    let Some(c) = case(label, &v) else { return };
    let m = &v["molecules"];
    let molecule = |name: &str| Molecule::new(name, serde_json::from_value(m[name]["elements"].clone()).unwrap(), serde_json::from_value(m[name]["xyz"].clone()).unwrap()).unwrap();
    let mut built = c.start.clone();
    hypothesis(&mut built, &c.phase, c.theirs["hypothesis"].as_str().unwrap(), &[molecule("R22"), molecule("N2")]).unwrap();
    hold_fixed(&mut built, &c.theirs);
    // Background, profile and scales first, so that a pose is judged on the Bragg intensities.
    let clock = std::time::Instant::now();
    let mut ready = built.clone();
    run_routine(&mut ready, &c.obs, Purpose::Quantify, &Options::default(), &mut |_| true).unwrap();
    let before = clock.elapsed().as_secs_f64();
    let target = [Target { phase: c.phase.clone(), guest: "R22".into(), cage: "LC".into() }];
    let rotations: Vec<[[f64; 3]; 3]> = serde_json::from_value(m["r22_rotations"].clone()).unwrap();

    let clock = std::time::Instant::now();
    let listed = SearchOptions { orientations: Some(rotations.iter().map(quaternion).collect()), ..SearchOptions::default() };
    let ranked = Search::new(&ready, &c.obs, &target, listed).unwrap().run(&mut |_| true).unwrap();
    let preset = ranked[0].poses[0].pose;
    println!("    {label}: three orientations at the centre, Rwp {:?}", ranked.iter().map(|r| (r.rwp * 100.0).round() / 100.0).collect::<Vec<_>>());
    let scored = before + clock.elapsed().as_secs_f64();

    let clock = std::time::Instant::now();
    let mut search = Search::new(&ready, &c.obs, &target, SearchOptions::default()).unwrap();
    let ranked = search.run(&mut |_| true).unwrap();
    let found = ranked[0].poses[0].pose;
    let off = found.offset.iter().map(|x| x * x).sum::<f64>().sqrt();
    println!("    {label}: search, seed 1, {} moves: Rwp {:.2}, {off:.2} Å off the centre, reached by {} of 4, {} poses listed", search.total(), ranked[0].rwp, ranked[0].reached, ranked.len());
    let searched = before + clock.elapsed().as_secs_f64();

    let mut failed = Vec::new();
    println!("{HEAD}");
    for (start, pose, orientation, extra, judged) in [
        ("centre, best of three orientations", preset, false, scored, true),
        ("search, seed 1", found, false, searched, true),
        ("centre, orientation refined", preset, true, scored, false),
    ] {
        let mut p = built.clone();
        apply_pose(&mut p, &c.phase, "R22", "LC", &pose).unwrap();
        let out = fit(&c, start, &mut p, orientation, extra);
        if judged {
            judge(format!("{label} {start}"), out, &mut failed);
        } else if let Err(why) = out {
            println!("    PRINTED ONLY {label} {start}: {why}");
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn r22_and_n2_in_si() {
    mixed("03_R22_N2_sI");
}

#[test]
fn r22_and_n2_in_sii() {
    mixed("04_R22_N2_sII");
}

/// 05: the complete model, neohexane as a rigid body filling the large cage.
#[test]
fn xe_and_neohexane_in_sh() {
    let v = json("fixtures/golden/lab/validation.json");
    let label = "05_Xe_NH_sH";
    let Some(c) = case(label, &v) else { return };
    let mut built = c.start.clone();
    hold_fixed(&mut built, &c.theirs);
    let mut failed = Vec::new();
    println!("{HEAD}");
    judge(format!("{label} model as given"), fit(&c, "model as given", &mut built.clone(), false, 0.0), &mut failed);
    if let Err(why) = fit(&c, "orientation refined", &mut built.clone(), true, 0.0) {
        println!("    PRINTED ONLY {label} orientation refined: {why}");
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn at_most_one_case_is_a_recorded_gap() {
    let cases: std::collections::BTreeSet<&str> = KNOWN_GAPS.iter().map(|(label, _)| &label[..2]).collect();
    assert!(cases.len() <= 1, "{cases:?}");
}
