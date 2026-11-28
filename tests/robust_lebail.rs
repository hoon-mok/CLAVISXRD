// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-A Todo 5: Le Bail extraction against GSAS-II `DoLeBail` after 1 and after 10 cycles, started
//! from a structure with wrong guest occupancies.

mod common;

use std::collections::HashMap;

use clavisxrd::refine::lebail::LeBail;
use clavisxrd::refine::lsq::Controls;
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::vary_list;
use common::{pattern_rwp, robust, robust_json, robust_project};

/// One name for the equivalent indices the two programs choose from: sorted |h|, |k|, |l| in the
/// cubic phase (m-3m), sorted |h|, |k|, |h+k| with |l| in the hexagonal one (6/mmm).
fn key(hkl: [i32; 3], hexagonal: bool) -> [i32; 4] {
    let [h, k, l] = hkl;
    let mut a = if hexagonal { [h.abs(), k.abs(), (h + k).abs()] } else { [h.abs(), k.abs(), l.abs()] };
    a.sort();
    [a[0], a[1], a[2], if hexagonal { l.abs() } else { 0 }]
}

/// Reflection -> (2θ, Fo² after 1 cycle, after 10) of a phase.
fn golden(phase: &str, hexagonal: bool) -> HashMap<[i32; 4], [f64; 3]> {
    robust(&format!("lebail_{phase}.csv"))
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let v: Vec<f64> = l.split(',').map(|s| s.parse().unwrap()).collect();
            (key([v[0] as i32, v[1] as i32, v[2] as i32], hexagonal), [v[4], v[5], v[6]])
        })
        .collect()
}

fn forward(n: usize) -> Vec<f64> {
    robust(&format!("lebail_forward_{n}.csv")).lines().skip(1).filter(|l| !l.is_empty()).map(|l| l.split(',').nth(1).unwrap().parse().unwrap()).collect()
}

#[test]
fn extraction_matches_gsas_after_1_and_10_cycles() {
    let (p, obs) = robust_project("lebail_start.json");
    let summary = robust_json("lebail.json");
    let mut lb = LeBail::start(&p, &obs).unwrap();
    let mut done = 0;
    for (col, upto) in [(1, 1), (2, 10)] {
        let a = lb.extract(&p, &obs, upto - done).unwrap();
        done = upto;
        let rwp = summary["cycles"][upto.to_string()]["Rwp"].as_f64().unwrap();
        let pattern = pattern_rwp(&a.ycalc, &forward(upto));
        println!("cycle {upto:2}: Rwp {:.4} GSAS-II {rwp:.4}; pattern against GSAS-II {:.5} %", a.rwp, 100.0 * pattern);
        assert!((a.rwp - rwp).abs() < 0.01, "cycle {upto}");
        assert!(pattern < 1e-3, "cycle {upto}: y_calc differs from GSAS-II");
        for (i, ph) in p.phases.iter().enumerate() {
            let hexagonal = (ph.cell[5] - 120.0).abs() < 1e-6;
            let want = golden(&ph.name, hexagonal);
            let ours = lb.fwd.intensities(&p, i).unwrap();
            let top = want.values().map(|v| v[col]).fold(0.0, f64::max);
            let (mut worst, mut compared) = (0.0f64, 0);
            for (r, f) in lb.fwd.reflections[i].iter().zip(&ours) {
                let g = want.get(&key(r.hkl, hexagonal)).unwrap_or_else(|| panic!("{} {:?} not in GSAS-II's list", ph.name, r.hkl))[col];
                // Weak reflections under a strong neighbour are ill-determined in both programs.
                if g > 1e-3 * top {
                    worst = worst.max((f / g - 1.0).abs());
                    compared += 1;
                }
            }
            println!("  {:7} {compared} reflections, largest relative difference {worst:.2e}", ph.name);
            assert_eq!(ours.len(), want.len(), "{}", ph.name);
            assert!(worst < 0.01, "{}: {worst}", ph.name);
        }
    }
}

/// With the intensities held, the cell and the zero shift can be refined; structure parameters
/// are refused; and the fit ends better than the structure it started from.
#[test]
fn cell_refines_with_extracted_intensities() {
    let (mut p, obs) = robust_project("lebail_start.json");
    let truth = p.phases[0].cell[0];
    p.phases[0].cell[..3].iter_mut().for_each(|a| *a *= 1.0005);
    let mut lb = LeBail::start(&p, &obs).unwrap();
    let before = lb.extract(&p, &obs, 3).unwrap().rwp;
    let c = Controls { max_cyc: 10, ..Controls::default() };
    let vary = vary_list(&p, &["cells@0".to_string()]).unwrap();
    let f = lb.refine(&mut p, &obs, &vary, &c, &mut |_| true).unwrap();
    println!("a {:.5} (true {truth:.5}), Rwp {before:.3} -> {:.3}", p.phases[0].cell[0], f.rwp);
    assert!((p.phases[0].cell[0] - truth).abs() < 2e-4 && f.rwp < before);
    let e = lb.refine(&mut p, &obs, &[ParamId::Frac(0, 9)], &c, &mut |_| true).unwrap_err();
    println!("{e}");
    assert!(e.contains("cannot be refined in a Le Bail fit"));
    let shares = lb.shares(&p).unwrap();
    println!("shares {shares:?}");
    assert!((shares.iter().sum::<f64>() - 1.0).abs() < 1e-12 && shares[0] > shares[1]);
}
