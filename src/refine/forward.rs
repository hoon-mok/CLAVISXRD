// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Background, reflection positions with sample displacement, intensity corrections and the
// per-run reflection list follow GSAS-II 5.10.3 `GSASIIpwd.getBackground`,
// `GSASIIstrMath.GetReflPos`, `GetIntensityCorr`, `GetAbsorb`, `getPowderProfile` and
// `GSASIIstrIO.GetHistogramPhaseData` (UChicago Argonne, LLC; see NOTICE).

//! Calculated powder pattern of a refinement [`Project`]: Σ phases + Chebyshev background.

use crate::intensity::{lorentz, polarization};
use crate::pattern::{add_peak, peak_weights, structure_factors, unit_peak, Instrument, Placed, Radiation, Window};
use crate::reflections::generate;
use crate::refine::model::{cell_to_a, Histogram, Phase, Project};
use crate::sf::{KeptTerms, UnitCell};
use crate::tof;

/// Floor of phase and histogram scales (GSAS-II `GetIntensityCorr`).
pub const SCALE_FLOOR: f64 = 1e-12;

const ATELN2: f64 = 5.545177444479562;

/// One reflection of a phase's run list: indices and multiplicity (Friedel pairs included).
#[derive(Debug, Clone, PartialEq)]
pub struct RunReflection {
    pub hkl: [i32; 3],
    pub mult: f64,
}

/// Per-phase reflection lists, fixed for one refinement run as in GSAS-II: every allowed hkl
/// with d ≥ d_min whose start position (2 asin(min(0.995, λ/2d)) + Zero, or its time of flight)
/// lies strictly inside the limits. Positions and intensities are recomputed at every evaluation.
pub fn run_reflections(project: &Project) -> Result<Vec<Vec<RunReflection>>, String> {
    let h = &project.histogram;
    let lam = h.instrument.lam;
    let [lo, hi] = h.limits;
    let d_min = h.d_min();
    project
        .phases
        .iter()
        .map(|ph| {
            let s = ph.structure()?;
            Ok(generate(&s, d_min, f64::INFINITY)?
                .into_iter()
                .filter(|r| {
                    let pos = match &h.instrument.tof {
                        Some(t) => t.tof(r.d),
                        None => 2.0 * (lam / (2.0 * r.d)).min(0.995).asin().to_degrees() + h.instrument.zero,
                    };
                    lo < pos && pos < hi
                })
                .map(|r| RunReflection { hkl: r.hkl, mult: r.multiplicity as f64 })
                .collect())
        })
        .collect()
}

/// Chebyshev-1 background on the fitted points `x`: Σ cₙ Tₙ(ξ), ξ = −1 + 2(x − x₀)/(x_N − x₀).
pub fn background(coeffs: &[f64], x: &[f64]) -> Vec<f64> {
    let (x0, dt) = (x[0], x[x.len() - 1] - x[0]);
    x.iter()
        .map(|xi| {
            let t = (-1.0 + 2.0 * (xi - x0) / dt).clamp(-1.0, 1.0).acos();
            coeffs.iter().enumerate().map(|(n, c)| c * (n as f64 * t).cos()).sum()
        })
        .collect()
}

/// Peak position of spacing `d`: Bragg angle (degrees), then sample displacement, then Zero; or the
/// time of flight (µs).
pub fn peak_position(h: &Histogram, d: f64) -> f64 {
    if let Some(t) = &h.instrument.tof {
        return t.tof(d);
    }
    let pos = 2.0 * (h.instrument.lam / (2.0 * d)).asin().to_degrees();
    let c = 9.0e-2 / (std::f64::consts::PI * h.gonio_radius);
    let dsp = &h.displacement;
    let shifted = if h.bragg_brentano() {
        pos - c * (4.0 * dsp.shift * (pos / 2.0).to_radians().cos() + dsp.transparency * pos.to_radians().sin() * 100.0)
    } else {
        pos - 2.0 * c * (dsp.displace_x * pos.to_radians().cos() + dsp.displace_y * pos.to_radians().sin())
    };
    shifted + h.instrument.zero
}

