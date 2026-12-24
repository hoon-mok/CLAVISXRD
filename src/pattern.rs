// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Peak widths, positions and the reflection loop follow GSAS-II 5.10.3
// `GSASIIstrMath.getPowderProfile` (UChicago Argonne, LLC; see NOTICE).

//! Simulated constant-wavelength powder pattern of one phase.

use crate::cif::Structure;
use crate::intensity::{icorr, two_theta};
use crate::profile::{window, FcjPeak};
use crate::reflections::generate;
use crate::sf::UnitCell;

/// The probe: X-rays (GSAS-II `PXC`) or constant-wavelength neutrons (`PNC`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Radiation {
    #[default]
    XRay,
    Neutron,
}

/// Constant-wavelength instrument, GSAS-II `.instprm` conventions.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub radiation: Radiation,
    /// Primary wavelength (Lam, or Lam1 of a doublet), Å.
    pub lam1: f64,
    /// Second line of a doublet: (Lam2 Å, I(L2)/I(L1)).
    pub lam2: Option<(f64, f64)>,
    pub polariz: f64,
    /// Zero shift, degrees 2θ.
    pub zero: f64,
    /// Gaussian U, V, W (centideg²) and Lorentzian X, Y, Z (centideg).
    pub uvw: [f64; 3],
    pub xyz: [f64; 3],
    /// Axial divergence (S+H)/L.
    pub shl: f64,
}

/// Isotropic sample broadening, GSAS-II HAP `Size` and `Mustrain`. One `lgmix` stands for
/// both `Size;mx` and `Mustrain;mx`.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Crystallite size, µm.
    pub size: f64,
    /// Microstrain, ×10⁶.
    pub mustrain: f64,
    /// Lorentzian fraction of size and strain broadening (`Size;mx`, `Mustrain;mx`).
    pub lgmix: f64,
}

impl Default for Sample {
    /// GSAS-II defaults for a new phase-histogram entry.
    fn default() -> Self {
        Self { size: 1.0, mustrain: 1000.0, lgmix: 1.0 }
    }
}

/// 8 ln 2, GSAS-II `ateln2`.
const ATELN2: f64 = 5.545177444479562;

/// Peak (σ² centideg², γ centideg) at 2θ = `pos`, GSAS-II `GetReflSigGamCW` + `GetSampleSigGam`.
pub fn sig_gam(inst: &Instrument, sample: &Sample, pos: f64) -> (f64, f64) {
    let th = (pos / 2.0).to_radians();
    let (tan, cos) = (th.tan(), th.cos());
    let sgam = 1.8 * inst.lam1 / (std::f64::consts::PI * sample.size * cos);
    let mgam = 0.018 * sample.mustrain * tan / std::f64::consts::PI;
    let gam_s = (sgam + mgam) * sample.lgmix;
    let sig_s = ((sgam * (1.0 - sample.lgmix)).powi(2) + (mgam * (1.0 - sample.lgmix)).powi(2)) / ATELN2;
    let [u, v, w] = inst.uvw;
    let [x, y, z] = inst.xyz;
    let sig = (u * tan * tan + v * tan + w + sig_s).max(0.001);
    let gam = (x / cos + y * tan + gam_s + z).max(0.001);
    (sig, gam)
}

/// Where a peak window falls relative to the grid.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Placed {
    Below,
    Added,
    Beyond,
}

/// Add one peak of integrated intensity `area` at `pos` to `y` on grid `x`.
pub(crate) fn add_peak(x: &[f64], y: &mut [f64], pos: f64, sig: f64, gam: f64, shl: f64, area: f64) -> Placed {
    let (fmin, fmax) = window(pos, sig, gam, shl);
    let i_beg = x.partition_point(|&v| v < pos - fmin);
    let i_fin = x.partition_point(|&v| v < pos + fmax);
    if i_fin == 0 {
        return Placed::Below;
    }
    // GSAS-II stops when iBeg == iFin; that only means "beyond the grid" at the end, so a
    // window falling between two points of a coarse grid is skipped instead.
    if i_beg == x.len() {
        return Placed::Beyond;
    }
    let peak = FcjPeak::new(pos * 100.0, sig, gam, shl / 2.0, shl / 2.0);
    for (xi, yi) in x[i_beg..i_fin].iter().zip(&mut y[i_beg..i_fin]) {
        *yi += area * peak.at((xi - pos) * 100.0);
    }
    Placed::Added
}

/// The profile of a peak of unit area at `pos` on grid `x`: where [`add_peak`] would put it, the
/// first grid index of its window and the values `add_peak` multiplies the area with.
pub(crate) fn unit_peak(x: &[f64], pos: f64, sig: f64, gam: f64, shl: f64) -> (Placed, usize, Vec<f64>) {
    let (fmin, fmax) = window(pos, sig, gam, shl);
    let i_beg = x.partition_point(|&v| v < pos - fmin);
    let i_fin = x.partition_point(|&v| v < pos + fmax);
    if i_fin == 0 {
        return (Placed::Below, 0, Vec::new());
    }
    if i_beg == x.len() {
        return (Placed::Beyond, 0, Vec::new());
    }
    let peak = FcjPeak::new(pos * 100.0, sig, gam, shl / 2.0, shl / 2.0);
    let values = x[i_beg..i_fin].iter().map(|xi| peak.at((xi - pos) * 100.0)).collect();
    (Placed::Added, i_beg, values)
}

