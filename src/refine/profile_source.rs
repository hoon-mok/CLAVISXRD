// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The seed values, the 19-step schedule with its forbidden pairs, the usability filters, the
// robust subset and the subtraction of fixed sample broadening follow the lab's GSAS-II driver script 0.2.0
// (`schedule.py`, `physics.py`, `steps.py`, `backend/gsas.py`; J. Mok and co-workers).

//! A profile for a sample measured without a LaB6 standard: U, V, W, X and Y are seeded from the
//! widths of the sample's own peaks, refined in Le Bail mode in a fixed order, and then held for
//! the structure stages. Such a profile contains the sample's broadening; it describes this
//! pattern and is not an instrument calibration.

use serde::Serialize;

use crate::pattern::add_peak;
use crate::refine::engine::{Engine, StageOpts};
use crate::refine::forward::background;
use crate::refine::gates::widths_positive;
use crate::refine::lsq::{hessian_lsq, Controls, Observed, Problem};
use crate::refine::model::{InstrumentParams, Project};
use crate::refine::nnls::solve;

/// Blocks that may never be refined in one least-squares call: they describe the same feature
/// of a peak and the fit cannot tell them apart.
pub const FORBIDDEN_PAIRS: [(&str, &str); 4] = [("Zero", "SH/L"), ("U", "V"), ("W", "V"), ("X", "Y")];

/// The order in which the profile terms are introduced; one row is one call.
pub const SCHEDULE: [&[&str]; 19] = [
    &["Zero"],
    &["W"],
    &["Zero", "W"],
    &["X"],
    &["W", "X"],
    &["Zero", "W", "X"],
    &["U"],
    &["W", "U"],
    &["U", "X"],
    &["W", "U", "X"],
    &["Zero", "W", "U", "X"],
    &["Y"],
    &["W", "U", "Y"],
    &["Zero", "W", "U", "Y"],
    &["V"],
    &["V", "X"],
    &["Zero", "V", "X"],
    &["V", "Y"],
    &["Zero", "V", "Y"],
];

/// Refuse a stage that frees a forbidden pair.
pub fn check_combination(blocks: &[String]) -> Result<(), String> {
    let has = |k: &str| blocks.iter().any(|b| b == k);
    let bad: Vec<String> = FORBIDDEN_PAIRS.iter().filter(|(a, b)| has(a) && has(b)).map(|(a, b)| format!("{a}+{b}")).collect();
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("forbidden simultaneous refinement: {}", bad.join(", ")))
    }
}

/// Numerical start values of U, V, W, X, Y for a pattern of step `step` (degrees): wide enough to
/// be resolved on the grid, positive over any range.
pub fn seed(step: f64) -> [f64; 5] {
    let w = ((2.5 * step * 100.0).powi(2) / (8.0 * std::f64::consts::LN_2)).max(0.4);
    [1.0, -0.1, w, (50.0 * step).max(0.3), 1.0]
}

fn tan_theta(tth: f64) -> f64 {
    (tth / 2.0).to_radians().tan()
}

/// U, V, W from σ² = U tan²θ + V tanθ + W and X, Y from γ = X/cosθ + Y tanθ by least squares over
/// single-peak widths. V may come out negative; nothing is clamped.
pub fn least_squares_uvwxy(tth: &[f64], sig2: &[f64], gam: &[f64]) -> Option<[f64; 5]> {
    let fit = |rows: Vec<Vec<f64>>, y: &[f64]| -> Option<Vec<f64>> {
        let m = rows[0].len();
        let a = (0..m).map(|i| (0..m).map(|j| rows.iter().map(|r| r[i] * r[j]).sum()).collect()).collect();
        solve(a, (0..m).map(|i| rows.iter().zip(y).map(|(r, v)| r[i] * v).sum()).collect())
    };
    let uvw = fit(tth.iter().map(|&t| vec![tan_theta(t).powi(2), tan_theta(t), 1.0]).collect(), sig2)?;
    let xy = fit(tth.iter().map(|&t| vec![1.0 / (t / 2.0).to_radians().cos(), tan_theta(t)]).collect(), gam)?;
    Some([uvw[0], uvw[1], uvw[2], xy[0], xy[1]])
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    match s.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => s[n / 2],
        n => 0.5 * (s[n / 2 - 1] + s[n / 2]),
    }
}

