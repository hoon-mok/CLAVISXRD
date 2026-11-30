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
use clavisxrd::refine::lsq::{fit, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::recipe::vary_list;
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

/// Rwp (%) of a model as it stands, with only the scales fitted (and the background terms when
/// `background` is set).
fn rwp_of(p: &Project, obs: &Observed, background: bool) -> f64 {
    let mut q = p.clone();
    q.constraints.clear();
    let mut blocks = vec![if q.phases.len() > 1 { "phase_scales" } else { "hist_scale" }.to_string()];
    if background {
        blocks.push("background".into());
    }
    let vary = vary_list(&q, &blocks).unwrap();
    fit(&mut q, obs, &vary, &Controls::default()).unwrap().rwp
}

/// `to` with one part of the model taken from `from`.
fn with_part(to: &Project, from: &Project, part: &str) -> Project {
    let mut p = to.clone();
    let guest = |q: &Project, phase: &str, label: &str| q.cages.iter().any(|g| g.phase == phase && g.atoms.iter().any(|a| a == label));
    match part {
        "background" => p.histogram.background = from.histogram.background.clone(),
        "profile" => {
            let (zero, shift) = (p.histogram.instrument.zero, p.histogram.displacement.clone());
            p.histogram.instrument = from.histogram.instrument.clone();
            (p.histogram.instrument.zero, p.histogram.displacement) = (zero, shift);
            for (a, b) in p.phases.iter_mut().zip(&from.phases) {
                (a.size, a.mustrain) = (b.size.clone(), b.mustrain.clone());
            }
        }
        "position" => {
            p.histogram.instrument.zero = from.histogram.instrument.zero;
            p.histogram.displacement = from.histogram.displacement.clone();
            for (a, b) in p.phases.iter_mut().zip(&from.phases) {
                a.cell = b.cell;
            }
        }
        "host" => {
            for (a, b) in p.phases.iter_mut().zip(&from.phases) {
                let name = a.name.clone();
                for at in a.atoms.iter_mut().filter(|at| !guest(to, &name, &at.label)) {
                    if let Some(src) = b.atoms.iter().find(|s| s.label == at.label) {
                        *at = src.clone();
                    }
                }
            }
        }
        "guests" => {
            for (a, b) in p.phases.iter_mut().zip(&from.phases) {
                let name = a.name.clone();
                a.atoms.retain(|at| !guest(to, &name, &at.label));
                a.atoms.extend(b.atoms.iter().filter(|at| guest(from, &name, &at.label)).cloned());
                a.bodies = b.bodies.clone();
            }
            p.cages = from.cages.clone();
        }
        other => panic!("unknown part {other}"),
    }
    p
}

/// P3-C Todo 2: where the structure routine loses the fit the lab's hand refinement has. The
/// routine's result and the lab's model exchange one part at a time; only the scales are fitted
/// after an exchange. The table is the deliverable.
#[test]
fn etoh60_where_the_routine_and_the_hand_refinement_differ() {
    let Some(lab) = md_lab::etoh60() else { return };
    let (centre, phase, _) = rebuilt(&lab);
    let obs = observed(&centre);
    let mut hand = lab.project("results/offcenter.gpx");
    let mut groups = lab.groups(&hand);
    for (g, (guest, cage)) in groups.iter_mut().zip(GUESTS) {
        (g.guest, g.cage) = (Some(guest.into()), cage.into());
    }
    hand.cages = groups;
    hand.phases.iter_mut().find(|ph| ph.name == phase).unwrap().framework = Some("sI".into());
    let mut ours = centre.clone();
    let (run, checked) = run_routine(&mut ours, &obs, Purpose::Structure, &Options::default(), &mut |_| true).unwrap();
    println!("routine from the cage centre: Rwp {:.3}, {} held, background of {} terms and {} peaks; the lab's: {} terms and {} peaks", run.fit.rwp, checked.held.len(), ours.histogram.background.coeffs.len(), ours.histogram.background.peaks.len(), hand.histogram.background.coeffs.len(), hand.histogram.background.peaks.len());
    let i = |p: &Project| { let i = &p.histogram.instrument; format!("Zero {:.4} U {:.2} V {:.2} W {:.2} X {:.2} Y {:.2} SH/L {:.4}", i.zero, i.u, i.v, i.w, i.x, i.y, i.shl) };
    println!("profile ours: {}", i(&ours));
    println!("profile lab:  {}", i(&hand));
    for (a, b) in ours.phases.iter().zip(&hand.phases) {
        println!("{}: a {:.4} / {:.4}, size {:.3} / {:.3} µm, microstrain {:.0} / {:.0} (ours / lab)", a.name, a.cell[0], b.cell[0], a.size.value, b.size.value, a.mustrain.value, b.mustrain.value);
    }
    let (base_ours, base_hand) = (rwp_of(&ours, &obs, false), rwp_of(&hand, &obs, false));
    println!("| model | Rwp, scales fitted | Rwp, scales and background terms fitted |");
    println!("| the routine's result | {base_ours:.3} | {:.3} |", rwp_of(&ours, &obs, true));
    println!("| the lab's hand refinement | {base_hand:.3} | {:.3} |", rwp_of(&hand, &obs, true));
    println!("| part exchanged | ours with the lab's part | change | the lab's with our part | change |");
    let mut rows = Vec::new();
    for part in ["background", "profile", "position", "host", "guests"] {
        let (a, b) = (rwp_of(&with_part(&ours, &hand, part), &obs, false), rwp_of(&with_part(&hand, &ours, part), &obs, false));
        println!("| {part} | {a:.3} | {:+.3} | {b:.3} | {:+.3} |", a - base_ours, b - base_hand);
        assert!(a.is_finite() && b.is_finite(), "{part}");
        rows.push((part, base_ours - a, b - base_hand));
    }
    let both = with_part(&with_part(&ours, &hand, "background"), &hand, "profile");
    println!("| background and profile | {:.3} | {:+.3} | | |", rwp_of(&both, &obs, false), rwp_of(&both, &obs, false) - base_ours);
    rows.sort_by(|x, y| (y.1 + y.2).total_cmp(&(x.1 + x.2)));
    println!("largest: {} ({:+.3} points gained by taking the lab's, {:+.3} lost by giving it ours), then {}", rows[0].0, rows[0].1, rows[0].2, rows[1].0);
    assert!(base_hand < base_ours);

    // The same start with the background terms refined against the structure model.
    let theta = |run: &clavisxrd::refine::recipe::Run| -> String {
        run.occupancy.cages.iter().filter(|r| r.phase == phase).map(|r| format!("{}/{} {:.3}", r.guest.as_deref().unwrap_or("?"), r.cage, r.theta)).collect::<Vec<_>>().join(", ")
    };
    let mut refined = centre.clone();
    let (with, checked_with) = run_routine(&mut refined, &obs, Purpose::Structure, &Options { refine_background: true, ..Options::default() }, &mut |_| true).unwrap();
    println!("| routine | Rwp | θ | held |");
    println!("| background fixed after its estimate (default) | {:.3} | {} | {} |", run.fit.rwp, theta(&run), checked.held.len());
    println!("| background terms refined | {:.3} | {} | {} |", with.fit.rwp, theta(&with), checked_with.held.len());
    for n in checked_with.notes.iter().filter(|n| n.contains("background")) {
        println!("  note {n}");
    }
    for h in &checked_with.held {
        println!("  held {} [{}]: {}", h.stage, h.code, h.reason);
    }
    assert!(with.fit.rwp < run.fit.rwp - 1.0, "refining the background closes most of the gap");
}

/// P3-F row 3: the routine from the searched start, with the background fixed after its estimate
/// and with its terms refined, beside the lab's hand refinement.
#[test]
fn etoh60_from_the_search_with_the_background_fixed_and_refined() {
    let Some(lab) = md_lab::etoh60() else { return };
    let (centre, phase, lab_theta) = rebuilt(&lab);
    let obs = observed(&centre);
    let targets: Vec<Target> = GUESTS.iter().map(|(guest, cage)| Target { phase: phase.clone(), guest: guest.to_string(), cage: cage.to_string() }).collect();
    let mut searched = centre.clone();
    let mut search = Search::new(&centre, &obs, &targets, SearchOptions::default()).unwrap();
    let ranked = search.run(&mut |_| true).unwrap();
    for f in &ranked[0].poses {
        apply_pose(&mut searched, &phase, &f.guest, &f.cage, &f.pose).unwrap();
    }
    println!("lab model: θ {}", GUESTS.iter().zip(&lab_theta).map(|((g, c), t)| format!("{g}/{c} {t:.3}")).collect::<Vec<_>>().join(", "));
    println!("| searched start, seed 1 | Rwp | θ | status | held |");
    for (name, refine_background) in [("background fixed after its estimate (default)", false), ("background terms refined", true)] {
        let mut p = searched.clone();
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Structure, &Options { refine_background, ..Options::default() }, &mut |_| true).unwrap();
        let theta: Vec<String> = run.occupancy.cages.iter().filter(|r| r.phase == phase).map(|r| format!("{}/{} {:.3}{}", r.guest.as_deref().unwrap_or("?"), r.cage, r.theta, r.sigma.map_or(String::new(), |s| format!(" ± {s:.3}")))).collect();
        let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
        println!("| {name} | {:.3} | {} | {status} | {} |", run.fit.rwp, theta.join(", "), checked.held.len());
        for n in checked.notes.iter().filter(|n| n.contains("background")) {
            println!("    note {n}");
        }
        for h in &checked.held {
            println!("    held {} [{}]: {}", h.stage, h.code, h.reason);
        }
        assert!(run.fit.rwp.is_finite(), "{name}");
    }
}