/// Where a peak's window meets the grid, for the Le Bail extraction.
pub(crate) enum Window {
    Below,
    Beyond,
    /// First grid index and the profile × bin width at each point, summing to 1 (GSAS-II
    /// `ComputeFobsSqCW`: `100·fp·cw/sumfp`).
    At(usize, Vec<f64>),
}

/// The normalised weights of a peak at `pos` over its window, which stops before grid index `end`
/// (GSAS-II's `xF`, the first point at or above the upper limit); the last bin takes the width of
/// the one before it, as `numpy.diff` with the last value repeated.
pub(crate) fn peak_weights(x: &[f64], end: usize, pos: f64, sig: f64, gam: f64, shl: f64) -> Window {
    let (fmin, fmax) = window(pos, sig, gam, shl);
    let i_beg = x.partition_point(|&v| v < pos - fmin);
    let i_fin = x.partition_point(|&v| v < pos + fmax).min(end);
    if i_fin == 0 {
        return Window::Below;
    }
    if i_beg >= i_fin {
        return Window::Beyond;
    }
    let peak = FcjPeak::new(pos * 100.0, sig, gam, shl / 2.0, shl / 2.0);
    let last = x.len() - 1;
    let mut w: Vec<f64> = (i_beg..i_fin)
        .map(|i| {
            let cw = if i < last { x[i + 1] - x[i] } else { x[last] - x[last - 1] };
            cw * peak.at((x[i] - pos) * 100.0)
        })
        .collect();
    let sum: f64 = w.iter().sum();
    if sum > 0.0 {
        w.iter_mut().for_each(|v| *v /= sum);
    }
    Window::At(i_beg, w)
}

fn check(ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(what.to_string())
    }
}

/// Calculated intensity on the ascending 2θ grid `x` (degrees), on GSAS-II's absolute scale
/// with unit phase and histogram scale. `lattice_scale` multiplies a, b and c.
pub fn simulate(
    structure: &Structure,
    inst: &Instrument,
    sample: &Sample,
    x: &[f64],
    lattice_scale: f64,
) -> Result<Vec<f64>, String> {
    validate(inst, sample, x, lattice_scale)?;
    let cell = UnitCell::from_structure(structure)?;
    let volume = structure.cell.volume() * lattice_scale.powi(3);
    let refl = generate(structure, d_min(inst, x, lattice_scale), f64::INFINITY)?;
    let f2 = structure_factors(&cell, inst)?;
    Ok(profile_sum(inst, sample, x, volume, refl.iter().map(|r| {
        let d = r.d * lattice_scale;
        (d, f2(r.hkl, d) * r.multiplicity as f64)
    })))
}

/// |F|² as a function of (hkl, d Å).
pub type FSquared<'a> = Box<dyn Fn([i32; 3], f64) -> f64 + 'a>;

/// |F|²(hkl, d) for the instrument's radiation and primary wavelength.
pub fn structure_factors<'a>(cell: &'a UnitCell, inst: &Instrument) -> Result<FSquared<'a>, String> {
    Ok(match inst.radiation {
        Radiation::XRay => {
            let disp = cell.dispersion(inst.lam1);
            Box::new(move |h, d| cell.f_squared(h, d, &disp))
        }
        Radiation::Neutron => {
            let b = cell.neutron_lengths()?;
            Box::new(move |h, d| cell.f_squared_neutron(h, d, &b))
        }
    })
}

/// Polarisation fraction to use in the intensity factor: GSAS-II applies the polarisation
/// correction to X-ray data only (`GetIntensityCorr`); P = 1 makes the factor exactly 1.
pub fn effective_polariz(inst: &Instrument) -> f64 {
    match inst.radiation {
        Radiation::XRay => inst.polariz,
        Radiation::Neutron => 1.0,
    }
}

/// Smallest unscaled d to generate: GSAS-II goes down to the d of the upper 2θ limit.
pub fn d_min(inst: &Instrument, x: &[f64], lattice_scale: f64) -> f64 {
    let top = x[x.len() - 1] - inst.zero;
    inst.lam1 / (2.0 * (top.min(179.9) / 2.0).to_radians().sin()) / lattice_scale
}

