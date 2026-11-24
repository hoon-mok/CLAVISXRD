// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Method B: frame-averaged structure factors, on synthetic boxes and, with the lab package
//! (`CLAVISXRD_ETOH60`), against the lab's EtOH60 reflections and Rwp.

mod md_lab;

use clavisxrd::gro::read_frame;
use clavisxrd::md::MdModel;
use clavisxrd::md_thermal::average_f::{pattern, Factors, OnHost, WholeBox};
use clavisxrd::md_thermal::Setup;
use clavisxrd::refine::model::Project;
use clavisxrd::traj::topo::Topology;
use clavisxrd::traj::{decode, Frame, Kind};

const LAM: f64 = 1.540598;

fn box_of(file: &str) -> (Topology, Frame, String) {
    let text = std::fs::read_to_string(format!("{}/fixtures/md/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    (Topology::from_gro(&text).unwrap(), decode(Kind::Gro, text.as_bytes()).unwrap(), text)
}

#[test]
fn a_static_box_is_the_single_frame_pattern() {
    for file in ["sI_CH4_222.gro", "sH_222.gro"] {
        let (topology, frame, _) = box_of(file);
        let mut one = WholeBox::new(&topology, true, 2.5);
        one.push(&frame).unwrap();
        let mut five = WholeBox::new(&topology, true, 2.5);
        for _ in 0..5 {
            five.push(&frame).unwrap();
        }
        assert_eq!(five.frames, 5);
        let (one, five) = (one.finish().unwrap().peaks(LAM, 1.0, 0.0, 2.5), five.finish().unwrap().peaks(LAM, 1.0, 0.0, 2.5));
        assert!(one.len() > 20);
        assert_eq!(one, five, "{file}");
    }
}

/// The same box read by the single-frame path of the app (64-bit coordinates from the text; the
/// trajectory path keeps 32 bits).
#[test]
fn a_static_box_is_the_app_pattern_of_the_frame() {
    let (topology, frame, text) = box_of("sI_CH4_222.gro");
    let mut w = WholeBox::new(&topology, true, 2.5);
    (0..3).for_each(|_| w.push(&frame).unwrap());
    let mean = w.finish().unwrap().peaks(LAM, 1.0, 0.0, 2.5);
    let want = MdModel::new(&read_frame(&text, 0).unwrap(), true, 2.5).unwrap().peaks(LAM, 1.0, 0.0, 2.5);
    assert_eq!(mean.len(), want.len());
    let top = want.iter().map(|p| p.f2_mult).fold(0.0, f64::max);
    let worst = mean.iter().zip(&want).map(|(a, b)| (a.f2_mult - b.f2_mult).abs() / top).fold(0.0, f64::max);
    println!("largest |ΔF²| {worst:.1e} of the strongest peak");
    assert!(worst < 1e-6);
}

/// A vibrating box loses Bragg intensity by the Debye–Waller factor; a drifting one loses none.
#[test]
fn motion_damps_the_mean_and_drift_does_not() {
    let (topology, frame, _) = box_of("sI_CH4_222.gro");
    let mut seed = 20261125u64;
    let mut normal = || {
        let mut u = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        (-2.0 * (1.0 - u()).ln()).sqrt() * (std::f64::consts::TAU * u()).cos()
    };
    let u: f64 = 0.03;
    let mut rest = WholeBox::new(&topology, false, 2.5);
    rest.push(&frame).unwrap();
    let still = rest.finish().unwrap();
    let (mut hot, mut moved) = (WholeBox::new(&topology, false, 2.5), WholeBox::new(&topology, false, 2.5));
    for f in 0..200 {
        let mut a = frame.clone();
        a.x.iter_mut().flatten().for_each(|v| *v += (u.sqrt() / 10.0 * normal()) as f32);
        hot.push(&a).unwrap();
        let mut b = frame.clone();
        b.x.iter_mut().for_each(|x| x[0] += 0.004 * f as f32);
        moved.push(&b).unwrap();
    }
    let strongest = still.peaks(LAM, 1.0, 0.0, 2.5).into_iter().map(|p| p.f2_mult).fold(0.0, f64::max);
    // The drift is measured against a first frame that vibrates itself: U/N_water more, 0.3 %.
    let damped = still.peaks(LAM, 1.0, u, 2.5);
    for (got, want) in hot.finish().unwrap().peaks(LAM, 1.0, 0.0, 2.5).iter().zip(&damped) {
        assert!((got.f2_mult - want.f2_mult).abs() < 0.02 * strongest.min(want.f2_mult + 0.1 * strongest), "{got:?} {want:?}");
    }
    for (got, want) in moved.finish().unwrap().peaks(LAM, 1.0, 0.0, 2.5).iter().zip(still.peaks(LAM, 1.0, 0.0, 2.5)) {
        assert!((got.f2_mult - want.f2_mult).abs() < 1e-4 * strongest, "{got:?} {want:?}");
    }
}

fn si(project: &Project) -> usize {
    project.phases.iter().position(|p| p.name.starts_with("sI")).unwrap()
}

fn on_host(lab: &md_lab::Lab, project: &Project) -> OnHost {
    OnHost::new(project, si(project), &lab.reference(project), &["LC EtOH".into()]).unwrap()
}

/// The lab's sampled C–C–O geometry of one replicate: poses in Å around the cage centre.
fn geometry(lab: &md_lab::Lab, replicate: usize) -> Vec<[[f64; 3]; 3]> {
    let bytes = std::fs::read(lab.path(&format!("../golden_local/rep_{}.f64", replicate + 1))).unwrap();
    let v: Vec<f64> = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap())).collect();
    assert_eq!(v.len(), 161 * 97 * 9);
    v.chunks_exact(9).map(|p| [0, 3, 6].map(|i| [p[i], p[i + 1], p[i + 2]])).collect()
}