/// One fitted peak: position (degrees), integrated intensity, σ² (centidegrees²), γ (centidegrees).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PeakFit {
    pub pos: f64,
    pub area: f64,
    pub sig: f64,
    pub gam: f64,
}

/// Fits usable for a width seed: positive area and widths, position within one FWHM of the pick,
/// and widths within ten times the median (overlapped and runaway fits removed).
pub fn usable_single_peaks(fits: &[PeakFit], picks: &[f64], fwhm: &[f64]) -> Vec<bool> {
    let mut ok: Vec<bool> = (0..fits.len())
        .map(|i| {
            let f = &fits[i];
            f.pos.is_finite() && f.sig.is_finite() && f.gam.is_finite() && f.area > 0.0 && f.sig > 0.0 && f.gam > 0.0 && (f.pos - picks[i]).abs() < fwhm[i]
        })
        .collect();
    if ok.iter().filter(|v| **v).count() >= 3 {
        let kept = |get: fn(&PeakFit) -> f64| median(&fits.iter().zip(&ok).filter(|(_, k)| **k).map(|(f, _)| get(f)).collect::<Vec<_>>());
        let (ms, mg) = (kept(|f| f.sig), kept(|f| f.gam));
        for (k, f) in ok.iter_mut().zip(fits) {
            *k &= f.sig < 10.0 * ms && f.gam < 10.0 * mg;
        }
    }
    ok
}

/// Drop peaks whose width is more than three scaled median deviations from the U..Y fit (two
/// passes).
pub fn robust_width_subset(tth: &[f64], sig2: &[f64], gam: &[f64]) -> Vec<bool> {
    let n = tth.len();
    let mut keep = vec![true; n];
    for _ in 0..2 {
        let idx: Vec<usize> = (0..n).filter(|&i| keep[i]).collect();
        if idx.len() < 6 {
            break;
        }
        let pick = |v: &[f64]| idx.iter().map(|&i| v[i]).collect::<Vec<_>>();
        let Some(f) = least_squares_uvwxy(&pick(tth), &pick(sig2), &pick(gam)) else { break };
        let model = |t: f64| (f[0] * tan_theta(t).powi(2) + f[1] * tan_theta(t) + f[2], f[3] / (t / 2.0).to_radians().cos() + f[4] * tan_theta(t));
        let mut next = keep.clone();
        for (data, part) in [(sig2, 0), (gam, 1)] {
            let res: Vec<f64> = (0..n).map(|i| data[i] - if part == 0 { model(tth[i]).0 } else { model(tth[i]).1 }).collect();
            let r = pick(&res);
            let centre = median(&r);
            let mad = median(&r.iter().map(|v| (v - centre).abs()).collect::<Vec<_>>()).max(1e-12);
            for i in 0..n {
                next[i] &= (res[i] - centre).abs() <= 3.0 * 1.4826 * mad;
            }
        }
        if next == keep {
            break;
        }
        keep = next;
    }
    keep
}

/// Remove the fixed isotropic size and strain of a phase from total widths (GSAS-II
/// `GetSampleSigGam`, constant wavelength, centidegrees).
pub fn subtract_fixed_broadening(uvwxy: [f64; 5], lam: f64, size: (f64, f64), strain: (f64, f64)) -> [f64; 5] {
    let aa = 1.8 * lam / (std::f64::consts::PI * size.0);
    let bb = 0.018 * strain.0 / std::f64::consts::PI;
    let fac = 8.0 * std::f64::consts::LN_2;
    let (gs, gm) = ((1.0 - size.1).powi(2), (1.0 - strain.1).powi(2));
    let [u, v, w, x, y] = uvwxy;
    [u - (aa * aa * gs + bb * bb * gm) / fac, v, w - aa * aa * gs / fac, x - aa * size.1, y - bb * strain.1]
}

