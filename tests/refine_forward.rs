// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P2-2 Todo 2: the Rust forward model at each golden case's start values against GSAS-II
//! `getPowderProfile` (`fixtures/golden/refine/<case>/forward.csv`).

use std::path::{Path, PathBuf};

use clavisxrd::refine::forward::Forward;
use clavisxrd::refine::model::Project;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Columns of a CSV with one header line.
fn columns(path: &Path) -> Vec<Vec<f64>> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut lines = text.lines();
    let n = lines.next().expect("header").split(',').count();
    let mut cols = vec![Vec::new(); n];
    for line in lines.filter(|l| !l.is_empty()) {
        for (c, v) in cols.iter_mut().zip(line.split(',')) {
            c.push(v.parse::<f64>().unwrap());
        }
    }
    cols
}

/// Rwp with weights 1/max(y_gsas, 1e-6·max y_gsas), as the P1 goldens use.
fn rwp(ours: &[f64], gsas: &[f64]) -> f64 {
    let floor = 1e-6 * gsas.iter().cloned().fold(0.0, f64::max);
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in ours.iter().zip(gsas) {
        let w = 1.0 / b.max(floor);
        num += w * (a - b).powi(2);
        den += w * b * b;
    }
    (num / den).sqrt()
}

fn cases() -> Vec<String> {
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root().join("fixtures/golden/refine/manifest.json")).unwrap()).unwrap();
    m["cases"].as_array().unwrap().iter().map(|c| c["case"].as_str().unwrap().to_string()).collect()
}

struct Agreement {
    rwp: f64,
    bkg_rel: Option<f64>,
}

fn agreement(case: &str, drop_background: bool) -> Agreement {
    let dir = root().join("fixtures/golden/refine").join(case);
    let mut project = Project::from_json(&std::fs::read_to_string(dir.join("start.json")).unwrap()).unwrap();
    if drop_background {
        project.histogram.background.coeffs.iter_mut().for_each(|c| *c = 0.0);
    }
    let cols = columns(&dir.join("forward.csv"));
    let [lo, hi] = project.histogram.limits;
    let inside: Vec<usize> = (0..cols[0].len()).filter(|&i| cols[0][i] >= lo && cols[0][i] <= hi).collect();
    let x: Vec<f64> = inside.iter().map(|&i| cols[0][i]).collect();
    let gsas: Vec<f64> = inside.iter().map(|&i| cols[1][i]).collect();
    let calc = Forward::new(&project, x).unwrap().calc(&project).unwrap();
    let bkg_rel = cols.get(2).filter(|_| !drop_background).map(|b| {
        inside.iter().zip(&calc.ybkg).map(|(&i, ours)| ((ours - b[i]) / b[i].abs().max(1e-12)).abs()).fold(0.0, f64::max)
    });
    Agreement { rwp: rwp(&calc.ycalc, &gsas), bkg_rel }
}

#[test]
fn forward_matches_gsas_at_start_values() {
    let mut failures = Vec::new();
    for case in cases() {
        let a = agreement(&case, false);
        println!("{case:16} Rwp(rust, gsas) = {:.5} %  y_bkg max rel = {:?}", 100.0 * a.rwp, a.bkg_rel);
        if a.rwp > 5e-4 || a.bkg_rel.is_some_and(|r| r > 1e-6) {
            failures.push(case);
        }
    }
    assert!(failures.is_empty(), "forward model disagrees with GSAS-II: {failures:?}");
}

#[test]
fn cell_terms_follow_the_laue_class() {
    use clavisxrd::refine::params::ParamId;
    let dir = root().join("fixtures/golden/refine/syn_two_phase");
    let mut p = Project::from_json(&std::fs::read_to_string(dir.join("start.json")).unwrap()).unwrap();
    let ih = p.phases.iter().position(|ph| ph.name == "Ih").unwrap();
    let a0 = p.get(ParamId::A(0, 0)).unwrap();
    p.set(ParamId::A(0, 0), a0 * 1.01).unwrap();
    let c = p.phases[0].cell;
    assert!((c[0] - c[1]).abs() < 1e-12 && (c[0] - c[2]).abs() < 1e-12, "cubic broke: {c:?}");
    assert!((c[0] - p.phases[0].cell[0]).abs() < 1e-12 && (p.get(ParamId::A(0, 0)).unwrap() / a0 - 1.01).abs() < 1e-12);
    assert!(p.set(ParamId::A(0, 1), 0.1).is_err(), "A1 is tied to A0 in m3m");
    p.set(ParamId::A(ih, 0), p.get(ParamId::A(ih, 0)).unwrap() * 0.99).unwrap();
    let h = p.phases[ih].cell;
    assert!((h[0] - h[1]).abs() < 1e-12 && (h[5] - 120.0).abs() < 1e-9, "hexagonal broke: {h:?}");
}

#[test]
fn dropping_the_background_fails() {
    for case in cases() {
        let a = agreement(&case, true);
        assert!(a.rwp > 5e-4, "{case}: no-background control passed (Rwp {})", a.rwp);
    }
}
