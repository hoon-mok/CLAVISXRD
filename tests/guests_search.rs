// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 5: the pose search on a pattern simulated from a known pose
//! (`fixtures/golden/guests/a_*`: R22 0.42 Å off the large-cage centre of sI, N2 in the small
//! cage, seeded Poisson noise).

mod common;

use clavisxrd::expdata;
use clavisxrd::refine::cages::hydrate_constraints;
use clavisxrd::refine::gates::{validate, Check, CONTACT_H, CONTACT_HEAVY};
use clavisxrd::refine::guests::{apply_pose, place_guest, pose_of, Molecule, Pose};
use clavisxrd::refine::lsq::{fit, Controls};
use clavisxrd::refine::recipe::vary_list;
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::search::{Search, SearchEvent, SearchOptions, Start, Target};

fn text(name: &str) -> String {
    std::fs::read_to_string(common::root().join("fixtures/golden/guests").join(name)).unwrap()
}

fn truth() -> (Project, Observed) {
    let p = Project::from_json(&text("a_truth.json")).unwrap();
    let d = expdata::parse(&text("a_data.csv")).unwrap();
    let sigma = d.sigma.expect("sigma column");
    (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
}

fn target(guest: &str, cage: &str) -> Target {
    Target { phase: "sI".into(), guest: guest.into(), cage: cage.into() }
}

fn seeded(seed: u64) -> SearchOptions {
    SearchOptions { seed, ..SearchOptions::default() }
}

/// From the cage centre and a random orientation to the pose the pattern was made from.
#[test]
fn the_search_finds_the_known_pose() {
    let (p, obs) = truth();
    let known = pose_of(&p, "sI", "R22", "LC").unwrap();
    let mut hits = 0;
    println!("| seed | Rwp | truth Rwp | RMSD Å | worst Å | reached | host Å | seconds |");
    for seed in 1..=5 {
        let t = std::time::Instant::now();
        let mut s = Search::new(&p, &obs, &[target("R22", "LC")], seeded(seed)).unwrap();
        let at_truth = s.rwp_at(&[known]).unwrap().expect("the truth touches nothing");
        let ranked = s.run(&mut |_| true).unwrap();
        let top = &ranked[0];
        let (worst, rms) = s.distance(&[top.poses[0].pose], &[known]).unwrap();
        let clear = s.host_clearance(&[top.poses[0].pose]).unwrap();
        println!("| {seed} | {:.4} | {at_truth:.4} | {rms:.3} | {worst:.3} | {} of 4 | {clear:.2} | {:.1} |", top.rwp, top.reached, t.elapsed().as_secs_f64());
        assert_eq!(s.done(), s.total());
        assert!(ranked.windows(2).all(|w| w[0].rwp <= w[1].rwp), "best first");
        assert_eq!(ranked.iter().map(|r| r.reached).sum::<usize>(), 4, "every restart is counted once");
        for r in &ranked {
            assert!(!s.touches_host(&[r.poses[0].pose]).unwrap());
        }
        if rms <= 0.15 && top.rwp <= at_truth + 0.05 {
            hits += 1;
        }
        // The pose that comes back is the one `apply_pose` builds.
        let mut q = p.clone();
        apply_pose(&mut q, "sI", "R22", "LC", &top.poses[0].pose).unwrap();
        let applied = pose_of(&q, "sI", "R22", "LC").unwrap();
        assert!(s.distance(&[applied], &[top.poses[0].pose]).unwrap().0 < 1e-9);
        assert_eq!(p.phases[0].atoms, Project::from_json(&text("a_truth.json")).unwrap().phases[0].atoms, "the project is not touched");
    }
    println!("found in {hits} of 5 seeds");
    assert!(hits >= 4, "{hits} of 5");
}

#[test]
fn one_seed_gives_one_list() {
    let (p, obs) = truth();
    let opts = SearchOptions { steps: 60, restarts: 2, ..seeded(11) };
    let run = |opts: &SearchOptions| Search::new(&p, &obs, &[target("R22", "LC")], opts.clone()).unwrap().run(&mut |_| true).unwrap();
    let (a, b) = (run(&opts), run(&opts));
    assert_eq!(a, b);
    assert_ne!(a, run(&SearchOptions { seed: 12, ..opts }));
}

#[test]
fn a_stopped_search_keeps_its_best() {
    let (p, obs) = truth();
    let mut s = Search::new(&p, &obs, &[target("R22", "LC")], seeded(3)).unwrap();
    let (mut steps, mut bests) = (Vec::new(), 0);
    let ranked = s
        .run(&mut |e| match e {
            SearchEvent::Step { done, of, best_rwp, .. } => {
                steps.push((*done, *of, *best_rwp));
                *done < 50
            }
            SearchEvent::Best { .. } => {
                bests += 1;
                true
            }
        })
        .unwrap();
    println!("stopped at {} of {}; {} ranked, best Rwp {:.4}, {bests} improvements", s.done(), s.total(), ranked.len(), ranked[0].rwp);
    assert_eq!((s.done(), s.total()), (50, 1200));
    assert_eq!(steps.iter().map(|s| s.0).collect::<Vec<_>>(), [10, 20, 30, 40, 50]);
    assert_eq!(ranked.len(), 1);
    assert_eq!(Some(ranked[0].rwp), s.best_rwp());
    assert!(bests >= 1);
}

/// N2 is linear: turned end over end it is the same molecule, and the list has it once.
#[test]
fn a_linear_molecule_and_its_twin_are_one_pose() {
    let (p, obs) = truth();
    let known = pose_of(&p, "sI", "N2", "SC").unwrap();
    let [r, i, j, k] = known.quaternion;
    let twin = Pose { offset: known.offset, quaternion: [r, -i, -j, -k] };
    let opts = SearchOptions { radius: 0.0, steps: 80, restarts: 6, ..seeded(5) };
    let mut s = Search::new(&p, &obs, &[target("N2", "SC")], opts).unwrap();
    let (worst, _) = s.distance(&[known], &[twin]).unwrap();
    println!("N2 and its twin: {worst:.2e} Å apart after symmetry");
    assert!(worst < 1e-9);
    let ranked = s.run(&mut |_| true).unwrap();
    for r in &ranked {
        println!("| Rwp {:.4} | reached by {} of 6 | {:?} |", r.rwp, r.reached, r.poses[0].pose.quaternion);
        assert_eq!(r.poses[0].pose.offset, [0.0; 3], "radius 0 keeps the centre");
    }
    assert_eq!(ranked.iter().map(|r| r.reached).sum::<usize>(), 6);
    assert!(ranked.len() < 6, "equivalent ends are merged");
}

#[test]
fn listed_orientations_are_scored_as_given() {
    let (p, obs) = truth();
    let known = pose_of(&p, "sI", "R22", "LC").unwrap();
    let list = vec![[1.0, 0.0, 0.0, 0.0], known.quaternion, [0.5, 0.5, 0.5, 0.5]];
    let opts = SearchOptions { orientations: Some(list.clone()), ..seeded(1) };
    let mut s = Search::new(&p, &obs, &[target("R22", "LC")], opts).unwrap();
    assert_eq!(s.total(), 3);
    let ranked = s.run(&mut |_| true).unwrap();
    for r in &ranked {
        println!("| Rwp {:.4} | {:?} |", r.rwp, r.poses[0].pose.quaternion);
        assert_eq!(r.poses[0].pose.offset, [0.0; 3]);
    }
    assert_eq!(ranked.iter().map(|r| r.reached).sum::<usize>(), 3);
    // Each row is the Rwp of its orientation at the cage centre, and the list is in that order.
    assert!(ranked.windows(2).all(|w| w[0].rwp <= w[1].rwp));
    for r in &ranked {
        let again = s.rwp_at(&[r.poses[0].pose]).unwrap().unwrap();
        assert!((again - r.rwp).abs() < 1e-9, "{again} vs {}", r.rwp);
    }
    let centred = Pose { offset: [0.0; 3], quaternion: known.quaternion };
    assert!(ranked.iter().any(|r| s.distance(&[r.poses[0].pose], &[centred]).unwrap().0 < 1e-6), "the listed orientation is in the result");
}

#[test]
fn bad_requests_are_refused_by_name() {
    let (p, obs) = truth();
    let err = |p: &Project, t: &[Target], o: SearchOptions| Search::new(p, &obs, t, o).err().expect("refused");
    let mut loose = p.clone();
    loose.phases[0].bodies.retain(|b| b.name != "R22_LC");
    let e = err(&loose, &[target("R22", "LC")], seeded(1));
    println!("no body: {e}");
    assert!(e.contains("R22") && e.contains("LC") && e.contains("no rigid body"));
    let e = err(&p, &[target("Xe", "LC")], seeded(1));
    println!("no group: {e}");
    assert!(e.contains("Xe") && e.contains("not there"));
    println!("no target: {}", err(&p, &[], seeded(1)));
    println!("no steps: {}", err(&p, &[target("R22", "LC")], SearchOptions { steps: 0, ..seeded(1) }));
    let e = err(&p, &[target("R22", "LC"), target("R22", "LC")], seeded(1));
    println!("twice: {e}");
    assert!(e.contains("twice"));
}

/// P3-C Todo 2: a hydrogen may come nearer to the cage wall than a heavy atom (a hydrogen bond
/// O–H···O puts it about 1.8 Å from the oxygen), and the search and the gate judge alike.
#[test]
fn a_hydrogen_may_come_nearer_to_the_wall_than_a_heavy_atom() {
    let (mut p, obs) = truth();
    let hydroxyl = Molecule::new("OH", vec!["O".into(), "H".into()], vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.96]]).unwrap();
    place_guest(&mut p, "sI", "SC", &hydroxyl, 0.1, &Pose::default(), false).unwrap();
    p.constraints = hydrate_constraints(&p).unwrap();
    let cells: Vec<[f64; 6]> = p.phases.iter().map(|ph| ph.cell).collect();
    let stage: Vec<String> = vec!["hist_scale".into(), "guest_rot@0/SC/OH".into()];
    let scale = vary_list(&p, &["hist_scale".to_string()]).unwrap();
    let f = fit(&mut p.clone(), &obs, &scale, &Controls { max_cyc: 0, ..Controls::default() }).unwrap();
    let s = Search::new(&p, &obs, &[Target { phase: "sI".into(), guest: "OH".into(), cage: "SC".into() }], seeded(1)).unwrap();
    // The molecule lies along z, H first for +z and O first for -z.
    let (mut bonded, mut heavy, mut light) = (None, None, None);
    for sign in [1.0, -1.0] {
        for step in 0..400 {
            let pose = Pose { offset: [0.0, 0.0, sign * 0.01 * step as f64], quaternion: [1.0, 0.0, 0.0, 0.0] };
            let clear = s.host_clearance(&[pose]).unwrap();
            let mut q = p.clone();
            apply_pose(&mut q, "sI", "OH", "SC", &pose).unwrap();
            let verdict = validate(&q, &f, &Check { limits: &q.limits, start_cells: &cells, start: None, host: None, blocks: &stage, structural: true });
            assert_eq!(s.touches_host(&[pose]).unwrap(), verdict.is_err(), "search and gate at {pose:?}");
            match verdict {
                Ok(()) if clear < CONTACT_HEAVY && bonded.is_none() => bonded = Some((pose.offset[2], clear)),
                Err(e) => {
                    assert_eq!(e.code, "guest_contact");
                    let slot = if e.message.contains("OH_SC_H2") { &mut light } else { &mut heavy };
                    if slot.is_none() {
                        *slot = Some((pose.offset[2], clear, e.message.clone()));
                    }
                    break;
                }
                Ok(()) => {}
            }
        }
    }
    let (z, clear) = bonded.expect("a pose with the hydrogen between the two limits");
    println!("accepted: OH at z {z:+.2} Å, its hydrogen {clear:.2} Å from a host O (one limit of {CONTACT_HEAVY} Å refused it)");
    assert!((CONTACT_H..CONTACT_HEAVY).contains(&clear));
    let (z, clear, message) = light.expect("the hydrogen reaches its own limit");
    println!("refused: z {z:+.2} Å, {clear:.2} Å: {message}");
    assert!(clear < CONTACT_H && message.contains("nearer than 1.5 Å"), "{message}");
    let (z, clear, message) = heavy.expect("the oxygen reaches its limit");
    println!("refused: z {z:+.2} Å, {clear:.2} Å: {message}");
    assert!(clear < CONTACT_HEAVY && message.contains("OH_SC_O1") && message.contains("nearer than 2 Å"), "{message}");
}