/// Cylinder absorption (Lobanov & Alte da Veiga, GSAS-II `Absorb('Cylinder')`).
fn absorb_cylinder(mu_r: f64, tth: f64) -> f64 {
    let s2 = (tth / 2.0).to_radians().sin().powi(2);
    if mu_r <= 3.0 {
        let t0 = 16.0 / (3.0 * std::f64::consts::PI);
        let t1 = (25.99978 - 0.01911 * s2.powf(0.25)) * (-0.024551 * s2).exp() + 0.109561 * s2.sqrt() - 26.04556;
        let t2 = -0.02489 - 0.39499 * s2 + 1.219077 * s2.powf(1.5) - 1.31268 * s2 * s2 + 0.871081 * s2.powf(2.5)
            - 0.2327 * s2.powi(3);
        let t3 = 0.003045 + 0.018167 * s2 - 0.03305 * s2 * s2;
        (-t0 * mu_r - t1 * mu_r * mu_r - t2 * mu_r.powi(3) - t3 * mu_r.powi(4)).exp()
    } else {
        let t1 = 1.433902 + 11.07504 * s2 - 8.77629 * s2 * s2 + 10.02088 * s2.powi(3) - 3.36778 * s2.powi(4);
        let t2 = (0.013869 - 0.01249 * s2) * (3.27094 * s2).exp() + (0.337894 + 13.77317 * s2) / (1.0 + 11.53544 * s2).powf(1.555039);
        let t3 = 1.933433 / (1.0 + 23.12967 * s2).powf(1.686715) - 0.13576 * s2.sqrt() + 1.163198;
        let t4 = 0.044365 - 0.04259 / (1.0 + 0.41051 * s2).powf(148.4202);
        ((t1 - t4) / (1.0 + t2 * (mu_r - 3.0)).powf(t3) + t4) / 100.0
    }
}

/// Absorption or surface-roughness factor at 2θ = `tth`, by geometry (GSAS-II `GetAbsorb`).
pub fn absorption(h: &Histogram, tth: f64) -> f64 {
    let a = &h.absorption;
    if h.bragg_brentano() {
        let sth = (tth / 2.0).to_radians().sin();
        (a.surf_a + (1.0 - a.surf_a) * (-a.surf_b / sth).exp()) / (a.surf_a + (1.0 - a.surf_a) * (-a.surf_b).exp())
    } else {
        absorb_cylinder(a.mu_r, tth)
    }
}

/// Peak (σ² centideg², γ centideg) at `pos`: instrument terms plus isotropic size and strain,
/// each with its own Lorentzian fraction (GSAS-II `GetReflSigGamCW`, `GetSampleSigGam`).
pub fn sig_gam(h: &Histogram, ph: &Phase, pos: f64) -> (f64, f64) {
    let inst = &h.instrument;
    let th = (pos / 2.0).to_radians();
    let (tan, cos) = (th.tan(), th.cos());
    let sgam = 1.8 * inst.lam / (std::f64::consts::PI * ph.size.value * cos);
    let mgam = 0.018 * ph.mustrain.value * tan / std::f64::consts::PI;
    let (smx, mmx) = (ph.size.mix, ph.mustrain.mix);
    let gam_s = sgam * smx + mgam * mmx;
    let sig_s = ((sgam * (1.0 - smx)).powi(2) + (mgam * (1.0 - mmx)).powi(2)) / ATELN2;
    let sig = (inst.u * tan * tan + inst.v * tan + inst.w + sig_s).max(0.001);
    let gam = (inst.x / cos + inst.y * tan + gam_s + inst.z).max(0.001);
    (sig, gam)
}

/// The P1 [`Instrument`] the structure-factor code takes.
pub fn instrument(h: &Histogram) -> Instrument {
    let i = &h.instrument;
    Instrument {
        radiation: if i.kind == "PXC" { Radiation::XRay } else { Radiation::Neutron },
        lam1: i.lam,
        lam2: i.lam2.zip(i.i2_i1),
        polariz: i.polariz,
        zero: i.zero,
        uvw: [i.u, i.v, i.w],
        xyz: [i.x, i.y, i.z],
        shl: i.shl,
    }
}

/// d (Å) of `hkl` from the reciprocal metric A0..A5.
pub fn d_from_a(a: &[f64; 6], hkl: [i32; 3]) -> f64 {
    let [h, k, l] = hkl.map(|v| v as f64);
    1.0 / (a[0] * h * h + a[1] * k * k + a[2] * l * l + a[3] * h * k + a[4] * h * l + a[5] * k * l).sqrt()
}

/// Calculated pattern on the fitted points, with its background part.
#[derive(Debug, Clone)]
pub struct Calc {
    pub ycalc: Vec<f64>,
    pub ybkg: Vec<f64>,
}

/// |F|² of one phase, kept while its atoms and cell are unchanged.
#[derive(Clone)]
struct PhaseCache {
    key: Vec<f64>,
    f2: Vec<f64>,
}

