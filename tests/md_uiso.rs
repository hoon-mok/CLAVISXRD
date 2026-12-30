// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Method A: displacement parameters from trajectories, against a harmonic oscillator of known U
//! and, with the lab package (`CLAVISXRD_ETOH60`), against the lab's EtOH60 table.

mod md_lab;

use clavisxrd::md_thermal::uiso::{table, Collector, Options, Row, Table};
use clavisxrd::md_thermal::{Reference, Setup};
use clavisxrd::refine::model::{CageGroup, Phase};
use clavisxrd::symmetry::{space_group, SITE_TOL};
use clavisxrd::traj::topo::Topology;
use clavisxrd::traj::{Frame, Kind};

struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        (-2.0 * (1.0 - self.uniform()).ln()).sqrt() * (std::f64::consts::TAU * self.uniform()).cos()
    }
}

/// Methane hydrate I from the fixture CIF.
fn methane_hydrate() -> (Phase, Vec<CageGroup>) {
    let text = std::fs::read_to_string(format!("{}/fixtures/structures/sI-CH4.cif", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let s = clavisxrd::cif::parse_cif(&text).unwrap();
    let atoms: Vec<_> = s
        .sites
        .iter()
        .map(|a| serde_json::json!({"label": a.label, "type": a.element, "xyz": a.frac, "occ": a.occupancy, "mult": 1, "adp": "I", "uiso": 0.02}))
        .collect();
    let b = serde_json::json!({"value": 1.0, "mix": 1.0});
    let phase: Phase = serde_json::from_value(serde_json::json!({"name": "sI", "space_group": s.space_group.unwrap(), "cell": s.parameters,
        "scale": 1.0, "size": b, "mustrain": b, "atoms": atoms}))
    .unwrap();
    let groups = phase
        .atoms
        .iter()
        .filter(|a| a.element == "C")
        .map(|a| CageGroup { phase: "sI".into(), cage: a.label.clone(), guest: None, atoms: vec![a.label.clone()], cages_per_cell: 1.0, full: false, max_molecules: 1 })
        .collect();
    (phase, groups)
}

/// U of the oscillators in the frame of the standard cages (Å²): SC isotropic, LC along and across
/// the fourfold axis (y at (0, ¼, ½)).
const U_SC: f64 = 0.020;
const U_LC: [f64; 3] = [0.090, 0.040, 0.090];

/// A 2×2×2 box of methane hydrate: oscillators of known U in the cages, vibrating water, a breathing
/// box and a drift of 0.03 Å per frame.
fn oscillators(phase: &Phase, frames: usize) -> (Topology, Frame, Vec<Frame>) {
    let ops = space_group(&phase.space_group).unwrap().full_ops();
    let a = phase.cell[0];
    let mut water = Vec::new();
    let mut guests: Vec<([f64; 3], [f64; 3])> = Vec::new();
    let cells = (0..8).map(|i| [(i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64]);
    for o in cells {
        let put = |x: [f64; 3]| [0, 1, 2].map(|k| (x[k] + o[k]) / 2.0);
        for s in phase.atoms.iter().filter(|s| s.element == "O") {
            water.extend(clavisxrd::symmetry::expand_site(&ops, s.xyz, SITE_TOL).into_iter().map(put));
        }
        for (centre, u) in [([0.0, 0.0, 0.0], [U_SC; 3]), ([0.0, 0.25, 0.5], U_LC)] {
            let mut seen: Vec<[f64; 3]> = Vec::new();
            for op in &ops {
                let c = op.apply(centre);
                if seen.iter().any(|s| [0, 1, 2].iter().all(|&k| (s[k] - c[k] - (s[k] - c[k]).round()).abs() < 1e-6)) {
                    continue;
                }
                seen.push(c);
                let turned = [0, 1, 2].map(|i| (0..3).map(|j| f64::from(op.rot[i][j] * op.rot[i][j]) * u[j]).sum::<f64>());
                guests.push((put(c), turned));
            }
        }
    }
    assert_eq!((water.len(), guests.len()), (368, 64));
    let rows = (0..368).map(|i| ("SOL", "OW", i)).chain((368..432).map(|i| ("CH4", "C", i)));
    let topology = Topology::build(rows).unwrap();
    let mut rng = Rng(20261124);
    let phases: Vec<[f64; 3]> = guests.iter().map(|_| [0, 1, 2].map(|_| rng.uniform())).collect();
    let l0 = 2.0 * a;
    let build = |f: Option<usize>, rng: &mut Rng| {
        let t = f.unwrap_or(0) as f64;
        let l = l0 * (1.0 + if f.is_some() { 0.002 * (0.37 * t).sin() } else { 0.0 });
        let drift = [0.03 * t, -0.01 * t, 0.02 * t];
        let mut x = Vec::new();
        let mut push = |p: [f64; 3], d: [f64; 3]| {
            x.push([0, 1, 2].map(|k| (((p[k] + 0.31 + (d[k] + drift[k]) / l0).rem_euclid(1.0)) * l / 10.0) as f32));
        };
        for w in &water {
            let d = if f.is_some() { [0, 1, 2].map(|_| 0.1 * rng.normal()) } else { [0.0; 3] };
            push(*w, d);
        }
        for (g, (p, u)) in guests.iter().enumerate() {
            // ½A² = U over whole periods; the three directions run at different, whole frequencies.
            let periods = [17.0, 23.0, 29.0];
            let d = [0, 1, 2].map(|k| match f {
                Some(_) => (2.0 * u[k]).sqrt() * (std::f64::consts::TAU * (periods[k] * t / frames as f64 + phases[g][k])).cos(),
                None => 0.0,
            });
            push(*p, d);
        }
        Frame { step: t as i64, time: t, cell: [[l / 10.0, 0.0, 0.0], [0.0, l / 10.0, 0.0], [0.0, 0.0, l / 10.0]], x }
    };
    let align = build(None, &mut rng);
    let run = (0..frames).map(|f| build(Some(f), &mut rng)).collect();
    (topology, align, run)
}

fn analyse(setup: &Setup, frames: &[Frame], options: Options) -> Table {
    let mut c = Collector::new(setup, options);
    for f in frames {
        c.push(f).unwrap();
    }
    table(setup, &[c.finish().unwrap()]).unwrap()
}

fn row<'a>(t: &'a Table, site: &str) -> &'a Row {
    t.rows.iter().find(|r| r.site == site).unwrap_or_else(|| panic!("{site} not in {:?}", t.rows))
}

/// Largest relative error of the oscillator table.
fn oscillator_error(phase: &Phase, t: &Table) -> f64 {
    let mut worst = 0.0f64;
    for a in phase.atoms.iter().filter(|a| a.element == "C") {
        let r = row(t, &a.label);
        let sc = a.xyz.iter().all(|v| (v * 2.0).fract().abs() < 1e-6);
        assert_eq!((r.cage.as_str(), r.n), (if sc { "SC" } else { "LC" }, if sc { 16 } else { 48 } * 300));
        let mut want = if sc { [U_SC; 3] } else { U_LC };
        if !sc {
            // The table is in the frame of the reference atom: its axis is the direction that carries ¼.
            let axis = (0..3).find(|&k| (a.xyz[k] * 4.0).round() as i32 % 2 != 0).unwrap();
            want = [0, 1, 2].map(|k| if k == axis { U_LC[1] } else { U_LC[0] });
        }
        let iso = want.iter().sum::<f64>() / 3.0;
        println!("{} {}: Uiso {:.5} (want {iso:.5}), Uij {:.5?}", r.cage, r.site, r.uiso, r.uij);
        worst = worst.max((r.uiso / iso - 1.0).abs());
        #[allow(clippy::needless_range_loop)]
        for k in 0..3 {
            worst = worst.max((r.uij[k] / want[k] - 1.0).abs());
        }
        worst = worst.max(r.uij[3..].iter().fold(0.0, |m: f64, v| m.max(v.abs())) / iso);
        assert!((r.biso / r.uiso - 78.95683520871486).abs() < 1e-9);
    }
    worst
}

#[test]
fn harmonic_oscillators_are_recovered() {
    let (phase, groups) = methane_hydrate();
    let (topology, align, frames) = oscillators(&phase, 300);
    let setup = Setup::new(Reference::new(&phase, &groups, None).unwrap(), &topology, &align).unwrap();
    assert!(setup.align_rms < 0.05, "{}", setup.align_rms);
    assert_eq!(setup.cages.len(), 64);
    let t = analyse(&setup, &frames, Options::default());
    assert!(t.warnings.is_empty() && t.cage_changes == [0] && t.site_moves == [0], "{t:?}");
    let error = oscillator_error(&phase, &t);
    println!("largest error {:.3} %", 100.0 * error);
    assert!(error < 0.01, "{error}");

    let bad = analyse(&setup, &frames, Options { remove_drift: false, ..Options::default() });
    let wrong = bad.rows.iter().map(|r| (r.uiso / row(&t, &r.site).uiso - 1.0).abs()).fold(f64::INFINITY, f64::min);
    println!("without drift removal: every Uiso is off by {:.0} % at least", 100.0 * wrong);
    assert!(wrong > 1.0, "the negative control must fail");
    assert!(bad.cage_changes[0] > 0 && bad.warnings.iter().any(|w| w.contains("changed cage")));
}

#[test]
fn replicates_are_weighted_and_frames_chosen() {
    let (phase, groups) = methane_hydrate();
    let (topology, align, frames) = oscillators(&phase, 300);
    let setup = Setup::new(Reference::new(&phase, &groups, None).unwrap(), &topology, &align).unwrap();
    let part = |o: Options| {
        let mut c = Collector::new(&setup, o);
        frames.iter().for_each(|f| c.push(f).unwrap());
        c.finish().unwrap()
    };
    let (a, b) = (part(Options { end: 99.0, ..Options::default() }), part(Options { start: 100.0, stride: 2, ..Options::default() }));
    assert_eq!((a.frames, a.first, a.last), (100, 0.0, 99.0));
    assert_eq!((b.frames, b.first, b.last), (100, 100.0, 298.0));
    let t = table(&setup, &[a, b]).unwrap();
    for r in &t.rows {
        let (x, y) = (r.replicates[0].unwrap(), r.replicates[1].unwrap());
        assert!((r.uiso - (x + y) / 2.0).abs() < 1e-12, "equal frame counts weigh the same");
    }
    let c = part(Options { end: 49.0, ..Options::default() });
    let d = part(Options { start: 50.0, end: 199.0, ..Options::default() });
    for r in table(&setup, &[c, d]).unwrap().rows {
        let want = 0.25 * r.replicates[0].unwrap() + 0.75 * r.replicates[1].unwrap();
        assert!((r.uiso - want).abs() < 1e-12);
    }
    let none = Collector::new(&setup, Options { start: 1e6, ..Options::default() });
    assert!(none.finish().unwrap_err().contains("at least 2"));
}

#[test]
fn wrong_inputs_are_errors() {
    let (phase, groups) = methane_hydrate();
    let (topology, align, frames) = oscillators(&phase, 3);
    let reference = Reference::new(&phase, &groups, None).unwrap();
    let mut big = align.clone();
    big.cell[0][0] *= 1.3;
    assert!(Setup::new(reference.clone(), &topology, &big).unwrap_err().contains("different framework"));
    let mut half = align.clone();
    for k in 0..3 {
        half.cell[k][k] /= 2.0;
    }
    assert!(Setup::new(reference.clone(), &topology, &half).unwrap_err().contains("different framework"));
    let mut melted = align.clone();
    let mut rng = Rng(7);
    melted.x.iter_mut().flatten().for_each(|v| *v = (rng.uniform() * align.cell[0][0]) as f32);
    assert!(Setup::new(reference.clone(), &topology, &melted).unwrap_err().contains("different framework"));
    let setup = Setup::new(reference, &topology, &align).unwrap();
    let mut c = Collector::new(&setup, Options::default());
    c.push(&frames[1]).unwrap();
    assert!(c.push(&frames[0]).unwrap_err().contains("ascend"));
    let mut short = frames[2].clone();
    short.x.pop();
    assert!(c.push(&short).unwrap_err().contains("atoms"));
}

#[test]
fn a_guest_without_a_reference_is_named() {
    let (phase, groups) = methane_hydrate();
    let (topology, align, frames) = oscillators(&phase, 60);
    let rows = topology.atoms.iter().enumerate().map(|(i, _)| if i < 368 { ("SOL", "OW", i) } else { ("XEN", "Xe", i) });
    let xenon = Topology::build(rows).unwrap();
    let setup = Setup::new(Reference::new(&phase, &groups, None).unwrap(), &xenon, &align).unwrap();
    let t = analyse(&setup, &frames, Options::default());
    assert!(t.rows.iter().all(|r| !r.mapped && r.element == "Xe"));
    assert_eq!(t.warnings.iter().filter(|w| w.contains("no such guest")).count(), 2, "{:?}", t.warnings);
}

#[test]
fn etoh60_table_matches_the_lab() {
    let Some(lab) = md_lab::etoh60() else { return };
    let project = lab.project("results/offcenter.gpx");
    let sites = lab.reference(&project);
    let golden = md_lab::goldens();
    let mut replicates = Vec::new();
    let mut setup = None;
    for run in 0..3 {
        let topology = Topology::from_gro(&std::fs::read_to_string(lab.run(run, "prod.gro")).unwrap()).unwrap();
        let align = clavisxrd::traj::decode(Kind::Gro, &std::fs::read(lab.run(run, "finalbox.gro")).unwrap()).unwrap();
        let s = Setup::new(sites.clone(), &topology, &align).unwrap();
        println!("replicate {}: water framework {:.3} Å rms from its sites", run + 1, s.align_rms);
        assert_eq!(s.cages.iter().filter(|c| s.reference.kinds[c.kind].cage == "SC").count(), 54);
        assert_eq!(s.cages.len(), 54 + 162);
        let mut c = Collector::new(&s, Options { start: 400.0, end: 2000.0, ..Options::default() });
        lab.frames(run, |time| time >= 400.0, |f| c.push(&f).unwrap());
        replicates.push(c.finish().unwrap());
        setup.get_or_insert(s.clone());
    }
    let t = table(&setup.unwrap(), &replicates).unwrap();
    assert_eq!(t.frames, [1601; 3]);
    assert_eq!(t.cage_changes, [0; 3]);
    for w in &t.warnings {
        println!("warning: {w}");
    }
    for r in &t.rows {
        println!("{:<6} {} {:<3} {:<2} Uiso {:.5}  Uij {:.4?}  B {:.3}  N {}  {:.4?}", r.site, r.cage, r.residue, r.element, r.uiso, r.uij, r.biso, r.n, r.replicates);
    }
    let mean = |sites: &[&str]| sites.iter().map(|s| row(&t, s).uiso).sum::<f64>() / sites.len() as f64;
    for (key, value) in [
        ("SC CO2 C", mean(&["RbC11"])),
        ("SC CO2 O", mean(&["RbO12", "RbO13"])),
        ("LC CO2 C", mean(&["RbC14"])),
        ("LC CO2 O", mean(&["RbO15", "RbO16"])),
        ("LC EtOH heavy", mean(&["RbC17", "RbC18", "RbO19"])),
        ("LC EtOH methyl C", mean(&["RbC17"])),
        ("LC EtOH methylene C", mean(&["RbC18"])),
        ("LC EtOH O", mean(&["RbO19"])),
    ] {
        let want = golden["uiso"][key]["table"].as_f64().unwrap();
        println!("{key:<20} {value:.5}  lab {want:.4}  difference {:+.2} %", 100.0 * (value / want - 1.0));
        assert!((value - want).abs() <= f64::max(0.002, 0.05 * want), "{key}: {value} against {want}");
    }
    assert!(t.rows.iter().all(|r| r.mapped));
}