fn lab_reference(lab: &md_lab::Lab) -> Project {
    lab.project("reference/LC_EtOH_OffCenter.gpx")
}

/// Pattern of the factors, checked against the lab's scores `key` within `tol` (percentage points).
fn check_rwp(project: &Project, f2: &[f64], key: &str, tol: f64) {
    let p = pattern(project, si(project), f2).unwrap();
    let scores = &md_lab::goldens()["summary"]["scores"][key];
    for (range, lo, hi) in [("full", 3.0, 26.9976), ("low", 3.0, 12.0), ("weak", 3.0, 9.35)] {
        let (got, want) = (p.rwp_in(lo, hi), scores[range].as_f64().unwrap());
        println!("{key:<9} {range:<5} Rwp {got:.5} %  lab {want:.5} %  difference {:+.5} pp", got - want);
        assert!((got - want).abs() <= tol, "{key} {range}: {got} against {want}");
    }
}

fn joined(parts: &[Factors]) -> Vec<f64> {
    (0..parts[0].hkl.len())
        .map(|r| {
            let n = parts.len() as f64;
            let g = parts.iter().fold((0.0, 0.0), |s, p| (s.0 + p.guest[r].0 / n, s.1 + p.guest[r].1 / n));
            (g.0 + parts[0].fixed[r].0).powi(2) + (g.1 + parts[0].fixed[r].1).powi(2)
        })
        .collect()
}

