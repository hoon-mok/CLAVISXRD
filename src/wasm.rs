// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Browser API (wasm-bindgen). The logic lives in plain functions so native tests cover it.

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::cif::{parse_cif, Structure};
use crate::expdata::{self, ExpData};
use crate::intensity::{icorr, two_theta};
use crate::pattern::{simulate as simulate_pattern, Instrument, Sample};
use crate::reflections::generate;
use crate::sf::UnitCell;

/// Reference structures (guests included) exported from the RA example refinements.
const REFERENCES: [(&str, &str, &str); 4] = [
    ("sI-CH4", "sI CH4 hydrate (Pm-3n)", include_str!("../fixtures/structures/sI-CH4.cif")),
    ("sII-THF", "sII THF hydrate (Fd-3m)", include_str!("../fixtures/structures/sII-THF.cif")),
    ("sH-Xe-NH", "sH Xe + neohexane hydrate (P6/mmm)", include_str!("../fixtures/structures/sH-Xe-NH.cif")),
    ("Ih", "Hexagonal ice Ih (P63/mmc)", include_str!("../fixtures/structures/Ih.cif")),
];

/// Synthetic instrument profile used for every reference (same as the GSAS-II golden runs).
const PROFILE: &str = include_str!("../fixtures/golden/instrument_cu1.instprm");

/// Largest number of grid points one call may request.
const MAX_POINTS: usize = 200_000;

#[derive(Debug, Clone, Serialize)]
pub struct ReferenceInfo {
    pub id: String,
    pub label: String,
    /// a, b, c (Å), α, β, γ (°)
    pub cell: [f64; 6],
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimRequest {
    /// (λ Å, intensity ratio); the first entry is the primary line, at most two entries.
    pub wavelengths: Vec<(f64, f64)>,
    pub two_theta_min: f64,
    pub two_theta_max: f64,
    pub step: f64,
    #[serde(default = "one")]
    pub lattice_scale: f64,
    #[serde(default)]
    pub zero_shift: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize)]
pub struct Tick {
    pub hkl: [i32; 3],
    pub two_theta: f64,
    pub d: f64,
    /// Integrated intensity |F|²·Icorr of the primary line.
    pub i: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SimResult {
    pub two_theta: Vec<f64>,
    pub y: Vec<f64>,
    pub ticks: Vec<Tick>,
}

pub fn references() -> Vec<ReferenceInfo> {
    REFERENCES
        .iter()
        .map(|(id, label, _)| ReferenceInfo {
            id: id.to_string(),
            label: label.to_string(),
            cell: reference(id).expect("embedded CIF parses").parameters,
        })
        .collect()
}

fn reference(id: &str) -> Result<Structure, String> {
    let (_, _, cif) = REFERENCES.iter().find(|r| r.0 == id).ok_or_else(|| format!("unknown reference {id:?}"))?;
    parse_cif(cif)
}

fn profile_value(key: &str) -> f64 {
    PROFILE
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.trim().parse().ok())
        .unwrap_or_else(|| panic!("embedded profile lacks {key}"))
}

fn instrument(req: &SimRequest) -> Result<Instrument, String> {
    let (lam1, _) = *req.wavelengths.first().ok_or("at least one wavelength is required")?;
    if req.wavelengths.len() > 2 {
        return Err("at most two wavelengths (Kα1, Kα2) are supported".into());
    }
    let lam2 = req.wavelengths.get(1).copied();
    for (lam, ratio) in req.wavelengths.iter() {
        if !(lam.is_finite() && *lam > 0.1 && *lam < 5.0 && ratio.is_finite() && *ratio >= 0.0) {
            return Err(format!("wavelength {lam} Å / ratio {ratio} out of range"));
        }
    }
    if !req.zero_shift.is_finite() || req.zero_shift.abs() > 5.0 {
        return Err("zero shift must be within ±5°".into());
    }
    Ok(Instrument {
        lam1,
        lam2,
        polariz: profile_value("Polariz."),
        zero: req.zero_shift,
        uvw: [profile_value("U"), profile_value("V"), profile_value("W")],
        xyz: [profile_value("X"), profile_value("Y"), profile_value("Z")],
        shl: profile_value("SH/L"),
    })
}

fn grid(req: &SimRequest) -> Result<Vec<f64>, String> {
    let (lo, hi, step) = (req.two_theta_min, req.two_theta_max, req.step);
    if !(lo.is_finite() && hi.is_finite() && step.is_finite()) || lo <= 0.0 || hi >= 180.0 || hi <= lo || step <= 0.0 {
        return Err("need 0 < 2θ min < 2θ max < 180 and step > 0".into());
    }
    let intervals = ((hi - lo) / step).floor();
    if intervals >= MAX_POINTS as f64 {
        return Err(format!("{intervals} points requested; at most {MAX_POINTS}"));
    }
    let n = intervals as usize + 1;
    Ok((0..n).map(|i| lo + i as f64 * step).collect())
}

