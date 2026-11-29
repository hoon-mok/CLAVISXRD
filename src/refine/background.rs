// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The Bragg-aware update, the broad-feature search, the splice, the envelope and the diagnostics
// are ported from the lab's GSAS-II driver script 0.2.0 (`background.py`, `steps.py`; J. Mok and co-workers). The
// smoother is Eilers' Whittaker smoother (Anal. Chem. 75 (2003) 3631); the first estimate is the
// improved asymmetrically reweighted penalised least squares baseline of Ye et al. (Appl. Opt. 59
// (2020) 10933), which GSAS-II uses for its automatic background.

//! Background estimation and its checks.
//!
//! Two estimators run in sequence. Before any phase model exists, a peak-blind baseline gives the
//! first background. After a Le Bail extraction, the Bragg part of that model is subtracted from
//! the observation and the rest is smoothed robustly: a peak-blind baseline cannot tell the top of
//! an amorphous halo from the overlapping tails of many weak reflections, the Le Bail model can.
//! Broad humps that a Chebyshev series cannot follow become background peaks.

use serde::Serialize;

use crate::pattern::add_peak;
use crate::refine::forward::background as chebyshev;
use crate::refine::lsq::sym_eigen;
use crate::refine::model::{Background, BackgroundPeak};

/// Second-difference Whittaker smoother: the z that minimises Σ w (y − z)² + λ Σ (Δ² z)².
pub fn whittaker(y: &[f64], w: &[f64], lam: f64) -> Vec<f64> {
    let n = y.len();
    if n < 3 {
        return y.to_vec();
    }
    // Bands of W + λ DᵀD: diagonal, first and second off-diagonal.
    let (mut d0, mut d1, mut d2) = (w.to_vec(), vec![0.0; n], vec![0.0; n]);
    for k in 0..n - 2 {
        d0[k] += lam;
        d0[k + 1] += 4.0 * lam;
        d0[k + 2] += lam;
        d1[k] -= 2.0 * lam;
        d1[k + 1] -= 2.0 * lam;
        d2[k] += lam;
    }
    // LDLᵀ of the pentadiagonal matrix, then the two triangular solves.
    let (mut d, mut l1, mut l2) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    for i in 0..n {
        let mut di = d0[i];
        if i >= 1 {
            di -= l1[i - 1] * l1[i - 1] * d[i - 1];
        }
        if i >= 2 {
            di -= l2[i - 2] * l2[i - 2] * d[i - 2];
        }
        d[i] = di;
        if i + 1 < n {
            let mut e = d1[i];
            if i >= 1 {
                e -= l1[i - 1] * d[i - 1] * l2[i - 1];
            }
            l1[i] = e / di;
        }
        if i + 2 < n {
            l2[i] = d2[i] / di;
        }
    }
    let mut z: Vec<f64> = y.iter().zip(w).map(|(y, w)| y * w).collect();
    for i in 0..n {
        if i >= 1 {
            z[i] -= l1[i - 1] * z[i - 1];
        }
        if i >= 2 {
            z[i] -= l2[i - 2] * z[i - 2];
        }
    }
    for i in (0..n).rev() {
        z[i] /= d[i];
        if i + 1 < n {
            z[i] -= l1[i] * z[i + 1];
        }
        if i + 2 < n {
            z[i] -= l2[i] * z[i + 2];
        }
    }
    z
}

/// λ whose half-power cutoff period is `scale` (same unit as `step`): the smoother's gain is
/// 1/(1 + λ (2 sin πf)⁴), one half at a period of 2π λ^¼ points.
pub fn lambda_for_scale(step: f64, scale: f64) -> f64 {
    let p = (scale / step.max(1e-9)).max(2.0);
    (p / (2.0 * std::f64::consts::PI)).powi(4)
}

fn median(v: &[f64]) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return f64::NAN;
    }
    s.sort_by(f64::total_cmp);
    let m = s.len() / 2;
    if s.len() % 2 == 1 {
        s[m]
    } else {
        0.5 * (s[m - 1] + s[m])
    }
}

/// Median spacing of the grid.
pub fn step_of(x: &[f64]) -> f64 {
    median(&x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>())
}

/// True where a point lies within `k`·FWHM of a reflection.
pub fn bragg_mask(x: &[f64], positions: &[f64], fwhm: &[f64], k: f64) -> Vec<bool> {
    let mut m = vec![false; x.len()];
    for (&p, &f) in positions.iter().zip(fwhm) {
        if !(p.is_finite() && f.is_finite()) || f <= 0.0 || k.is_nan() || k < 0.0 {
            continue;
        }
        let (i0, i1) = (x.partition_point(|&v| v < p - k * f), x.partition_point(|&v| v < p + k * f));
        m[i0..i1].iter_mut().for_each(|v| *v = true);
    }
    m
}

