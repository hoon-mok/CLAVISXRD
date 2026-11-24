// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
//
// Derived from GSAS-II (GSASIIimage.py ImageIntegrate, Make2ThetaAzimuthMap, GetTthAzmG,
// Fill2ThetaAzimuthMap; GSASIIpwd.py Polarization, Oblique; histogram2d.for). Copyright UChicago
// Argonne, LLC; see NOTICE.

//! 2D detector image to 1D patterns, as GSAS-II does it. GSAS-II works in single precision up to
//! cos 2θ, which moves pixels between narrow bins, so this port rounds in the same places. Like
//! GSAS-II, the 2θ of a point is the lower edge of its bin.

use serde_json::{Map, Value};

use super::bmpmask::Mask;
use super::tiff::Image;

const BLOCK: usize = 128;

#[derive(Debug, Clone)]
pub struct Controls {
    /// µm.
    pub pixel_size: [f64; 2],
    /// Sample to detector, mm.
    pub distance: f64,
    /// Beam centre, mm.
    pub center: [f64; 2],
    pub tilt: f64,
    pub rotation: f64,
    pub det_depth: f64,
    pub det_two_theta: f64,
    pub azimuth_offset: f64,
    pub polarization: f64,
    /// Detector absorption coefficient when the oblique correction is on.
    pub oblique: Option<f64>,
    pub flat_background: f64,
    pub two_theta: [f64; 2],
    pub azimuth: [f64; 2],
    pub channels: usize,
    pub sectors: usize,
    /// Used intensity range; GSAS-II uses 0 to the largest pixel when this is not set.
    pub threshold: Option<[f64; 2]>,
    /// σ = sigma_scale·√I. GSAS-II itself uses 1.
    pub sigma_scale: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Pattern {
    /// Azimuth limits, degrees.
    pub azimuth: [f64; 2],
    pub intensity: Vec<f64>,
    pub sigma: Vec<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Integrated {
    pub two_theta: Vec<f64>,
    pub patterns: Vec<Pattern>,
    /// Pixels that fell into a bin.
    pub pixels_used: usize,
}

impl Controls {
    /// From [`super::imctrl::parse_imctrl`] keys, plus `pixelSize` (µm) and optionally `det2theta`,
    /// `Thresholds` ([low, high]) and `sigma_scale`, which the file does not carry.
    pub fn from_map(m: &Map<String, Value>) -> Result<Controls, String> {
        let num = |key: &str, default: Option<f64>| match m.get(key) {
            None => default.ok_or_else(|| format!("image control {key} missing")),
            Some(v) => v.as_f64().filter(|v| v.is_finite()).ok_or_else(|| format!("image control {key} is not a number: {v}")),
        };
        let pair = |key: &str, default: Option<[f64; 2]>| match m.get(key) {
            None => default.ok_or_else(|| format!("image control {key} missing")),
            Some(v) => match (v.get(0).and_then(Value::as_f64), v.get(1).and_then(Value::as_f64)) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Ok([a, b]),
                _ => Err(format!("image control {key} is not two numbers: {v}")),
            },
        };
        let count = |key: &str, default: f64| {
            let v = num(key, Some(default))?;
            if v.fract() != 0.0 || !(1.0..=1e6).contains(&v) {
                return Err(format!("image control {key} is not a count: {v}"));
            }
            Ok(v as usize)
        };
        let flagged = |key: &str| match m.get(key).and_then(|v| v.get(1)) {
            Some(Value::Bool(true)) => num_in(m, key),
            _ => Ok(None),
        };
        for (key, allowed) in [("type", "PWDR"), ("binType", "2-theta")] {
            if let Some(v) = m.get(key).and_then(Value::as_str).filter(|v| !v.contains(allowed)) {
                return Err(format!("image control {key} {v:?} unsupported"));
            }
        }
        if flagged("SampleAbs")?.is_some() {
            return Err("image control SampleAbs (sample absorption) unsupported".into());
        }
        for key in ["dark image", "background image"] {
            if m.get(key).and_then(|v| v.get(0)).and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
                return Err(format!("image control {key} unsupported"));
            }
        }
        let polarization = match m.get("PolaVal") {
            None => 0.99,
            Some(v) => v.get(0).and_then(Value::as_f64).ok_or_else(|| format!("image control PolaVal is not a number: {v}"))?,
        };
        let c = Controls {
            pixel_size: pair("pixelSize", None)?,
            distance: num("distance", None)?,
            center: pair("center", None)?,
            tilt: num("tilt", Some(0.0))?,
            rotation: num("rotation", Some(0.0))?,
            det_depth: num("DetDepth", Some(0.0))?,
            det_two_theta: num("det2theta", Some(0.0))?,
            azimuth_offset: num("azmthOff", Some(0.0))?,
            polarization,
            oblique: flagged("Oblique")?,
            flat_background: num("Flat Bkg", Some(0.0))?,
            two_theta: pair("IOtth", Some([5.0, 50.0]))?,
            azimuth: pair("LRazimuth", Some([0.0, 360.0]))?,
            channels: count("outChannels", 2500.0)? / 4 * 4,
            sectors: count("outAzimuths", 1.0)?,
            threshold: m.get("Thresholds").map(|_| pair("Thresholds", None)).transpose()?,
            sigma_scale: num("sigma_scale", Some(1.0))?,
        };
        for (key, ok) in [
            ("pixelSize", c.pixel_size.iter().all(|&p| p > 0.0)),
            ("distance", c.distance > 0.0),
            ("IOtth", c.two_theta[0] >= 0.0 && c.two_theta[0] < c.two_theta[1] && c.two_theta[1] < 180.0),
            ("LRazimuth", c.azimuth[0] < c.azimuth[1]),
            ("outChannels", c.channels >= 4),
            ("outChannels x outAzimuths", c.channels * c.sectors <= 10_000_000),
            ("sigma_scale", c.sigma_scale > 0.0),
        ] {
            if !ok {
                return Err(format!("image control {key} out of range"));
            }
        }
        Ok(c)
    }
}

