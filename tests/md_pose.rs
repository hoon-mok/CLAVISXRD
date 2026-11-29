// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-B Todo 6: the typical pose of a guest from a trajectory, on a synthetic box whose guests sit
//! in a known off-centre pose with thermal scatter and, with the lab package (`CLAVISXRD_ETOH60`),
//! on the lab's EtOH60 run.

mod common;
mod md_lab;

use clavisxrd::md_thermal::pose::{MdPose, Poses};
use clavisxrd::md_thermal::{Reference, Setup};
use clavisxrd::refine::guests::{apply_pose, Pose};
use clavisxrd::refine::model::Project;
use clavisxrd::symmetry::{expand_site, space_group, SymOp, SITE_TOL};
use clavisxrd::traj::topo::Topology;
use clavisxrd::traj::{decode, Frame, Kind};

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

    /// A rotation matrix drawn uniformly.
    fn rotation(&mut self) -> [[f64; 3]; 3] {
        let q = [self.normal(), self.normal(), self.normal(), self.normal()];
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
        let [w, x, y, z] = q.map(|v| v / n);
        [
            [w * w + x * x - y * y - z * z, 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
            [2.0 * (x * y + w * z), w * w - x * x + y * y - z * z, 2.0 * (y * z - w * x)],
            [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), w * w - x * x - y * y + z * z],
        ]
    }
}

fn golden(name: &str) -> Project {
    Project::from_json(&std::fs::read_to_string(common::root().join("fixtures/golden/guests").join(name)).unwrap()).unwrap()
}

fn ops(p: &Project) -> Vec<SymOp> {
    space_group(&p.phases[0].space_group).unwrap().full_ops()
}

/// A 2×2×2 box of the sI model: vibrating water, and in every cage the guest of `truth` carried
/// there by an operation of the space group, shaken as a rigid body (σ 0.08 Å) with 0.03 Å per
/// atom on top. A share `tumbling` of the molecules is turned at random about its centre.
fn trajectory(truth: &Project, frames: usize, tumbling: f64) -> (Topology, Frame, Vec<Frame>) {
    let ph = &truth.phases[0];
    let ops = ops(truth);
    let a = ph.cell[0];
    let xyz = |label: &str| ph.atoms.iter().find(|at| at.label == label).unwrap().xyz;
    let mut water = Vec::new();
    // Residue, atom names, and the atoms (fractional, of the box) of each molecule.
    let mut guests: Vec<(&str, Vec<&str>, Vec<[f64; 3]>)> = Vec::new();
    for o in (0..8).map(|i| [(i & 1) as f64, (i >> 1 & 1) as f64, (i >> 2) as f64]) {
        let put = |x: [f64; 3]| [0, 1, 2].map(|k| (x[k] + o[k]) / 2.0);
        for s in ph.atoms.iter().filter(|s| s.element == "O") {
            water.extend(expand_site(&ops, s.xyz, SITE_TOL).into_iter().map(put));
        }
        for g in &truth.cages {
            let names: Vec<&str> = match g.guest.as_deref().unwrap() {
                "R22" => vec!["C", "F1", "F2", "CL", "H"],
                _ => vec!["N1", "N2"],
            };
            let atoms: Vec<[f64; 3]> = g.atoms.iter().map(|l| xyz(l)).collect();
            let centre = clavisxrd::refine::guests::centre("sI", &g.cage).unwrap();
            let mut seen: Vec<[f64; 3]> = Vec::new();
            for op in &ops {
                let c = op.apply(centre);
                if seen.iter().any(|s| (0..3).all(|k| (s[k] - c[k] - (s[k] - c[k]).round()).abs() < 1e-6)) {
                    continue;
                }
                seen.push(c);
                guests.push((g.guest.as_deref().unwrap(), names.clone(), atoms.iter().map(|x| put(op.apply(*x))).collect()));
            }
        }
    }
    assert_eq!((water.len(), guests.len()), (368, 64));
    let mut rows: Vec<(&str, &str, usize)> = (0..368).map(|i| ("SOL", "OW", i)).collect();
    for (m, (residue, names, _)) in guests.iter().enumerate() {
        rows.extend(names.iter().map(|n| (*residue, *n, 368 + m)));
    }
    let topology = Topology::build(rows.into_iter()).unwrap();
    let l = 2.0 * a;
    let mut rng = Rng(20261129);
    let mut build = |moving: bool| {
        let mut x = Vec::new();
        let mut push = |p: [f64; 3], d: [f64; 3]| x.push([0, 1, 2].map(|k| ((p[k] + 0.17 + d[k] / l).rem_euclid(1.0) * l / 10.0) as f32));
        for w in &water {
            push(*w, if moving { [0, 1, 2].map(|_| 0.1 * rng.normal()) } else { [0.0; 3] });
        }
        for (_, _, atoms) in &guests {
            let n = atoms.len() as f64;
            let mid: [f64; 3] = [0, 1, 2].map(|k| atoms.iter().map(|p| p[k]).sum::<f64>() / n);
            let shift = [0, 1, 2].map(|_| if moving { 0.08 * rng.normal() } else { 0.0 });
            let turn = (moving && rng.uniform() < tumbling).then(|| rng.rotation());
            for p in atoms {
                // The cell is cubic: fractional differences times the edge are Cartesian.
                let r: [f64; 3] = [0, 1, 2].map(|k| (p[k] - mid[k]) * l);
                let r = match &turn {
                    Some(m) => [0, 1, 2].map(|i| (0..3).map(|j| m[i][j] * r[j]).sum::<f64>()),
                    None => r,
                };
                let jitter = [0, 1, 2].map(|_| if moving { 0.03 * rng.normal() } else { 0.0 });
                push(mid, [0, 1, 2].map(|k| r[k] + shift[k] + jitter[k]));
            }
        }
        Frame { step: 0, time: 0.0, cell: [[l / 10.0, 0.0, 0.0], [0.0, l / 10.0, 0.0], [0.0, 0.0, l / 10.0]], x }
    };
    let align = build(false);
    let run = (0..frames).map(|_| build(true)).collect();
    (topology, align, run)
}