/// Robust (Tukey biweight, c = 2.5) Whittaker smooth of `r` at the period `scale`. Points inside
/// `mask` start at weight 0.2: the Le Bail residual is least reliable on the flanks of peaks.
pub fn robust_smooth(x: &[f64], r: &[f64], sigma: &[f64], scale: f64, iters: usize, mask: Option<&[bool]>) -> (Vec<f64>, f64) {
    const C: f64 = 2.5;
    let lam = lambda_for_scale(step_of(x), scale);
    let base: Vec<f64> = (0..r.len()).map(|i| if mask.is_some_and(|m| m[i]) { 0.2 } else { 1.0 }).collect();
    let mut w = base.clone();
    let mut z = r.to_vec();
    for _ in 0..iters {
        z = whittaker(r, &w, lam);
        let next: Vec<f64> = (0..r.len())
            .map(|i| {
                let u = (r[i] - z[i]) / sigma[i].max(1e-12);
                base[i] * if u.abs() < C { (1.0 - (u / C).powi(2)).powi(2) } else { 0.0 } + 1e-6
            })
            .collect();
        let same = next.iter().zip(&w).all(|(a, b)| (a - b).abs() <= 1e-4 + 1e-5 * b.abs());
        w = next;
        if same {
            break;
        }
    }
    (z, lam)
}

/// A broad hump of the residual that is neither a reflection nor the halo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feature {
    pub pos: f64,
    pub height: f64,
    pub fwhm: f64,
}

/// Local maxima of `y` with their height, prominence and width at half prominence in samples,
/// as `scipy.signal.find_peaks` computes them.
fn peaks_of(y: &[f64]) -> Vec<(usize, f64, f64)> {
    let n = y.len();
    let mut out = Vec::new();
    for i in 1..n.saturating_sub(1) {
        if !(y[i] > y[i - 1] && y[i] >= y[i + 1]) {
            continue;
        }
        let (mut left, mut lmin) = (i, y[i]);
        while left > 0 && y[left - 1] <= y[i] {
            left -= 1;
            lmin = lmin.min(y[left]);
        }
        let (mut right, mut rmin) = (i, y[i]);
        while right + 1 < n && y[right + 1] <= y[i] {
            right += 1;
            rmin = rmin.min(y[right]);
        }
        let prominence = y[i] - lmin.max(rmin);
        let level = y[i] - 0.5 * prominence;
        let cross = |dir: isize, stop: usize| -> f64 {
            let mut j = i as isize;
            while j != stop as isize && y[j as usize] > level {
                j += dir;
            }
            let (j, inner) = (j as usize, (j - dir) as usize);
            if y[j] < level && y[inner] != y[j] {
                j as f64 - dir as f64 * (level - y[j]) / (y[inner] - y[j])
            } else {
                j as f64
            }
        };
        out.push((i, prominence, cross(1, right) - cross(-1, left)));
    }
    out
}

/// Localised broad humps in the Bragg-subtracted residual `r` that sit on a much smoother trend
/// (sample-cell or window scattering), highest first, at most three, with the lightly smoothed
/// residual used to place them. Only humps wider than eight times the median Bragg FWHM and
/// narrower than 4° qualify, so neither reflections nor the halo itself are returned.
pub fn broad_features(x: &[f64], r: &[f64], sigma: &[f64], bragg_fwhm: f64, mask: Option<&[bool]>) -> (Vec<Feature>, Vec<f64>) {
    const LIGHT: f64 = 0.3;
    const MIN_WIDTH_FACTOR: f64 = 8.0;
    const MAX_WIDTH: f64 = 4.0;
    const MIN_SIGMA: f64 = 8.0;
    const MAX_PEAKS: usize = 3;
    let step = step_of(x);
    let (light, _) = robust_smooth(x, r, sigma, LIGHT, 10, mask);
    // A plain trend: robust weights at the scale of counting noise would reject the halo itself.
    let trend = whittaker(&light, &vec![1.0; light.len()], lambda_for_scale(step, 2.0 * MAX_WIDTH));
    let hp: Vec<f64> = light.iter().zip(&trend).map(|(a, b)| a - b).collect();
    let centre = median(&hp);
    let noise = (1.4826 * median(&hp.iter().map(|v| (v - centre).abs()).collect::<Vec<_>>())).max(1e-3 * median(sigma));
    let (min_w, max_w) = ((MIN_WIDTH_FACTOR * bragg_fwhm).max(3.0 * step) / step, MAX_WIDTH / step);
    let mut out: Vec<Feature> = peaks_of(&hp)
        .into_iter()
        .filter(|&(i, prominence, width)| hp[i] >= MIN_SIGMA * noise && prominence >= MIN_SIGMA * noise && (min_w..=max_w).contains(&width))
        .map(|(i, _, width)| Feature { pos: x[i], height: hp[i], fwhm: width * step })
        .collect();
    out.sort_by(|a, b| b.height.total_cmp(&a.height));
    out.truncate(MAX_PEAKS);
    (out, light)
}

