// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 10: the lab's EtOH60 model (`CLAVISXRD_ETOH60`) with its guests rebuilt as molecules
//! of the library and started in three ways: at the cage centre, where the pose search puts them,
//! and in the typical pose of the lab's MD runs. The table is the deliverable; the test asserts
//! that every start runs and that no value ends outside its limit.

mod md_lab;

use clavisxrd::md_thermal::pose::Poses;
use clavisxrd::md_thermal::{Reference, Setup};
use clavisxrd::refine::cages::hydrate_constraints;
use clavisxrd::refine::gates::warnings;
use clavisxrd::refine::guests::{apply_pose, library, place_guest, remove_guest, Pose};
use clavisxrd::refine::lsq::Observed;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::routines::{run_routine, Options, Purpose, Status};
use clavisxrd::refine::search::{Search, SearchOptions, Target};
use clavisxrd::traj::topo::Topology;
use clavisxrd::traj::{decode, Kind};

fn observed(p: &Project) -> Observed {
    let d = p.histogram.data.points.as_ref().unwrap();
    let keep: Vec<usize> =
        (0..d.two_theta.len()).filter(|&i| (p.histogram.limits[0]..=p.histogram.limits[1]).contains(&d.two_theta[i])).collect();
    let sigma: Vec<f64> = keep.iter().map(|&i| d.sigma.as_ref().unwrap()[i]).collect();
    Observed::from_sigma(keep.iter().map(|&i| d.two_theta[i]).collect(), keep.iter().map(|&i| d.intensity[i]).collect(), &sigma)
}

/// Guest and cage of the lab's three molecules, in the order of `Lab::groups`.
const GUESTS: [(&str, &str); 3] = [("CO2", "SC"), ("CO2", "LC"), ("EtOH", "LC")];

/// The lab's model with each guest taken out and put back as a library molecule at the cage
/// centre, at the lab's occupancy. Returns the lab's θ too.
fn rebuilt(lab: &md_lab::Lab) -> (Project, String, Vec<f64>) {
    let mut p = lab.project("results/offcenter.gpx");
    let mut groups = lab.groups(&p);
    let phase = groups[0].phase.clone();
    for (g, (guest, cage)) in groups.iter_mut().zip(GUESTS) {
        g.guest = Some(guest.into());
        g.cage = cage.into();
    }
    let atoms = &p.phases.iter().find(|ph| ph.name == phase).unwrap().atoms;
    let theta: Vec<f64> = groups
        .iter()
        .map(|g| {
            let a = atoms.iter().find(|a| a.label == g.atoms[0]).unwrap();
            a.occ * a.mult as f64 / g.cages_per_cell
        })
        .collect();
    p.cages = groups;
    // A .gpx does not say which framework its phase is.
    p.phases.iter_mut().find(|ph| ph.name == phase).unwrap().framework = Some("sI".into());
    let molecules = library();
    for ((guest, cage), theta) in GUESTS.into_iter().zip(&theta) {
        remove_guest(&mut p, &phase, guest, cage).unwrap();
        let molecule = molecules.iter().find(|m| m.name == guest).unwrap();
        place_guest(&mut p, &phase, cage, molecule, *theta, &Pose::default(), false).unwrap();
    }
    // The hydrate rows tie the new molecules and say again what the lab's Uiso row says of the
    // host oxygens, so that row goes; its scale equation stays.
    let rows = hydrate_constraints(&p).unwrap();
    p.constraints.retain(|c| !c.vars.iter().all(|v| rows.iter().any(|r| r.vars.contains(v))));
    p.constraints.extend(rows);
    (p, phase, theta)
}