/// The model the user starts from: the guests of the truth at their cage centres, unturned.
fn centred(truth: &Project) -> Project {
    let mut p = truth.clone();
    for g in truth.cages.clone() {
        apply_pose(&mut p, "sI", g.guest.as_deref().unwrap(), &g.cage, &Pose::default()).unwrap();
    }
    p
}

fn poses(start: &Project, topology: &Topology, align: &Frame, run: &[Frame], guests: &[String]) -> Vec<MdPose> {
    let reference = Reference::new(&start.phases[0], &start.cages, None).unwrap();
    let setup = Setup::new(reference.clone(), topology, align).unwrap();
    let mut poses = Poses::new(start, 0, &reference, guests).unwrap();
    for f in run {
        poses.add_frame(&setup, f).unwrap();
    }
    assert!(poses.warnings.is_empty(), "{:?}", poses.warnings);
    assert_eq!(poses.frames, run.len());
    poses.finish().unwrap()
}

/// Largest distance (Å) from an atom of `guest` in `a` to the nearest image of that atom in `b`.
fn apart(a: &Project, b: &Project, guest: &str) -> f64 {
    let ops = ops(a);
    let l = a.phases[0].cell[0];
    let group = a.cages.iter().find(|g| g.guest.as_deref() == Some(guest)).unwrap();
    let at = |p: &Project, label: &str| p.phases[0].atoms.iter().find(|x| x.label == label).unwrap().clone();
    let mut worst: f64 = 0.0;
    for label in &group.atoms {
        let x = at(a, label).xyz;
        let mut least = f64::INFINITY;
        // An atom may land on the place of another of its element (the two F, the two N).
        for other in group.atoms.iter().filter(|o| at(b, o).element == at(a, label).element) {
            for op in &ops {
                let y = op.apply(at(b, other).xyz);
                let d: f64 = (0..3).map(|k| ((x[k] - y[k]) - (x[k] - y[k]).round()).powi(2)).sum();
                least = least.min(d.sqrt() * l);
            }
        }
        worst = worst.max(least);
    }
    worst
}

#[test]
fn the_preferred_pose_comes_out_of_the_frames() {
    let truth = golden("a_truth.json");
    let start = centred(&truth);
    println!("before: R22 {:.3} Å, N2 {:.3} Å from the truth", apart(&start, &truth, "R22"), apart(&start, &truth, "N2"));
    let (topology, align, run) = trajectory(&truth, 60, 0.15);
    let t = std::time::Instant::now();
    let found = poses(&start, &topology, &align, &run, &[]);
    println!("| guest | cage | offset Å | spread Å | share | poses | warning | to the truth Å |   ({:.1?})", t.elapsed());
    let mut fitted = start.clone();
    for p in &found {
        apply_pose(&mut fitted, "sI", &p.guest, &p.cage, &p.pose).unwrap();
        let off = p.pose.offset.iter().map(|v| v * v).sum::<f64>().sqrt();
        let d = apart(&fitted, &truth, &p.guest);
        println!("| {} | {} | {off:.3} | {:.3} | {:.2} | {} | {:?} | {d:.3} |", p.guest, p.cage, p.spread, p.share, p.n, p.warning);
        assert!(d <= 0.1, "{}: {d} Å from the truth", p.guest);
        assert!(p.warning.is_none() && p.share > 0.7 && p.spread < 0.2);
    }
    let n = |guest: &str| found.iter().find(|p| p.guest == guest).unwrap().n;
    assert_eq!((found.len(), n("R22"), n("N2")), (2, 60 * 48, 60 * 16));

    let only = poses(&start, &topology, &align, &run[..5], &["N2".to_string()]);
    assert_eq!(only.iter().map(|p| p.guest.as_str()).collect::<Vec<_>>(), ["N2"]);
    assert_eq!(poses(&start, &topology, &align, &run[..5], &[]), poses(&start, &topology, &align, &run[..5], &[]), "the same frames give the same poses");
}