fn num_in(m: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    let v = &m[key][0];
    v.as_f64().map(Some).ok_or_else(|| format!("image control {key} is not a number: {v}"))
}

type Mat = [[f32; 3]; 3];

fn rotation(angle: f64, axis: usize) -> Mat {
    let (s, c) = angle.to_radians().sin_cos();
    let base = [[1.0, 0.0, 0.0], [0.0, c as f32, -s as f32], [0.0, s as f32, c as f32]];
    let mut m = [[0.0; 3]; 3];
    for (r, row) in base.iter().enumerate() {
        for (k, &v) in row.iter().enumerate() {
            m[(r + axis) % 3][(k + axis) % 3] = v;
        }
    }
    m
}

/// Single-precision a·b + s with one rounding, as the BLAS dot products of GSAS-II do.
#[inline]
fn fma(a: f32, b: f32, s: f32) -> f32 {
    (a as f64 * b as f64 + s as f64) as f32
}

#[inline]
fn inner(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    fma(a[2], b[2], fma(a[1], b[1], a[0] * b[0]))
}

fn matmul_t(a: &Mat, b: &Mat) -> Mat {
    let mut m = [[0.0; 3]; 3];
    for (r, row) in m.iter_mut().enumerate() {
        for (k, v) in row.iter_mut().enumerate() {
            *v = inner(&a[r], &b[k]);
        }
    }
    m
}

struct Geometry<'a> {
    c: &'a Controls,
    det_depth: f64,
    dist: f64,
    center: [f32; 2],
    turn: Mat,
    normal: [f64; 3],
    swing: Mat,
}

struct Pixel {
    two_theta: f64,
    azimuth: f32,
    /// Parallax × distance², m².
    geometry: f64,
}

impl<'a> Geometry<'a> {
    fn new(c: &'a Controls) -> Self {
        let r = rotation(c.rotation, 2);
        let turn = matmul_t(&r, &matmul_t(&r, &rotation(c.tilt, 0)));
        let normal = [0, 1, 2].map(|k| turn[k][2] as f64);
        let len = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
        Geometry {
            c,
            det_depth: if c.det_depth > 0.5 { c.det_depth / c.distance } else { c.det_depth },
            dist: c.distance / c.tilt.to_radians().cos(),
            center: c.center.map(|v| v as f32),
            turn,
            normal: normal.map(|v| v / len),
            swing: rotation(-c.det_two_theta, 1),
        }
    }