/// Local maxima at least one standard deviation of the pattern high, without those that have a
/// neighbour within two FWHM further up in angle, strongest first (GSAS-II's automatic peak search).
pub fn auto_search(x: &[f64], y: &[f64], fwhm: &dyn Fn(f64) -> f64) -> Vec<(f64, f64)> {
    let n = y.len();
    let mean = y.iter().sum::<f64>() / n as f64;
    let std = (y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    let mut refs: Vec<(f64, f64)> = (1..n.saturating_sub(1)).filter(|&i| y[i] >= std && y[i] > y[i - 1] && y[i] > y[i + 1]).map(|i| (x[i], y[i])).collect();
    let mut i = 0;
    while i < refs.len() {
        if refs[i + 1..].iter().any(|r| (r.0 - refs[i].0).abs() < 2.0 * fwhm(refs[i].0)) {
            refs.remove(i);
        } else {
            i += 1;
        }
    }
    refs.sort_by(|a, b| b.1.total_cmp(&a.1));
    refs
}

/// One peak on its own stretch of the pattern, over a fixed background.
struct PeakProblem<'a> {
    x: &'a [f64],
    y: &'a [f64],
    w: &'a [f64],
    bkg: &'a [f64],
    shl: f64,
    /// pos, area, sig, gam.
    value: [f64; 4],
    free: Vec<usize>,
}

impl PeakProblem<'_> {
    fn model(&self, v: &[f64; 4]) -> Vec<f64> {
        let mut y = self.bkg.to_vec();
        add_peak(self.x, &mut y, v[0], v[2].max(1e-3), v[3].max(1e-3), self.shl, v[1]);
        y
    }

    fn at(&self, x: &[f64]) -> [f64; 4] {
        let mut v = self.value;
        self.free.iter().zip(x).for_each(|(&k, a)| v[k] = *a);
        v
    }
}

impl Problem for PeakProblem<'_> {
    type Eval = ();

    fn eval(&mut self, x: &[f64]) -> Result<(f64, ()), String> {
        let m = self.model(&self.at(x));
        let chisq: f64 = m.iter().zip(self.y).zip(self.w).map(|((m, y), w)| w * (y - m).powi(2)).sum();
        if chisq.is_finite() {
            Ok((chisq, ()))
        } else {
            Err("peak fit is not finite".into())
        }
    }

    fn normal(&mut self, x: &[f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
        let v = self.at(x);
        let base = self.model(&v);
        let cols: Vec<Vec<f64>> = self
            .free
            .iter()
            .map(|&k| {
                let d = if k == 0 { 1e-5 } else { 1e-5 * v[k].abs().max(1e-6) };
                let (mut up, mut down) = (v, v);
                up[k] += d;
                down[k] -= d;
                self.model(&up).iter().zip(self.model(&down)).map(|(a, b)| (a - b) / (2.0 * d)).collect()
            })
            .collect();
        let r: Vec<f64> = (0..base.len()).map(|i| self.w[i] * (self.y[i] - base[i])).collect();
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(p, q)| p * q).sum() };
        let yvec = cols.iter().map(|c| dot(c, &r)).collect();
        let amat = cols.iter().map(|a| cols.iter().map(|b| a.iter().zip(b).zip(self.w).map(|((p, q), w)| p * q * w).sum()).collect()).collect();
        Ok((yvec, amat))
    }
}

/// Full width at half maximum (degrees) of the peak at grid index `j` of `above`, the pattern over
/// its background, read off the data.
pub fn measured_fwhm(x: &[f64], above: &[f64], j: usize) -> Option<f64> {
    let half = 0.5 * above[j];
    let edge = |dir: isize| -> Option<f64> {
        let mut k = j as isize;
        while (0..above.len() as isize).contains(&(k + dir)) && above[k as usize] > half {
            k += dir;
        }
        let (k, inner) = (k as usize, (k - dir) as usize);
        (above[k] <= half && above[inner] > above[k]).then(|| x[k] + (x[inner] - x[k]) * (half - above[k]) / (above[inner] - above[k]))
    };
    Some(edge(1)? - edge(-1)?).filter(|w| *w > 0.0)
}