#[test]
fn a_tumbling_guest_is_said_to_rotate_freely() {
    let truth = golden("a_truth.json");
    let start = centred(&truth);
    let (topology, align, run) = trajectory(&truth, 12, 1.0);
    let found = poses(&start, &topology, &align, &run, &["R22".to_string()]);
    let p = &found[0];
    println!("R22 tumbling: spread {:.3} Å, share {:.3}, warning {:?}", p.spread, p.share, p.warning);
    assert!(p.share < 0.2);
    assert_eq!(p.warning.as_deref(), Some("rotates freely; the cage centre is as good a start"));
}

#[test]
fn wrong_inputs_are_errors() {
    let truth = golden("a_truth.json");
    let (topology, align, run) = trajectory(&truth, 1, 0.0);
    let reference = Reference::new(&truth.phases[0], &truth.cages, None).unwrap();
    let e = Poses::new(&truth, 0, &reference, &["Xe".to_string()]).err().unwrap();
    println!("unknown guest: {e}");
    assert!(e.contains("Xe"));
    let none = Poses::new(&truth, 0, &reference, &[]).unwrap();
    println!("no frame: {}", none.finish().unwrap_err());
    // A box of another framework does not sit on the phase: the mapping refuses it.
    let sh = golden("d_truth.json");
    let other = Reference::new(&sh.phases[0], &sh.cages, None).unwrap();
    let e = Setup::new(other, &topology, &align).err().unwrap();
    println!("sI box on the sH model: {e}");
    assert!(e.contains("framework"), "{e}");
    let setup = Setup::new(reference.clone(), &topology, &align).unwrap();
    let mut short = run[0].clone();
    short.x.pop();
    let mut poses = Poses::new(&truth, 0, &reference, &[]).unwrap();
    assert!(poses.add_frame(&setup, &short).unwrap_err().contains("atoms"));
}

/// The lab's EtOH60 run: where ethanol and CO2 sit in their cages.
#[test]
fn etoh60_poses_per_cage() {
    let Some(lab) = md_lab::etoh60() else { return };
    let mut project = lab.project("reference/LC_EtOH_OffCenter.gpx");
    project.cages = lab.groups(&project);
    let phase = project.phases.iter().position(|p| p.name.starts_with("sI")).unwrap();
    let reference = lab.reference(&project);
    println!("| replicate | guest | offset Å | spread Å | share | poses | warning |");
    for rep in 0..3 {
        let topology = Topology::from_gro(&std::fs::read_to_string(lab.run(rep, "prod.gro")).unwrap()).unwrap();
        let align = decode(Kind::Gro, &std::fs::read(lab.run(rep, "finalbox.gro")).unwrap()).unwrap();
        let setup = Setup::new(reference.clone(), &topology, &align).unwrap();
        let mut poses = Poses::new(&project, phase, &reference, &[]).unwrap();
        lab.frames(rep, |t| t >= 400.0 && (t / 10.0).fract().abs() < 1e-6, |f| poses.add_frame(&setup, &f).unwrap());
        match poses.finish() {
            Ok(found) => {
                assert!(!found.is_empty());
                for p in found {
                    let off = p.pose.offset.iter().map(|v| v * v).sum::<f64>().sqrt();
                    println!("| {} | {} | {off:.3} | {:.3} | {:.3} | {} | {:?} |", rep + 1, p.guest, p.spread, p.share, p.n, p.warning);
                    assert!(p.pose.offset.iter().chain(&p.pose.quaternion).all(|v| v.is_finite()) && (0.0..=1.0).contains(&p.share));
                }
            }
            Err(e) => panic!("replicate {}: {e}", rep + 1),
        }
        for w in &poses.warnings {
            println!("  note {w}");
        }
    }
}