/// The profile of one reflection of unit area, kept while its position and widths are the same
/// to the last bit: a value that changes only |F|² (a coordinate, an occupancy, a Uiso) or belongs
/// to another phase then costs one multiplication per point instead of the profile function.
#[derive(Clone)]
struct PeakShape {
    /// Position, σ², γ and S/L the profile was computed with, and the Kα2 position if there is one.
    at: [f64; 5],
    main: (Placed, usize, Vec<f64>),
    alpha2: Option<(Placed, usize, Vec<f64>)>,
}

impl PeakShape {
    fn len(&self) -> usize {
        self.main.2.len() + self.alpha2.as_ref().map_or(0, |a| a.2.len())
    }

    /// Add `area` times the profile to `y`, and `area`·`ratio` times its Kα2 partner.
    fn add(&self, y: &mut [f64], area: f64, ratio: Option<f64>) -> Placed {
        let put = |y: &mut [f64], (_, begin, values): &(Placed, usize, Vec<f64>), area: f64| {
            for (yi, v) in y[*begin..].iter_mut().zip(values) {
                *yi += area * v;
            }
        };
        if self.main.0 != Placed::Added {
            return self.main.0;
        }
        put(y, &self.main, area);
        if let (Some(alpha2), Some(ratio)) = (&self.alpha2, ratio) {
            if alpha2.0 == Placed::Beyond {
                return Placed::Beyond;
            }
            put(y, alpha2, area * ratio);
        }
        Placed::Added
    }
}

/// Profile values kept by one forward model at most (8 bytes each); beyond it a reflection is
/// computed as before.
const SHAPES_MAX: usize = 4_000_000;

/// Atom terms of structure factors kept by one forward model at most, over all of its phases
/// (16 bytes each); a larger structure is computed as before.
const TERMS_MAX: usize = 4_000_000;

/// Forward model for one refinement run: the fitted points, the run reflection lists and
/// the structure-factor cache.
#[derive(Clone)]
pub struct Forward {
    pub x: Vec<f64>,
    pub reflections: Vec<Vec<RunReflection>>,
    cache: Vec<Option<PhaseCache>>,
    shapes: Vec<Vec<Option<PeakShape>>>,
    shapes_len: usize,
    /// Profile values and atom terms this model may keep.
    shapes_max: usize,
    terms_max: usize,
    /// Keep nothing: every profile, structure factor and background is computed as before.
    plain: bool,
    /// The atom terms of each phase's structure factors, kept between two calculations. They are
    /// built when a phase's structure factors are asked for a second time, so a model that
    /// calculates one pattern holds none.
    terms: Vec<Option<KeptTerms>>,
    asked: Vec<bool>,
    /// The background of the last calculation with the bits of the values it was computed from.
    background: Option<(Vec<u64>, Vec<f64>)>,
    /// Extracted intensities of a phase in Le Bail mode; they stay while cell and atoms move.
    fixed: Vec<Option<Vec<f64>>>,
}

fn structural_key(ph: &Phase) -> Vec<f64> {
    let mut k = ph.cell.to_vec();
    for a in &ph.atoms {
        k.extend_from_slice(&a.xyz);
        k.push(a.occ);
        k.push(a.uiso.unwrap_or(0.0));
        k.extend_from_slice(&a.uij.unwrap_or([0.0; 6]));
    }
    k
}

impl Forward {
    /// `x` is the observed grid inside the histogram limits (ascending, degrees 2θ or µs).
    pub fn new(project: &Project, x: Vec<f64>) -> Result<Self, String> {
        if x.len() < 2 || !x.windows(2).all(|w| w[1] > w[0]) {
            return Err("the data grid must be ascending with at least two points".to_string());
        }
        let reflections = run_reflections(project)?;
        let cache = project.phases.iter().map(|_| None).collect();
        let fixed = project.phases.iter().map(|_| None).collect();
        let shapes = reflections.iter().map(|r| vec![None; r.len()]).collect();
        let n = project.phases.len();
        Ok(Self { x, reflections, cache, shapes, shapes_len: 0, shapes_max: SHAPES_MAX, terms_max: TERMS_MAX, plain: false, terms: vec![None; n], asked: vec![false; n], background: None, fixed })
    }

    /// Hold |F|² of phase `i` at `f2` (the order of its run list) whatever its cell and atoms do
    /// (GSAS-II's Le Bail flag); `None` returns the phase to its structure.
    pub fn fix_intensities(&mut self, i: usize, f2: Option<Vec<f64>>) -> Result<(), String> {
        let n = self.reflections.get(i).map(Vec::len).ok_or_else(|| format!("phase {i}: no such phase"))?;
        if f2.as_ref().is_some_and(|f| f.len() != n) {
            return Err(format!("phase {i}: the intensities do not fit its {n} reflections"));
        }
        if f2.is_some() {
            // Fixed intensities are never computed from the atoms: the kept terms would lie idle.
            self.terms[i] = None;
            self.asked[i] = false;
        }
        self.fixed[i] = f2;
        Ok(())
    }

