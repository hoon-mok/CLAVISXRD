// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The order of the stages (background, position, W, then U V W, then X Y) follows the profile
// recipe of the lab's own GSAS-II driver script (J. Mok and co-workers).

//! The instrument profile from a standard: a pattern of a material whose structure and cell are
//! known (LaB6 SRM 660) gives Zero, U, V, W, X and Y of the instrument. The structure stays fixed;
//! the cell stays at its certified value unless the wavelength is refined in its place.

use crate::refine::engine::{Engine, StageOpts};
use crate::refine::forward::sig_gam;
use crate::refine::model::{BackgroundPeak, Project};
use crate::refine::routines::{background_passes, Checked, Options};

fn one(name: &str) -> Vec<String> {
    vec![name.to_string()]
}

fn blocks(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// Refuse what a standard cannot give.
pub fn check_standard(project: &Project, o: &Options) -> Result<(), String> {
    let name = match project.phases.as_slice() {
        [only] => &only.name,
        many => return Err(format!("the instrument profile needs the standard as the only phase of the project (found {})", many.len())),
    };
    if o.free_cell && o.free_wavelength {
        return Err(format!("phase {name}: cell and wavelength cannot both be refined on a standard; they move every peak the same way"));
    }
    if o.free_cell {
        return Err(format!("phase {name} is the standard and needs a fixed cell; refine the wavelength instead"));
    }
    let cell = project.phases[0].cell;
    if o.free_wavelength && !(cell[0] == cell[1] && cell[1] == cell[2]) {
        return Err(format!("phase {name} is not cubic: the wavelength can be refined in place of the cell only when the cell has one length"));
    }
    if project.phases[0].atoms.is_empty() && o.structure_intensities {
        return Err(format!("phase {name} has no atoms: its intensities can only be extracted"));
    }
    Ok(())
}

/// The stages on a started engine. A stage that does not settle or fails a gate is held and the
/// values of before it stay. With extracted intensities the background is updated from the Le Bail
/// model, as in the other routines, since a least-squares background and free intensities fit
/// the same counts.
pub fn run_standard(e: &mut Engine, o: &Options, declared: &[BackgroundPeak], rec: &mut Checked) -> Result<(), String> {
    let plain = StageOpts { standard: true, ..StageOpts::default() };
    let profile = StageOpts { profile: true, ..plain };
    let scale: &[&str] = if o.structure_intensities {
        e.stage("I01_background", &blocks(&["background", "hist_scale"]), plain)?;
        &["hist_scale"]
    } else {
        if !e.project.phases[0].atoms.is_empty() {
            e.stage("I00_hist_scale", &one("hist_scale"), StageOpts { repeats: 1, recover: false, require_stability: false, ..plain })?;
        }
        e.extract("I00_start_LeBail", 1)?;
        e.extract("I00_LeBail_extract", o.extract_cycles)?;
        background_passes(e, o, declared, 1, 1, rec)?;
        &[]
    };
    if o.free_wavelength {
        e.stage("I02_cell", &one("cells"), plain)?;
    }
    e.stage("I03_zero", &one("Zero"), plain)?;
    e.stage("I04_W", &one("W"), profile)?;
    e.stage("I05_UVW", &blocks(&["U", "V", "W"]), profile)?;
    e.stage("I06_XY", &blocks(&["X", "Y"]), profile)?;
    let mut joint = blocks(scale);
    if o.structure_intensities {
        joint.push("background".into());
    } else {
        background_passes(e, o, declared, 2, o.background_passes, rec)?;
    }
    if o.free_wavelength {
        joint.push("cells".into());
    }
    joint.extend(blocks(&["Zero", "U", "V", "W", "X", "Y"]));
    e.stage("I07_joint", &joint, profile)?;
    asymmetry(e, o)
}

/// SH/L, kept when it lowers Rwp by the share a background update has to gain.
fn asymmetry(e: &mut Engine, o: &Options) -> Result<(), String> {
    let Some(before) = e.last.as_ref().map(|f| f.rwp) else { return Ok(()) };
    if e.cancelled {
        return Ok(());
    }
    let saved = (e.project.clone(), e.lebail.clone(), e.last.clone(), e.at_last.clone(), e.held.len());
    let out = e.stage("I08_SH/L", &one("SH/L"), StageOpts { profile: true, standard: true, recover: false, ..StageOpts::default() })?;
    let gained = out.strict && out.rwp.is_some_and(|after| after <= before * (1.0 - o.background_min_gain));
    if !gained && !e.cancelled {
        (e.project, e.lebail, e.last, e.at_last) = (saved.0, saved.1, saved.2, saved.3);
        e.held.truncate(saved.4);
    }
    Ok(())
}

/// A refined cell written as a wavelength: with the cell back at its certified value, λ scaled by
/// certified/refined puts every peak where the refined cell had it. Returns the note.
pub fn cell_to_wavelength(project: &mut Project, certified: [f64; 6]) -> Option<String> {
    let refined = project.phases[0].cell;
    if refined == certified {
        return None;
    }
    let ratio = certified[0] / refined[0];
    let i = &mut project.histogram.instrument;
    let old = i.lam;
    i.lam *= ratio;
    i.lam2 = i.lam2.map(|l| l * ratio);
    project.phases[0].cell = certified;
    Some(format!("wavelength refined with the cell of {} fixed at {:.5} Å: {old:.6} to {:.6} Å", project.phases[0].name, certified[0], project.histogram.instrument.lam))
}

/// The header note of a calibrated profile: one line, so control characters of the name are left out.
pub fn calibrated_note(standard: &str, date: Option<&str>) -> String {
    let note = match date {
        Some(d) => format!("calibrated on {standard}, {d}"),
        None => format!("calibrated on {standard}"),
    };
    note.chars().filter(|c| !c.is_control()).collect()
}

/// FWHM (degrees) of the instrument alone at `n` evenly spaced angles of the fitted range.
pub fn fwhm_curve(project: &Project, n: usize) -> Vec<(f64, f64)> {
    let h = &project.histogram;
    let mut bare = project.phases[0].clone();
    (bare.size.value, bare.mustrain.value) = (f64::INFINITY, 0.0);
    let [lo, hi] = h.limits;
    (0..n)
        .map(|k| {
            let x = lo + (hi - lo) * k as f64 / (n.max(2) - 1) as f64;
            let (s, g) = sig_gam(h, &bare, x);
            (x, crate::refine::background::fwhm(s, g))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use crate::refine::lsq::Observed;
    use crate::refine::model::ProfileSource;
    use crate::refine::routines::{run_routine, Purpose, Status};
    use serde_json::Value;
    use std::path::PathBuf;

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/irf").join(name)).unwrap()
    }

    fn start() -> (Project, Observed) {
        let p = Project::from_json(&file("start.json")).unwrap();
        let d = expdata::parse(&file("data.csv")).unwrap();
        let sigma = d.sigma.unwrap();
        (p, Observed::from_sigma(d.two_theta, d.intensity, &sigma))
    }

    /// GSAS-II's last call: values, σ and Rwp.
    fn golden() -> (Vec<(&'static str, f64, f64)>, f64) {
        let v: Value = serde_json::from_str(&file("stages.json")).unwrap();
        let last = v["records"].as_array().unwrap().last().unwrap().clone();
        let rows = ["Zero", "U", "V", "W", "X", "Y"].map(|k| (k, last["values"][format!(":0:{k}")].as_f64().unwrap(), last["sigma"][format!(":0:{k}")].as_f64().unwrap())).to_vec();
        (rows, last["Rwp"].as_f64().unwrap())
    }

    fn profile(p: &Project) -> [f64; 6] {
        let i = &p.histogram.instrument;
        [i.zero, i.u, i.v, i.w, i.x, i.y]
    }

    /// The note is one header line of the .instprm file, whatever the phase is called.
    #[test]
    fn irf_note_stays_on_one_line() {
        assert_eq!(calibrated_note("LaB6", Some("2026-11-29")), "calibrated on LaB6, 2026-11-29");
        assert_eq!(calibrated_note("LaB6\nLam:0.5\r", Some("2026\n-11-29")), "calibrated on LaB6Lam:0.5, 2026-11-29");
        assert_eq!(calibrated_note("Si\t640", None), "calibrated on Si640");
    }

    /// With the structure's intensities and twelve background terms the routine does what the
    /// GSAS-II golden did, and ends where it ended.
    #[test]
    fn irf_recovers_the_profile_gsas2_finds() {
        let (mut p, obs) = start();
        let o = Options { structure_intensities: true, background_terms: 12, calibration_date: Some("2026-11-29".into()), ..Options::default() };
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Irf, &o, &mut |_| true).unwrap();
        let (rows, rwp) = golden();
        println!("| value | ours | GSAS-II | σ | truth |");
        let truth = [0.012, 2.4, -2.1, 4.2, 0.45, 3.2];
        for ((k, theirs, sigma), (ours, t)) in rows.iter().zip(profile(&p).into_iter().zip(truth)) {
            println!("| {k} | {ours:.5} | {theirs:.5} | {sigma:.5} | {t} |");
            assert!((ours - theirs).abs() <= *sigma, "{k}: {ours} against {theirs} ± {sigma}");
        }
        println!("Rwp {:.4} (GSAS-II {rwp:.4}); status {:?}; held {:?}; notes {:?}", run.fit.rwp, checked.status, checked.held, checked.notes);
        assert!((run.fit.rwp - rwp).abs() < 0.02);
        assert_eq!(checked.status, Status::StableCandidate, "{:?} {:?}", checked.held, checked.warnings);
        assert_eq!(p.histogram.profile_source, ProfileSource::Standard);
        assert!(checked.notes.iter().any(|n| n == "calibrated on LaB6, 2026-11-29"), "{:?}", checked.notes);
        // The standard itself did not move.
        let (before, _) = start();
        assert_eq!(p.phases, before.phases);
    }

    /// The default: intensities extracted, so a standard whose intensities the structure does not
    /// reproduce (texture, absorption) still gives its widths.
    #[test]
    fn irf_with_extracted_intensities_finds_the_same_widths() {
        let (mut p, obs) = start();
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Irf, &Options { background_terms: 12, ..Options::default() }, &mut |_| true).unwrap();
        let golden: Value = serde_json::from_str(&file("fwhm.json")).unwrap();
        let mut worst: f64 = 0.0;
        for row in golden["rows"].as_array().unwrap() {
            let x = row["two_theta"].as_f64().unwrap();
            let mut at = p.clone();
            at.histogram.limits = [x, x + 1.0];
            let ours = fwhm_curve(&at, 2)[0].1;
            worst = worst.max((ours / row["fwhm_deg"].as_f64().unwrap() - 1.0).abs());
        }
        println!("extracted intensities: Rwp {:.4}, {:?}, profile {:?}, FWHM within {:.2} % of the truth's from 20 to 130°, held {:?}", run.fit.rwp, checked.status, profile(&p), 100.0 * worst, checked.held);
        assert!(worst < 0.03, "{worst}");
        // 0.3 points above the least-squares background of the other path: here the background is
        // the smoothed update under the Le Bail model.
        assert!(run.fit.rwp < 5.4);
    }

    #[test]
    fn irf_refuses_what_a_standard_cannot_give() {
        let (p, obs) = start();
        let run = |o: Options, p: &Project| run_routine(&mut p.clone(), &obs, Purpose::Irf, &o, &mut |_| true).map(|_| ()).unwrap_err();
        let both = run(Options { free_cell: true, free_wavelength: true, ..Options::default() }, &p);
        let cell = run(Options { free_cell: true, ..Options::default() }, &p);
        let mut two = p.clone();
        two.phases.push(p.phases[0].clone());
        two.phases[1].name = "sample".into();
        let phases = run(Options::default(), &two);
        println!("both: {both}\ncell: {cell}\nphases: {phases}");
        assert!(both.contains("cell and wavelength cannot both be refined"));
        assert!(cell.contains("phase LaB6 is the standard and needs a fixed cell"));
        assert!(phases.contains("as the only phase of the project (found 2)"));
        // One refined length gives one ratio for the wavelength: only a cubic cell has a single length.
        let mut long = p.clone();
        long.phases[0].cell[2] *= 1.5;
        let axes = run(Options { free_wavelength: true, ..Options::default() }, &long);
        println!("axes: {axes}");
        assert!(axes.contains("phase LaB6 is not cubic: the wavelength can be refined in place of the cell only when the cell has one length"));
    }

    /// A wavelength that is off by 0.1 %: refined in place of the cell, which stays certified.
    #[test]
    fn irf_refines_the_wavelength_in_place_of_the_cell() {
        let (mut p, obs) = start();
        let (cell, lam) = (p.phases[0].cell, p.histogram.instrument.lam);
        p.histogram.instrument.lam = lam * 1.001;
        let o = Options { free_wavelength: true, structure_intensities: true, background_terms: 12, ..Options::default() };
        let (run, checked) = run_routine(&mut p, &obs, Purpose::Irf, &o, &mut |_| true).unwrap();
        println!("λ {:.6} (true {lam}), Zero {:.5}, Rwp {:.4}; {:?}", p.histogram.instrument.lam, p.histogram.instrument.zero, run.fit.rwp, checked.notes);
        assert_eq!(p.phases[0].cell, cell);
        assert!((p.histogram.instrument.lam / lam - 1.0).abs() < 2e-5);
        assert!(run.fit.rwp < 5.1);
        assert!(checked.notes.iter().any(|n| n.starts_with("wavelength refined with the cell of LaB6 fixed")));
    }

    /// One reflection cannot give five width terms: the routine ends with the profile held.
    #[test]
    fn irf_with_one_reflection_holds_the_profile() {
        let (mut p, obs) = start();
        p.histogram.limits = [20.0, 23.0];
        let keep: Vec<usize> = (0..obs.x.len()).filter(|&i| (20.0..=23.0).contains(&obs.x[i])).collect();
        let sigma: Vec<f64> = keep.iter().map(|&i| 1.0 / obs.w[i].sqrt()).collect();
        let cut = Observed::from_sigma(keep.iter().map(|&i| obs.x[i]).collect(), keep.iter().map(|&i| obs.y[i]).collect(), &sigma);
        let (_, checked) = run_routine(&mut p, &cut, Purpose::Irf, &Options { background_terms: 6, ..Options::default() }, &mut |_| true).unwrap();
        for h in &checked.held {
            println!("held {} [{}]: {}", h.stage, h.code, h.reason);
        }
        assert_eq!(checked.status, Status::NeedsReview);
        assert!(checked.held.iter().any(|h| h.stage.starts_with("I05_UVW")));
        // A profile with a held width stage is not a calibration: no note, and the source stays.
        assert_eq!(p.histogram.profile_source, start().0.histogram.profile_source);
        assert_eq!(p.histogram.calibration, None);
        assert_eq!(checked.profile_source, p.histogram.profile_source);
        assert!(checked.notes.iter().any(|n| n.starts_with("not marked as calibrated: I05_UVW")), "{:?}", checked.notes);
    }

    /// A calibrated profile is not refined by the routines that use it.
    #[test]
    fn irf_profile_stays_fixed_in_quantify_and_structure() {
        let (mut p, obs) = start();
        let truth = Project::from_json(&file("truth.json")).unwrap();
        p.histogram.instrument = truth.histogram.instrument.clone();
        p.histogram.profile_source = ProfileSource::Standard;
        for purpose in [Purpose::Quantify, Purpose::Structure] {
            let mut q = p.clone();
            let (run, _) = run_routine(&mut q, &obs, purpose, &Options::default(), &mut |_| true).unwrap();
            let (a, b) = (&q.histogram.instrument, &p.histogram.instrument);
            assert_eq!((a.u, a.v, a.w, a.x, a.y), (b.u, b.v, b.w, b.x, b.y), "{purpose:?}");
            assert!(run.stages.iter().all(|s| !s.vary.iter().any(|v| [":0:U", ":0:V", ":0:W", ":0:X", ":0:Y"].contains(&v.as_str()))), "{purpose:?}");
        }
    }
}