/// The lightly smoothed residual within two FWHM of each broad feature, the smooth background
/// elsewhere, blended linearly over one more FWHM.
pub fn splice(x: &[f64], smooth: &[f64], light: &[f64], features: &[Feature]) -> Vec<f64> {
    const K: f64 = 2.0;
    let mut out = smooth.to_vec();
    for f in features {
        let (inner, outer) = (K * f.fwhm, (K + 1.0) * f.fwhm);
        for i in 0..x.len() {
            let t = ((outer - (x[i] - f.pos).abs()) / (outer - inner).max(1e-9)).clamp(0.0, 1.0);
            out[i] = (1.0 - t) * out[i] + t * light[i];
        }
    }
    out
}

/// A background cannot lie above the observation: a 0.15° smooth of the observation plus one σ.
pub fn upper_envelope(x: &[f64], yobs: &[f64], sigma: &[f64]) -> Vec<f64> {
    let lam = lambda_for_scale(step_of(x), 0.15);
    whittaker(yobs, &vec![1.0; yobs.len()], lam).iter().zip(sigma).map(|(a, s)| a + s).collect()
}

/// What a background does against the data and the Bragg model.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Diagnostics {
    /// Fraction of peak-free points where the background is above the observation by more than 3σ.
    pub over_subtraction: f64,
    /// Median of (observation − Bragg − background)/σ between the peaks.
    pub under_subtraction: f64,
    pub peak_free_points: usize,
    /// Reflections (2θ, bump in σ) under which the background has a bump the size of a peak: the
    /// curve is taking intensity that belongs to a reflection.
    pub absorbed: Vec<(f64, f64)>,
    pub flags: Vec<String>,
}

impl Diagnostics {
    pub fn passed(&self) -> bool {
        self.flags.is_empty()
    }
}

pub const OVER_SUBTRACTION: f64 = 0.01;

/// Judge `bg`. `bragg` is the calculated pattern without its background; `positions` are the
/// reflections, `mask` the points within 1.5 FWHM of one.
pub fn diagnostics(x: &[f64], yobs: &[f64], sigma: &[f64], bg: &[f64], bragg: &[f64], mask: &[bool], positions: &[f64]) -> Diagnostics {
    let n = x.len();
    let mut free: Vec<usize> = (0..n).filter(|&i| !mask[i]).collect();
    if free.len() < 10 {
        free = (0..n).collect();
    }
    let over = free.iter().filter(|&&i| bg[i] - yobs[i] > 3.0 * sigma[i]).count() as f64 / free.len() as f64;
    let under = median(&free.iter().map(|&i| (yobs[i] - bg[i] - bragg[i]) / sigma[i].max(1e-12)).collect::<Vec<_>>());
    // Noise at background level: σ interpolated between peak-free points, not the σ of a peak top.
    let sig_bg: Vec<f64> = (0..n)
        .map(|i| {
            let k = free.partition_point(|&j| j < i);
            match (k.checked_sub(1).map(|a| free[a]), free.get(k).copied()) {
                (Some(a), Some(b)) if b > a => sigma[a] + (sigma[b] - sigma[a]) * (x[i] - x[a]) / (x[b] - x[a]),
                (Some(a), _) => sigma[a],
                (None, Some(b)) => sigma[b],
                (None, None) => sigma[i],
            }
        })
        .collect();
    let (smooth, _) = robust_smooth(x, bg, &sig_bg, 3.0, 1, None);
    let mut absorbed = Vec::new();
    for &p in positions {
        let j = x.partition_point(|&v| v < p).min(n - 1);
        let bump = (bg[j] - smooth[j]) / sig_bg[j].max(1e-12);
        if bump > 3.0 {
            absorbed.push((p, bump));
        }
    }
    let mut flags = Vec::new();
    if over > OVER_SUBTRACTION {
        flags.push("background above the observation on more than 1 % of the peak-free points (over-subtraction)".to_string());
    }
    if under > 2.0 {
        flags.push("observation above background plus Bragg model between the peaks (under-subtraction)".to_string());
    }
    if !absorbed.is_empty() {
        flags.push(format!("background bump under {} reflection(s): it may absorb Bragg intensity", absorbed.len()));
    }
    absorbed.truncate(20);
    Diagnostics { over_subtraction: over, under_subtraction: under, peak_free_points: free.len(), absorbed, flags }
}

