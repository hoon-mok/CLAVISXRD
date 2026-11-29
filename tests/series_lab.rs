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
