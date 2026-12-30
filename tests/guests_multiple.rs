// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Several molecules per cage: a cage group with `max_molecules` above 1 holds up to that many,
//! as one rigid-body site with θ above 1 (the arrangement of the molecules is not modelled).
//! Nitrogen in sII with the large cage doubly occupied, against a pattern computed here.

mod common;

use clavisxrd::io::export::to_json;
use clavisxrd::refine::builder::{build, BuildRequest, GuestRequest};
use clavisxrd::refine::cages::{cage_max, hydrate_constraints, occupancy};
use clavisxrd::refine::guests::{library, place_guest, place_guest_max, Pose};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose, Status};

/// sII with N2 in the small cages at 0.8 and in the large ones at `theta` of at most `max`.
fn nitrogen(theta: f64, max: u32) -> Result<Project, String> {
    let guest = |cage: &str, theta: f64, max_molecules: u32| GuestRequest { molecule: "N2".into(), cage: cage.into(), theta, pose: None, full: false, max_molecules };
    let mut p = common::guest_shell();
    build(&mut p, &BuildRequest { framework: "sII".into(), guests: vec![guest("LC", theta, max), guest("SC", 0.8, 1)], ..BuildRequest::default() }, &[])?;
    Ok(p)
}

#[test]
fn several_molecules_per_cage_are_placed_written_and_counted() {
    let p = nitrogen(2.0, 2).unwrap();
    let lc = p.cages.iter().find(|g| g.cage == "LC").unwrap();
    assert_eq!((lc.max_molecules, cage_max(&p, "sII", "LC"), cage_max(&p, "sII", "SC")), (2, 2.0, 1.0));
    // θ = mult·occ / cages for every atom of the molecule: two molecules per cage.
    for a in p.phases[0].atoms.iter().filter(|a| lc.atoms.contains(&a.label)) {
        assert!((a.mult as f64 * a.occ / lc.cages_per_cell - 2.0).abs() < 1e-12, "{}: {} x {}", a.label, a.mult, a.occ);
    }
    // The key is written for the group that has it and read back; the project is the same text again.
    let saved = to_json(&p).unwrap();
    assert_eq!(saved.matches("\"max_molecules\": 2").count(), 1, "the large cage only");
    assert!(!saved.contains("\"max_molecules\": 1"));
    let back = Project::from_json(&saved).unwrap();
    assert_eq!(back.cages, p.cages);
    assert_eq!(to_json(&back).unwrap(), saved);
    // One molecule per cage, as every project before: no key.
    let single = nitrogen(0.9, 1).unwrap();
    assert!(!to_json(&single).unwrap().contains("max_molecules"));
    assert!(single.cages.iter().all(|g| g.max_molecules == 1));

    // The report: θ in molecules per cage, not marked as above its limit, and a hydration number
    // that counts every molecule: 136 water for 8·2 + 16·0.8 nitrogen.
    let o = occupancy(&p, None).unwrap();
    let row = o.cages.iter().find(|r| r.cage == "LC").unwrap();
    assert!((row.theta - 2.0).abs() < 1e-12 && (row.population - 16.0).abs() < 1e-9 && row.max_molecules == 2 && !row.above_one, "{row:?}");
    assert!(!o.any_above_one());
    assert!((o.hydration[0].number - 136.0 / 28.8).abs() < 1e-9, "{:?}", o.hydration);
    assert!((o.hydration[0].guests_per_cell - 28.8).abs() < 1e-9);
    let text = serde_json::to_string(&o).unwrap();
    assert_eq!(text.matches("\"max_molecules\":2").count(), 1, "{text}");
    // The same θ in a cage of one molecule is marked.
    let mut marked = p.clone();
    marked.cages.iter_mut().for_each(|g| g.max_molecules = 1);
    assert!(occupancy(&marked, None).unwrap().cages.iter().any(|r| r.cage == "LC" && r.above_one));
    assert!(!serde_json::to_string(&occupancy(&single, None).unwrap()).unwrap().contains("max_molecules"));
}

