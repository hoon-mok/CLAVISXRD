// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Browser API (wasm-bindgen). The logic lives in plain functions so native tests cover it.

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::cif::{parse_cif, Structure};
use crate::expdata::{self, ExpData};
use crate::intensity::{icorr, two_theta};
use crate::md::{MdModel, MAX_UISO};
use crate::pattern::{d_min, profile_sum, simulate as simulate_pattern, validate, Instrument, Sample};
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
    simulate_structure(&reference(id)?, req, 0.0)
}

/// Pattern and ticks of `s`; ticks weaker than `tick_floor` × the strongest tick are dropped.
fn simulate_structure(s: &Structure, req: &SimRequest, tick_floor: f64) -> Result<SimResult, String> {
    let inst = instrument(req)?;
    let x = grid(req)?;
    let scale = req.lattice_scale;
    if !(scale.is_finite() && (0.5..=2.0).contains(&scale)) {
        return Err("lattice scale must be within 0.5–2".into());
    }
    let y = simulate_pattern(s, &inst, &Sample::default(), &x, scale)?;

    let cell = UnitCell::from_structure(s)?;
    let disp = cell.dispersion(inst.lam1);
    let volume = s.cell.volume() * scale.powi(3);
    let (lo, hi) = (x[0], x[x.len() - 1]);
    let d_min = inst.lam1 / (2.0 * ((hi - inst.zero).clamp(0.01, 179.9) / 2.0).to_radians().sin()) / scale;
    let mut ticks: Vec<Tick> = generate(s, d_min, f64::INFINITY)?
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
    if tick_floor > 0.0 {
        let imax = ticks.iter().map(|t| t.i).fold(0.0, f64::max);
        ticks.retain(|t| t.i >= tick_floor * imax);
    }
    Ok(SimResult { two_theta: x, y, ticks })
}

/// Largest number of scattering atoms one MD frame may hold.
pub const MAX_MD_ATOMS: usize = 50_000;
/// Largest estimated atoms × reflections product of one MD model. Measured (tools/md_bench.mjs,
/// release WASM in Node): 444_S1 at 5–80° is 1.3e9 and takes 1.9 s, so 3e9 stays under 5 s.
pub const MAX_MD_WORK: f64 = 3.0e9;
/// MD ticks below this fraction of the strongest are left out (a supercell has thousands).
const MD_TICK_FLOOR: f64 = 1e-3;