/// Fit one peak picked at `pos`, of full width `fw` (degrees) in the data, on the points between
/// `lo` and `hi`, in three steps: position and intensity, then σ², then γ. None when a step does
/// not converge.
pub fn fit_peak(obs: &Observed, bkg: &[f64], shl: f64, pos: f64, fw: f64, (lo, hi): (f64, f64)) -> Option<PeakFit> {
    let (i0, i1) = (obs.x.partition_point(|&v| v < lo), obs.x.partition_point(|&v| v < hi));
    if i1 < i0 + 8 {
        return None;
    }
    let j = obs.x.partition_point(|&v| v < pos).min(obs.x.len() - 1);
    // Half Gaussian, half Lorentzian to start with; the area of a peak is about 1.3 × height × FWHM.
    let (sig, gam) = ((60.0 * fw / 2.355).powi(2), 60.0 * fw);
    let area = (obs.y[j] - bkg[j]).max(1.0) * 100.0 * fw * 1.3;
    let mut p = PeakProblem { x: &obs.x[i0..i1], y: &obs.y[i0..i1], w: &obs.w[i0..i1], bkg: &bkg[i0..i1], shl, value: [pos, area, sig, gam], free: vec![] };
    let names: Vec<String> = ["pos", "area", "sig", "gam"].map(String::from).to_vec();
    for free in [vec![0, 1], vec![0, 1, 2], vec![0, 1, 2, 3]] {
        p.free = free.clone();
        let x0 = free.iter().map(|&k| p.value[k]).collect();
        let labels: Vec<String> = free.iter().map(|&k| names[k].clone()).collect();
        let out = hessian_lsq(&mut p, x0, &labels, &Controls { max_cyc: 30, ..Controls::default() }).ok()?;
        if out.aborted {
            return None;
        }
        p.value = p.at(&out.x);
    }
    Some(PeakFit { pos: p.value[0], area: p.value[1], sig: p.value[2], gam: p.value[3] })
}

/// How the width seed went.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SeedLog {
    pub picked: usize,
    pub usable: usize,
    pub robust: usize,
    /// U, V, W, X, Y of the total widths, and after the fixed sample broadening is taken off.
    pub total: Option<[f64; 5]>,
    pub adopted: Option<[f64; 5]>,
    /// Why the previous values were kept.
    pub kept: Option<String>,
}

fn set_uvwxy(i: &mut InstrumentParams, v: [f64; 5]) {
    (i.u, i.v, i.w, i.x, i.y) = (v[0], v[1], v[2], v[3], v[4]);
}

/// Seed U, V, W, X and Y of `project` from single-peak fits of the twenty strongest separate
/// peaks, with the fixed size and strain of the first phase taken off. The project keeps its
/// values when fewer than six usable peaks remain or the result is not positive over the range.
pub fn width_seed(project: &mut Project, obs: &Observed) -> Result<SeedLog, String> {
    const MAX_PEAKS: usize = 20;
    const MIN_PEAKS: usize = 6;
    let h = &project.histogram;
    if h.instrument.tof.is_some() {
        return Err("a sample-derived profile needs a constant-wavelength pattern".into());
    }
    let first = project.phases.first().ok_or("no phase")?;
    let widths = |pos: f64| crate::refine::forward::sig_gam(h, first, pos);
    let fwhm_at = |pos: f64| {
        let (s, g) = widths(pos);
        crate::refine::background::fwhm(s, g)
    };
    let bkg = {
        let mut b = background(&h.background.coeffs, &obs.x);
        for pk in &h.background.peaks {
            add_peak(&obs.x, &mut b, pk.pos, pk.sig.max(0.01), pk.gam.max(0.1), h.instrument.shl, pk.int.max(0.1));
        }
        b
    };
    let above: Vec<f64> = obs.y.iter().zip(&bkg).map(|(y, b)| y - b).collect();
    let mut picks = auto_search(&obs.x, &above, &fwhm_at);
    picks.truncate(MAX_PEAKS);
    picks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut log = SeedLog { picked: picks.len(), ..SeedLog::default() };
    if picks.len() < MIN_PEAKS {
        log.kept = Some(format!("only {} peaks found, fewer than {MIN_PEAKS}", picks.len()));
        return Ok(log);
    }
    let shl = h.instrument.shl;
    let mut fits = Vec::new();
    let (mut at, mut fw) = (Vec::new(), Vec::new());
    for (n, &(pos, _)) in picks.iter().enumerate() {
        let j = obs.x.partition_point(|&v| v < pos).min(obs.x.len() - 1);
        let Some(width) = measured_fwhm(&obs.x, &above, j) else { continue };
        // Four widths to each side, and never past the middle to the next picked peak.
        let lo = (pos - 4.0 * width).max(if n > 0 { 0.5 * (pos + picks[n - 1].0) } else { f64::NEG_INFINITY });
        let hi = (pos + 4.0 * width).min(picks.get(n + 1).map_or(f64::INFINITY, |next| 0.5 * (pos + next.0)));
        if let Some(f) = fit_peak(obs, &bkg, shl, pos, width, (lo, hi)) {
            fits.push(f);
            at.push(pos);
            fw.push(width);
        }
    }
    let ok = usable_single_peaks(&fits, &at, &fw);
    let good: Vec<PeakFit> = fits.iter().zip(&ok).filter(|(_, k)| **k).map(|(f, _)| *f).collect();
    log.usable = good.len();
    let col = |get: fn(&PeakFit) -> f64| good.iter().map(get).collect::<Vec<_>>();
    let (tth, sig2, gam) = (col(|f| f.pos), col(|f| f.sig), col(|f| f.gam));
    let keep = if good.len() >= MIN_PEAKS { robust_width_subset(&tth, &sig2, &gam) } else { vec![false; good.len()] };
    log.robust = keep.iter().filter(|k| **k).count();
    if log.robust < MIN_PEAKS {
        log.kept = Some(format!("only {} usable peak widths, fewer than {MIN_PEAKS}", log.robust));
        return Ok(log);
    }
    let sub = |v: &[f64]| v.iter().zip(&keep).filter(|(_, k)| **k).map(|(v, _)| *v).collect::<Vec<_>>();
    let Some(total) = least_squares_uvwxy(&sub(&tth), &sub(&sig2), &sub(&gam)) else {
        log.kept = Some("the width fit is singular".into());
        return Ok(log);
    };
    log.total = Some(total);
    let seeded = subtract_fixed_broadening(total, h.instrument.lam, (first.size.value, first.size.mix), (first.mustrain.value, first.mustrain.mix));
    let mut trial = project.clone();
    set_uvwxy(&mut trial.histogram.instrument, seeded);
    match widths_positive(&trial) {
        Ok(()) => {
            *project = trial;
            log.adopted = Some(seeded);
        }
        Err(r) => log.kept = Some(r.message),
    }
    Ok(log)
}