/// Peak-blind baseline of `y` (improved asymmetrically reweighted penalised least squares), with
/// the ten iterations GSAS-II allows.
pub fn iarpls(y: &[f64], lam: f64) -> Vec<f64> {
    const MAX_ITER: usize = 10;
    const TOL: f64 = 1e-3;
    let n = y.len();
    let mut w = vec![1.0; n];
    let mut z = whittaker(y, &w, lam);
    for it in 1..=MAX_ITER + 1 {
        let r: Vec<f64> = y.iter().zip(&z).map(|(a, b)| a - b).collect();
        let neg: Vec<f64> = r.iter().copied().filter(|v| *v < 0.0).collect();
        if neg.len() < 2 {
            break;
        }
        let mean = neg.iter().sum::<f64>() / neg.len() as f64;
        let std = (neg.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (neg.len() - 1) as f64).sqrt().max(f64::MIN_POSITIVE);
        let scale = (it as f64).exp() / std;
        let next: Vec<f64> = r
            .iter()
            .map(|ri| {
                let inner = scale * (ri - 2.0 * std);
                0.5 * (1.0 - inner / (1.0 + inner * inner).sqrt())
            })
            .collect();
        let norm = |v: &[f64]| v.iter().map(|a| a * a).sum::<f64>().sqrt();
        let change = norm(&next.iter().zip(&w).map(|(a, b)| a - b).collect::<Vec<_>>()) / norm(&w).max(f64::MIN_POSITIVE);
        if change < TOL {
            break;
        }
        w = next;
        z = whittaker(y, &w, lam);
    }
    z
}

/// GSAS-II's default log₁₀ λ for its automatic background on `n` points.
pub fn default_log_lambda(n: usize) -> f64 {
    ((10.0 * (n as f64).log10().powf(1.5)).floor() - 9.5).min(100.0) / 10.0
}

/// Least-squares solution of the symmetric positive system `a·c = b`, singular directions left out.
fn solve_symmetric(a: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = b.len();
    // Normalised by the diagonal, as the columns differ by orders of magnitude.
    let scale: Vec<f64> = (0..n).map(|i| if a[i][i] > 0.0 { a[i][i].sqrt() } else { 1.0 }).collect();
    let norm: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| a[i][j] / (scale[i] * scale[j])).collect()).collect();
    let (vals, vecs) = sym_eigen(&norm);
    let top = vals.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    let mut c = vec![0.0; n];
    for (k, &l) in vals.iter().enumerate() {
        if l.abs() <= 1e-12 * top {
            continue;
        }
        let proj: f64 = (0..n).map(|i| vecs[i][k] * b[i] / scale[i]).sum();
        for i in 0..n {
            c[i] += vecs[i][k] * proj / l / scale[i];
        }
    }
    c
}

/// A background fitted to points: its terms, how well it follows them, and the peaks that were
/// dropped because their fitted intensity was not positive.
#[derive(Debug, Clone)]
pub struct PointFit {
    pub background: Background,
    /// RMS misfit over the median of the points.
    pub relative_rmse: f64,
    pub dropped: Vec<BackgroundPeak>,
}

/// Fit `terms` Chebyshev coefficients, and the intensity of each of `peaks` (positions and widths
/// stay), to the values `at` the grid indices `idx`. `x` is the fitted grid: the Chebyshev
/// variable runs over it from end to end, as in the forward model.
pub fn fit_points(x: &[f64], idx: &[usize], at: &[f64], terms: usize, peaks: &[BackgroundPeak], shl: f64) -> Result<PointFit, String> {
    if idx.len() < terms + peaks.len() || terms == 0 {
        return Err(format!("{} background points cannot carry {terms} terms", idx.len()));
    }
    let mut peaks = peaks.to_vec();
    let mut dropped = Vec::new();
    let basis: Vec<Vec<f64>> = (0..terms)
        .map(|n| {
            let mut unit = vec![0.0; terms];
            unit[n] = 1.0;
            let full = chebyshev(&unit, x);
            idx.iter().map(|&i| full[i]).collect()
        })
        .collect();
    loop {
        let mut cols = basis.clone();
        for pk in &peaks {
            let mut full = vec![0.0; x.len()];
            add_peak(x, &mut full, pk.pos, pk.sig.max(0.01), pk.gam.max(0.1), shl, 1.0);
            cols.push(idx.iter().map(|&i| full[i]).collect());
        }
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(p, q)| p * q).sum() };
        let a: Vec<Vec<f64>> = cols.iter().map(|ci| cols.iter().map(|cj| dot(ci, cj)).collect()).collect();
        let b: Vec<f64> = cols.iter().map(|c| dot(c, at)).collect();
        let c = solve_symmetric(&a, &b);
        if let Some(bad) = (0..peaks.len()).rev().find(|&k| !(c[terms + k] > 0.0)) {
            dropped.push(peaks.remove(bad));
            continue;
        }
        let model: Vec<f64> = (0..idx.len()).map(|r| cols.iter().zip(&c).map(|(col, v)| col[r] * v).sum()).collect();
        let rms = (model.iter().zip(at).map(|(m, v)| (m - v).powi(2)).sum::<f64>() / at.len() as f64).sqrt();
        for (pk, v) in peaks.iter_mut().zip(&c[terms..]) {
            pk.int = *v;
        }
        let background = Background { kind: "chebyschev-1".into(), coeffs: c[..terms].to_vec(), peaks };
        return Ok(PointFit { background, relative_rmse: rms / median(at).abs().max(1e-12), dropped });
    }
}