/// P3-G row 3: the routine from the searched start with the background refined, without and with
/// holding a guest Uiso that a fit puts just below zero.
#[test]
fn etoh60_with_a_guest_uiso_held() {
    let Some(lab) = md_lab::etoh60() else { return };
    let (centre, phase, lab_theta) = rebuilt(&lab);
    let obs = observed(&centre);
    let targets: Vec<Target> = GUESTS.iter().map(|(guest, cage)| Target { phase: phase.clone(), guest: guest.to_string(), cage: cage.to_string() }).collect();
    let mut searched = centre.clone();
    let mut search = Search::new(&centre, &obs, &targets, SearchOptions::default()).unwrap();
    let ranked = search.run(&mut |_| true).unwrap();
    for f in &ranked[0].poses {
        apply_pose(&mut searched, &phase, &f.guest, &f.cage, &f.pose).unwrap();
    }
    println!("lab model: θ {}", GUESTS.iter().zip(&lab_theta).map(|((g, c), t)| format!("{g}/{c} {t:.3}")).collect::<Vec<_>>().join(", "));
    println!("| searched start, seed 1, background refined | Rwp | θ | status | held |");
    for (name, hold_guest_uiso) in [("Uiso option off (default)", false), ("guest Uiso held", true)] {
        let mut p = searched.clone();
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Structure, &Options { refine_background: true, hold_guest_uiso, ..Options::default() }, &mut |_| true).unwrap();
        let theta: Vec<String> = run.occupancy.cages.iter().filter(|r| r.phase == phase).map(|r| format!("{}/{} {:.3}{}", r.guest.as_deref().unwrap_or("?"), r.cage, r.theta, r.sigma.map_or(String::new(), |s| format!(" ± {s:.3}")))).collect();
        let status = if checked.status == Status::StableCandidate { "stable_candidate" } else { "needs_review" };
        println!("| {name} | {:.3} | {} | {status} | {} |", run.fit.rwp, theta.join(", "), checked.held.len());
        for n in checked.notes.iter().filter(|n| n.starts_with("Uiso of ")) {
            println!("    note {n}");
            // A held Uiso is no refined value of the result: it has no σ there.
            let label = n["Uiso of ".len()..].split(" in ").next().unwrap();
            for (ph, phase) in p.phases.iter().enumerate() {
                for (i, _) in phase.atoms.iter().enumerate().filter(|(_, a)| a.label == label && n.contains(&format!(" in {} held", phase.name))) {
                    assert!(!run.fit.names.contains(&format!("{ph}::AUiso:{i}")), "{label} is held and has a σ");
                }
            }
        }
        for h in &checked.held {
            println!("    held {} [{}]: {}", h.stage, h.code, h.reason);
        }
        assert!(run.fit.rwp.is_finite(), "{name}");
        assert!(hold_guest_uiso || checked.notes.iter().all(|n| !n.starts_with("Uiso of ")), "off, nothing is held");
    }
}