/// P3-O: MD or a fit gives a pose; the search goes on from it. Every restart starts at the pose
/// the project has, no pose that comes back is further than the radius from it, and none is worse.
#[test]
fn a_search_from_the_current_pose_stays_near_it_and_is_never_worse() {
    let (p, obs) = truth();
    let known = pose_of(&p, "sI", "R22", "LC").unwrap();
    // A start 0.25 Å and about 20° away from the pose the pattern was made from.
    let (h, c) = (10f64.to_radians().sin(), 10f64.to_radians().cos());
    let [r, i, j, k] = known.quaternion;
    let turned = [c * r - h * k, c * i + h * j, c * j - h * i, c * k + h * r];
    let start = Pose { offset: [known.offset[0] + 0.25, known.offset[1], known.offset[2]], quaternion: turned };
    let mut q = p.clone();
    apply_pose(&mut q, "sI", "R22", "LC", &start).unwrap();
    let opts = SearchOptions { start: Start::Current, radius: 0.4, ..seeded(1) };
    let mut s = Search::new(&q, &obs, &[target("R22", "LC")], opts).unwrap();
    let at_start = s.rwp_at(&[start]).unwrap().expect("the start touches nothing");
    let at_truth = s.rwp_at(&[known]).unwrap().unwrap();
    let (_, start_rms) = s.distance(&[start], &[known]).unwrap();
    let ranked = s.run(&mut |_| true).unwrap();
    let top = &ranked[0];
    let (_, rms) = s.distance(&[top.poses[0].pose], &[known]).unwrap();
    println!("start Rwp {at_start:.4} ({start_rms:.3} Å rms from the truth), found {:.4} ({rms:.3} Å), truth {at_truth:.4}", top.rwp);
    assert!(top.rwp <= at_start, "never worse than the start");
    assert!(rms <= 0.15, "{rms} Å from the truth");
    for r in &ranked {
        let o = r.poses[0].pose.offset;
        let d = (0..3).map(|n| (o[n] - start.offset[n]).powi(2)).sum::<f64>().sqrt();
        assert!(d <= 0.4 + 1e-9, "{d} Å from the start");
    }
    assert_eq!(ranked.iter().map(|r| r.reached).sum::<usize>(), 4);
}