    pub fn is_fixed(&self, i: usize) -> bool {
        self.fixed.get(i).is_some_and(Option::is_some)
    }

    /// |F|² of phase `i` as the next evaluation uses them. A phase without atoms starts at 1.
    pub fn intensities(&mut self, project: &Project, i: usize) -> Result<Vec<f64>, String> {
        let ph = project.phases.get(i).ok_or_else(|| format!("phase {i}: no such phase"))?;
        if ph.atoms.is_empty() && self.fixed[i].is_none() {
            return Ok(vec![1.0; self.reflections[i].len()]);
        }
        let a = cell_to_a(&ph.cell)?;
        Ok(self.f_squared(i, ph, &instrument(&project.histogram), &a)?.to_vec())
    }

    fn f_squared(&mut self, i: usize, ph: &Phase, inst: &Instrument, a: &[f64; 6]) -> Result<&[f64], String> {
        if let Some(f2) = &self.fixed[i] {
            return Ok(f2);
        }
        let key = structural_key(ph);
        if self.cache[i].as_ref().is_none_or(|c| c.key != key) {
            let _clock = crate::prof::span(crate::prof::Part::FSquared);
            let s = ph.structure()?;
            let cell = UnitCell::from_structure(&s)?;
            let values = if self.plain || !self.asked[i] {
                self.asked[i] = true;
                let f2 = structure_factors(&cell, inst)?;
                self.reflections[i].iter().map(|r| f2(r.hkl, d_from_a(a, r.hkl))).collect()
            } else {
                let list: Vec<([i32; 3], f64)> = self.reflections[i].iter().map(|r| (r.hkl, d_from_a(a, r.hkl))).collect();
                let (xray, scatter) = match inst.radiation {
                    Radiation::XRay => (true, cell.dispersion(inst.lam1)),
                    Radiation::Neutron => (false, cell.neutron_lengths()?),
                };
                let others: usize = self.terms.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, t)| t.as_ref().map_or(0, KeptTerms::len)).sum();
                cell.f_squared_kept(&list, xray, &scatter, &mut self.terms[i], self.terms_max.saturating_sub(others))
            };
            self.cache[i] = Some(PhaseCache { key, f2: values });
        }
        Ok(&self.cache[i].as_ref().expect("cache filled above").f2)
    }

    /// Use these |F|² for phase `i` (in the order of its run list) while its atoms and cell stay as
    /// they are in `project`.
    pub fn set_f_squared(&mut self, project: &Project, i: usize, f2: Vec<f64>) -> Result<(), String> {
        if self.reflections.get(i).map(Vec::len) != Some(f2.len()) {
            return Err(format!("phase {i}: {} structure factors do not fit its reflection list", f2.len()));
        }
        self.cache[i] = Some(PhaseCache { key: structural_key(&project.phases[i]), f2 });
        Ok(())
    }

    /// y_calc = background + Σ_phases Σ_hkl scale·|F|²·mult·corrections·profile.
    pub fn calc(&mut self, project: &Project) -> Result<Calc, String> {
        let parts = self.evaluate(project, &mut [])?;
        let mut ycalc = parts.ybkg.clone();
        for yp in &parts.phases {
            ycalc.iter_mut().zip(yp).for_each(|(a, b)| *a += b);
        }
        Ok(Calc { ycalc, ybkg: parts.ybkg })
    }

    /// The Bragg part of the pattern: the sum of the phases without the background.
    pub fn evaluate_bragg(&mut self, project: &Project) -> Result<Vec<f64>, String> {
        let parts = self.evaluate(project, &mut [])?;
        Ok((0..self.x.len()).map(|k| parts.phases.iter().map(|y| y[k]).sum()).collect())
    }

    /// Background and each phase's pattern. Each entry of `shift_cols` receives
    /// Σ_hkl (∂pos/∂p)·∂y_hkl/∂pos for one peak-position parameter p; the reflection's whole
    /// contribution (corrections, widths, Kα2 included) is differenced in its own position.
    pub(crate) fn evaluate(&mut self, project: &Project, shift_cols: &mut [(PosParam, Vec<f64>)]) -> Result<Parts, String> {
        let _clock = crate::prof::span(crate::prof::Part::Evaluate);
        let h = &project.histogram;
        let inst = instrument(h);
        let background_clock = crate::prof::span(crate::prof::Part::Background);
        let key: Vec<u64> = (h.background.coeffs.iter().copied())
            .chain(h.background.peaks.iter().flat_map(|pk| [pk.pos, pk.int, pk.sig, pk.gam]))
            .chain([h.instrument.shl, h.background.peaks.len() as f64])
            .map(f64::to_bits)
            .collect();
        if self.plain || self.background.as_ref().is_none_or(|b| b.0 != key) {
            let mut ybkg = background(&h.background.coeffs, &self.x);
            // GSAS-II getBackground: intensity ≥ 0.1, sig ≥ 0.01, gam ≥ 0.1, the instrument's SH/L.
            for pk in &h.background.peaks {
                add_peak(&self.x, &mut ybkg, pk.pos, pk.sig.max(0.01), pk.gam.max(0.1), h.instrument.shl, pk.int.max(0.1));
            }
            self.background = Some((key, ybkg));
        }
        let ybkg = self.background.as_ref().expect("set above").1.clone();
        drop(background_clock);
        let pol =if inst.radiation == Radiation::XRay { Some(h.instrument.polariz) } else { None };
        let hist_scale = h.scale.max(SCALE_FLOOR);
        let mut phases = Vec::with_capacity(project.phases.len());
        for (i, ph) in project.phases.iter().enumerate() {
            let a = cell_to_a(&ph.cell)?;
            let vst = (a[0] * a[1] * a[2] + a[3] * a[4] * a[5] / 4.0 - a[0] * a[5] * a[5] / 4.0 - a[1] * a[4] * a[4] / 4.0
                - a[2] * a[3] * a[3] / 4.0)
                .sqrt();
            let ctx = PeakCtx { h, ph, pol, scale: ph.scale.max(SCALE_FLOOR) * hist_scale * vst };
            let f2 = self.f_squared(i, ph, &inst, &a)?.to_vec();
            let _place_clock = crate::prof::span(crate::prof::Part::Place);
            let mut y = vec![0.0; self.x.len()];
            for ((r, f2), shape) in self.reflections[i].iter().zip(f2).zip(&mut self.shapes[i]) {
                let d = d_from_a(&a, r.hkl);
                let pos = peak_position(h, d);
                if !pos.is_finite() {
                    continue;
                }
                let strength = f2 * r.mult;
                let placed = match self.plain {
                    true => ctx.place(&self.x, &mut y, pos, d, strength),
                    false => ctx.place_kept(&self.x, &mut y, pos, d, strength, shape, (&mut self.shapes_len, self.shapes_max)),
                };
                match placed {
                    Placed::Below => continue,
                    Placed::Beyond => break,
                    Placed::Added => {}
                }
                if shift_cols.is_empty() {
                    continue;
                }
                let step = if h.instrument.tof.is_some() { TOF_STEP } else { POS_STEP };
                let bragg = 2.0 * (h.instrument.lam / (2.0 * d)).asin().to_degrees();
                for (p, col) in shift_cols.iter_mut() {
                    let dpos = p.dpos(h, bragg);
                    if dpos != 0.0 {
                        let w = strength * dpos / (2.0 * step);
                        ctx.place(&self.x, col, pos + step, d, w);
                        ctx.place(&self.x, col, pos - step, d, -w);
                    }
                }
            }
            phases.push(y);
        }
        Ok(Parts { ybkg, phases })
    }

    /// One Le Bail extraction (GSAS-II `GetFobsSq` with `ComputeFobsSqCW`): every reflection's
    /// |F|² times the profile-weighted mean of (y_obs − y_bkg)/(y_calc − y_bkg) over its window,
    /// points with a ratio ≤ 0 left out. Returns the new |F|² of every phase, in run-list order;
    /// nothing is fixed here.
    pub fn extract(&mut self, project: &Project, yobs: &[f64]) -> Result<Vec<Vec<f64>>, String> {
        let h = &project.histogram;
        if h.instrument.tof.is_some() {
            return Err("Le Bail extraction needs a constant-wavelength pattern".into());
        }
        if yobs.len() != self.x.len() {
            return Err("the observed pattern does not fit the grid".into());
        }
        let parts = self.evaluate(project, &mut [])?;
        let ratio: Vec<f64> = (0..self.x.len())
            .map(|k| {
                let ymb = yobs[k] - parts.ybkg[k];
                let ymb = if ymb == 0.0 { 1.0 } else { ymb };
                let ycmb: f64 = parts.phases.iter().map(|p| p[k]).sum();
                if ycmb == 0.0 {
                    1e-10
                } else {
                    ymb / ycmb
                }
            })
            .collect();
        let mean = |beg: usize, w: &[f64]| -> f64 { w.iter().zip(&ratio[beg..]).filter(|(_, r)| **r > 0.0).map(|(w, r)| w * r).sum() };
        let shl = h.instrument.shl.max(0.0005);
        let end = self.x.partition_point(|&v| v < h.limits[1]);
        let ka2 = h.instrument.lam2.zip(h.instrument.i2_i1);
        let mut out = Vec::with_capacity(project.phases.len());
        for (i, ph) in project.phases.iter().enumerate() {
            let a = cell_to_a(&ph.cell)?;
            let mut f2 = self.intensities(project, i)?;
            for (r, f) in self.reflections[i].iter().zip(f2.iter_mut()) {
                let pos = peak_position(h, d_from_a(&a, r.hkl));
                if !pos.is_finite() {
                    continue;
                }
                let (sig, gam) = sig_gam(h, ph, pos);
                let first = match peak_weights(&self.x, end, pos, sig, gam, shl) {
                    Window::Below => continue,
                    Window::Beyond => break,
                    Window::At(beg, w) => mean(beg, &w),
                };
                *f *= match ka2 {
                    None => first,
                    Some((lam2, k)) => {
                        let pos2 = pos + 360.0 * (lam2 - h.instrument.lam) / (std::f64::consts::PI * h.instrument.lam) * (pos / 2.0).to_radians().tan();
                        let second = match peak_weights(&self.x, end, pos2, sig, gam, shl) {
                            Window::At(beg, w) => mean(beg, &w),
                            _ => 0.0,
                        };
                        (first + k * second) / (1.0 + k)
                    }
                };
            }
            out.push(f2);
        }
        Ok(out)
    }
}