#[test]
fn the_maximum_of_the_cage_bounds_placement() {
    let n2 = library().into_iter().find(|m| m.name == "N2").unwrap();
    let ch4 = library().into_iter().find(|m| m.name == "CH4").unwrap();
    let mut host = common::guest_shell();
    build(&mut host, &BuildRequest { framework: "sII".into(), ..BuildRequest::default() }, &[]).unwrap();
    let refused = |e: Result<Vec<String>, String>| {
        let e = e.unwrap_err();
        println!("{e}");
        e
    };
    // As before: one molecule per cage unless the caller says otherwise.
    let mut p = host.clone();
    assert!(refused(place_guest(&mut p, "sII", "LC", &n2, 2.0, &Pose::default(), false)).contains("must be between 0 and 1"));
    assert_eq!(nitrogen(2.0, 1).unwrap_err(), "cage LC: N2 2 = 2 is more than one molecule per cage");
    assert!(refused(place_guest_max(&mut p, "sII", "LC", &n2, 2.5, &Pose::default(), false, 2)).contains("must be between 0 and 2"));
    assert!(refused(place_guest_max(&mut p, "sII", "LC", &n2, 0.5, &Pose::default(), false, 0)).contains("at least one molecule"));
    assert_eq!(p, host, "a refused placement leaves the project as it was");
    // A second guest joins: together they may hold the maximum of the cage, and no more.
    place_guest_max(&mut p, "sII", "LC", &n2, 1.5, &Pose::default(), false, 2).unwrap();
    let e = refused(place_guest(&mut p, "sII", "LC", &ch4, 0.6, &Pose::default(), false));
    assert!(e.contains("N2 1.5 + CH4 0.6 = 2.1 is more than 2 molecules per cage"), "{e}");
    place_guest(&mut p, "sII", "LC", &ch4, 0.5, &Pose::default(), false).unwrap();
    let sum = &occupancy(&p, None).unwrap().sums[0];
    assert!((sum.theta - 2.0).abs() < 1e-12 && sum.max_molecules == 2 && !sum.above_one, "{sum:?}");
    // Marked full, the guests of such a cage add up to its maximum: Σ mult·occ = 8 cages · 2.
    p.cages.iter_mut().for_each(|g| g.full = true);
    let rows = hydrate_constraints(&p).unwrap();
    assert_eq!(rows.iter().filter(|c| c.vars.len() == 2 && c.total == Some(16.0)).count(), 1, "{rows:#?}");
    // In a request for the builder the sum is judged the same way.
    let guest = |m: &str, theta: f64, max_molecules: u32| GuestRequest { molecule: m.into(), cage: "LC".into(), theta, pose: None, full: false, max_molecules };
    let mut q = common::guest_shell();
    let e = build(&mut q, &BuildRequest { framework: "sII".into(), guests: vec![guest("N2", 1.5, 2), guest("CH4", 0.6, 1)], ..BuildRequest::default() }, &[]).unwrap_err();
    assert_eq!(e, "cage LC: N2 1.5 + CH4 0.6 = 2.1 is more than 2 molecules per cage");
    // A request without the key is one molecule per cage; a group with 0 is refused on use.
    let r: GuestRequest = serde_json::from_str(r#"{"molecule": "N2", "cage": "LC", "theta": 0.5}"#).unwrap();
    assert_eq!(r.max_molecules, 1);
    assert!(!serde_json::to_string(&r).unwrap().contains("max_molecules"));
    let mut zero = nitrogen(0.9, 1).unwrap();
    zero.cages[0].max_molecules = 0;
    assert!(hydrate_constraints(&zero).unwrap_err().contains("max_molecules must be at least 1"));
}

/// The pattern of sII nitrogen with two molecules in every large cage, with counting noise, and
/// the `structure` routine from one molecule per large cage.
#[test]
fn two_molecules_per_large_cage_are_refined_back_when_the_cage_may_hold_two() {
    let truth = nitrogen(2.0, 2).unwrap();
    let (obs, expected) = common::noisy_pattern(&truth, 0.02, 20261230);

    // The cage may hold two: θ comes back.
    let mut p = truth.clone();
    common::set_theta(&mut p, "N2", "LC", 1.0);
    common::set_theta(&mut p, "N2", "SC", 0.5);
    let (run, checked) = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
    println!("maximum 2: Rwp {:.3} % (expected {expected:.3} %), {:?}, held {:?}", run.fit.rwp, checked.status, checked.held.iter().map(|h| &h.code).collect::<Vec<_>>());
    for row in &run.occupancy.cages {
        println!("| {} | {:.4} | {:?} | max {} |", row.cage, row.theta, row.sigma, row.max_molecules);
    }
    let lc = run.occupancy.cages.iter().find(|r| r.cage == "LC").unwrap();
    let sigma = lc.sigma.expect("the occupancy of the large cage was refined");
    assert!((lc.theta - 2.0).abs() <= 3.0 * sigma.max(0.01), "θ(LC) = {} ± {sigma}, true 2", lc.theta);
    assert!(lc.theta <= 2.0 + 1e-6 && !lc.above_one && lc.max_molecules == 2);
    let sc = run.occupancy.cages.iter().find(|r| r.cage == "SC").unwrap();
    assert!((sc.theta - 0.8).abs() <= 3.0 * sc.sigma.unwrap().max(0.01), "θ(SC) = {} ± {:?}, true 0.8", sc.theta, sc.sigma);
    assert!(run.fit.rwp < 1.2 * expected, "Rwp {} against the expected {expected}", run.fit.rwp);
    let n = run.occupancy.hydration[0].number;
    assert!((n - 136.0 / 28.8).abs() < 0.15, "hydration number {n}, true {}", 136.0 / 28.8);

    // The cage holds one, as every cage did before: the same pattern cannot take θ above 1. The
    // occupancy stage is refused and the result says so.
    let mut q = truth.clone();
    common::set_theta(&mut q, "N2", "LC", 1.0);
    common::set_theta(&mut q, "N2", "SC", 0.5);
    q.cages.iter_mut().for_each(|g| g.max_molecules = 1);
    let (run, checked) = run_routine(&mut q, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
    let held: Vec<&str> = checked.held.iter().map(|h| h.code.as_str()).collect();
    println!("maximum 1: Rwp {:.3} %, {:?}, held {held:?}", run.fit.rwp, checked.status);
    let lc = run.occupancy.cages.iter().find(|r| r.cage == "LC").unwrap();
    println!("| LC | {:.4} | {:?} |", lc.theta, lc.sigma);
    assert!(lc.theta <= 1.0 + 1e-6, "θ(LC) = {} in a cage of one molecule", lc.theta);
    assert!(held.iter().any(|c| *c == "cage_theta" || *c == "occupancy"), "{held:?}");
    assert_eq!(checked.status, Status::NeedsReview);
    assert!(run.fit.rwp > 1.2 * expected, "one molecule per large cage does not explain the pattern: Rwp {}", run.fit.rwp);
}