#[test]
fn a_search_from_the_truth_keeps_it() {
    let (p, obs) = truth();
    let known = pose_of(&p, "sI", "R22", "LC").unwrap();
    let mut s = Search::new(&p, &obs, &[target("R22", "LC")], SearchOptions { start: Start::Current, steps: 100, restarts: 2, ..seeded(2) }).unwrap();
    let at_truth = s.rwp_at(&[known]).unwrap().unwrap();
    let top = s.run(&mut |_| true).unwrap().remove(0);
    let (_, rms) = s.distance(&[top.poses[0].pose], &[known]).unwrap();
    println!("from the truth: Rwp {:.4} (truth {at_truth:.4}), {rms:.3} Å", top.rwp);
    assert!(top.rwp <= at_truth + 1e-9);
    assert!(rms <= 0.15);
}

#[test]
fn a_current_pose_against_the_wall_is_refused_and_options_read_as_before() {
    let (p, obs) = truth();
    let mut q = p.clone();
    apply_pose(&mut q, "sI", "R22", "LC", &Pose { offset: [2.5, 0.0, 0.0], quaternion: [1.0, 0.0, 0.0, 0.0] }).unwrap();
    let e = Search::new(&q, &obs, &[target("R22", "LC")], SearchOptions { start: Start::Current, ..seeded(1) }).err().expect("refused");
    println!("against the wall: {e}");
    assert!(e.contains("R22") && e.contains("LC") && e.contains("current pose"), "{e}");
    let old: SearchOptions = serde_json::from_str(r#"{"seed": 3, "steps": 50}"#).unwrap();
    assert_eq!(old.start, Start::Centre);
    let new: SearchOptions = serde_json::from_str(r#"{"start": "current"}"#).unwrap();
    assert_eq!(new.start, Start::Current);
}
