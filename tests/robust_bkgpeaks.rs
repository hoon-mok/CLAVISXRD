// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-A Todo 4: background peaks against a GSAS-II pattern with two `peaksList` entries.

mod common;

use clavisxrd::refine::forward::Forward;
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::vary_list;
use common::{pattern_rwp, robust, robust_project};

fn golden() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut cols = vec![Vec::new(); 3];
    for line in robust("bkgpeaks_forward.csv").lines().skip(1).filter(|l| !l.is_empty()) {
        for (c, v) in cols.iter_mut().zip(line.split(',')) {
            c.push(v.parse::<f64>().unwrap());
        }
    }
    let ybkg = cols.pop().unwrap();
    let ycalc = cols.pop().unwrap();
    (cols.pop().unwrap(), ycalc, ybkg)
}

#[test]
fn pattern_with_background_peaks_matches_gsas() {
    let (p, _) = robust_project("bkgpeaks.json");
    assert_eq!(p.histogram.background.peaks.len(), 2);
    let (x, ycalc, ybkg) = golden();
    let calc = Forward::new(&p, x).unwrap().calc(&p).unwrap();
    let rwp = pattern_rwp(&calc.ycalc, &ycalc);
    let bkg = calc.ybkg.iter().zip(&ybkg).map(|(a, b)| ((a - b) / b).abs()).fold(0.0, f64::max);
    println!("Rwp(rust, gsas) = {:.5} %, y_bkg max rel = {bkg:.2e}", 100.0 * rwp);
    assert!(rwp < 5e-4 && bkg < 1e-6);

    // Without the peaks the background is far off: the comparison can fail.
    let mut q = p.clone();
    q.histogram.background.peaks.clear();
    let flat = Forward::new(&q, calc.ycalc.iter().enumerate().map(|(i, _)| 5.0 + 0.02 * i as f64).collect()).unwrap().calc(&q).unwrap();
    assert!(pattern_rwp(&flat.ycalc, &ycalc) > 0.01);
}

#[test]
fn peaks_round_trip_and_are_parameters() {
    let (p, _) = robust_project("bkgpeaks.json");
    let back = Project::from_json(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back.histogram.background, p.histogram.background);
    let vary = vary_list(&p, &["bkg_peaks".to_string()]).unwrap();
    assert_eq!(vary.len(), 8);
    assert_eq!(vary[5], ParamId::BkPk(1, 1));
    assert_eq!(p.get(ParamId::BkPk(1, 0)).unwrap(), 41.5);
    let mut q = p.clone();
    q.set(ParamId::BkPk(0, 3), 250.0).unwrap();
    assert_eq!(q.histogram.background.peaks[0].gam, 250.0);
    // A project without peaks serialises without the field, so old files read back unchanged.
    q.histogram.background.peaks.clear();
    assert!(!serde_json::to_string(&q).unwrap().contains("\"peaks\""));
}

#[test]
fn negative_width_is_rejected_with_its_index() {
    let mut v: serde_json::Value = serde_json::from_str(&robust("bkgpeaks.json")).unwrap();
    v["histogram"]["background"]["peaks"][1]["gam"] = serde_json::json!(-1.0);
    let e = Project::from_json(&v.to_string()).unwrap_err();
    println!("{e}");
    assert!(e.contains("background peak 1"));
}