/// Sum the peaks `(d Å, |F|²·multiplicity)`, given in order of decreasing d, on grid `x`.
/// `volume` is the (scaled) cell volume. Inputs must have passed [`validate`].
pub fn profile_sum(
    inst: &Instrument,
    sample: &Sample,
    x: &[f64],
    volume: f64,
    peaks: impl IntoIterator<Item = (f64, f64)>,
) -> Vec<f64> {
    let mut y = vec![0.0; x.len()];
    let shl = inst.shl.max(0.002);
    for (d, f2_mult) in peaks {
        let Some(tth) = two_theta(d, inst.lam1) else { continue };
        let pos = tth + inst.zero;
        // GSAS-II lists only reflections inside the 2θ range, so the tails of peaks below the
        // first point are left out; this matters for large cells (TBAB (001) sits at 2.3° Cu).
        if !(pos >= x[0] && pos < 180.0) {
            continue;
        }
        let (sig, gam) = sig_gam(inst, sample, pos);
        let area = f2_mult * icorr(1, pos, effective_polariz(inst), volume);
        match add_peak(x, &mut y, pos, sig, gam, shl, area) {
            Placed::Below => continue,
            Placed::Beyond => break,
            Placed::Added => {}
        }
        if let Some((lam2, ratio)) = inst.lam2 {
            let lam_ratio = 360.0 * (lam2 - inst.lam1) / (std::f64::consts::PI * inst.lam1);
            let pos2 = pos + lam_ratio * (pos / 2.0).to_radians().tan();
            if add_peak(x, &mut y, pos2, sig, gam, shl, area * ratio) == Placed::Beyond {
                break;
            }
        }
    }
    y
}

/// Check the grid, lattice scale, instrument and sample before a simulation.
pub fn validate(inst: &Instrument, sample: &Sample, x: &[f64], lattice_scale: f64) -> Result<(), String> {
    let fin = |v: f64| v.is_finite();
    check(
        x.len() >= 2 && x.iter().all(|v| fin(*v) && *v > 0.0 && *v < 180.0) && x.windows(2).all(|w| w[1] > w[0]),
        "2θ grid must be finite, ascending, within (0°, 180°) and have at least two points",
    )?;
    check(fin(lattice_scale) && lattice_scale > 0.0, "lattice scale must be positive")?;
    check(fin(inst.lam1) && inst.lam1 > 0.0, "wavelength must be positive")?;
    if let Some((l2, r)) = inst.lam2 {
        check(fin(l2) && l2 > 0.0 && fin(r) && r >= 0.0, "second wavelength and ratio must be positive")?;
    }
    check((0.0..=1.0).contains(&inst.polariz), "polarisation must be within [0, 1]")?;
    check(
        fin(inst.zero) && fin(inst.shl) && inst.uvw.iter().chain(&inst.xyz).all(|v| fin(*v)),
        "instrument parameters must be finite",
    )?;
    check(
        fin(sample.size) && sample.size > 0.0 && fin(sample.mustrain) && (0.0..=1.0).contains(&sample.lgmix),
        "sample size must be positive, microstrain finite and LGmix within [0, 1]",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cif::parse_cif;

    #[test]
    fn invalid_inputs_are_errors() {
        let s = parse_cif(include_str!("../fixtures/structures/Ih.cif")).unwrap();
        let inst = Instrument {
            radiation: Radiation::XRay,
            lam1: 1.54,
            lam2: None,
            polariz: 0.99,
            zero: 0.0,
            uvw: [2.0, -2.0, 5.0],
            xyz: [0.0, 8.0, 0.0],
            shl: 0.002,
        };
        let x: Vec<f64> = (0..500).map(|i| 10.0 + 0.1 * i as f64).collect();
        let ok = Sample::default();
        assert!(simulate(&s, &inst, &ok, &x, 1.0).is_ok());
        let mut bad_x = x.clone();
        bad_x[0] = f64::NAN;
        assert!(simulate(&s, &inst, &ok, &bad_x, 1.0).is_err());
        for lam1 in [0.0, -1.0, 1e-4, f64::NAN] {
            assert!(simulate(&s, &Instrument { lam1, ..inst.clone() }, &ok, &x, 1.0).is_err(), "lam1 {lam1}");
        }
        assert!(simulate(&s, &Instrument { zero: f64::NAN, ..inst.clone() }, &ok, &x, 1.0).is_err());
        assert!(simulate(&s, &inst, &Sample { size: 0.0, ..ok.clone() }, &x, 1.0).is_err());
        assert!(simulate(&s, &inst, &ok, &x, f64::INFINITY).is_err());
    }

    #[test]
    fn coarse_grid_keeps_later_peaks() {
        let s = parse_cif(include_str!("../fixtures/structures/Ih.cif")).unwrap();
        let inst = Instrument {
            radiation: Radiation::XRay,
            lam1: 1.54,
            lam2: None,
            polariz: 0.99,
            zero: 0.0,
            uvw: [0.0, 0.0, 0.01],
            xyz: [0.0, 0.0, 0.0],
            shl: 0.002,
        };
        let sharp = Sample { size: 100.0, mustrain: 0.0, lgmix: 1.0 };
        let x: Vec<f64> = (0..60).map(|i| 10.0 + 1.0 * i as f64).collect();
        let y = simulate(&s, &inst, &sharp, &x, 1.0).unwrap();
        assert!(y[40..].iter().any(|v| *v > 0.0), "peaks past a skipped window were dropped");
    }
}