    /// `GetTthAzmG` at pixel (column, row).
    fn pixel(&self, col: usize, row: usize) -> Pixel {
        let x = ((col as f64 + 0.5) * (self.c.pixel_size[0] / 1000.0)) as f32 - self.center[0];
        let y = ((row as f64 + 0.5) * (self.c.pixel_size[1] / 1000.0)) as f32 - self.center[1];
        let d = [x, y, 0.0];
        let mut p = [inner(&d, &self.turn[0]), inner(&d, &self.turn[1]), inner(&d, &self.turn[2])];
        p[2] = (p[2] as f64 + self.dist) as f32;
        let len = norm(&p);
        let cos0: f64 = (0..3).map(|k| (p[k] / len) as f64 * self.normal[k]).sum();
        if self.det_depth != 0.0 {
            let depth = self.det_depth * (1.0 - cos0).powi(2) * self.c.distance.powi(2) / 1000.0;
            p[2] = (p[2] as f64 + depth) as f32;
        }
        let q = if self.c.det_two_theta == 0.0 {
            p
        } else {
            [inner(&p, &self.swing[0]), inner(&p, &self.swing[1]), inner(&p, &self.swing[2])]
        };
        let cos = (q[2] / norm(&q)) as f64;
        let azimuth = 180.0 * q[1].atan2(q[0]) / std::f32::consts::PI;
        let azimuth = (azimuth + self.c.azimuth_offset as f32 + 720.0).rem_euclid(360.0);
        let sq = p[0] * p[0] + p[1] * p[1] + p[2] * p[2];
        Pixel { two_theta: 180.0 * cos.acos() / std::f64::consts::PI, azimuth, geometry: 1.0 / cos0 * sq as f64 * 1e-6 }
    }
}