#[derive(Debug, Clone, Serialize)]
pub struct MdInfo {
    pub frames: usize,
    /// Scattering atoms in frame 0.
    pub atoms: usize,
    pub elements: std::collections::BTreeMap<String, usize>,
    /// a, b, c (Å), α, β, γ (°) of frame 0.
    pub cell: [f64; 6],
    pub dropped_virtual: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MdRequest {
    #[serde(flatten)]
    pub sim: SimRequest,
    #[serde(default = "yes")]
    pub include_h: bool,
    #[serde(default)]
    pub uiso: f64,
}

fn yes() -> bool {
    true
}

pub fn md_info(text: &str) -> Result<MdInfo, String> {
    let frames = crate::gro::count_frames(text)?;
    let f = crate::gro::read_frame(text, 0)?;
    let mut elements = std::collections::BTreeMap::new();
    for a in &f.atoms {
        *elements.entry(a.element.to_string()).or_default() += 1;
    }
    Ok(MdInfo { frames, atoms: f.atoms.len(), elements, cell: f.cell.parameters(), dropped_virtual: f.dropped_virtual })
}

/// The sums are built for this lattice scale (the slider's top), so moving the slider reuses them.
const MD_SCALE_MAX: f64 = 1.03;
/// Largest estimated reflection count of one MD model (memory and peak count, whatever the atoms).
pub const MAX_MD_REFL: f64 = 2.0e6;

thread_local! {
    /// The last MD model, keyed by (text hash, frame, include_h).
    static MD_CACHE: std::cell::RefCell<Option<(u64, MdModel)>> = const { std::cell::RefCell::new(None) };
}

fn md_key(text: &str, frame: usize, include_h: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (text, frame, include_h).hash(&mut h);
    h.finish()
}

fn build_md_model(text: &str, frame: usize, include_h: bool, d0_min: f64) -> Result<MdModel, String> {
    let f = crate::gro::read_frame(text, frame)?;
    let atoms = f.atoms.iter().filter(|a| include_h || a.element != "H").count();
    if atoms > MAX_MD_ATOMS {
        return Err(format!("{atoms} atoms; at most {MAX_MD_ATOMS} are supported"));
    }
    // Reflections in half the reciprocal sphere of radius 1/d_min.
    let n_refl = 2.0 * std::f64::consts::PI / 3.0 * f.cell.volume() / d0_min.powi(3);
    let work = atoms as f64 * n_refl;
    if !(work.is_finite() && work <= MAX_MD_WORK && n_refl <= MAX_MD_REFL) {
        return Err(format!(
            "this box needs about {n_refl:.1e} reflections and {work:.1e} atom-reflection terms \
             (limits {MAX_MD_REFL:.0e} and {MAX_MD_WORK:.0e}); use a smaller box, or trim the pattern file to a lower 2θ max"
        ));
    }
    MdModel::new(&f, include_h, d0_min)
}

pub fn simulate_md_frame(text: &str, frame: usize, req: &MdRequest) -> Result<SimResult, String> {
    let inst = instrument(&req.sim)?;
    let x = grid(&req.sim)?;
    let scale = req.sim.lattice_scale;
    if !(scale.is_finite() && (0.5..=2.0).contains(&scale)) {
        return Err("lattice scale must be within 0.5–2".into());
    }
    if !(req.uiso.is_finite() && (0.0..=MAX_UISO).contains(&req.uiso)) {
        return Err(format!("Uiso must be within 0–{MAX_UISO} Å²"));
    }
    let sample = Sample::default();
    validate(&inst, &sample, &x, scale)?;
    let d0 = d_min(&inst, &x, scale);
    let key = md_key(text, frame, req.include_h);
    MD_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let fresh = matches!(&*cache, Some((k, m)) if *k == key && m.d0_min <= d0);
        if !fresh {
            *cache = None;
            let build_d = d0 * (scale / MD_SCALE_MAX).min(1.0);
            *cache = Some((key, build_md_model(text, frame, req.include_h, build_d)?));
        }
        let model = &cache.as_ref().expect("model just built").1;
        let peaks = model.peaks(inst.lam1, scale, req.uiso, d0);
        let volume = model.cell.volume() * scale.powi(3);
        let y = profile_sum(&inst, &sample, &x, volume, peaks.iter().map(|p| (p.d, p.f2_mult)));
        let (lo, hi) = (x[0], x[x.len() - 1]);
        let mut ticks: Vec<Tick> = peaks
            .iter()
            .filter_map(|p| {
                let tth = two_theta(p.d, inst.lam1)? + inst.zero;
                (lo..=hi).contains(&tth).then(|| Tick {
                    hkl: p.hkl,
                    two_theta: tth,
                    d: p.d,
                    i: p.f2_mult * icorr(1, tth, inst.polariz, volume),
                })
            })
            .collect();
        let imax = ticks.iter().map(|t| t.i).fold(0.0, f64::max);
        ticks.retain(|t| t.i >= MD_TICK_FLOOR * imax);
        Ok(SimResult { two_theta: x, y, ticks })
    })
}

fn to_js<T: Serialize>(v: &T) -> Result<JsValue, JsError> {
    // Maps (MdInfo.elements) become plain objects, not JS `Map`s.
    v.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true))
        .map_err(|e| JsError::new(&e.to_string()))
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
pub fn parse_md(text: &str) -> Result<JsValue, JsError> {
    to_js(&md_info(text).map_err(|e| JsError::new(&e))?)
}