pub fn simulate_reference(id: &str, req: &SimRequest) -> Result<SimResult, String> {
    let s = reference(id)?;
    let inst = instrument(req)?;
    let x = grid(req)?;
    let scale = req.lattice_scale;
    if !(scale.is_finite() && (0.5..=2.0).contains(&scale)) {
        return Err("lattice scale must be within 0.5–2".into());
    }
    let y = simulate_pattern(&s, &inst, &Sample::default(), &x, scale)?;

    let cell = UnitCell::from_structure(&s)?;
    let disp = cell.dispersion(inst.lam1);
    let volume = s.cell.volume() * scale.powi(3);
    let (lo, hi) = (x[0], x[x.len() - 1]);
    let d_min = inst.lam1 / (2.0 * ((hi - inst.zero).clamp(0.01, 179.9) / 2.0).to_radians().sin()) / scale;
    let ticks = generate(&s, d_min, f64::INFINITY)?
        .into_iter()
        .filter_map(|r| {
            let d = r.d * scale;
            let tth = two_theta(d, inst.lam1)? + inst.zero;
            (lo..=hi).contains(&tth).then(|| Tick {
                hkl: r.hkl,
                two_theta: tth,
                d,
                i: cell.f_squared(r.hkl, d, &disp) * icorr(r.multiplicity, tth, inst.polariz, volume),
            })
        })
        .collect();
    Ok(SimResult { two_theta: x, y, ticks })
}

fn to_js<T: Serialize>(v: &T) -> Result<JsValue, JsError> {
    serde_wasm_bindgen::to_value(v).map_err(|e| JsError::new(&e.to_string()))
}

#[wasm_bindgen(start)]
pub fn start() {
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn list_references() -> Result<JsValue, JsError> {
    to_js(&references())
}

#[wasm_bindgen]
pub fn simulate(ref_id: &str, request: JsValue) -> Result<JsValue, JsError> {
    let req: SimRequest = serde_wasm_bindgen::from_value(request).map_err(|e| JsError::new(&e.to_string()))?;
    to_js(&simulate_reference(ref_id, &req).map_err(|e| JsError::new(&e))?)
}

#[wasm_bindgen]
pub fn parse_experimental(text: &str) -> Result<JsValue, JsError> {
    let d: ExpData = expdata::parse(text).map_err(|e| JsError::new(&e))?;
    to_js(&d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(lattice_scale: f64, zero_shift: f64) -> SimRequest {
        SimRequest {
            wavelengths: vec![(1.540598, 1.0)],
            two_theta_min: 5.0,
            two_theta_max: 60.0,
            step: 0.02,
            lattice_scale,
            zero_shift,
        }
    }

    #[test]
    fn lists_four_references() {
        let ids: Vec<String> = references().into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["sI-CH4", "sII-THF", "sH-Xe-NH", "Ih"]);
    }

    #[test]
    fn lattice_scale_scales_every_tick_d() {
        for id in ["sI-CH4", "sII-THF", "sH-Xe-NH", "Ih"] {
            let a = simulate_reference(id, &req(1.0, 0.0)).unwrap();
            let b = simulate_reference(id, &req(1.01, 0.0)).unwrap();
            let by_hkl: std::collections::HashMap<_, _> = a.ticks.iter().map(|t| (t.hkl, t.d)).collect();
            let mut n = 0;
            for t in &b.ticks {
                if let Some(d0) = by_hkl.get(&t.hkl) {
                    assert!((t.d / d0 - 1.01).abs() <= 1e-9, "{id} {:?}", t.hkl);
                    n += 1;
                }
            }
            assert!(n > 5, "{id}: too few common ticks");
        }
    }

    #[test]
    fn zero_shift_moves_ticks_exactly() {
        let a = simulate_reference("sII-THF", &req(1.0, 0.0)).unwrap();
        let b = simulate_reference("sII-THF", &req(1.0, 0.1)).unwrap();
        let by_hkl: std::collections::HashMap<_, _> = a.ticks.iter().map(|t| (t.hkl, t.two_theta)).collect();
        for t in &b.ticks {
            if let Some(t0) = by_hkl.get(&t.hkl) {
                assert!((t.two_theta - t0 - 0.1).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn bad_requests_are_errors() {
        assert!(simulate_reference("nope", &req(1.0, 0.0)).is_err());
        assert!(simulate_reference("Ih", &req(-1.0, 0.0)).is_err());
        assert!(simulate_reference("Ih", &req(f64::NAN, 0.0)).is_err());
        let mut r = req(1.0, 0.0);
        r.step = 1e-7;
        assert!(simulate_reference("Ih", &r).is_err());
        r = req(1.0, 0.0);
        r.wavelengths.clear();
        assert!(simulate_reference("Ih", &r).is_err());
    }
}