fn norm(v: &[f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn polarization(p: f64, two_theta: f64, azimuth: f64) -> f64 {
    let (s, c) = azimuth.to_radians().sin_cos();
    let (s, c) = (s * s, c * c);
    ((1.0 - p) * c + p * s) * two_theta.to_radians().cos().powi(2) + (1.0 - p) * s + p * c
}

fn oblique(k: f64, two_theta: f64) -> f64 {
    if k == 0.0 {
        return 1.0;
    }
    (1.0 - k) / (1.0 - (k.ln() / two_theta.to_radians().cos()).exp())
}

pub fn integrate(image: &Image, mask: Option<&Mask>, c: &Controls) -> Result<Integrated, String> {
    let (w, h) = (image.width, image.height);
    if let Some(m) = mask.filter(|m| (m.width, m.height) != (w, h)) {
        return Err(format!("mask is {} x {}, image is {w} x {h}", m.width, m.height));
    }
    let max = image.pixels.iter().fold(0.0f64, |a, &v| a.max(v.trunc()));
    let [low, high] = c.threshold.unwrap_or([0.0, max]);
    let flat = c.flat_background.trunc();
    let (n, sectors) = (c.channels, c.sectors);
    let [x0, x1] = c.azimuth;
    let [y0, y1] = c.two_theta;
    let (dx, dy) = ((x1 - x0) / sectors as f64, (y1 - y0) / n as f64);
    let mut sum = vec![0.0f32; n * sectors];
    let mut count = vec![0.0f32; n * sectors];
    let g = Geometry::new(c);
    let mut used = 0;
    for top in (0..h).step_by(BLOCK) {
        for left in (0..w).step_by(BLOCK) {
            for row in top..(top + BLOCK).min(h) {
                for col in left..(left + BLOCK).min(w) {
                    let i = row * w + col;
                    let v = image.pixels[i].trunc() - flat;
                    let masked = mask.is_some_and(|m| m.excluded[i]);
                    if masked || !(low..=high).contains(&v) {
                        continue;
                    }
                    let p = g.pixel(col, row);
                    let tth = p.two_theta as f32;
                    if !(y0..y1).contains(&(tth as f64)) {
                        continue;
                    }
                    let mut azm = p.azimuth as f64;
                    if azm > x1 {
                        azm -= 360.0;
                    }
                    if azm < x0 {
                        azm += 360.0;
                    }
                    let azm = azm as f32;
                    if !(x0..x1).contains(&(azm as f64)) {
                        continue;
                    }
                    let pol = polarization(c.polarization, p.two_theta, p.azimuth as f64 - 90.0);
                    let a = (((azm as f64 - x0) / dx) as f32 as usize).min(sectors - 1);
                    let b = (((tth as f64 - y0) / dy) as f32 as usize).min(n - 1);
                    sum[a * n + b] += (v / pol * p.geometry) as f32;
                    count[a * n + b] += 1.0;
                    used += 1;
                }
            }
        }
    }
    let two_theta: Vec<f64> = (0..n).map(|k| y0 + k as f64 * dy).collect();
    let patterns = (0..sectors)
        .map(|a| {
            let mut y = fill_empty(&two_theta, &sum[a * n..][..n], &count[a * n..][..n]);
            for (y, &t) in y.iter_mut().zip(&two_theta) {
                *y *= polarization(c.polarization, t, 0.0);
                if let Some(k) = c.oblique {
                    *y /= oblique(k, t);
                }
            }
            // GSAS-II weights: 1/I, and 1e-6 where I is not positive
            let sigma = y.iter().map(|&v| c.sigma_scale * if v > 0.0 { v.sqrt() } else { 1000.0 }).collect();
            Pattern { azimuth: [x0 + a as f64 * dx, x0 + (a + 1) as f64 * dx], intensity: y, sigma }
        })
        .collect();
    Ok(Integrated { two_theta, patterns, pixels_used: used })
}

/// Mean per bin; bins without pixels get the line between their filled neighbours, and 0 outside them.
fn fill_empty(x: &[f64], sum: &[f32], count: &[f32]) -> Vec<f64> {
    let filled: Vec<usize> = (0..x.len()).filter(|&k| count[k] > 0.0).collect();
    let mut y = vec![0.0; x.len()];
    for &k in &filled {
        y[k] = (sum[k] / count[k]) as f64;
    }
    for p in filled.windows(2) {
        let (a, b) = (p[0], p[1]);
        let slope = (y[b] - y[a]) / (x[b] - x[a]);
        for k in a + 1..b {
            y[k] = y[a] + slope * (x[k] - x[a]);
        }
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn controls(extra: Value) -> Result<Controls, String> {
        let mut m = json!({"pixelSize": [100.0, 100.0], "distance": 100.0, "center": [5.0, 5.0], "IOtth": [0.5, 3.0], "outChannels": 40})
            .as_object()
            .unwrap()
            .clone();
        for (k, v) in extra.as_object().unwrap() {
            m.insert(k.clone(), v.clone());
        }
        Controls::from_map(&m)
    }

    #[test]
    fn bad_controls_are_named_errors() {
        for (extra, want) in [
            (json!({"distance": null}), "image control distance is not a number: null"),
            (json!({"distance": 0}), "image control distance out of range"),
            (json!({"center": [1]}), "image control center is not two numbers: [1]"),
            (json!({"type": "SASD"}), "image control type \"SASD\" unsupported"),
            (json!({"binType": "q"}), "image control binType \"q\" unsupported"),
            (json!({"outChannels": 2}), "image control outChannels out of range"),
            (json!({"outAzimuths": 0}), "image control outAzimuths is not a count: 0"),
            (json!({"SampleAbs": [0.4, true]}), "image control SampleAbs (sample absorption) unsupported"),
            (json!({"dark image": ["a.tif", -1.0]}), "image control dark image unsupported"),
        ] {
            assert_eq!(controls(extra).unwrap_err(), want);
        }
        assert_eq!(Controls::from_map(&Map::new()).unwrap_err(), "image control pixelSize missing");
    }

    #[test]
    fn mask_threshold_and_sigma() {
        let image = Image { width: 100, height: 100, pixels: (0..10_000).map(|i| (i % 7) as f64).collect(), description: None };
        let all = integrate(&image, None, &controls(json!({})).unwrap()).unwrap();
        let half = Mask { width: 100, height: 100, excluded: (0..10_000).map(|i| i % 100 < 50).collect() };
        let some = integrate(&image, Some(&half), &controls(json!({})).unwrap()).unwrap();
        assert!(some.pixels_used * 2 == all.pixels_used, "{} {}", some.pixels_used, all.pixels_used);
        let cut = integrate(&image, None, &controls(json!({"Thresholds": [1, 3], "sigma_scale": 2})).unwrap()).unwrap();
        assert!(cut.pixels_used < all.pixels_used / 2);
        for (y, s) in cut.patterns[0].intensity.iter().zip(&cut.patterns[0].sigma) {
            assert_eq!(*s, if *y > 0.0 { 2.0 * y.sqrt() } else { 2000.0 });
        }
        let wrong = Mask { width: 99, height: 100, excluded: vec![false; 9900] };
        assert_eq!(integrate(&image, Some(&wrong), &controls(json!({})).unwrap()).unwrap_err(), "mask is 99 x 100, image is 100 x 100");
    }
}
