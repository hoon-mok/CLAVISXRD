// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 3: two guests in one cage against GSAS-II (`fixtures/golden/guests/b_*`): R22 and N2
//! share the large cage of sI, with and without the equation that fills the cage; the cage-sum
//! gate; the limit of one cage judged on that cage's atoms.

mod common;

use clavisxrd::expdata;
use clavisxrd::refine::cages::{hydrate_constraints, occupancy, Occupancy};
use clavisxrd::refine::engine::{Engine, StageOpts};
use clavisxrd::refine::gates::{validate, Check};
use clavisxrd::refine::guests::{hypothesis, library, remove_guest};
use clavisxrd::refine::lsq::{fit, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::recipe::{vary_list, Progress};
use clavisxrd::refine::routines::{run_routine, Options, Purpose};
use serde_json::Value;

fn text(name: &str) -> String {
    std::fs::read_to_string(common::root().join("fixtures/golden/guests").join(name)).unwrap()
}

fn json(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap()
}

fn start(name: &str) -> (Project, Observed) {
    let p = Project::from_json(&text(name)).unwrap();
    let d = expdata::parse(&text("b_data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn blocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn theta(o: &Occupancy, guest: &str, cage: &str) -> (f64, Option<f64>) {
    let row = o.cages.iter().find(|r| r.guest.as_deref() == Some(guest) && r.cage == cage).unwrap_or_else(|| panic!("no row {guest}/{cage}"));
    (row.theta, row.sigma)
}

fn set_theta(p: &mut Project, guest: &str, cage: &str, theta: f64) {
    let g = p.cages.iter().find(|g| g.guest.as_deref() == Some(guest) && g.cage == cage).unwrap().clone();
    for a in p.phases[0].atoms.iter_mut().filter(|a| g.atoms.contains(&a.label)) {
        a.occ = theta * g.cages_per_cell / a.mult as f64;
    }
}

/// The least-squares call GSAS-II made: histogram scale and the large-cage occupancies.
#[test]
fn lc_occupancies_match_gsas_with_and_without_the_sum() {
    let golden = json("b_refine.json");
    println!("| run | guest/cage | ours | sigma | GSAS-II | sigma | truth |");
    for (run, file) in [("with_sum", "b_start_with_sum.json"), ("free_sum", "b_start_free_sum.json")] {
        let (mut p, obs) = start(file);
        let vary = vary_list(&p, &blocks(&["hist_scale", "guest_occ@0/LC"])).unwrap();
        let f = fit(&mut p, &obs, &vary, &Controls::default()).unwrap();
        let o = occupancy(&p, Some(&f)).unwrap();
        let rwp = golden["runs"][run]["Rwp"].as_array().unwrap().last().unwrap().as_f64().unwrap();
        assert!((f.rwp - rwp).abs() < 0.01, "{run}: Rwp {} vs GSAS-II {rwp}", f.rwp);
        for row in golden["runs"][run]["theta"].as_array().unwrap().iter().filter(|r| r["cage"] == "LC") {
            let guest = row["guest"].as_str().unwrap();
            let (want, want_sigma) = (row["theta"].as_f64().unwrap(), row["sigma"].as_f64().unwrap());
            let truth = golden["truth"][format!("{guest}/LC")].as_f64().unwrap();
            let (ours, sigma) = theta(&o, guest, "LC");
            let sigma = sigma.expect("refined, so it has a σ");
            println!("| {run} | {guest}/LC | {ours:.4} | {sigma:.4} | {want:.4} | {want_sigma:.4} | {truth} |");
            assert!((ours - want).abs() <= 2.0 * want_sigma, "{run} {guest}: {ours} vs GSAS-II {want} ± {want_sigma}");
            assert!((ours - truth).abs() <= 2.0 * sigma, "{run} {guest}: {ours} ± {sigma} vs truth {truth}");
            assert!((sigma / want_sigma - 1.0).abs() < 0.05, "{run} {guest}: σ {sigma} vs GSAS-II {want_sigma}");
        }
        let sum = o.sums.iter().find(|s| s.cage == "LC").expect("a shared cage has a sum row");
        println!("| {run} | sum LC | {:.4} | {:.4} | | | 1 |", sum.theta, sum.sigma.unwrap());
        assert_eq!(sum.guests, ["R22", "N2"]);
        if run == "with_sum" {
            assert!((sum.theta - 1.0).abs() < 1e-9 && sum.sigma.unwrap() < 1e-9, "the equation holds: {} ± {:?}", sum.theta, sum.sigma);
        } else {
            // Left free, the noise of this pattern puts the sum just above one, inside its σ.
            assert!((sum.theta - 1.0).abs() <= 2.0 * sum.sigma.unwrap(), "{} ± {:?}", sum.theta, sum.sigma);
        }
        assert!(o.sums.iter().all(|s| s.cage != "SC"), "a cage with one guest has no sum row");
    }
}

/// The hypothesis templates build the groups, the starting occupancies and the equation of a
/// shared cage, as the lab script does for its examples 03 and 04.
#[test]
fn hypotheses_build_the_groups_and_the_sum_equation() {
    let (mut host, _) = start("b_start_with_sum.json");
    for (guest, cage) in [("R22", "LC"), ("N2", "SC"), ("N2", "LC")] {
        remove_guest(&mut host, "sI", guest, cage).unwrap();
    }
    assert!(host.cages.is_empty() && host.constraints.is_empty());
    let molecules = library();
    for (name, want, shared) in [
        ("SC_only", vec![("R22", "LC", 1.0), ("N2", "SC", 0.5)], false),
        ("SC_LC", vec![("R22", "LC", 0.8), ("N2", "SC", 0.5), ("N2", "LC", 0.2)], true),
        ("pure", vec![("R22", "LC", 1.0)], false),
    ] {
        let mut p = host.clone();
        hypothesis(&mut p, "sI", name, &molecules).unwrap();
        let o = occupancy(&p, None).unwrap();
        for (guest, cage, t) in &want {
            assert!((theta(&o, guest, cage).0 - t).abs() < 1e-12, "{name}: {guest}/{cage}");
        }
        assert_eq!(p.cages.len(), want.len(), "{name}");
        let sums: Vec<_> = p.constraints.iter().filter(|c| c.total == Some(6.0)).collect();
        assert_eq!(sums.len(), usize::from(shared), "{name}: {:?}", p.constraints);
        assert_eq!(p.cages.iter().filter(|g| g.full).count(), if shared { 2 } else { 0 }, "{name}");
        // The equations are those hydrate_constraints writes, so a rebuilt list keeps the sum.
        assert_eq!(p.constraints, hydrate_constraints(&p).unwrap(), "{name}");
        if let Some(c) = sums.first() {
            // N2 lies along z at the centre, on a symmetry axis: its atoms have 24 images, not 48.
            println!("{name}: {} = {:?}, coefficients {:?}", c.vars.join(" + "), c.total, c.mults);
            assert_eq!(c.mults, [48.0, 24.0]);
            let sum = o.sums.iter().find(|s| s.cage == "LC").unwrap();
            assert!((sum.theta - 1.0).abs() < 1e-12 && sum.guests == ["R22", "N2"]);
        }
    }
    let e = hypothesis(&mut host.clone(), "sI", "SC_MC", &molecules).unwrap_err();
    println!("unknown hypothesis: {e}");
    assert!(e.contains("SC_MC") && e.contains("SC_only"));
    let e = hypothesis(&mut host.clone(), "sI", "SC_LC", &molecules[..2]).unwrap_err();
    println!("molecule missing: {e}");
    assert!(e.contains("R22"));
}

fn check_of<'a>(p: &'a Project, cells: &'a [[f64; 6]], blocks: &'a [String]) -> Check<'a> {
    Check { limits: &p.limits, start_cells: cells, start: None, host: None, blocks, structural: true }
}

/// Σθ of a cage above one is refused with the cage and both guests in the message.
#[test]
fn a_cage_filled_past_one_is_rejected_by_name() {
    let (mut p, obs) = start("b_start_free_sum.json");
    set_theta(&mut p, "R22", "LC", 0.8);
    set_theta(&mut p, "N2", "LC", 0.3);
    let cells: Vec<[f64; 6]> = p.phases.iter().map(|ph| ph.cell).collect();
    let stage = blocks(&["hist_scale"]);
    let vary = vary_list(&p, &stage).unwrap();
    let f = fit(&mut p, &obs, &vary, &Controls::default()).unwrap();
    let e = validate(&p, &f, &check_of(&p, &cells, &stage)).unwrap_err();
    println!("[{}] {}", e.code, e.message);
    assert_eq!(e.code, "cage_sum");
    assert!(e.message.contains("sI/LC") && e.message.contains("R22") && e.message.contains("N2") && e.message.contains("1.1000"), "{}", e.message);

    // In the engine: a stage that leaves the cage above one is undone and held under that name,
    // when the cage was not above one at the start of the run.
    let mut quiet = |_: &Progress| true;
    let mut below = p.clone();
    set_theta(&mut below, "N2", "LC", 0.2);
    let mut engine = Engine::new(&below, &obs, 20, &mut quiet);
    engine.project = p.clone();
    let before = engine.project.clone();
    let out = engine.stage("guest_F_SC", &blocks(&["guest_occ@0/SC"]), StageOpts { structural: true, ..StageOpts::default() }).unwrap();
    assert_eq!((out.accepted, out.error.map(|e| e.code).as_deref()), (false, Some("cage_sum")));
    assert_eq!(engine.project, before);
    assert!(engine.held.iter().any(|h| h.code == "cage_sum"), "{:?}", engine.held);

    // A run that was given the cage like this may leave it so, and no worse.
    let mut engine = Engine::new(&p, &obs, 20, &mut quiet);
    let out = engine.stage("guest_F_SC", &blocks(&["guest_occ@0/SC"]), StageOpts { structural: true, ..StageOpts::default() }).unwrap();
    assert!(out.accepted, "{:?}", out.error);

    // One guest alone above one keeps the name of the single-guest gate.
    set_theta(&mut p, "N2", "LC", 0.0);
    set_theta(&mut p, "N2", "SC", 1.05);
    assert_eq!(validate(&p, &f, &check_of(&p, &cells, &stage)).unwrap_err().code, "cage_theta");
}

/// Q10 of the P3-A review: a guest Uiso that came outside its limit in one cage does not refuse a
/// stage of another cage, or of another guest in the same cage.
#[test]
fn a_limit_is_judged_on_the_atoms_of_the_block() {
    let (start, obs) = start("b_start_with_sum.json");
    let cells: Vec<[f64; 6]> = start.phases.iter().map(|ph| ph.cell).collect();
    let far = |p: &mut Project, label: &str| p.phases[0].atoms.iter_mut().find(|a| a.label == label).unwrap().uiso = Some(0.25);
    let f = fit(&mut start.clone(), &obs, &vary_list(&start, &blocks(&["hist_scale"])).unwrap(), &Controls::default()).unwrap();
    let judge = |label: &str, block: &str| {
        let mut p = start.clone();
        far(&mut p, label);
        let stage = blocks(&[block]);
        validate(&p, &f, &check_of(&p, &cells, &stage)).map_err(|e| e.code)
    };
    println!("| atom at 0.25 | block | verdict |");
    for (label, block, want) in [
        ("N2_SC_N1", "guest_uiso@0/SC", Err("guest_uiso_max")),
        ("N2_SC_N1", "guest_uiso@0/LC", Ok(())),
        ("N2_SC_N1", "guest_uiso@0", Err("guest_uiso_max")),
        ("N2_SC_N1", "guest_uiso", Err("guest_uiso_max")),
        ("R22_LC_C1", "guest_uiso@0/LC", Err("guest_uiso_max")),
        ("R22_LC_C1", "guest_uiso@0/LC/R22", Err("guest_uiso_max")),
        ("R22_LC_C1", "guest_uiso@0/LC/N2", Ok(())),
        ("R22_LC_C1", "guest_uiso@0/SC", Ok(())),
        ("R22_LC_C1", "guest_occ@0/LC", Ok(())),
    ] {
        let got = judge(label, block);
        println!("| {label} | {block} | {got:?} |");
        assert_eq!(got, want.map_err(String::from), "{label} with {block}");
    }

    // The same through the engine: the large-cage stage is accepted and kept.
    let mut p = start.clone();
    p.constraints = hydrate_constraints(&p).unwrap();
    p.phases[0].atoms.iter_mut().filter(|a| a.label.starts_with("N2_SC")).for_each(|a| a.uiso = Some(0.25));
    let mut quiet = |_: &Progress| true;
    let mut engine = Engine::new(&p, &obs, 20, &mut quiet);
    let opts = || StageOpts { structural: true, ..StageOpts::default() };
    assert!(engine.stage("scale", &blocks(&["hist_scale"]), opts()).unwrap().accepted);
    assert!(engine.stage("LC_F", &blocks(&["guest_occ@0/LC"]), opts()).unwrap().accepted);
    let lc = engine.stage("LC", &blocks(&["guest_uiso@0/LC/R22"]), opts()).unwrap();
    println!("LC stage with the SC value outside its limit: accepted {}, Rwp {:?}", lc.accepted, lc.rwp);
    assert!(lc.accepted, "{:?}", lc.error);
    let sc = engine.stage("SC", &blocks(&["guest_occ@0/SC", "guest_uiso@0/SC"]), opts()).unwrap();
    println!("SC stage: accepted {}, {:?}", sc.accepted, sc.error.as_ref().map(|e| &e.code));
    assert!(vary_list(&start, &blocks(&["guest_occ@0/LC/Xe"])).unwrap_err().contains("no such cage group"));
}

fn routine(p: &mut Project, obs: &Observed) -> (Occupancy, clavisxrd::refine::routines::Checked, Vec<String>) {
    let t = std::time::Instant::now();
    let mut stages = Vec::new();
    let (run, checked) = run_routine(p, obs, Purpose::Structure, &Options::default(), &mut |e| {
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
    (run.occupancy, checked, stages)
}

/// The checked routine on the shared cage: with the equation the cage is full, without it the
/// sum is never past one, and each guest of the shared cage has its own stage.
#[test]
fn structure_runs_two_guests_in_one_cage() {
    let truth = json("b_refine.json")["truth"].clone();
    let want = |guest: &str, cage: &str| truth[format!("{guest}/{cage}")].as_f64().unwrap();
    println!("| start | guest/cage | theta | sigma | truth |");
    for (file, full) in [("b_start_with_sum.json", true), ("b_start_free_sum.json", false)] {
        let (mut p, obs) = start(file);
        if full {
            p.cages.iter_mut().filter(|g| g.cage == "LC").for_each(|g| g.full = true);
        }
        // The routine takes a project with its hydrate equations, as the page writes them.
        p.constraints = hydrate_constraints(&p).unwrap();
        assert_eq!(p.constraints.iter().filter(|c| c.total == Some(6.0)).count(), usize::from(full));
        let (o, checked, stages) = routine(&mut p, &obs);
        for row in &o.cages {
            let guest = row.guest.as_deref().unwrap();
            println!("| {file} | {guest}/{} | {:.4} | {:?} | {} |", row.cage, row.theta, row.sigma, want(guest, &row.cage));
        }
        let sum = o.sums.iter().find(|s| s.cage == "LC").unwrap();
        println!("| {file} | sum LC | {:.4} | {:?} | 1 |", sum.theta, sum.sigma);
        assert!(sum.theta <= 1.0 + 1e-6, "Σθ {}", sum.theta);
        if full {
            assert!((sum.theta - 1.0).abs() < 1e-9, "the equation holds: {}", sum.theta);
            for (guest, cage) in [("R22", "LC"), ("N2", "LC")] {
                let (t, s) = theta(&o, guest, cage);
                let tol = (2.0 * s.unwrap_or(0.0)).max(0.02);
                assert!((t - want(guest, cage)).abs() <= tol, "{guest}/{cage}: {t} vs {} ± {tol}", want(guest, cage));
            }
        }
        assert!(!checked.held.iter().any(|h| h.code == "model"), "{:?}", checked.held);
        assert!(stages.iter().any(|s| s.contains("guest")), "{stages:?}");
    }
}
