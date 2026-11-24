// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P2-2 Todo 9: `hydrate_default` on measured patterns against GSAS-II run through the same stages
//! from the same start model. The patterns are local only; a test skips when its file is absent.

use std::path::{Path, PathBuf};

use clavisxrd::io::{bmpmask::parse_bmp_mask, image, imctrl::parse_imctrl, tiff::parse_tiff};
use clavisxrd::refine::cages::{guests, hydrate_constraints, occupancy};
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::{Constraint, Project};
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::{hydrate_default, run, Run};
use serde_json::Value;

const RWP_PP: f64 = 0.3;
const THETA: f64 = 0.02;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn text(case: &str, name: &str) -> String {
    std::fs::read_to_string(root().join("fixtures/golden/refine").join(case).join(name)).unwrap()
}

fn json(case: &str, name: &str) -> Value {
    serde_json::from_str(&text(case, name)).unwrap()
}

/// The points inside the 2θ range, weighted as the golden generator does. None when the file is absent.
fn observed(data: &Value) -> Option<Observed> {
    let rel = data["path"].as_str().unwrap();
    let path: &Path = &root().join(rel);
    let Ok(raw) = std::fs::read_to_string(path) else {
        println!("skipped: {rel} not present");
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

fn load(case: &str) -> Option<(Project, Observed)> {
    let start = json(case, "start.json");
    let obs = observed(&start["histogram"]["data"])?;
    Some((Project::from_json(&start.to_string()).unwrap(), obs))
}

fn golden(case: &str) -> (Project, Value) {
    let mut g = json(case, "final.json");
    g["name"] = g["case"].clone();
    (Project::from_json(&g.to_string()).unwrap(), g)
}

/// θ of every cage against GSAS-II: |Δ| ≤ max(2σ_GSAS, 0.02).
fn theta_misses(r: &Run, g: &Value) -> Vec<String> {
    let mut off = Vec::new();
    for w in g["occupancy"].as_array().unwrap().iter().filter(|w| w["cage"] != "hydration_number") {
        let (theta, s) = (w["theta"].as_f64().unwrap(), w["sigma"].as_f64().unwrap());
        let c = r.occupancy.cages.iter().find(|c| w["cage"] == c.cage.as_str()).unwrap();
        let line = format!("θ {} {:.4} ± {:.4}  GSAS-II {theta:.4} ± {s:.4}", c.cage, c.theta, c.sigma.unwrap_or(f64::NAN));
        println!("{line}");
        let d = (c.theta - theta).abs();
        if d.is_nan() || d > THETA.max(2.0 * s) {
            off.push(line);
        }
    }
    off
}

fn check(case: &str) {
    let Some((p, obs)) = load(case) else { return };
    check_from(case, p, obs);
}

fn check_from(case: &str, mut p: Project, obs: Observed) {
    let clock = std::time::Instant::now();
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    println!("{case}: {} points, {:.1} s", obs.x.len(), clock.elapsed().as_secs_f64());
    let stages = json(case, "stages.json");
    let stages = stages.as_array().unwrap();
    assert_eq!(obs.x.len() as u64, stages[0]["Nobs"].as_u64().unwrap(), "{case}: not the points GSAS-II fitted");
    for i in 0..r.stages.len().max(stages.len()) {
        let ours = r.stages.get(i).map(|s| format!("{:13} Rwp {:8.4} cycles {:2} no effect {:?} singular {:?}", s.stage, s.rwp, s.cycles, s.no_effect, s.singular));
        let gsas = stages.get(i).map(|s| format!("GSAS-II {:13} {:8.4}", s["stage"].as_str().unwrap(), s["Rwp"].as_f64().unwrap()));
        println!("{} | {}", ours.unwrap_or_default(), gsas.unwrap_or_default());
    }
    let (gp, g) = golden(case);
    let mut off = Vec::new();
    let rwp = g["Rwp"].as_f64().unwrap();
    println!("final Rwp {:.4} GSAS-II {rwp:.4}  converged {}", r.fit.rwp, r.converged);
    let d = (r.fit.rwp - rwp).abs();
    if d.is_nan() || d > RWP_PP {
        off.push(format!("Rwp {:.4} vs {rwp:.4}", r.fit.rwp));
    }
    off.extend(theta_misses(&r, &g));
    for (name, s) in g["sigma"].as_object().unwrap() {
        let Ok(id @ ParamId::A(..)) = ParamId::parse(name) else { continue };
        let (x, y, s) = (p.get(id).unwrap(), gp.get(id).unwrap(), s.as_f64().unwrap());
        let z = (x - y).abs() / s;
        println!("{name} {x:.8e} GSAS-II {y:.8e} ± {s:.1e}: {z:.2} σ");
        if z.is_nan() || z > 3.0 {
            off.push(format!("{name}: {z:.2} σ"));
        }
    }
    for (a, b) in p.phases.iter().zip(&gp.phases) {
        println!("cell {} {:?} GSAS-II {:?}", a.name, &a.cell[..3], &b.cell[..3]);
    }
    assert!(off.is_empty(), "{case}: {off:#?}");
}

#[test]
fn ra01_ch4() {
    check("ra01_ch4");
}

#[test]
fn ra02_thf() {
    check("ra02_thf");
}

#[test]
#[ignore = "GSAS-II aborts at water Uiso -1.45 Å², θ_SC 404 ± 116 (correlation 1.00 with its Uiso); our fit stops elsewhere on the same steps of the thermal factor"]
fn ra03_r22n2_si() {
    check("ra03_r22n2_si");
}

#[test]
#[ignore = "GSAS-II aborts at water Uiso -1.03 Å², θ_LC 2.37; the thermal factor steps from e to 1 at negative U, χ² jumps there and each fit stops on its own step"]
fn ra04_r22n2_sii() {
    check("ra04_r22n2_sii");
}

#[test]
fn ra05_xe_nh_sh() {
    check("ra05_xe_nh_sh");
}

#[test]
fn tbpb_v1() {
    check("tbpb_v1");
}

/// The TBPB image integrated here, cut to the points GSAS-II refined (σ = √I, as 1/I weights).
fn tbpb_v2_observed() -> Option<(Project, Observed)> {
    let (p, golden) = load("tbpb_v2")?;
    let data = json("tbpb_v2", "start.json")["histogram"]["data"].clone();
    let read = |k: &str| std::fs::read(root().join(data["integration"][k].as_str().unwrap())).ok();
    let (Some(tif), Some(mask), Some(ctrl)) = (read("image"), read("mask"), read("imctrl")) else {
        println!("skipped: TBPB image not present");
        return None;
    };
    let mut m = parse_imctrl(std::str::from_utf8(&ctrl).unwrap()).unwrap();
    m.extend(data["integration"]["extra"].as_object().unwrap().clone());
    let r = image::integrate(&parse_tiff(&tif).unwrap(), Some(&parse_bmp_mask(&mask).unwrap()), &image::Controls::from_map(&m).unwrap()).unwrap();
    let (lo, hi) = (data["two_theta"][0].as_f64().unwrap(), data["two_theta"][1].as_f64().unwrap());
    let pat = &r.patterns[0];
    let use_: Vec<usize> = (0..r.two_theta.len()).filter(|&i| r.two_theta[i] >= lo && r.two_theta[i] <= hi && pat.intensity[i] > 0.0).collect();
    let pick = |v: &[f64]| use_.iter().map(|&i| v[i]).collect::<Vec<_>>();
    let (x, y, s) = (pick(&r.two_theta), pick(&pat.intensity), pick(&pat.sigma));
    assert_eq!(x.len(), golden.x.len());
    let worst = y.iter().zip(&golden.y).map(|(a, b)| (a - b).abs() / b).fold(0.0, f64::max);
    println!("tbpb_v2: {} pixels, worst bin against GSAS-II {worst:.1e}", r.pixels_used);
    assert!(worst < 1e-3);
    Some((p, Observed::from_sigma(x, y, &s)))
}

#[test]
fn tbpb_v2() {
    let Some((p, obs)) = tbpb_v2_observed() else { return };
    let lab = json("tbpb_v2", "start.json")["lab_2_gpx_rwp_for_reference"].as_f64().unwrap();
    println!("lab 2.gpx (36 background terms, rigid body): Rwp {lab} %");
    check_from("tbpb_v2", p, obs);
}

/// Failure QA: without the TBP+ cation the fit is more than 1 pp worse.
#[test]
fn tbpb_v2_without_the_cation_fits_worse() {
    let Some((mut p, obs)) = tbpb_v2_observed() else { return };
    let full = golden("tbpb_v2").1["Rwp"].as_f64().unwrap();
    let g = p.cages.remove(0);
    let ph = p.phases.iter_mut().find(|ph| ph.name == g.phase).unwrap();
    ph.atoms.retain(|a| !g.atoms.contains(&a.label));
    p.constraints = hydrate_constraints(&p).unwrap();
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    println!("without the cation: Rwp {:.4}, with it {full:.4}", r.fit.rwp);
    assert!(r.fit.rwp > full + 1.0);
}

/// Failure QA: every cage occupancy forced to 0.5 and held fails the θ check.
#[test]
fn held_half_occupancy_fails_the_theta_check() {
    let Some((mut p, obs)) = load("ra01_ch4") else { return };
    let start = occupancy(&p, None).unwrap();
    for (g, c) in p.cages.clone().iter().zip(&start.cages) {
        assert_eq!(g.cage, c.cage);
        let i = p.phases.iter().position(|ph| ph.name == g.phase).unwrap();
        for a in guests(&p, i).unwrap() {
            if !g.atoms.contains(&p.phases[i].atoms[a].label) {
                continue;
            }
            let id = ParamId::Frac(i, a);
            p.set(id, p.get(id).unwrap() * 0.5 / c.theta).unwrap();
            p.constraints.push(Constraint { kind: "hold".into(), vars: vec![id.name()], mults: vec![1.0], total: None });
        }
    }
    assert!(occupancy(&p, None).unwrap().cages.iter().all(|c| (c.theta - 0.5).abs() < 1e-12));
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    let off = theta_misses(&r, &golden("ra01_ch4").1);
    assert_eq!(off.len(), 2, "{off:?}");
}