/// Step of the central difference of one reflection in its own position, degrees and µs.
const POS_STEP: f64 = 1e-5;
const TOF_STEP: f64 = 1e-3;

/// Parameters that only move peak positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PosParam {
    Zero,
    Shift,
    DisplaceX,
    DisplaceY,
}

impl PosParam {
    /// ∂pos/∂p at Bragg angle `bragg` (GSAS-II `GetReflPos` and its derivatives `GetReflPosDerv`).
    fn dpos(self, h: &Histogram, bragg: f64) -> f64 {
        if h.instrument.tof.is_some() {
            return if self == PosParam::Zero { 1.0 } else { 0.0 };
        }
        let c = 9.0e-2 / (std::f64::consts::PI * h.gonio_radius);
        let bb = h.bragg_brentano();
        match self {
            PosParam::Zero => 1.0,
            PosParam::Shift if bb => -4.0 * c * (bragg / 2.0).to_radians().cos(),
            PosParam::DisplaceX if !bb => -2.0 * c * bragg.to_radians().cos(),
            PosParam::DisplaceY if !bb => -2.0 * c * bragg.to_radians().sin(),
            _ => 0.0,
        }
    }
}

/// Background and per-phase patterns on the fitted points.
pub(crate) struct Parts {
    pub ybkg: Vec<f64>,
    pub phases: Vec<Vec<f64>>,
}

