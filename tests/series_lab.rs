// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-C Todo 4: the lab's in-situ frames (example 08, local patterns) as a series. With the
//! template as every frame's start a row is the single run of `tests/robust_lab.rs`; with
//! the previous frame carried the table shows what that changes. The frames skip when absent.

mod common;

use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose};
use clavisxrd::refine::series::{Carry, Frame, Series, SeriesOptions};
use common::root;
use serde_json::Value;

fn json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(rel)).unwrap()).unwrap()
}

/// The frames of the validation list that are on disk, in order of time, with the template.
fn frames() -> Option<(Project, Vec<Frame>, String)> {
    let v = json("fixtures/golden/lab/validation.json");
    let series = &v["cases"]["08_insitu"];
    let start = json(series["start"].as_str().unwrap());
    let data = &start["histogram"]["data"];
    let dir = root().join(data["path"].as_str().unwrap()).parent().unwrap().to_path_buf();
    let cols: Vec<usize> = data["columns"].as_array().unwrap().iter().map(|c| c.as_u64().unwrap() as usize - 1).collect();
    let poisson = data["weight_mode"] == "poisson";
    let mut minutes: Vec<u32> = series["frames"].as_object().unwrap().keys().map(|k| k.parse().unwrap()).collect();
    minutes.sort();
    let mut frames = Vec::new();
    for min in minutes {
        let path = std::fs::read_dir(&dir).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().contains(&format!("_{min}min_"))));
        let Some(raw) = path.and_then(|p| std::fs::read_to_string(p).ok()) else {
            println!("skipped: no frame of {min} min in {}", dir.display());
            continue;
        };
        let mut f = Frame { name: format!("{min} min"), time: Some(min as f64), x: Vec::new(), y: Vec::new(), sigma: Vec::new() };
        for line in raw.lines() {
            let Ok(v) = line.split_whitespace().map(str::parse::<f64>).collect::<Result<Vec<_>, _>>() else { continue };
            if v.len() < cols.len() {
                continue;
            }
            f.x.push(v[cols[0]]);
            f.y.push(v[cols[1]]);
            if !poisson {
                f.sigma.push(v[cols[2]]);
            }
        }
        frames.push(f);
    }
    let phase = series["frames"].as_object().unwrap().values().next().unwrap()["fraction"].as_object().unwrap().keys().next().unwrap().clone();
    (!frames.is_empty()).then(|| (Project::from_json(&start.to_string()).unwrap(), frames, phase))
}

/// The series run to its end, with the seconds and the held stages (`stage code`) of every frame.
fn run(template: &Project, frames: &[Frame], carry: Carry) -> (Series, Vec<f64>, Vec<String>) {
    let o = SeriesOptions { routine: Purpose::Structure, carry, ..SeriesOptions::default() };
    let mut s = Series::new(template.clone(), frames.to_vec(), o).unwrap();
    let (mut seconds, mut held) = (Vec::new(), Vec::new());
    loop {
        let clock = std::time::Instant::now();
        let Some((row, fitted)) = s.advance_fitted(&mut |_| true) else { break };
        seconds.push(clock.elapsed().as_secs_f64());
        s.stamp(row.index, *seconds.last().unwrap());
        held.push(fitted.map_or(String::new(), |f| f.checked.held.iter().map(|h| format!("{} {}", h.stage, h.code)).collect::<Vec<_>>().join(", ")));
    }
    (s, seconds, held)
}

/// The points of a frame inside the limits of the template.
fn observed(template: &Project, f: &Frame) -> Observed {
    let [lo, hi] = template.histogram.limits;
    let keep: Vec<usize> = (0..f.x.len()).filter(|&i| (lo..=hi).contains(&f.x[i])).collect();
    let sigma: Vec<f64> = keep.iter().map(|&i| if f.sigma.is_empty() { f.y[i].max(1.0).sqrt() } else { f.sigma[i] }).collect();
    Observed::from_sigma(keep.iter().map(|&i| f.x[i]).collect(), keep.iter().map(|&i| f.y[i]).collect(), &sigma)
}