#[test]
fn etoh60_from_the_centre_the_search_and_md() {
    let Some(lab) = md_lab::etoh60() else { return };
    let (centre, phase, lab_theta) = rebuilt(&lab);
    let obs = observed(&centre);
    let index = centre.phases.iter().position(|ph| ph.name == phase).unwrap();
    let targets: Vec<Target> = GUESTS.iter().map(|(guest, cage)| Target { phase: phase.clone(), guest: guest.to_string(), cage: cage.to_string() }).collect();

    let clock = std::time::Instant::now();
    let mut searched = centre.clone();
    let mut search = Search::new(&centre, &obs, &targets, SearchOptions::default()).unwrap();
    let ranked = search.run(&mut |_| true).unwrap();
    println!("search, seed 1, {} moves: Rwp {:.3}, reached by {} of 4, {} poses listed", search.total(), ranked[0].rwp, ranked[0].reached, ranked.len());
    for f in &ranked[0].poses {
        let off = f.pose.offset.iter().map(|x| x * x).sum::<f64>().sqrt();
        println!("  {} in {}: {off:.2} Å off the centre", f.guest, f.cage);
        apply_pose(&mut searched, &phase, &f.guest, &f.cage, &f.pose).unwrap();
    }
    let search_s = clock.elapsed().as_secs_f64();

    let clock = std::time::Instant::now();
    let mut from_md = centre.clone();
    let reference = Reference::new(&centre.phases[index], &centre.cages, None).unwrap();
    let mut poses = Poses::new(&centre, index, &reference, &[]).unwrap();
    for rep in 0..3 {
        let topology = Topology::from_gro(&std::fs::read_to_string(lab.run(rep, "prod.gro")).unwrap()).unwrap();
        let align = decode(Kind::Gro, &std::fs::read(lab.run(rep, "finalbox.gro")).unwrap()).unwrap();
        let setup = Setup::new(reference.clone(), &topology, &align).unwrap();
        lab.frames(rep, |t| t >= 400.0 && (t / 10.0).fract().abs() < 1e-6, |f| poses.add_frame(&setup, &f).unwrap());
    }
    println!("| MD pose | offset Å | spread Å | share | poses | note |");
    for m in poses.finish().unwrap() {
        let off = m.pose.offset.iter().map(|x| x * x).sum::<f64>().sqrt();
        println!("| {} in {} | {off:.3} | {:.3} | {:.3} | {} | {} |", m.guest, m.cage, m.spread, m.share, m.n, m.warning.as_deref().unwrap_or(""));
        apply_pose(&mut from_md, &phase, &m.guest, &m.cage, &m.pose).unwrap();
    }
    let md_s = clock.elapsed().as_secs_f64();

    println!("lab model: θ {}", GUESTS.iter().zip(&lab_theta).map(|((g, c), t)| format!("{g}/{c} {t:.3}")).collect::<Vec<_>>().join(", "));
    println!("| start | Rwp | θ | status | held | seconds (start + fit) |");
    let mut outside = Vec::new();
    for (start, mut p, before) in [("cage centre", centre, 0.0), ("search, seed 1", searched, search_s), ("MD pose", from_md, md_s)] {
        let clock = std::time::Instant::now();
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap_or_else(|e| panic!("{start}: {e}"));
        let theta: Vec<String> = run
            .occupancy
            .cages
            .iter()
            .filter(|r| r.phase == phase)
            .map(|r| format!("{}/{} {:.3}{}", r.guest.as_deref().unwrap_or("?"), r.cage, r.theta, r.sigma.map_or(String::new(), |s| format!(" ± {s:.3}"))))
            .collect();
        let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
        println!("| {start} | {:.3} | {} | {status} | {} | {before:.0} + {:.0} |", run.fit.rwp, theta.join(", "), checked.held.len(), clock.elapsed().as_secs_f64());
        for h in &checked.held {
            println!("    {start}: held {} [{}]: {}", h.stage, h.code, h.reason);
        }
        assert!(run.fit.rwp.is_finite(), "{start}");
        outside.extend(warnings(&p).into_iter().filter(|w| w.contains("outside its limit")).map(|w| format!("{start}: {w}")));
    }
    assert!(outside.is_empty(), "{outside:#?}");
}