/// What one phase's reflections share: histogram, phase, polarisation and scale·Vst.
struct PeakCtx<'a> {
    h: &'a Histogram,
    ph: &'a Phase,
    pol: Option<f64>,
    scale: f64,
}

impl PeakCtx<'_> {
    /// [`place`](Self::place) with the reflection's profile kept in `shape`: the same products in
    /// the same order, so the pattern is the same to the last bit. `kept` counts the values held
    /// and `max` is how many may be.
    #[allow(clippy::too_many_arguments)]
    fn place_kept(&self, x: &[f64], y: &mut [f64], pos: f64, d: f64, strength: f64, shape: &mut Option<PeakShape>, (kept, max): (&mut usize, usize)) -> Placed {
        let h = self.h;
        // Time of flight keeps nothing; neither does a reflection that found the limit reached.
        if h.instrument.tof.is_some() || (shape.is_none() && *kept >= max) {
            return self.place(x, y, pos, d, strength);
        }
        let mut area = strength * self.scale * lorentz(pos) * absorption(h, pos);
        if let Some(p) = self.pol {
            area *= polarization(p, pos);
        }
        let (sig, gam) = sig_gam(h, self.ph, pos);
        let shl = h.instrument.shl.max(0.002);
        let second = h.instrument.lam2.zip(h.instrument.i2_i1).map(|(lam2, ratio)| {
            let lam_ratio = 360.0 * (lam2 - h.instrument.lam) / (std::f64::consts::PI * h.instrument.lam);
            (pos + lam_ratio * (pos / 2.0).to_radians().tan(), ratio)
        });
        let at = [pos, sig, gam, shl, second.map_or(f64::NAN, |s| s.0)];
        let same = |s: &PeakShape| s.at.iter().zip(&at).all(|(a, b)| a.to_bits() == b.to_bits());
        if !shape.as_ref().is_some_and(same) {
            let main = unit_peak(x, pos, sig, gam, shl);
            // A peak that is not on the grid ends here, as in `place`: its Kα2 partner is not asked.
            let alpha2 = second.filter(|_| main.0 == Placed::Added).map(|(pos2, _)| unit_peak(x, pos2, sig, gam, shl));
            let new = PeakShape { at, main, alpha2 };
            *kept -= shape.as_ref().map_or(0, PeakShape::len);
            *shape = None;
            if *kept + new.len() > max {
                return new.add(y, area, second.map(|s| s.1));
            }
            *kept += new.len();
            *shape = Some(new);
        }
        shape.as_ref().expect("filled above").add(y, area, second.map(|s| s.1))
    }

    /// Add `strength` (|F|²·mult) × corrections × profile of a reflection of spacing `d` centred at
    /// `pos`, with its Kα2 partner. Time-of-flight peaks come in order of falling position, so none
    /// of them ends the list.
    fn place(&self, x: &[f64], y: &mut [f64], pos: f64, d: f64, strength: f64) -> Placed {
        let h = self.h;
        if let Some(t) = &h.instrument.tof {
            let mu_r = h.absorption.mu_r * t.wavelength(d);
            let area = strength * self.scale * t.lorentz(d) * absorb_cylinder(mu_r, t.two_theta.abs());
            let (size, strain) = (&self.ph.size, &self.ph.mustrain);
            tof::add_peak(x, y, pos, &t.shape(d, (size.value, size.mix), (strain.value, strain.mix)), area);
            return Placed::Added;
        }
        let mut area = strength * self.scale * lorentz(pos) * absorption(h, pos);
        if let Some(p) = self.pol {
            area *= polarization(p, pos);
        }
        let (sig, gam) = sig_gam(h, self.ph, pos);
        let shl = h.instrument.shl.max(0.002);
        match add_peak(x, y, pos, sig, gam, shl, area) {
            Placed::Added => {}
            other => return other,
        }
        if let (Some(lam2), Some(ratio)) = (h.instrument.lam2, h.instrument.i2_i1) {
            let lam_ratio = 360.0 * (lam2 - h.instrument.lam) / (std::f64::consts::PI * h.instrument.lam);
            let pos2 = pos + lam_ratio * (pos / 2.0).to_radians().tan();
            if add_peak(x, y, pos2, sig, gam, shl, area * ratio) == Placed::Beyond {
                return Placed::Beyond;
            }
        }
        Placed::Added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chebyshev_terms() {
        let x: Vec<f64> = (0..=10).map(|i| 10.0 + i as f64).collect();
        let b = background(&[1.0, 2.0, 3.0], &x);
        // ξ = -1, 0, 1 at the ends and middle: T0 + 2 T1 + 3 T2.
        assert!((b[0] - (1.0 - 2.0 + 3.0)).abs() < 1e-12);
        assert!((b[5] - (1.0 + 0.0 - 3.0)).abs() < 1e-12);
        assert!((b[10] - (1.0 + 2.0 + 3.0)).abs() < 1e-12);
    }

    /// What a forward model keeps gives the pattern of the plain calculation to the last bit: after
    /// each single value a profile, an atom term or the background depends on, back at the start
    /// and at the moved value again; with and without a Kα2 line; with reflections below and
    /// beyond the grid; when only some profiles or no terms fit under the limits; in a copy, and
    /// with fixed intensities.
    #[test]
    fn kept_profiles_give_the_same_bits() {
        let root = env!("CARGO_MANIFEST_DIR");
        let text = std::fs::read_to_string(format!("{root}/fixtures/golden/robust/truth.json")).unwrap();
        let mut one = Project::from_json(&text).unwrap();
        one.histogram.instrument.lam2 = None;
        one.histogram.instrument.i2_i1 = None;
        let mut two = one.clone();
        two.histogram.instrument.lam2 = Some(two.histogram.instrument.lam * 1.0025);
        two.histogram.instrument.i2_i1 = Some(0.5);
        // The grid is narrower than the limits, so reflections fall below and beyond it.
        let x: Vec<f64> = (0..1500).map(|i| 20.0 + 0.02 * i as f64).collect();
        let bits = |c: Calc| c.ycalc.iter().map(|v| v.to_bits()).collect::<Vec<u64>>();
        // One value at a time: each of the inputs a kept profile, term or background depends on.
        type Move = (&'static str, fn(&mut Project));
        let moves: [Move; 17] = [
            ("nothing", |_| {}),
            ("W", |p| p.histogram.instrument.w += 1.0),
            ("X", |p| p.histogram.instrument.x += 0.3),
            ("S/L", |p| p.histogram.instrument.shl += 0.004),
            ("Zero", |p| p.histogram.instrument.zero += 0.01),
            ("Kα2 wavelength", |p| p.histogram.instrument.lam2 = p.histogram.instrument.lam2.map(|l| l * 1.0003)),
            ("Kα2 ratio", |p| p.histogram.instrument.i2_i1 = p.histogram.instrument.i2_i1.map(|r| r * 0.9)),
            ("cell", |p| (0..3).for_each(|k| p.phases[0].cell[k] *= 1.0005)),
            ("size", |p| p.phases[1].size.value *= 0.5),
            ("microstrain mix", |p| p.phases[0].mustrain.mix = 0.4),
            ("phase scale", |p| p.phases[1].scale *= 1.1),
            ("background term", |p| p.histogram.background.coeffs[1] += 3.0),
            ("background peak", |p| p.histogram.background.peaks[0].int *= 1.5),
            ("occupancy", |p| p.phases[0].atoms[0].occ *= 0.9),
            ("coordinate", |p| p.phases[0].atoms[1].xyz[0] += 0.01),
            ("Uiso", |p| p.phases[1].atoms[0].uiso = p.phases[1].atoms[0].uiso.map(|u| u * 1.5)),
            ("two atoms of two phases", |p| {
                p.phases[0].atoms[2].occ *= 0.8;
                p.phases[1].atoms[1].xyz[2] += 0.02;
            }),
        ];
        for mut p in [one, two] {
            p.histogram.background.peaks.push(crate::refine::model::BackgroundPeak { pos: 30.0, int: 50.0, sig: 4000.0, gam: 2.0 });
            let mut plain = Forward::new(&p, x.clone()).unwrap();
            plain.plain = true;
            let base = bits(plain.calc(&p).unwrap());
            for (shapes_max, terms_max) in [(SHAPES_MAX, TERMS_MAX), (2000, TERMS_MAX), (SHAPES_MAX, 0), (SHAPES_MAX, 3000)] {
                let mut kept = Forward::new(&p, x.clone()).unwrap();
                (kept.shapes_max, kept.terms_max) = (shapes_max, terms_max);
                for (name, change) in moves {
                    let mut moved = p.clone();
                    change(&mut moved);
                    let want = bits(plain.calc(&moved).unwrap());
                    let skip = p.histogram.instrument.lam2.is_none() && name.starts_with("Kα2");
                    assert!(skip || name == "nothing" || want != base, "{name} changes the pattern");
                    // The moved model, the start again, and the moved model once more.
                    for (project, want) in [(&moved, &want), (&p, &base), (&moved, &want)] {
                        assert!(&bits(kept.calc(project).unwrap()) == want, "{name}, limits {shapes_max} and {terms_max}");
                        assert!(kept.shapes_len <= shapes_max);
                        assert_eq!(kept.shapes_len, kept.shapes.iter().flatten().flatten().map(PeakShape::len).sum::<usize>());
                        assert!(kept.terms.iter().flatten().map(KeptTerms::len).sum::<usize>() <= terms_max);
                    }
                }
                assert!(kept.shapes_len > 0);
                assert_eq!(kept.terms.iter().any(Option::is_some), terms_max > 0, "limit {terms_max}");
                // A copy goes on from the same state; fixed intensities drop the terms of their phase.
                let mut copy = kept.clone();
                assert!(bits(copy.calc(&p).unwrap()) == base);
                let n = copy.reflections[0].len();
                copy.fix_intensities(0, Some(vec![2.0; n])).unwrap();
                plain.fix_intensities(0, Some(vec![2.0; n])).unwrap();
                assert!(copy.terms[0].is_none());
                assert!(bits(copy.calc(&p).unwrap()) == bits(plain.calc(&p).unwrap()));
                plain.fix_intensities(0, None).unwrap();
            }
        }
    }

    #[test]
    fn no_absorption_is_one() {
        assert!((absorb_cylinder(0.0, 40.0) - 1.0).abs() < 1e-12);
    }
}