/// Fewest background points of the first estimate.
pub const MIN_POINTS: usize = 54;

/// First background of a pattern, before any phase model: the peak-blind baseline sampled at about
/// a hundred points, fitted by `terms` Chebyshev terms and the intensities of the declared `peaks`.
/// `log_lambda` None takes GSAS-II's default.
pub fn initial(x: &[f64], y: &[f64], terms: usize, log_lambda: Option<f64>, max_relative_rmse: f64, peaks: &[BackgroundPeak], shl: f64) -> Result<PointFit, String> {
    let n = x.len();
    let lam = 10f64.powf(log_lambda.unwrap_or_else(|| default_log_lambda(n))).floor();
    let base = iarpls(y, lam);
    let stride = (n / 100).max(1);
    let idx: Vec<usize> = (0..n).step_by(stride).collect();
    if idx.len() < MIN_POINTS {
        return Err(format!("only {} background points, fewer than {MIN_POINTS}", idx.len()));
    }
    let at: Vec<f64> = idx.iter().map(|&i| base[i]).collect();
    let mut fit = fit_points(x, &idx, &at, terms.min(idx.len() / 2), peaks, shl)?;
    // A pattern whose background was taken off has a baseline near zero: the miss is then
    // measured against a twentieth of the pattern's height instead.
    let height = y.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - y.iter().cloned().fold(f64::INFINITY, f64::min);
    let level = median(&at).abs();
    if level < 0.05 * height {
        fit.relative_rmse *= level.max(1e-12) / (0.05 * height);
    }
    if !(fit.relative_rmse <= max_relative_rmse) {
        return Err(format!("the background fit misses its points by {:.4} (relative), more than {max_relative_rmse}", fit.relative_rmse));
    }
    Ok(fit)
}

/// FWHM (degrees) of a pseudo-Voigt with Gaussian variance `sig` (centidegrees²) and Lorentzian
/// width `gam` (centidegrees).
pub fn fwhm(sig: f64, gam: f64) -> f64 {
    let g = (8.0 * std::f64::consts::LN_2 * sig).max(0.0).sqrt() / 100.0;
    let l = gam.max(0.0) / 100.0;
    0.5346 * l + (0.2166 * l * l + g * g).sqrt()
}

/// What the Bragg-aware update needs to know of the pattern.
pub struct Pattern<'a> {
    pub x: &'a [f64],
    pub yobs: &'a [f64],
    pub sigma: &'a [f64],
    /// Calculated pattern of the Le Bail model without its background.
    pub bragg: &'a [f64],
    /// Reflection positions and their FWHM, degrees.
    pub positions: &'a [f64],
    pub fwhm: &'a [f64],
    pub shl: f64,
}

/// Settings of the update (the lab script's `profile.sample_lebail` step).
#[derive(Debug, Clone, Copy)]
pub struct UpdateOpts {
    pub terms: usize,
    /// Cutoff period of the smooth, degrees.
    pub smooth: f64,
    /// Half width of the reflection mask in FWHM.
    pub mask_fwhm: f64,
    /// Turn broad humps into background peaks.
    pub auto_peaks: bool,
    pub max_relative_rmse: f64,
}

impl Default for UpdateOpts {
    fn default() -> Self {
        UpdateOpts { terms: 36, smooth: 1.2, mask_fwhm: 1.5, auto_peaks: true, max_relative_rmse: 0.02 }
    }
}

/// A proposed background and how it compares with the old one.
#[derive(Debug, Clone)]
pub struct Update {
    pub background: Background,
    pub curve: Vec<f64>,
    pub mean_change: f64,
    pub max_change: f64,
    pub features: Vec<Feature>,
    pub diagnostics: Diagnostics,
}

