// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 7: origin and orientation of a guest molecule in the structure routine
//! (`fixtures/golden/guests/c_*`: R22 in the large cage of sI, started 0.38 Å and 10° from the pose
//! the pattern was made from).

mod common;

use clavisxrd::expdata;
use clavisxrd::refine::cages::hydrate_constraints;
use clavisxrd::refine::engine::{Engine, StageOpts};
use clavisxrd::refine::gates::{validate, Check, HostReference};
use clavisxrd::refine::guests::{apply_pose, pose_of, recount, Pose};
use clavisxrd::refine::lsq::{fit, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::{vary_list, Progress};
use clavisxrd::refine::routines::{run_routine, Checked, Options, Purpose};

fn text(name: &str) -> String {
    std::fs::read_to_string(common::root().join("fixtures/golden/guests").join(name)).unwrap()
}

fn start() -> (Project, Observed) {
    let mut p = Project::from_json(&text("c_start.json")).unwrap();
    p.constraints = hydrate_constraints(&p).unwrap();
    let d = expdata::parse(&text("c_data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn blocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

/// Largest distance (Å) of an R22 atom from where the pattern was made with it.
fn to_truth(p: &Project) -> f64 {
    let golden: serde_json::Value = serde_json::from_str(&text("c_refine.json")).unwrap();
    let a = p.phases[0].cell[0];
    let mut worst: f64 = 0.0;
    for (label, xyz) in golden["truth"]["atoms"].as_object().unwrap() {
        let at = p.phases[0].atoms.iter().find(|x| x.label == *label).unwrap();
        let d: f64 = (0..3).map(|k| at.xyz[k] - xyz[k].as_f64().unwrap()).map(|d| (d - d.round()).powi(2)).sum();
        worst = worst.max(d.sqrt() * a);
    }
    worst
}

fn structure(p: &mut Project, obs: &Observed, o: &Options) -> (Vec<String>, f64, Checked) {
    let mut stages = Vec::new();
    let (run, checked) = run_routine(p, obs, Purpose::Structure, o, &mut |e| {
        if let Progress::Stage(s) = e {
            stages.push(s.stage.clone());
        }
        true
    })
    .unwrap();
    (stages, run.fit.rwp, checked)
}

fn report(checked: &Checked) {
    for h in &checked.held {
        println!("  held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    for n in &checked.notes {
        println!("  note {n}");
    }
}

#[test]
fn the_blocks_name_the_rigid_bodies_of_guests() {
    let (p, _) = start();
    let names = |b: &[&str]| -> Vec<String> { vary_list(&p, &blocks(b)).unwrap().iter().map(ParamId::name).collect() };
    assert_eq!(names(&["guest_origin@0/LC/R22"]), ["0::RBRPx:0", "0::RBRPy:0", "0::RBRPz:0"]);
    assert_eq!(names(&["guest_rot@0/LC"]).len(), 3);
    // N2 sits on the centre of the small cage, a special position: its origin stays, and so do
    // the turns of a linear molecule there.
    assert!(names(&["guest_origin@0/SC"]).is_empty());
    assert!(names(&["guest_rot@0/SC/N2"]).is_empty());
    assert_eq!(names(&["guest_origin", "guest_rot"]).len(), 3 + 3);
    // Off the centre it has its place and two turns.
    let mut off = p.clone();
    apply_pose(&mut off, "sI", "N2", "SC", &Pose { offset: [0.2, 0.1, -0.15], ..pose_of(&p, "sI", "N2", "SC").unwrap() }).unwrap();
    assert_eq!(vary_list(&off, &blocks(&["guest_origin@0/SC", "guest_rot@0/SC"])).unwrap().len(), 3 + 2);
    let e = vary_list(&p, &blocks(&["guest_rot@0/MC"])).unwrap_err();
    println!("unknown cage: {e}");
    assert!(e.contains("no such cage group"));
}

#[test]
fn orientation_refines_when_asked() {
    let golden: serde_json::Value = serde_json::from_str(&text("c_refine.json")).unwrap();
    let (mut p, obs) = start();
    let before = to_truth(&p);
    let t = std::time::Instant::now();
    let (stages, rwp, checked) = structure(&mut p, &obs, &Options { refine_orientation: true, ..Options::default() });
    let after = to_truth(&p);
    let moved: Vec<&String> = stages.iter().filter(|s| s.contains("orientation")).collect();
    println!("option on: {} stages ({} for the orientation), {:.1?}, Rwp {rwp:.4}, status {:?}", stages.len(), moved.len(), t.elapsed(), checked.status);
    println!("  R22 from the truth: {before:.3} Å at the start, {after:.3} Å at the end");
    println!("  GSAS-II 5.10.3 on the same start: {:.3} to {:.3} Å over twelve calls that do not settle, Rwp {:.4} to {:.4}", 0.0203, 0.0620, golden["Rwp_range_after_first_call"][0].as_f64().unwrap(), golden["Rwp_range_after_first_call"][1].as_f64().unwrap());
    report(&checked);
    assert!(moved.iter().any(|s| s.starts_with("S07b_sI_R22_orientation")), "{stages:?}");
    assert!(after <= 0.03, "{after} Å from the truth");
    assert!(p.phases[0].bodies.iter().all(|b| b.rotation == [0.0; 3]), "the turn is taken into the quaternion");
    // The pose that comes back is one `apply_pose` rebuilds.
    let pose = pose_of(&p, "sI", "R22", "LC").unwrap();
    let mut again = p.clone();
    apply_pose(&mut again, "sI", "R22", "LC", &pose).unwrap();
    assert!((to_truth(&again) - after).abs() < 1e-6);
}

#[test]
fn orientation_stays_when_not_asked() {
    let (mut p, obs) = start();
    let bodies = p.phases[0].bodies.clone();
    let (stages, rwp, checked) = structure(&mut p, &obs, &Options::default());
    println!("option off: {} stages, Rwp {rwp:.4}, R22 {:.3} Å from the truth", stages.len(), to_truth(&p));
    assert!(stages.iter().all(|s| !s.contains("orientation")), "{stages:?}");
    assert_eq!(p.phases[0].bodies, bodies);
    assert!(checked.notes.iter().any(|n| n.contains("keep their position and orientation")));
}

/// A molecule that would have to leave its place to fit is held where it is.
#[test]
fn a_molecule_far_from_its_place_is_held() {
    let (mut p, obs) = start();
    let truth = pose_of(&p, "sI", "R22", "LC").unwrap();
    let far = Pose { offset: [truth.offset[0] + 1.5, truth.offset[1], truth.offset[2]], quaternion: truth.quaternion };
    apply_pose(&mut p, "sI", "R22", "LC", &far).unwrap();
    println!("start {:.2} Å from the truth", to_truth(&p));
    let mut quiet = |_: &Progress| true;
    let mut e = Engine::new(&p, &obs, 30, &mut quiet);
    e.host = Some(HostReference::of(&e.project).unwrap());
    let before = e.project.clone();
    let opts = || StageOpts { structural: true, ..StageOpts::default() };
    assert!(e.stage("scale", &blocks(&["hist_scale"]), opts()).unwrap().accepted);
    let scaled = e.project.clone();
    let out = e.stage("R22_orientation", &blocks(&["guest_origin@0/LC/R22", "guest_rot@0/LC/R22"]), opts()).unwrap();
    for h in &e.held {
        println!("  held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    assert!(!out.accepted);
    assert_eq!(e.project.phases[0].bodies, before.phases[0].bodies, "the molecule is back where it was");
    assert_eq!(e.project, scaled);
    assert!(e.held.iter().any(|h| h.code == "guest_shift" || h.code == "guest_contact"), "{:?}", e.held);

    // The limit itself: one ångström by default, and the project may set its own.
    let (mut p, obs) = start();
    p.limits.guest_shift_max = 0.05;
    let mut quiet = |_: &Progress| true;
    let mut e = Engine::new(&p, &obs, 30, &mut quiet);
    e.host = Some(HostReference::of(&e.project).unwrap());
    assert!(e.stage("scale", &blocks(&["hist_scale"]), opts()).unwrap().accepted);
    let out = e.stage("R22_orientation", &blocks(&["guest_origin@0/LC/R22", "guest_rot@0/LC/R22"]), opts()).unwrap();
    let err = out.error.expect("a move of 0.38 Å passes a limit of 0.05 Å");
    println!("  limit 0.05 Å: [{}] {}", err.code, err.message);
    assert_eq!(err.code, "guest_shift");
    assert!(err.message.contains("sI/R22_LC_") && err.message.contains("0.05"), "{}", err.message);
}

/// A pose that brings a guest atom against the cage wall is refused whatever it does to the fit.
#[test]
fn a_molecule_against_the_wall_is_refused() {
    let (mut p, obs) = start();
    let cells: Vec<[f64; 6]> = p.phases.iter().map(|ph| ph.cell).collect();
    let stage = blocks(&["hist_scale", "guest_rot@0/LC/R22"]);
    let scale = vary_list(&p, &blocks(&["hist_scale"])).unwrap();
    let f = fit(&mut p, &obs, &scale, &Controls::default()).unwrap();
    let verdict = |p: &Project| validate(p, &f, &Check { limits: &p.limits, start_cells: &cells, start: None, host: None, blocks: &stage, structural: true });
    assert!(verdict(&p).is_ok());
    // The large cage of sI is about 4.3 Å to its oxygens: 2.6 Å off the centre touches them.
    let here = pose_of(&p, "sI", "R22", "LC").unwrap();
    apply_pose(&mut p, "sI", "R22", "LC", &Pose { offset: [2.6, 0.0, 0.0], ..here }).unwrap();
    let e = verdict(&p).unwrap_err();
    println!("[{}] {}", e.code, e.message);
    assert_eq!(e.code, "guest_contact");
    assert!(e.message.contains("sI/R22_LC_") && e.message.contains("2 Å"), "{}", e.message);
    // A stage that refines neither the place nor the turn does not judge it.
    let other = blocks(&["hist_scale", "guest_occ@0/LC"]);
    assert!(validate(&p, &f, &Check { limits: &p.limits, start_cells: &cells, start: None, host: None, blocks: &other, structural: true }).is_ok());
}

fn sites(name: &str) -> String {
    std::fs::read_to_string(common::root().join("fixtures/golden/sites").join(name)).unwrap()
}

fn offcentre(name: &str) -> (Project, Observed) {
    let mut p = Project::from_json(&sites(name)).unwrap();
    p.constraints = hydrate_constraints(&p).unwrap();
    let d = expdata::parse(&sites("offcentre_data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn pattern(p: &Project, obs: &Observed) -> Vec<f64> {
    let scale = vary_list(p, &blocks(&["hist_scale"])).unwrap();
    fit(&mut p.clone(), obs, &scale, &Controls { max_cyc: 0, ..Controls::default() }).unwrap().ycalc
}

fn theta(p: &Project, guest: &str) -> f64 {
    let g = p.cages.iter().find(|g| g.guest.as_deref() == Some(guest)).unwrap();
    let a = p.phases[0].atoms.iter().find(|a| a.label == g.atoms[0]).unwrap();
    a.mult as f64 * a.occ / g.cages_per_cell
}

fn apart(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max) / b.iter().cloned().fold(1.0, f64::max)
}

/// P3-C Todo 2 (`fixtures/golden/sites/offcentre_*`): a CO2 that a fit moved off the centre of the
/// small cage keeps its pattern and its θ, and the recount gives it GSAS-II's site counts.
#[test]
fn a_molecule_moved_off_a_special_position_is_recounted() {
    let golden: serde_json::Value = serde_json::from_str(&sites("offcentre_refine.json")).unwrap();
    let (mut p, obs) = offcentre("offcentre_start.json");
    let (truth, _) = offcentre("offcentre_truth.json");
    let count = |p: &Project| -> Vec<(String, u32)> { p.phases[0].atoms.iter().filter(|a| a.label.starts_with("CO2")).map(|a| (a.label.clone(), a.mult)).collect() };
    for (key, project) in [("start", &p), ("truth", &truth)] {
        for (row, (label, mult)) in golden["sites"][key].as_array().unwrap().iter().zip(count(project)) {
            assert_eq!((row["label"].as_str().unwrap(), row["mult"].as_u64().unwrap() as u32), (label.as_str(), mult), "{key}");
        }
    }
    println!("CO2 on the centre: {:?}, 0.44 Å off it: {:?}", count(&p), count(&truth));
    // What a fit of the origin does: the atoms move, the counts and occupancies stay.
    let moved: Vec<[f64; 3]> = truth.phases[0].atoms.iter().filter(|a| a.label.starts_with("CO2")).map(|a| a.xyz).collect();
    for (a, xyz) in p.phases[0].atoms.iter_mut().filter(|a| a.label.starts_with("CO2")).zip(moved) {
        a.xyz = xyz;
    }
    p.phases[0].bodies[0].origin = truth.phases[0].bodies[0].origin;
    let want = pattern(&truth, &obs);
    let stale = apart(&pattern(&p, &obs), &want);
    println!("moved, counts as at the start: pattern {stale:.2e} from the truth's, θ {:.4}", theta(&p, "CO2"));
    assert!(stale < 1e-9, "the atoms keep their number per cell while they move");
    let changed = recount(&mut p).unwrap();
    println!("recounted: {changed:?}");
    assert_eq!(changed, ["sI/CO2_SC_C1"]);
    assert_eq!(count(&p), count(&truth));
    assert!((theta(&p, "CO2") - theta(&truth, "CO2")).abs() < 1e-12 && (theta(&p, "CO2") - 0.8).abs() < 1e-9);
    for (a, t) in p.phases[0].atoms.iter().zip(&truth.phases[0].atoms) {
        assert!((a.occ - t.occ).abs() < 1e-12, "{}", a.label);
    }
    assert!(apart(&pattern(&p, &obs), &want) < 1e-9);
    assert_eq!(p.constraints, truth.constraints, "the tie rows carry the new counts");
    assert!(recount(&mut p).unwrap().is_empty());
}

/// In the structure routine: a CO2 with one oxygen on a twofold axis of the small cage, 0.1 Å
/// from where the pattern was made, is moved by the fit and comes back with every atom counted
/// where it is.
#[test]
fn the_routine_recounts_a_molecule_it_moved() {
    let (truth, obs) = offcentre("offcentre_truth.json");
    // The molecule's axis (the vector part of the quaternion) is tilted 20° from z; the carbon is
    // put so that the first oxygen lies 1 Å up the z axis through the cage centre, a twofold axis.
    let (tilt, about) = (20f64.to_radians(), 30f64.to_radians());
    let quaternion = [0.8, 0.6 * tilt.sin() * about.cos(), 0.6 * tilt.sin() * about.sin(), 0.6 * tilt.cos()];
    let counts = |p: &Project| -> Vec<(String, u32)> { p.phases[0].atoms.iter().filter(|a| a.label.starts_with("CO2")).map(|a| (a.label.clone(), a.mult)).collect() };
    let mut centred = truth.clone();
    apply_pose(&mut centred, "sI", "CO2", "SC", &Pose { offset: [0.0; 3], quaternion }).unwrap();
    let at = |label: &str| centred.phases[0].atoms.iter().find(|a| a.label == label).unwrap().xyz;
    let (c, o, a) = (at("CO2_SC_C1"), at("CO2_SC_O2"), centred.phases[0].cell[0]);
    let on_axis = Pose { offset: [-(o[0] - c[0]) * a, -(o[1] - c[1]) * a, 1.0 - (o[2] - c[2]) * a], quaternion };
    let mut q = truth.clone();
    apply_pose(&mut q, "sI", "CO2", "SC", &on_axis).unwrap();
    assert_eq!(counts(&q).iter().map(|(_, m)| *m).collect::<Vec<_>>(), [48, 12, 48], "the first oxygen is on the axis");
    let mut made = truth.clone();
    let there = Pose { offset: [on_axis.offset[0] + 0.06, on_axis.offset[1] + 0.05, on_axis.offset[2] + 0.06], quaternion };
    apply_pose(&mut made, "sI", "CO2", "SC", &there).unwrap();
    let y = pattern(&made, &obs);
    let sigma: Vec<f64> = y.iter().map(|v| v.max(1.0).sqrt()).collect();
    let clean = Observed::from_sigma(obs.x.clone(), y, &sigma);
    let mut p = truth.clone();
    apply_pose(&mut p, "sI", "CO2", "SC", &on_axis).unwrap();
    println!("start: {:?} at {:?}, θ {:.4}", counts(&p), on_axis.offset, theta(&p, "CO2"));
    let (_, rwp, checked) = structure(&mut p, &clean, &Options { refine_orientation: true, ..Options::default() });
    report(&checked);
    let end = pose_of(&p, "sI", "CO2", "SC").unwrap().offset;
    let from = |to: [f64; 3]| -> f64 { (0..3).map(|k| (end[k] - to[k]).powi(2)).sum::<f64>().sqrt() };
    // Place and turn of a CO2 trade against each other on this pattern, so the end is asked to
    // have left the axis, not to be the place the pattern was made at.
    println!("end: Rwp {rwp:.4}, CO2 {:.3} Å from its start and {:.3} Å from where the pattern was made, {:?}, θ {:.4}", from(on_axis.offset), from(there.offset), counts(&p), theta(&p, "CO2"));
    assert!(from(on_axis.offset) > 0.01, "the fit moved the molecule");
    assert!(checked.notes.iter().any(|n| n.contains("site counts recounted") && n.contains("sI/CO2_SC_O")), "{:?}", checked.notes);
    let mut again = p.clone();
    assert!(recount(&mut again).unwrap().is_empty(), "every count is the one of the atom's place");
    assert!(counts(&p).iter().all(|(_, m)| *m == 48));
    assert!((theta(&p, "CO2") - 0.8).abs() < 0.05);
    assert_eq!(p.constraints, hydrate_constraints(&p).unwrap());
}
