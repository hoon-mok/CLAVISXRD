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
use clavisxrd::refine::guests::{apply_pose, pose_of, Pose};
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
    let verdict = |p: &Project| validate(p, &f, &Check { limits: &p.limits, start_cells: &cells, host: None, blocks: &stage, structural: true });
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
    assert!(validate(&p, &f, &Check { limits: &p.limits, start_cells: &cells, host: None, blocks: &other, structural: true }).is_ok());
}