/// Every held entry of every frame with what a reader needs to judge it: the phase shares of the
/// Bragg intensity, the phases the routine set aside, the reason with the refused value, and the
/// Rwp of the refused call beside the Rwp the frame ends at. For the frames with a microstrain
/// refusal, the same run with the limit at 100 000 and at 300 000.
#[test]
fn series_lab_held_entries() {
    let Some((template, frames, _)) = frames() else { return };
    let names: Vec<String> = template.phases.iter().map(|p| p.name.clone()).collect();
    let line = |v: &[f64]| v.iter().map(|s| format!("{s:.3}")).collect::<Vec<_>>().join(" ");
    for f in &frames {
        let obs = observed(&template, f);
        let mut p = template.clone();
        let (run, c) = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
        let fractions: Vec<f64> = names.iter().map(|n| run.weight_fractions.iter().find(|w| &w.phase == n).map_or(f64::NAN, |w| w.fraction)).collect();
        println!("\n== {}: Rwp {:.3}, status {:?}, loop {} x{}", f.name, run.fit.rwp, c.status, c.loop_end, c.loops);
        println!("   phases {names:?}; shares of the Bragg intensity {}; weight fractions {}", line(&c.shares), line(&fractions));
        println!("   profile fixed for {:?}; atoms fixed for {:?}", c.minor_profile, c.minor_structure);
        println!("   size µm {}; microstrain {}", line(&p.phases.iter().map(|ph| ph.size.value).collect::<Vec<_>>()), line(&p.phases.iter().map(|ph| ph.mustrain.value).collect::<Vec<_>>()));
        for h in &c.held {
            let call = run.stages.iter().rev().find(|s| s.stage == h.stage);
            let rwp = call.map_or("no call recorded".to_string(), |s| format!("Rwp of the last call {:.3}, {} values", s.rwp, s.vary.len()));
            // A stage on a phase the routine itself set aside would be the routine's own doing.
            let set_aside = h.blocks.iter().any(|b| {
                let Some(p) = b.split('@').nth(1).and_then(|t| t.split('/').next()).and_then(|t| t.parse::<usize>().ok()) else { return false };
                let profile = ["mustrain", "lgmix", "size", "cells"].iter().any(|k| b.starts_with(k));
                if profile { c.minor_profile.contains(&names[p]) } else { c.minor_structure.contains(&names[p]) }
            });
            let class = match h.code.as_str() {
                _ if set_aside => "a defect: a stage on a phase that was set aside",
                "unstable" | "plateau" | "not_adopted" | "loop_limit" => "no gate: did not settle, the carry rule passes it",
                "cage_theta" | "occupancy" | "uiso_negative" | "profile" => "b limit of the data: the value leaves its physical range",
                "microstrain_max" | "guest_uiso_max" | "host_shift" | "aborted" => "c criterion: a limit or a rule that is a choice",
                other => panic!("{}: held code {other} has no class", f.name),
            };
            println!("   held | {} | {:?} | {} | {} | {rwp} | {class}", h.stage, h.blocks, h.code, h.reason);
        }
        for n in &c.notes {
            println!("   note | {n}");
        }
        if c.held.iter().any(|h| h.code == "microstrain_max") {
            for max in [100_000.0, 300_000.0] {
                let mut q = template.clone();
                q.limits.microstrain.max = Some(max);
                let (run, c) = run_routine(&mut q, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
                let fractions: Vec<f64> = names.iter().map(|n| run.weight_fractions.iter().find(|w| &w.phase == n).map_or(f64::NAN, |w| w.fraction)).collect();
                let codes: Vec<&str> = c.held.iter().map(|h| h.code.as_str()).collect();
                println!("   microstrain limit {max}: Rwp {:.3}, weight fractions {}, microstrain {}, held codes {codes:?}", run.fit.rwp, line(&fractions), line(&q.phases.iter().map(|ph| ph.mustrain.value).collect::<Vec<_>>()));
            }
        }
    }
}

#[test]
fn series_lab_in_situ_frames() {
    let Some((template, frames, phase)) = frames() else { return };
    let (by_template, t_template, held) = run(&template, &frames, Carry::Template);
    let (by_previous, t_previous, _) = run(&template, &frames, Carry::Previous);
    let fraction = |r: &clavisxrd::refine::series::Row| r.fractions.iter().find(|f| f.0 == phase).map_or(f64::NAN, |f| f.1);
    println!("| frame | carry template: Rwp | {phase} | status | held | s | carry previous: Rwp | {phase} | status | held | s |");
    let mut worse = 0;
    for (k, (a, b)) in by_template.state().rows.iter().zip(&by_previous.state().rows).enumerate() {
        println!(
            "| {} | {:.2} | {:.3} | {} | {} | {:.0} | {:.2} | {:.3} | {} | {} | {:.0} |",
            a.name,
            a.rwp.unwrap_or(f64::NAN),
            fraction(a),
            a.status,
            a.held,
            t_template[k],
            b.rwp.unwrap_or(f64::NAN),
            fraction(b),
            b.status,
            b.held,
            t_previous[k]
        );
        for r in [a, b] {
            if let Some(m) = &r.message {
                println!("    {}: failed: {m}", r.name);
            }
        }
        worse += (b.rwp.unwrap_or(f64::INFINITY) > a.rwp.unwrap_or(f64::INFINITY) + 0.2) as usize;
    }
    for (f, h) in frames.iter().zip(&held) {
        println!("held, {}: {h}", f.name);
    }
    println!("carry previous is more than 0.2 points worse on {worse} of {} frames", frames.len());
    println!("a frame without a refused value, to carry from: {}", by_previous.state().carried.is_some());
    assert!(by_template.state().rows.iter().all(|r| r.status != "failed"));
    // The first and the last frame against a run of the routine itself.
    for k in [0, frames.len() - 1] {
        let f = &frames[k];
        let [lo, hi] = template.histogram.limits;
        let keep: Vec<usize> = (0..f.x.len()).filter(|&i| (lo..=hi).contains(&f.x[i])).collect();
        let sigma: Vec<f64> = keep.iter().map(|&i| if f.sigma.is_empty() { f.y[i].max(1.0).sqrt() } else { f.sigma[i] }).collect();
        let obs = Observed::from_sigma(keep.iter().map(|&i| f.x[i]).collect(), keep.iter().map(|&i| f.y[i]).collect(), &sigma);
        let mut p = template.clone();
        let (single, _) = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
        let row = &by_template.state().rows[k];
        let theirs = single.weight_fractions.iter().find(|w| w.phase == phase).unwrap().fraction;
        println!("{}: single run Rwp {:.2}, {phase} {theirs:.3}", f.name, single.fit.rwp);
        assert_eq!((row.rwp, fraction(row)), (Some(single.fit.rwp), theirs), "{}", f.name);
    }
    let csv = by_template.csv();
    assert_eq!(csv.lines().count(), frames.len() + 1);
    println!("{}", csv.lines().next().unwrap());
}

/// P3-F row 2: the frames under the two options that are off at first, one table per way of
/// running. A row says what gate codes are left and whether the next frame would start from it.
#[test]
fn series_lab_carry_options() {
    use clavisxrd::refine::series::carries;
    let Some((template, frames, phase)) = frames() else { return };
    let ways = [
        ("template, neither option", Carry::Template, false, false),
        ("template, full cage at one", Carry::Template, false, true),
        ("previous, neither option", Carry::Previous, false, false),
        ("previous, carry over aborted", Carry::Previous, true, false),
        ("previous, full cage at one", Carry::Previous, false, true),
        ("previous, both options", Carry::Previous, true, true),
    ];
    for (name, carry, over_aborted, at_one) in ways {
        let o = SeriesOptions {
            routine: Purpose::Structure,
            carry,
            carry_over_aborted: over_aborted,
            options: Options { full_cage_at_one: at_one, ..Options::default() },
            ..SeriesOptions::default()
        };
        let mut s = Series::new(template.clone(), frames.to_vec(), o).unwrap();
        println!("\n== {name}");
        println!("| frame | status | Rwp | {phase} fraction | held | gate codes left | a start for the next | cages fixed |");
        let mut starts = 0;
        while let Some((row, fitted)) = s.advance_fitted(&mut |_| true) {
            let Some(f) = fitted else {
                println!("| {} | failed | | | | | no | |", row.name);
                continue;
            };
            let mut codes: Vec<&str> = f.checked.held.iter().map(|h| h.code.as_str()).filter(|c| !["unstable", "plateau", "not_adopted", "loop_limit"].contains(c)).collect();
            codes.sort();
            codes.dedup();
            let start = carries(&f.checked.held, over_aborted);
            starts += start as usize;
            let fraction = row.fractions.iter().find(|w| w.0 == phase).map_or(f64::NAN, |w| w.1);
            let fixed: Vec<&str> = f.checked.notes.iter().filter(|n| n.contains("fixed at 1: the fit asked")).map(|n| n.as_str()).collect();
            println!("| {} | {} | {:.3} | {fraction:.3} | {} | {} | {} | {} |", row.name, row.status, row.rwp.unwrap_or(f64::NAN), row.held, codes.join(" "), if start { "yes" } else { "no" }, fixed.join("; "));
        }
        println!("frames that are a start for the next: {starts} of {}", frames.len());
    }
}

/// P3-G row 3: the frames with a full cage fixed at 1, with and without holding a guest Uiso that
/// a fit puts just below zero. A row says what gate codes are left, whether the next frame would
/// start from it, and which Uiso were held.
#[test]
fn series_lab_uiso_option() {
    use clavisxrd::refine::series::carries;
    let Some((template, frames, phase)) = frames() else { return };
    let ways = [
        ("template, full cage", Carry::Template, false),
        ("template, full cage + hold Uiso", Carry::Template, true),
        ("previous, full cage", Carry::Previous, false),
        ("previous, full cage + hold Uiso", Carry::Previous, true),
    ];
    for (name, carry, hold) in ways {
        let o = SeriesOptions {
            routine: Purpose::Structure,
            carry,
            options: Options { full_cage_at_one: true, hold_guest_uiso: hold, ..Options::default() },
            ..SeriesOptions::default()
        };
        let mut s = Series::new(template.clone(), frames.to_vec(), o).unwrap();
        println!("\n== {name}");
        println!("| frame | status | Rwp | {phase} fraction | held | gate codes left | a start for the next | Uiso held |");
        let (mut starts, mut stages, at) = (0, 0, std::time::Instant::now());
        while let Some((row, fitted)) = s.advance_fitted(&mut |_| true) {
            let Some(f) = fitted else {
                println!("| {} | failed | | | | | no | |", row.name);
                continue;
            };
            let mut codes: Vec<&str> = f.checked.held.iter().map(|h| h.code.as_str()).filter(|c| !["unstable", "plateau", "not_adopted", "loop_limit"].contains(c)).collect();
            codes.sort();
            codes.dedup();
            let start = carries(&f.checked.held, false);
            starts += start as usize;
            stages += row.held;
            let fraction = row.fractions.iter().find(|w| w.0 == phase).map_or(f64::NAN, |w| w.1);
            let kept: Vec<&str> = f.checked.notes.iter().filter(|n| n.starts_with("Uiso of ")).map(|n| n.as_str()).collect();
            println!("| {} | {} | {:.3} | {fraction:.3} | {} | {} | {} | {} |", row.name, row.status, row.rwp.unwrap_or(f64::NAN), row.held, codes.join(" "), if start { "yes" } else { "no" }, kept.join("; "));
        }
        println!("frames that are a start for the next: {starts} of {}; held stages {stages}; {:.0} min", frames.len(), at.elapsed().as_secs_f64() / 60.0);
    }
}