#[wasm_bindgen]
pub fn simulate_md(text: &str, frame: usize, request: JsValue) -> Result<JsValue, JsError> {
    let req: MdRequest = serde_wasm_bindgen::from_value(request).map_err(|e| JsError::new(&e.to_string()))?;
    to_js(&simulate_md_frame(text, frame, &req).map_err(|e| JsError::new(&e))?)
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

    fn md(name: &str) -> String {
        std::fs::read_to_string(format!("{}/fixtures/md/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn md_request_defaults_and_info() {
        let r: MdRequest = serde_json::from_str(
            r#"{"wavelengths":[[1.540598,1.0]],"two_theta_min":5,"two_theta_max":40,"step":0.02}"#,
        )
        .unwrap();
        assert!(r.include_h && r.uiso == 0.0 && r.sim.lattice_scale == 1.0);
        let info = md_info(&md("222_S1_inputH2O.gro")).unwrap();
        assert_eq!((info.frames, info.atoms, info.dropped_virtual), (1, 1104, 368));
        assert_eq!(info.elements["O"], 368);
    }

    #[test]
    fn md_simulation_and_limits() {
        let mut r = MdRequest { sim: req(1.0, 0.0), include_h: true, uiso: 0.0 };
        r.sim.two_theta_max = 40.0;
        let out = simulate_md_frame(&md("sI_222.gro"), 0, &r).unwrap();
        let imax = out.ticks.iter().map(|t| t.i).fold(0.0, f64::max);
        assert!(!out.ticks.is_empty() && out.ticks.iter().all(|t| t.i >= MD_TICK_FLOOR * imax));
        assert!(out.y.iter().all(|v| v.is_finite()));
        // The cached path equals the plain structure path (the one matched to GSAS-II).
        for (scale, uiso, h) in [(1.0, 0.0, true), (1.012, 0.01, true), (0.99, 0.02, false)] {
            let text = md("sI_CH4_222.gro");
            let mut q = MdRequest { sim: req(scale, 0.05), include_h: h, uiso };
            q.sim.two_theta_max = 40.0;
            q.sim.wavelengths = vec![(1.540598, 1.0), (1.544426, 0.5)];
            let fast = simulate_md_frame(&text, 0, &q).unwrap().y;
            let f = crate::gro::read_frame(&text, 0).unwrap();
            let s = crate::md::structure_from_frame(&f, h, uiso).unwrap();
            let slow = simulate_structure(&s, &q.sim, 0.0).unwrap().y;
            let top = slow.iter().cloned().fold(0.0, f64::max);
            let worst = fast.iter().zip(&slow).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / top;
            assert!(worst < 1e-9, "scale {scale} uiso {uiso} H {h}: max diff {worst:e} of peak");
        }
        // sH: hexagonal equivalents merge within SAME_D; the shift stays invisible.
        let text = md("sH_222.gro");
        let mut q = MdRequest { sim: req(1.0, 0.0), include_h: true, uiso: 0.0 };
        q.sim.two_theta_max = 40.0;
        let fast = simulate_md_frame(&text, 0, &q).unwrap().y;
        let s = crate::md::structure_from_frame(&crate::gro::read_frame(&text, 0).unwrap(), true, 0.0).unwrap();
        let slow = simulate_structure(&s, &q.sim, 0.0).unwrap().y;
        let top = slow.iter().cloned().fold(0.0, f64::max);
        let worst = fast.iter().zip(&slow).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / top;
        assert!(worst < 1e-6, "sH merged peaks: max diff {worst:e} of peak");
        // A model built for 2θ ≤ 30° is rebuilt when 40° and a shorter λ need smaller d.
        let text = md("sI_222.gro");
        let mut q = MdRequest { sim: req(0.97, 0.0), include_h: true, uiso: 0.0 };
        q.sim.two_theta_max = 30.0;
        simulate_md_frame(&text, 0, &q).unwrap();
        q.sim.two_theta_max = 40.0;
        q.sim.wavelengths = vec![(1.5, 1.0)];
        let fast = simulate_md_frame(&text, 0, &q).unwrap().y;
        let s = crate::md::structure_from_frame(&crate::gro::read_frame(&text, 0).unwrap(), true, 0.0).unwrap();
        let slow = simulate_structure(&s, &q.sim, 0.0).unwrap().y;
        let top = slow.iter().cloned().fold(0.0, f64::max);
        let worst = fast.iter().zip(&slow).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / top;
        assert!(worst < 1e-9, "rebuilt model: max diff {worst:e} of peak");
        r.uiso = 0.5;
        assert!(simulate_md_frame(&md("sI_222.gro"), 0, &r).is_err());
        r.uiso = 0.0;
        assert!(simulate_md_frame(&md("sI_222.gro"), 1, &r).is_err());
        r.sim.lattice_scale = 3.0;
        assert!(simulate_md_frame(&md("sI_222.gro"), 0, &r).is_err());
        // A box far beyond the work bound is refused with a hint, before any reflection is built.
        let mut r = MdRequest { sim: req(1.0, 0.0), include_h: true, uiso: 0.0 };
        r.sim.two_theta_max = 170.0;
        let many: String = (0..40_000)
            .map(|i| format!("{:>5}SOL     OW{:>5}{:8.3}{:8.3}{:8.3}\n", i % 99999, i % 99999, 0.1, 0.2, 0.3))
            .collect();
        let text = format!("big\n{}\n{many}  30.00000  30.00000  30.00000\n", 40_000);
        let e = simulate_md_frame(&text, 0, &r).unwrap_err();
        assert!(e.contains("2θ max"), "{e}");
        // Two atoms in a 10 nm box at 170° (≈4.6e6 reflections) pass the work bound but not the reflection bound.
        let text = "few\n2\n    1SOL     OW    1   0.100   0.200   0.300\n    1SOL     OW    2   0.400   0.200   0.300\n  10.00000  10.00000  10.00000\n";
        let e = simulate_md_frame(text, 0, &r).unwrap_err();
        assert!(e.contains("reflections"), "{e}");
    }
}