/// Prepare a project for a sample-derived profile: the numerical seed widths, and in every phase
/// a crystallite size of 1 µm and a microstrain of 1000 with no Lorentzian part, which stay fixed.
pub fn start_sample_profile(project: &mut Project, step: f64) {
    set_uvwxy(&mut project.histogram.instrument, seed(step));
    for ph in &mut project.phases {
        (ph.size.value, ph.size.mix) = (1.0, 0.0);
        (ph.mustrain.value, ph.mustrain.mix) = (1000.0, 0.0);
    }
}

/// The 19 profile stages in Le Bail mode, each at most six calls, split and rejoined when it does
/// not settle. Returns how many of them settled.
pub fn run_schedule(e: &mut Engine) -> Result<usize, String> {
    let opts = StageOpts { repeats: 6, profile: true, ..StageOpts::default() };
    let mut strict = 0;
    for (i, row) in SCHEDULE.iter().enumerate() {
        let blocks: Vec<String> = row.iter().map(|b| b.to_string()).collect();
        let out = e.stage(&format!("profile_{:02}_{}", i + 1, row.join("+")), &blocks, opts)?;
        strict += (out.strict && !out.skipped) as usize;
        if e.cancelled {
            break;
        }
    }
    Ok(strict)
}

/// The instrument as a GSAS-II `.instprm` file. `note` goes into the header line; a
/// sample-derived profile says there that it is not a calibrated instrument profile.
pub fn instprm(i: &InstrumentParams, note: &str) -> String {
    let mut lines = vec![format!("#GSAS-II instrument parameter file; {note}"), format!("Type:{}", i.kind), "Bank:1".to_string()];
    match (i.lam2, i.i2_i1) {
        (Some(l2), Some(r)) => lines.extend([format!("Lam1:{}", i.lam), format!("Lam2:{l2}"), format!("I(L2)/I(L1):{r}")]),
        _ => lines.push(format!("Lam:{}", i.lam)),
    }
    for (k, v) in [("Zero", i.zero), ("Polariz.", i.polariz), ("Azimuth", i.azimuth), ("U", i.u), ("V", i.v), ("W", i.w), ("X", i.x), ("Y", i.y), ("Z", i.z), ("SH/L", i.shl)] {
        lines.push(format!("{k}:{v}"));
    }
    lines.join("\n") + "\n"
}

