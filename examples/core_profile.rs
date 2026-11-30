// SPDX-License-Identifier: Apache-2.0
//! Where a checked routine spends its time inside the refinement core.
//! Usage: cargo run --release --features profile --example core_profile -- [routine] [start.json]
//! Without a start file: the simulated sI CH4 + ice Ih pattern of the robust fixture. A start file
//! is one of the lab cases, whose `histogram.data` names a pattern file, its columns and its range.

use clavisxrd::expdata;
use clavisxrd::prof::{take, Part};
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose};
use serde_json::Value;
use std::time::Instant;

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The pattern a lab start file names, inside its 2θ range and weighted as it says.
fn lab_pattern(root: &str, data: &Value) -> Observed {
    let raw = read(&format!("{root}/{}", data["path"].as_str().expect("histogram.data.path")));
    let cols: Vec<usize> = data["columns"].as_array().expect("columns").iter().map(|c| c.as_u64().unwrap() as usize - 1).collect();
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
    Observed::from_sigma(x, y, &s)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = env!("CARGO_MANIFEST_DIR");
    let name = args.first().map_or("structure", String::as_str);
    let purpose = [Purpose::Identify, Purpose::Quantify, Purpose::Structure].into_iter().find(|p| p.name() == name).expect("identify, quantify or structure");
    let (mut project, obs) = match args.get(1) {
        Some(start) => {
            let text = read(&format!("{root}/{start}"));
            let value: Value = serde_json::from_str(&text).expect("JSON");
            (Project::from_json(&text).expect("a project"), lab_pattern(root, &value["histogram"]["data"]))
        }
        None => {
            let project = Project::from_json(&read(&format!("{root}/fixtures/golden/robust/truth.json"))).expect("a project");
            let d = expdata::parse(&read(&format!("{root}/fixtures/golden/robust/data.csv"))).expect("a pattern");
            let [lo, hi] = project.histogram.limits;
            let keep: Vec<usize> = (0..d.two_theta.len()).filter(|&i| (lo..=hi).contains(&d.two_theta[i])).collect();
            let pick = |v: &[f64]| keep.iter().map(|&i| v[i]).collect::<Vec<f64>>();
            let sigma = match &d.sigma {
                Some(s) => pick(s),
                None => pick(&d.intensity).iter().map(|i| i.max(1.0).sqrt()).collect(),
            };
            (project, Observed::from_sigma(pick(&d.two_theta), pick(&d.intensity), &sigma))
        }
    };
    take();
    let t = Instant::now();
    let (run, checked) = run_routine(&mut project, &obs, purpose, &Options::default(), &mut |_| true).expect("the routine runs");
    let wall = t.elapsed().as_secs_f64();
    let parts = take();
    let of = |p: Part| parts.iter().find(|r| r.0 == p).map(|r| (r.1, r.2)).expect("listed");
    println!("{}: {wall:.1} s, Rwp {:.3} %, status {:?}, {} points, {} stages", purpose.name(), run.fit.rwp, checked.status, obs.y.len(), run.stages.len());
    println!("{:<12} {:>9} {:>9} {:>7}", "part", "calls", "seconds", "share");
    for (part, calls, seconds) in &parts {
        println!("{:<12} {calls:>9} {seconds:>9.2} {:>6.1}%", format!("{part:?}"), 100.0 * seconds / wall);
    }
    let numeric: f64 = parts.iter().filter(|r| format!("{:?}", r.0).starts_with("Num")).map(|r| r.2).sum();
    let (evaluate, f2, place, background) = (of(Part::Evaluate).1, of(Part::FSquared).1, of(Part::Place).1, of(Part::Background).1);
    let (refine, jacobian, normal) = (of(Part::Refine).1, of(Part::Jacobian).1, of(Part::Normal).1);
    let row = |name: &str, s: f64| println!("  {name:<50} {s:>8.2} s {:>6.1}%", 100.0 * s / wall);
    println!("\nsplit of the wall time");
    row("numerical columns (two patterns each)", numeric);
    row("rest of the Jacobian (analytic columns)", jacobian - numeric);
    row("normal equations", normal);
    row("rest of the least-squares calls (trial patterns)", refine - jacobian - normal);
    row("outside a least-squares call (gates, extraction)", wall - refine);
    println!("split of the {} pattern calculations", of(Part::Evaluate).0);
    row("structure factors computed anew", f2);
    row("profiles added to the pattern", place);
    row("background", background);
    row("rest", evaluate - f2 - place - background);
}
