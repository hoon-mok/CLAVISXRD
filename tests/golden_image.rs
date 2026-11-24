// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P2-3 Todo 2: 2D integration against GSAS-II `G2Image.Integrate`. The lab cases are local only.

use std::path::PathBuf;

use clavisxrd::io::bmpmask::parse_bmp_mask;
use clavisxrd::io::image::{integrate, Controls, Integrated};
use clavisxrd::io::imctrl::parse_imctrl;
use clavisxrd::io::tiff::parse_tiff;
use serde_json::{Map, Value};

const PER_BIN: f64 = 1e-3;
const RWP: f64 = 0.005;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn case(name: &str) -> Value {
    let text = std::fs::read_to_string(root().join("fixtures/golden/image/cases.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["cases"][name].clone()
}

fn file(rel: &Value) -> Option<Vec<u8>> {
    let rel = rel.as_str().unwrap();
    let b = std::fs::read(root().join(rel));
    if b.is_err() {
        println!("skipped: {rel} not present");
    }
    b.ok()
}

fn controls(c: &Value) -> Option<Map<String, Value>> {
    if let Some(m) = c["controls"].as_object() {
        return Some(m.clone());
    }
    let mut m = parse_imctrl(std::str::from_utf8(&file(&c["imctrl"])?).unwrap()).unwrap();
    m.extend(c["extra"].as_object().unwrap().clone());
    Some(m)
}

fn run(c: &Value, change: &[(&str, Value)]) -> Option<Integrated> {
    let image = parse_tiff(&file(&c["image"])?).unwrap();
    let mask = parse_bmp_mask(&file(&c["mask"])?).unwrap();
    let mut m = controls(c)?;
    for (k, v) in change {
        m.insert(k.to_string(), v.clone());
    }
    let clock = std::time::Instant::now();
    let r = integrate(&image, Some(&mask), &Controls::from_map(&m).unwrap()).unwrap();
    println!("{} pixels used, {:.2} s", r.pixels_used, clock.elapsed().as_secs_f64());
    Some(r)
}

/// Largest per-bin relative error where I ≥ 1e-3·Imax, and Rwp, over all azimuth sectors.
fn compare(r: &Integrated, pattern: &[u8]) -> (f64, f64) {
    let rows: Vec<Vec<f64>> = std::str::from_utf8(pattern)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
        .collect();
    assert_eq!(rows.len(), r.two_theta.len());
    assert_eq!(rows[0].len(), r.patterns.len() + 1);
    for (row, t) in rows.iter().zip(&r.two_theta) {
        assert!((row[0] - t).abs() < 1e-7, "{} {t}", row[0]);
    }
    let (mut worst, mut num, mut den) = (0.0f64, 0.0, 0.0);
    for (k, p) in r.patterns.iter().enumerate() {
        let max = rows.iter().fold(0.0f64, |a, row| a.max(row[k + 1]));
        for (row, y) in rows.iter().zip(&p.intensity) {
            let g = row[k + 1];
            if g >= 1e-3 * max {
                worst = worst.max((y - g).abs() / g);
            }
            if g > 0.0 {
                num += (y - g).powi(2) / g;
                den += g;
            }
        }
    }
    (worst, (num / den).sqrt())
}

fn check(name: &str) {
    let c = case(name);
    let Some(r) = run(&c, &[]) else { return };
    let Some(pattern) = file(&c["pattern"]) else { return };
    let (worst, rwp) = compare(&r, &pattern);
    println!("{name}: worst bin {worst:.2e}, Rwp {:.2e} %", 100.0 * rwp);
    assert!(worst <= PER_BIN && rwp <= RWP, "{name}: worst bin {worst:.2e}, Rwp {rwp:.2e}");
}

#[test]
fn syn_tilt() {
    check("syn_tilt");
}

#[test]
fn syn_sectors() {
    check("syn_sectors");
}

#[test]
fn ra01_ch4() {
    check("ra01_ch4");
}

#[test]
fn ra06_ch4_mcp() {
    check("ra06_ch4_mcp");
}

#[test]
fn rings_come_out_at_their_two_theta() {
    let c = case("syn_tilt");
    let r = run(&c, &[]).unwrap();
    let step = r.two_theta[1] - r.two_theta[0];
    for ring in c["rings"].as_array().unwrap() {
        let at = ring[0].as_f64().unwrap();
        let (mut s, mut m) = (0.0, 0.0);
        let near: Vec<usize> = (0..r.two_theta.len()).filter(|&k| (r.two_theta[k] - at).abs() < 0.3).collect();
        let base = near.iter().map(|&k| r.patterns[0].intensity[k]).fold(f64::INFINITY, f64::min);
        for k in near {
            let y = r.patterns[0].intensity[k] - base;
            s += y;
            m += y * (r.two_theta[k] + step / 2.0);
        }
        println!("ring {at}: centroid {:.4}", m / s);
        assert!((m / s - at).abs() < 0.01, "ring {at}: {}", m / s);
    }
}

/// Failure QA: without the tilt the pattern does not match.
#[test]
fn dropping_the_tilt_fails() {
    let c = case("syn_tilt");
    let r = run(&c, &[("tilt", Value::from(0.0))]).unwrap();
    let (worst, rwp) = compare(&r, &file(&c["pattern"]).unwrap());
    println!("no tilt: worst bin {worst:.2e}, Rwp {:.2} %", 100.0 * rwp);
    assert!(worst > 10.0 * PER_BIN && rwp > 10.0 * RWP);
}
