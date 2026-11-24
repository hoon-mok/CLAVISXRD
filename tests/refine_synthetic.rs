// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P2-2 Todo 8: `hydrate_default` on the single- and two-phase synthetic cases against GSAS-II
//! run through the same stages from the same start model.

use std::path::PathBuf;

use clavisxrd::expdata;
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::{Constraint, Project};
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::{hydrate_default, run, Run};
use serde_json::Value;

fn file(case: &str, name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(case);
    std::fs::read_to_string(dir.join(name)).unwrap()
}

fn json(case: &str, name: &str) -> Value {
    serde_json::from_str(&file(case, name)).unwrap()
}

fn load(case: &str) -> (Project, Observed) {
    let p = Project::from_json(&file(case, "start.json")).unwrap();
    let d = expdata::parse(&file(case, "data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn fit(case: &str) -> (Project, Run) {
    let (mut p, obs) = load(case);
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    for (s, g) in r.stages.iter().zip(json(case, "stages.json").as_array().unwrap()) {
        println!("{:13} Rwp {:8.4} GSAS-II {:8.4}  cycles {}", s.stage, s.rwp, g["Rwp"].as_f64().unwrap(), s.cycles);
    }
    (p, r)
}

/// Rwp within 0.3 pp, every refined value within 2σ of GSAS-II's, weight fractions within 0.01.
fn check_final(case: &str) {
    let (p, r) = fit(case);
    let mut g = json(case, "final.json");
    g["name"] = g["case"].clone();
    let golden = Project::from_json(&g.to_string()).unwrap();
    assert!(r.converged, "{case} did not converge");
    let rwp = g["Rwp"].as_f64().unwrap();
    println!("final Rwp {:.4} GSAS-II {rwp:.4}", r.fit.rwp);
    assert!((r.fit.rwp - rwp).abs() < 0.3);

    let (mut compared, mut worst, mut off) = (0, (0.0, String::new()), Vec::new());
    for (name, sigma) in g["sigma"].as_object().unwrap() {
        if name.starts_with("::constr") || name.ends_with("WgtFrac") {
            continue;
        }
        let id = ParamId::parse(name).unwrap();
        let z = (p.get(id).unwrap() - golden.get(id).unwrap()).abs() / sigma.as_f64().unwrap();
        compared += 1;
        if z > worst.0 {
            worst = (z, name.clone());
        }
        if z.is_nan() || z > 2.0 {
            off.push((name.clone(), z));
        }
    }
    println!("{compared} values, largest difference {:.4} σ ({})", worst.0, worst.1);
    assert!(off.is_empty(), "{case}: more than 2σ from GSAS-II: {off:?}");
    let missing: Vec<&String> =
        r.fit.names.iter().filter(|n| !n.starts_with("::constr") && !g["sigma"].as_object().unwrap().contains_key(&n.replace("::A", "::dA")) && !g["sigma"].as_object().unwrap().contains_key(*n)).collect();
    assert!(missing.is_empty(), "refined here only: {missing:?}");

    for c in &r.occupancy.cages {
        let w = g["occupancy"].as_array().unwrap().iter().find(|w| w["cage"] == c.cage.as_str()).unwrap();
        println!("θ {} {:.4} ± {:.4}  GSAS-II {:.4} ± {:.4}", c.cage, c.theta, c.sigma.unwrap(), w["theta"].as_f64().unwrap(), w["sigma"].as_f64().unwrap());
    }
    let truth = json(case, "start.json")["truth"]["weight_fractions"].clone();
    for w in &r.weight_fractions {
        let want = g["weight_fractions"][&w.phase].as_f64().unwrap();
        println!("weight fraction {} {:.5} ± {:.5}  GSAS-II {want:.5}  truth {:.5}", w.phase, w.fraction, w.sigma.unwrap(), truth[&w.phase].as_f64().unwrap());
        assert!((w.fraction - want).abs() < 0.01);
        let p = golden.phases.iter().position(|ph| ph.name == w.phase).unwrap();
        if let Some(s) = g["sigma"][&format!("{p}:0:WgtFrac")].as_f64() {
            println!("  σ GSAS-II {s:.5}");
            assert!((w.sigma.unwrap() / s - 1.0).abs() < 0.05, "σ {} vs {s}", w.sigma.unwrap());
        }
    }
}

#[test]
fn single_phase_matches_gsas() {
    check_final("syn_si_ch4");
}

#[test]
fn two_phases_match_gsas() {
    check_final("syn_two_phase");
}

/// Failure QA: the ice scale held at 0 leaves its other terms without effect.
#[test]
fn phase_held_at_zero_scale_is_not_converged() {
    let (mut p, obs) = load("syn_two_phase");
    let ice = p.phases.iter().position(|ph| ph.name == "Ih").unwrap();
    p.phases[ice].scale = 0.0;
    let cell = p.phases[ice].cell;
    let scale = ParamId::PhaseScale(ice).name();
    p.constraints.push(Constraint { kind: "hold".into(), vars: vec![scale], mults: vec![1.0], total: None });
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    let last = r.stages.last().unwrap();
    println!("Rwp {:.4}, without effect: {:?}", last.rwp, last.no_effect);
    assert!(!r.converged);
    assert!(last.no_effect.iter().any(|n| n == "1::A0"), "{:?}", last.no_effect);
    assert_eq!(p.phases[ice].scale, 0.0);
    let moved = p.phases[ice].cell.iter().zip(&cell).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(moved < 1e-9, "a phase without effect keeps its cell: moved by {moved}");
}

/// A phase whose scale starts at the floor comes back.
#[test]
fn phase_at_the_scale_floor_comes_back() {
    let (mut p, obs) = load("syn_two_phase");
    let ice = ParamId::PhaseScale(p.phases.iter().position(|ph| ph.name == "Ih").unwrap());
    p.set(ice, -5.0).unwrap();
    assert_eq!(p.get(ice).unwrap(), 1e-12);
    let r = run(&mut p, &obs, &hydrate_default(), &mut |_| true).unwrap();
    let want = json("syn_two_phase", "final.json")["Rwp"].as_f64().unwrap();
    assert!(r.converged && (r.fit.rwp - want).abs() < 0.01, "{} vs {want}", r.fit.rwp);
}

/// A held phase scale with the histogram scale refined: nothing to fit in the scan or the scale
/// stage, the rest runs.
#[test]
fn held_phase_scale_skips_its_stages() {
    let (mut p, obs) = load("syn_si_ch4");
    p.constraints.push(Constraint { kind: "hold".into(), vars: vec!["0:0:Scale".into()], mults: vec![1.0], total: None });
    let mut recipe = hydrate_default();
    recipe.stages.last_mut().unwrap().blocks.push("hist_scale".into());
    let r = run(&mut p, &obs, &recipe, &mut |_| true).unwrap();
    assert!(r.stages.iter().all(|s| s.stage != "phase_scales"));
    assert_eq!(p.phases[0].scale, 1.0);
    assert!(r.converged && (r.fit.rwp - 4.7338).abs() < 0.01, "{}", r.fit.rwp);
}
