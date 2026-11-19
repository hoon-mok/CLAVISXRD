// SPDX-License-Identifier: Apache-2.0
//! Shared loaders for the GSAS-II golden fixtures (see tools/golden/make_golden.py).
#![allow(dead_code)]

use std::path::PathBuf;

use clavisxrd::cif::{parse_cif, Structure};
use serde_json::Value;

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn manifest() -> Value {
    let text = std::fs::read_to_string(root().join("fixtures/golden/manifest.json")).expect("manifest.json");
    serde_json::from_str(&text).expect("manifest JSON")
}

pub fn structure(reference: &str) -> Structure {
    let text = std::fs::read_to_string(root().join(format!("fixtures/structures/{reference}.cif"))).expect("CIF");
    parse_cif(&text).expect("parse CIF")
}

/// Rows of a golden CSV as f64 columns (header skipped).
pub fn csv(name: &str) -> Vec<Vec<f64>> {
    let text = std::fs::read_to_string(root().join("fixtures/golden").join(name)).expect("golden CSV");
    text.lines().skip(1).map(|l| l.split(',').map(|v| v.parse().expect("number")).collect()).collect()
}

pub struct Case {
    pub reference: String,
    pub instrument: String,
    pub refl_csv: String,
    pub pattern_csv: String,
}

pub fn cases() -> Vec<Case> {
    manifest()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Case {
            reference: c["reference"].as_str().unwrap().to_string(),
            instrument: c["instrument"].as_str().unwrap().to_string(),
            refl_csv: c["refl_csv"].as_str().unwrap().to_string(),
            pattern_csv: c["pattern_csv"].as_str().unwrap().to_string(),
        })
        .collect()
}

/// (primary wavelength, 2θ min, 2θ max, step) of an instrument in the manifest.
pub fn instrument(name: &str) -> (f64, f64, f64, f64) {
    let m = manifest();
    let spec = &m["instruments"][name];
    let lam = spec["lam"].get("Lam").or_else(|| spec["lam"].get("Lam1")).unwrap().as_f64().unwrap();
    let r: Vec<f64> = spec["range"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    (lam, r[0], r[1], r[2])
}

pub fn d_from_two_theta(lam: f64, tth: f64) -> f64 {
    lam / (2.0 * (tth.to_radians() / 2.0).sin())
}