/// One Bragg-aware update: observation minus the Le Bail Bragg model, smoothed robustly, humps
/// spliced in, clipped to the upper envelope of the data, and fitted by Chebyshev terms and
/// background peaks. `declared` are peaks the user named; `old` is the background curve in use.
/// Whether the result is adopted is the caller's decision (it has to improve the Le Bail fit).
pub fn update(p: &Pattern, old: &[f64], declared: &[BackgroundPeak], o: &UpdateOpts) -> Result<Update, String> {
    let n = p.x.len();
    let residual: Vec<f64> = p.yobs.iter().zip(p.bragg).map(|(y, b)| y - b).collect();
    let mask = bragg_mask(p.x, p.positions, p.fwhm, o.mask_fwhm);
    let (mut curve, _) = robust_smooth(p.x, &residual, p.sigma, o.smooth, 10, Some(&mask));
    let median_fwhm = if p.fwhm.is_empty() { 0.1 } else { median(p.fwhm) };
    let (found, light) = broad_features(p.x, &residual, p.sigma, median_fwhm, Some(&mask));
    let declared_features: Vec<Feature> = declared.iter().map(|d| Feature { pos: d.pos, height: 0.0, fwhm: fwhm(d.sig, d.gam) }).collect();
    let found: Vec<Feature> = match o.auto_peaks {
        true => found.into_iter().filter(|f| declared_features.iter().all(|d| (f.pos - d.pos).abs() > d.fwhm)).collect(),
        false => Vec::new(),
    };
    let mut all = declared_features.clone();
    all.extend(found.iter().cloned());
    curve = splice(p.x, &curve, &light, &all);
    let envelope = upper_envelope(p.x, p.yobs, p.sigma);
    curve.iter_mut().zip(&envelope).for_each(|(c, e)| *c = c.min(*e));
    let mut peaks = declared.to_vec();
    // A hump as a Lorentzian of its measured width; the fit sets its intensity.
    peaks.extend(found.iter().map(|f| BackgroundPeak { pos: f.pos, int: f.height * 1.6 * 100.0 * f.fwhm, sig: 1.0, gam: 100.0 * f.fwhm }));
    let stride = (n / 600).max(1);
    let idx: Vec<usize> = (0..n).step_by(stride).collect();
    let mut fit = None;
    let mut fitted = Vec::new();
    // Chebyshev ringing can still poke above the data: push those points down and fit again.
    for _ in 0..4 {
        let at: Vec<f64> = idx.iter().map(|&i| curve[i]).collect();
        let f = fit_points(p.x, &idx, &at, o.terms, &peaks, p.shl)?;
        fitted = chebyshev(&f.background.coeffs, p.x);
        for pk in &f.background.peaks {
            add_peak(p.x, &mut fitted, pk.pos, pk.sig.max(0.01), pk.gam.max(0.1), p.shl, pk.int.max(0.1));
        }
        let over: Vec<bool> = (0..n).map(|i| fitted[i] - envelope[i] > 0.5 * p.sigma[i]).collect();
        let share = over.iter().filter(|v| **v).count() as f64 / n as f64;
        fit = Some(f);
        if share < 0.002 {
            break;
        }
        for i in 0..n {
            if over[i] {
                curve[i] -= fitted[i] - envelope[i];
            }
        }
    }
    let fit = fit.expect("the loop ran");
    if !(fit.relative_rmse <= o.max_relative_rmse) {
        return Err(format!("the background fit misses its points by {:.4} (relative), more than {}", fit.relative_rmse, o.max_relative_rmse));
    }
    let change: Vec<f64> = fitted.iter().zip(old).map(|(a, b)| a - b).collect();
    Ok(Update {
        diagnostics: diagnostics(p.x, p.yobs, p.sigma, &fitted, p.bragg, &mask, p.positions),
        mean_change: change.iter().sum::<f64>() / n as f64,
        max_change: change.iter().fold(0.0, |m, v| m.max(v.abs())),
        background: fit.background,
        curve: fitted,
        features: found,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic standard normal numbers.
    struct Noise(u64);

    impl Noise {
        fn uniform(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        }

        fn normal(&mut self) -> f64 {
            (-2.0 * self.uniform().ln()).sqrt() * (2.0 * std::f64::consts::PI * self.uniform()).cos()
        }
    }

    struct Synthetic {
        x: Vec<f64>,
        y: Vec<f64>,
        sig: Vec<f64>,
        bg: Vec<f64>,
        bragg: Vec<f64>,
        pos: Vec<f64>,
        fw: Vec<f64>,
    }

    /// A silica-like halo at 22°, a cell hump at 5.7° and dense narrow reflections on the halo
    /// (the lab script `tests/test_background.py`).
    fn synthetic() -> Synthetic {
        let mut rng = Noise(20261128);
        let x: Vec<f64> = (0..).map(|i| 3.0 + 0.026 * i as f64).take_while(|v| *v < 60.0).collect();
        let gauss = |v: f64, c: f64, s: f64| (-0.5 * ((v - c) / s).powi(2)).exp();
        let bg: Vec<f64> = x.iter().map(|&v| 400.0 + 450.0 * gauss(v, 22.5, 3.6) - 2.0 * (v - 3.0) + 35.0 * gauss(v, 5.7, 0.35)).collect();
        let mut pos: Vec<f64> = (0..).map(|i| 18.0 + 0.45 * i as f64).take_while(|v| *v < 30.0).collect();
        pos.extend([33.1, 40.2, 44.0, 47.5]);
        let fwhm = 0.07;
        let lorentz = |v: f64, p: f64| 2500.0 * fwhm / std::f64::consts::PI * (0.5 * fwhm) / ((v - p).powi(2) + (0.5 * fwhm).powi(2));
        let bragg: Vec<f64> = x.iter().map(|&v| pos.iter().map(|&p| lorentz(v, p)).sum()).collect();
        // The in-situ series has normalised counts: σ of 2 to 4 on about 500.
        let sig: Vec<f64> = bg.iter().zip(&bragg).map(|(a, b)| 0.15 * (a + b).sqrt()).collect();
        let y: Vec<f64> = (0..x.len()).map(|i| bg[i] + bragg[i] + sig[i] * rng.normal()).collect();
        let fw = vec![fwhm; pos.len()];
        Synthetic { x, y, sig, bg, bragg, pos, fw }
    }

    #[test]
    fn lambda_matches_the_cutoff_period() {
        let lam = lambda_for_scale(0.02, 1.2);
        assert!((2.0 * std::f64::consts::PI * lam.powf(0.25) * 0.02 / 1.2 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn whittaker_solves_its_normal_equations() {
        let mut rng = Noise(7);
        let y: Vec<f64> = (0..40).map(|i| (i as f64 * 0.3).sin() + 0.2 * rng.normal()).collect();
        let w: Vec<f64> = (0..40).map(|i| 0.5 + (i % 3) as f64).collect();
        let lam = 12.5;
        let z = whittaker(&y, &w, lam);
        // (W + λ DᵀD) z = W y, written out row by row.
        let d2 = |v: &[f64], k: usize| v[k] - 2.0 * v[k + 1] + v[k + 2];
        for i in 0..40 {
            let mut lhs = w[i] * z[i];
            for k in i.saturating_sub(2)..=i.min(37) {
                lhs += lam * d2(&z, k) * [1.0, -2.0, 1.0][i - k];
            }
            assert!((lhs - w[i] * y[i]).abs() < 1e-9, "row {i}: {lhs} vs {}", w[i] * y[i]);
        }
        // A straight line has no second difference: the smoother returns it.
        let line: Vec<f64> = (0..40).map(|i| 3.0 + 0.5 * i as f64).collect();
        assert!(whittaker(&line, &w, 1e6).iter().zip(&line).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn bragg_aware_background_recovers_the_halo_under_dense_peaks() {
        let s = synthetic();
        let r: Vec<f64> = s.y.iter().zip(&s.bragg).map(|(a, b)| a - b).collect();
        let mask = bragg_mask(&s.x, &s.pos, &s.fw, 1.5);
        let (curve, _) = robust_smooth(&s.x, &r, &s.sig, 1.2, 10, Some(&mask));
        let (features, light) = broad_features(&s.x, &r, &s.sig, 0.07, Some(&mask));
        let curve = splice(&s.x, &curve, &light, &features);
        let rms = (curve.iter().zip(&s.bg).zip(&s.sig).map(|((c, b), e)| ((c - b) / e).powi(2)).sum::<f64>() / s.x.len() as f64).sqrt();
        let halo: Vec<usize> = (0..s.x.len()).filter(|&i| s.x[i] > 18.0 && s.x[i] < 30.0).collect();
        let bias = halo.iter().map(|&i| curve[i] - s.bg[i]).sum::<f64>() / halo.len() as f64;
        println!("rms {rms:.3} σ, bias on the halo {bias:.3}");
        assert!(rms < 1.0 && bias.abs() < 2.0);
        // Why the update exists: a smoother on the raw pattern, with no Bragg model, is pulled by
        // the peaks and misses the halo top by more than one σ on average.
        let (raw, _) = robust_smooth(&s.x, &s.y, &s.sig, 1.2, 10, None);
        let blind = halo.iter().map(|&i| (raw[i] - s.bg[i]).abs() / s.sig[i]).sum::<f64>() / halo.len() as f64;
        println!("peak-blind smooth is {blind:.2} σ off on the halo");
        assert!(blind > 1.0);
    }

    #[test]
    fn broad_feature_is_found_at_the_cell_hump_only() {
        let s = synthetic();
        let r: Vec<f64> = s.y.iter().zip(&s.bragg).map(|(a, b)| a - b).collect();
        let (features, _) = broad_features(&s.x, &r, &s.sig, 0.07, Some(&bragg_mask(&s.x, &s.pos, &s.fw, 1.5)));
        println!("{features:?}");
        assert_eq!(features.len(), 1);
        assert!((features[0].pos - 5.7).abs() < 0.15 && features[0].fwhm > 0.4 && features[0].fwhm < 1.4);
    }

    #[test]
    fn diagnostics_flag_over_and_under_subtraction_and_a_bump_under_a_reflection() {
        let s = synthetic();
        let mask = bragg_mask(&s.x, &s.pos, &s.fw, 1.5);
        let check = |bg: &[f64]| diagnostics(&s.x, &s.y, &s.sig, bg, &s.bragg, &mask, &s.pos);
        let good = check(&s.bg);
        assert!(good.passed(), "{:?}", good.flags);
        let high = check(&s.bg.iter().zip(&s.sig).map(|(b, e)| b + 8.0 * e).collect::<Vec<_>>());
        assert!(high.over_subtraction > 0.5 && !high.passed());
        let low = check(&s.bg.iter().zip(&s.sig).map(|(b, e)| b - 5.0 * e).collect::<Vec<_>>());
        assert!(low.under_subtraction > 2.0 && !low.passed());
        let stolen: Vec<f64> = s.bg.iter().zip(&s.x).map(|(b, v)| b + 100.0 * (-0.5 * ((v - 40.2) / 0.08).powi(2)).exp()).collect();
        let rep = check(&stolen);
        println!("{:?}", rep.flags);
        assert!(rep.absorbed.iter().any(|(p, _)| (p - 40.2).abs() < 0.01));
    }

    #[test]
    fn splice_only_changes_the_window_of_the_feature() {
        let x: Vec<f64> = (0..=1000).map(|i| i as f64 * 0.01).collect();
        let out = splice(&x, &vec![0.0; 1001], &vec![1.0; 1001], &[Feature { pos: 5.0, height: 1.0, fwhm: 0.5 }]);
        assert!(x.iter().zip(&out).filter(|(v, _)| (*v - 5.0).abs() < 1.0).all(|(_, o)| (*o - 1.0).abs() < 1e-12));
        assert!(x.iter().zip(&out).filter(|(v, _)| (*v - 5.0).abs() > 1.5).all(|(_, o)| *o == 0.0));
    }

    /// The whole update on the synthetic pattern, from a background that is only a constant: the
    /// Chebyshev terms and one background peak follow the true background, and the checks pass.
    #[test]
    fn update_fits_chebyshev_terms_and_a_peak_for_the_hump() {
        let s = synthetic();
        let p = Pattern { x: &s.x, yobs: &s.y, sigma: &s.sig, bragg: &s.bragg, positions: &s.pos, fwhm: &s.fw, shl: 0.002 };
        let old = vec![500.0; s.x.len()];
        let u = update(&p, &old, &[], &UpdateOpts::default()).unwrap();
        let rms = (u.curve.iter().zip(&s.bg).zip(&s.sig).map(|((c, b), e)| ((c - b) / e).powi(2)).sum::<f64>() / s.x.len() as f64).sqrt();
        println!("rms {rms:.3} σ, {} peak(s) {:?}, flags {:?}", u.background.peaks.len(), u.background.peaks, u.diagnostics.flags);
        assert_eq!(u.background.coeffs.len(), 36);
        assert_eq!(u.background.peaks.len(), 1);
        assert!((u.background.peaks[0].pos - 5.7).abs() < 0.15 && u.background.peaks[0].int > 0.0);
        assert!(rms < 2.0 && u.diagnostics.passed() && u.max_change > 100.0);
        // The same call on a pattern with too few points for its terms is an error.
        let few = Pattern { x: &s.x[..30], yobs: &s.y[..30], sigma: &s.sig[..30], bragg: &s.bragg[..30], positions: &[], fwhm: &[], shl: 0.002 };
        assert!(update(&few, &old[..30], &[], &UpdateOpts::default()).unwrap_err().contains("cannot carry"));
    }

    /// The first estimate on the same pattern, with no phase model: near the true background away
    /// from the dense peaks, and an error when the pattern is too short.
    #[test]
    fn initial_estimate_follows_the_baseline() {
        let s = synthetic();
        let fit = initial(&s.x, &s.y, 36, None, 0.01, &[], 0.002).unwrap();
        let curve = chebyshev(&fit.background.coeffs, &s.x);
        let away: Vec<usize> = (0..s.x.len()).filter(|&i| s.x[i] > 34.0 && s.x[i] < 58.0).collect();
        let off = away.iter().map(|&i| (curve[i] - s.bg[i]).abs() / s.bg[i]).fold(0.0, f64::max);
        println!("relative RMSE {:.5}, largest relative difference away from the halo {off:.4}", fit.relative_rmse);
        assert!(off < 0.03);
        assert_eq!(default_log_lambda(3251), 5.55);
        let e = initial(&s.x[..40], &s.y[..40], 36, None, 0.01, &[], 0.002).unwrap_err();
        println!("{e}");
        assert!(e.contains("fewer than 54"));
        // The same pattern with its background taken off: a baseline near zero is still a fit.
        let flat: Vec<f64> = s.y.iter().zip(&s.bg).map(|(y, b)| y - b).collect();
        let fit = initial(&s.x, &flat, 36, None, 0.01, &[], 0.002).unwrap();
        let top = flat.iter().cloned().fold(0.0, f64::max);
        let curve = chebyshev(&fit.background.coeffs, &s.x);
        println!("flat: relative RMSE {:.5}, largest |background| {:.2} of a top of {top:.0}", fit.relative_rmse, curve.iter().fold(0.0f64, |m, v| m.max(v.abs())));
        // It rises a little where the peaks are dense; it stays far below them.
        assert!(curve.iter().all(|v| v.abs() < 0.1 * top));
    }
}
