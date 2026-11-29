// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 4: structure H with its three cages (`fixtures/golden/guests/d_*`): Xe in the small
//! and medium cages, rigid neohexane filling the large one.

mod common;

use clavisxrd::expdata;
use clavisxrd::refine::cages::{hydrate_constraints, occupancy};
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::{vary_list, Progress};
use clavisxrd::refine::routines::{run_routine, Options, Purpose};

fn text(name: &str) -> String {
    std::fs::read_to_string(common::root().join("fixtures/golden/guests").join(name)).unwrap()
}

fn start() -> (Project, Observed) {
    let mut p = Project::from_json(&text("d_start.json")).unwrap();
    // The large cage holds one neohexane: its occupancy stays at one.
    p.cages.iter_mut().filter(|g| g.cage == "LC").for_each(|g| g.full = true);
    p.constraints = hydrate_constraints(&p).unwrap();
    let d = expdata::parse(&text("d_data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn blocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_full_cage_keeps_its_occupancy() {
    let (p, _) = start();
    let label = |id: &ParamId| match id {
        ParamId::Frac(_, i) => p.phases[0].atoms[*i].label.clone(),
        other => panic!("{other:?}"),
    };
    let all: Vec<String> = vary_list(&p, &blocks(&["guest_occ@0"])).unwrap().iter().map(label).collect();
    assert_eq!(all, ["Xe_SC", "Xe_MC"]);
    assert!(vary_list(&p, &blocks(&["guest_occ@0/LC"])).unwrap().is_empty());
    let mc: Vec<String> = vary_list(&p, &blocks(&["guest_occ@0/MC"])).unwrap().iter().map(label).collect();
    assert_eq!(mc, ["Xe_MC"]);
    // 34 waters over 3 + 1.4 + 1 guests at the start.
    let o = occupancy(&p, None).unwrap();
    assert!((o.hydration[0].number - 34.0 / 5.4).abs() < 1e-9, "{:?}", o.hydration);
}

#[test]
fn a_cage_the_framework_lacks_is_refused() {
    let (mut p, obs) = start();
    p.cages[1].cage = "XC".into();
    let err = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap_err();
    println!("cage XC in sH: {err}");
    assert!(err.contains("sH") && err.contains("XC"), "{err}");
}

#[test]
fn structure_recovers_the_small_and_medium_cages() {
    let (mut p, obs) = start();
    let truth: serde_json::Value = serde_json::from_str(&text("d_start.json")).unwrap();
    let want = |cage: &str| truth["truth_theta"][cage].as_f64().unwrap();
    let t = std::time::Instant::now();
    let mut stages = Vec::new();
    let (run, checked) = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |e| {
        if let Progress::Stage(s) = e {
            stages.push(s.stage.clone());
        }
        true
    })
    .unwrap();
    println!("structure: {} stages, {:.1?}, Rwp {:.4}, status {:?}", stages.len(), t.elapsed(), run.fit.rwp, checked.status);
    for h in &checked.held {
        println!("  held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    for w in checked.warnings.iter().chain(&checked.notes) {
        println!("  note {w}");
    }
    println!("| cage | guest | theta | sigma | truth |");
    for row in &run.occupancy.cages {
        println!("| {} | {} | {:.4} | {:?} | {} |", row.cage, row.guest.as_deref().unwrap(), row.theta, row.sigma, want(&row.cage));
    }
    let h = &run.occupancy.hydration[0];
    println!("hydration number {:.3} ± {:?} ({} waters per cell)", h.number, h.sigma, h.waters_per_cell);
    let row = |cage: &str| run.occupancy.cages.iter().find(|r| r.cage == cage).unwrap();
    for cage in ["SC", "MC"] {
        let r = row(cage);
        let s = r.sigma.unwrap_or_else(|| panic!("{cage} was not refined"));
        assert!((r.theta - want(cage)).abs() <= 2.0 * s, "{cage}: {} ± {s} vs {}", r.theta, want(cage));
    }
    assert_eq!(row("LC").theta, 1.0);
    assert!(row("LC").sigma.is_none());
    assert!((h.waters_per_cell - 34.0).abs() < 1e-9);
    assert!(stages.iter().all(|s| !s.ends_with("@LC")), "no stage for the full cage: {stages:?}");
}