/// Header note of a sample-derived profile.
pub const SAMPLE_NOTE: &str = "sample-derived profile; NOT a calibrated instrument profile";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use crate::refine::forward::sig_gam;
    use crate::refine::recipe::Progress;
    use std::path::PathBuf;

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/robust").join(name)).unwrap()
    }

    fn truth() -> (Project, Observed) {
        let p = Project::from_json(&file("truth.json")).unwrap();
        let d = expdata::parse(&file("data.csv")).unwrap();
        let sigma = d.sigma.unwrap();
        (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
    }

    #[test]
    fn profile_source_schedule_has_19_steps_and_no_forbidden_pair() {
        assert_eq!(SCHEDULE.len(), 19);
        let mut order: Vec<&str> = Vec::new();
        for row in SCHEDULE {
            check_combination(&row.iter().map(|b| b.to_string()).collect::<Vec<_>>()).unwrap();
            row.iter().for_each(|b| if !order.contains(b) { order.push(b) });
        }
        assert_eq!(order, ["Zero", "W", "X", "U", "Y", "V"]);
        for (a, b) in FORBIDDEN_PAIRS {
            let e = check_combination(&[a.to_string(), "cells".to_string(), b.to_string()]).unwrap_err();
            assert!(e.contains(&format!("{a}+{b}")), "{e}");
        }
        // W with U, and terms of different groups, go together.
        check_combination(&["W".to_string(), "U".to_string(), "X".to_string(), "Zero".to_string()]).unwrap();
    }

    #[test]
    fn profile_source_width_fit_recovers_the_coefficients_and_allows_a_negative_v() {
        let truth = [5.0, -3.0, 2.0, 0.5, 2.5];
        let tth: Vec<f64> = (0..15).map(|i| 5.0 + 55.0 * i as f64 / 14.0).collect();
        let width = |t: f64| (truth[0] * tan_theta(t).powi(2) + truth[1] * tan_theta(t) + truth[2], truth[3] / (t / 2.0).to_radians().cos() + truth[4] * tan_theta(t));
        let (mut sig2, gam): (Vec<f64>, Vec<f64>) = tth.iter().map(|&t| width(t)).unzip();
        let got = least_squares_uvwxy(&tth, &sig2, &gam).unwrap();
        for (g, t) in got.iter().zip(truth) {
            assert!((g / t - 1.0).abs() < 1e-8, "{got:?}");
        }
        assert!(got[1] < 0.0);
        // One peak with a width far off is dropped by the robust subset, the other 14 stay.
        sig2[7] *= 20.0;
        let keep = robust_width_subset(&tth, &sig2, &gam);
        assert!(!keep[7] && keep.iter().filter(|k| **k).count() == 14);
    }

    #[test]
    fn profile_source_usable_peaks_drop_runaway_and_negative_fits() {
        let f = |pos: f64, area: f64, sig: f64, gam: f64| PeakFit { pos, area, sig, gam };
        let fits = [f(10.0, 5.0, 4.0, 3.0), f(20.0, 5.0, 5.0, 3.0), f(30.5, 5.0, 4.0, 3.0), f(40.0, -1.0, 4.0, 3.0), f(50.0, 5.0, 400.0, 3.0)];
        assert_eq!(usable_single_peaks(&fits, &[10.0, 20.0, 30.0, 40.0, 50.0], &[0.1; 5]), [true, true, false, false, false]);
    }

    #[test]
    fn profile_source_broadening_subtraction_inverts_the_sample_terms() {
        let (p, _) = truth();
        let (h, ph) = (&p.histogram, &p.phases[0]);
        let i = &h.instrument;
        // Total widths of the first phase written as U..Y; taking the sample part off gives the instrument's.
        let aa = 1.8 * i.lam / (std::f64::consts::PI * ph.size.value);
        let bb = 0.018 * ph.mustrain.value / std::f64::consts::PI;
        let fac = 8.0 * std::f64::consts::LN_2;
        let total = [
            i.u + (aa * aa * (1.0 - ph.size.mix).powi(2) + bb * bb * (1.0 - ph.mustrain.mix).powi(2)) / fac,
            i.v,
            i.w + aa * aa * (1.0 - ph.size.mix).powi(2) / fac,
            i.x + aa * ph.size.mix,
            i.y + bb * ph.mustrain.mix,
        ];
        let back = subtract_fixed_broadening(total, i.lam, (ph.size.value, ph.size.mix), (ph.mustrain.value, ph.mustrain.mix));
        for (b, want) in back.iter().zip([i.u, i.v, i.w, i.x, i.y]) {
            assert!((b - want).abs() < 1e-9, "{back:?}");
        }
    }

    /// The whole flow on the simulated two-phase pattern, whose widths are known: from the
    /// numerical seed, at a third to a half of the simulated width, to a profile that follows it.
    #[test]
    fn profile_source_from_the_sample_matches_the_simulated_widths() {
        let (truth, obs) = truth();
        let fwhm_of = |p: &Project, pos: f64| {
            let (s, g) = sig_gam(&p.histogram, &p.phases[0], pos);
            crate::refine::background::fwhm(s, g)
        };
        let mut p = truth.clone();
        start_sample_profile(&mut p, 0.02);
        let seeded: Vec<f64> = [10.0, 30.0, 50.0, 65.0].iter().map(|&t| fwhm_of(&p, t) / fwhm_of(&truth, t)).collect();
        println!("numerical seed: FWHM / simulated at 10, 30, 50, 65°: {seeded:.3?}");
        let mut quiet = |_: &Progress| true;
        let mut e = Engine::new(&p, &obs, 20, &mut quiet);
        e.extract("lebail_1", 1).unwrap();
        e.extract("lebail_10", 10).unwrap();
        let log = width_seed(&mut e.project, &obs).unwrap();
        println!("width seed: {log:?}");
        assert!(log.adopted.is_some(), "{:?}", log.kept);
        e.extract("seed_check", 10).unwrap();
        let settled = run_schedule(&mut e).unwrap();
        let ratio: Vec<f64> = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 68.0].iter().map(|&t| fwhm_of(&e.project, t) / fwhm_of(&truth, t)).collect();
        let rwp = e.rwp().unwrap();
        let i = &e.project.histogram.instrument;
        println!("{settled} of 19 stages settled; U {:.3} V {:.3} W {:.3} X {:.3} Y {:.3}; Rwp {rwp:.3}", i.u, i.v, i.w, i.x, i.y);
        println!("FWHM / simulated from 10 to 68°: {ratio:.3?}; held {:?}", e.held.iter().map(|h| &h.stage).collect::<Vec<_>>());
        // From 20° up the widths are within 8 % of the simulated ones. At 10° they are 17 % wide: the
        // pattern has two reflections below 15°, so the low end is an extrapolation; the schedule
        // run from the numerical seed alone ends at the same widths and the same Rwp (6.13).
        assert!(ratio[1..].iter().all(|r| (r - 1.0).abs() < 0.08) && (ratio[0] - 1.0).abs() < 0.20, "{ratio:?}");
        assert!(rwp < 6.2 && settled >= 10);
        assert!(widths_positive(&e.project).is_ok());
        let text = instprm(&e.project.histogram.instrument, SAMPLE_NOTE);
        assert!(text.starts_with("#GSAS-II instrument parameter file; sample-derived profile; NOT a calibrated") && text.contains("\nLam:1.540598\n"));
    }

    /// A forbidden pair stops the stage before any call; with an instrument file nothing in the
    /// profile moves when no profile block is refined.
    #[test]
    fn profile_source_forbidden_pair_is_refused_by_the_engine() {
        let (p, obs) = truth();
        let mut quiet = |_: &Progress| true;
        let mut e = Engine::new(&p, &obs, 20, &mut quiet);
        let err = e.stage("bad", &["U".to_string(), "V".to_string()], StageOpts::default()).unwrap_err();
        println!("{err}");
        assert!(err.contains("forbidden simultaneous refinement: U+V") && e.stages.is_empty());
        e.stage("cells", &["cells".to_string()], StageOpts::default()).unwrap();
        assert_eq!(e.project.histogram.instrument, p.histogram.instrument);
    }
}