#[test]
fn etoh60_level_1_from_the_sampled_geometry() {
    let Some(lab) = md_lab::etoh60() else { return };
    let project = lab_reference(&lab);
    let parts: Vec<Factors> = (0..3)
        .map(|rep| {
            let mut h = on_host(&lab, &project);
            geometry(&lab, rep).iter().for_each(|p| h.add_pose("LC EtOH", p).unwrap());
            h.finish().unwrap()
        })
        .collect();
    let f2 = joined(&parts);
    let text = std::fs::read_to_string(format!("{}/fixtures/golden/md_thermal/reflections.csv", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (mut worst, mut worst_f, mut seen) = (0.0f64, 0.0f64, 0);
    let largest = f2.iter().fold(0.0f64, |m, v| m.max(*v));
    for line in text.lines().skip(1) {
        let v: Vec<f64> = line.split(',').map(|c| c.parse().unwrap()).collect();
        let want = [v[0] as i32, v[1] as i32, v[2] as i32];
        // The lab lists one index of each family, GSAS-II another.
        let family = |h: &[i32; 3]| {
            let mut a = h.map(i32::abs);
            a.sort();
            a
        };
        let hits: Vec<usize> = (0..f2.len()).filter(|&r| family(&parts[0].hkl[r]) == family(&want)).collect();
        // Pm-3n has Laue class m-3m: |hkl| in any order is one family.
        let [r] = hits[..] else { panic!("{want:?}: {} reflections", hits.len()) };
        let fixed = (v[5].powi(2) + v[6].powi(2)).sqrt();
        worst_f = worst_f.max((parts[0].fixed[r].0.hypot(parts[0].fixed[r].1) - fixed).abs() / fixed.max(1.0));
        let rel = (f2[r] - v[9]).abs() / v[9].max(1e-4 * largest);
        if rel > 1e-3 {
            println!("{want:?}: {} against {}", f2[r], v[9]);
        }
        worst = worst.max(rel);
        seen += 1;
    }
    println!("{seen} reflections of {}: |⟨F⟩|² within {worst:.2e}, |F_fixed| within {worst_f:.2e}", f2.len());
    assert_eq!(seen, f2.len());
    assert!(worst <= 1e-3, "{worst}");
    check_rwp(&project, &f2, "ensemble", 0.05);
    for (rep, p) in parts.iter().enumerate() {
        check_rwp(&project, &p.f2, &format!("md{}", rep + 1), 0.05);
    }

    // ⟨|F|²⟩ is not Bragg intensity.
    let total: Vec<f64> = f2.iter().enumerate().map(|(r, v)| v + parts.iter().map(|p| p.diffuse[r] / 3.0).sum::<f64>()).collect();
    let (right, wrong) = (pattern(&project, si(&project), &f2).unwrap(), pattern(&project, si(&project), &total).unwrap());
    let shift = wrong.rwp_in(3.0, 9.35) - right.rwp_in(3.0, 9.35);
    println!("⟨|F|²⟩ in place of |⟨F⟩|²: weak-range Rwp {:+.3} pp", shift);
    assert!(shift.abs() > 0.05);
}

#[test]
fn etoh60_level_2_from_the_trajectories() {
    let Some(lab) = md_lab::etoh60() else { return };
    let project = lab_reference(&lab);
    let reference = lab.reference(&project);
    let mut parts = Vec::new();
    for rep in 0..3 {
        let topology = Topology::from_gro(&std::fs::read_to_string(lab.run(rep, "prod.gro")).unwrap()).unwrap();
        let align = decode(Kind::Gro, &std::fs::read(lab.run(rep, "finalbox.gro")).unwrap()).unwrap();
        let setup = Setup::new(reference.clone(), &topology, &align).unwrap();
        let mut h = on_host(&lab, &project);
        lab.frames(rep, |t| t >= 400.0 && (t / 10.0).fract().abs() < 1e-6, |f| h.add_frame(&setup, &f).unwrap());
        let f = h.finish().unwrap();
        assert_eq!((f.frames, f.poses), (161, 161 * 97));
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
        parts.push(f);
    }
    check_rwp(&project, &joined(&parts), "ensemble", 0.3);
}

#[test]
fn wrong_inputs_are_errors() {
    let (topology, frame, _) = box_of("sI_222.gro");
    let mut w = WholeBox::new(&topology, true, 3.0);
    let mut short = frame.clone();
    short.x.pop();
    assert!(w.push(&short).unwrap_err().contains("atoms"));
    assert!(w.finish().unwrap_err().contains("no frame"));
    let Some(lab) = md_lab::etoh60() else { return };
    let project = lab_reference(&lab);
    let reference = lab.reference(&project);
    let e = OnHost::new(&project, si(&project), &reference, &["nope".into()]).err().unwrap();
    assert!(e.contains("nope"));
    let mut h = on_host(&lab, &project);
    assert!(h.add_pose("LC EtOH", &[[0.0; 3]]).unwrap_err().contains("heavy atoms"));
    assert!(h.add_pose("SC", &[[0.0; 3]]).unwrap_err().contains("not averaged"));
    assert!(h.finish().unwrap_err().contains("no guest pose"));
    assert!(pattern(&project, si(&project), &[1.0]).unwrap_err().contains("do not fit"));
}
