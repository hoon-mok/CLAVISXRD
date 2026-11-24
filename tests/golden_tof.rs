// SPDX-License-Identifier: Apache-2.0
//! Time-of-flight neutron (PNT) against GSAS-II 5.10.3 (fixtures from tools/golden/make_golden_tof.py).

mod common;

use clavisxrd::pattern::Sample;
use clavisxrd::profile::pseudo_voigt;
use clavisxrd::refine::forward::Forward;
use clavisxrd::refine::jacobian::jacobian;
use clavisxrd::refine::lsq::{fit, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::{Inst, ParamId};
use clavisxrd::sf::UnitCell;
use clavisxrd::tof::{simulate, Shape, TofInstrument};
use common::{csv, root, structure};
use serde_json::Value;

fn text(name: &str) -> String {
    std::fs::read_to_string(root().join("fixtures/golden/tof").join(name)).expect(name)
}

fn json(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap()
}

fn bank() -> TofInstrument {
    TofInstrument::from_instprm(&text("instrument_pnt.instprm")).unwrap()
}

fn rwp(ours: &[f64], gsas: &[f64]) -> f64 {
    let floor = 1e-6 * gsas.iter().cloned().fold(0.0, f64::max);
    let (mut num, mut den) = (0.0, 0.0);
    for (a, b) in ours.iter().zip(gsas) {
        let w = 1.0 / b.max(floor);
        num += w * (a - b).powi(2);
        den += w * b * b;
    }
    (num / den).sqrt() * 100.0
}

/// x and y_calc of a golden pattern.
fn pattern(case: &Value) -> (Vec<f64>, Vec<f64>) {
    csv(&format!("tof/{}", case["pattern_csv"].as_str().unwrap())).into_iter().map(|r| (r[0], r[1])).unzip()
}

#[test]
fn positions_intensities_and_pattern_match_gsas() {
    let inst = bank();
    for c in json("manifest.json")["cases"].as_array().unwrap() {
        let name = c["reference"].as_str().unwrap();
        let s = structure(name);
        let cell = UnitCell::from_structure(&s).unwrap();
        let b = cell.neutron_lengths().unwrap();
        let rows = csv(&format!("tof/{}", c["refl_csv"].as_str().unwrap()));
        let imax = rows.iter().map(|r| r[6] * r[7]).fold(0.0, f64::max);
        let default = Sample::default();
        let rel = |a: f64, b: f64| ((a - b) / b).abs();
        let (mut wp, mut wf, mut wi, mut ws) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for r in &rows {
            let hkl = [r[0] as i32, r[1] as i32, r[2] as i32];
            let d = s.cell.d_spacing(hkl);
            wp = wp.max(rel(inst.tof(d), r[5]));
            let Shape { alp, bet, sig, gam } = inst.shape(d, (default.size, default.lgmix), (default.mustrain, default.lgmix));
            for (a, g) in [(sig, r[8]), (gam, r[9]), (alp, r[10]), (bet, r[11])] {
                ws = ws.max(rel(a, g));
            }
            if r[6] * r[7] >= 1e-4 * imax {
                wf = wf.max(rel(cell.f_squared_neutron(hkl, d, &b), r[6]));
                wi = wi.max(rel(r[3] * inst.lorentz(d) / s.cell.volume(), r[7]));
            }
        }
        let (x, g) = pattern(c);
        let y = simulate(&s, &inst, &default, &x, 1.0).unwrap();
        let r = rwp(&y, &g);
        println!("{name} PNT: {} peaks, TOF {wp:.1e}, |F|^2 {wf:.1e}, Icorr {wi:.1e}, shape {ws:.1e}, Rwp {r:.4} %", rows.len());
        assert!(wp <= 1e-6 && ws <= 1e-6, "{name}: TOF {wp:e}, shape {ws:e}");
        assert!(wf <= 1e-3 && wi <= 1e-6, "{name}: |F|^2 {wf:e}, Icorr {wi:e}");
        assert!(r <= 1.0, "{name}: Rwp {r} %");
    }
}

/// Negative control: the symmetric constant-wavelength peak with the same positions, areas and
/// widths does not describe the pattern.
#[test]
fn cw_profile_does_not_match_tof_golden() {
    for c in json("manifest.json")["cases"].as_array().unwrap() {
        let (x, g) = pattern(c);
        let mut y = vec![0.0; x.len()];
        for r in csv(&format!("tof/{}", c["refl_csv"].as_str().unwrap())) {
            x.iter().zip(&mut y).for_each(|(x, y)| *y += r[6] * r[7] * pseudo_voigt(x - r[5], r[8], r[9]));
        }
        let r = rwp(&y, &g);
        println!("{} with the CW peak shape: Rwp {r:.1} %", c["reference"]);
        assert!(r > 10.0, "Rwp {r} %");
    }
}

fn start() -> (Project, Observed) {
    let p = Project::from_json(&text("fit/start.json")).unwrap();
    let rows = csv("tof/fit/data.csv");
    let col = |k: usize| rows.iter().map(|r| r[k]).collect::<Vec<f64>>();
    (p, Observed::from_sigma(col(0), col(1), &col(2)))
}

#[test]
fn refinement_recovers_the_truth() {
    let g = json("fit/fit.json");
    let (mut p, obs) = start();
    let names: Vec<&str> = g["vary"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    let vary: Vec<ParamId> = names.iter().map(|n| ParamId::parse(n).unwrap()).collect();
    let c = &g["controls"];
    let controls = Controls {
        max_cyc: c["max cyc"].as_u64().unwrap() as usize,
        ftol: c["min dM/M"].as_f64().unwrap(),
        xtol: c["SVDtol"].as_f64().unwrap(),
        lamda: c["Marquardt"].as_i64().unwrap() as i32,
    };
    let f = fit(&mut p, &obs, &vary, &controls).unwrap();
    println!("Rwp {:.4} % (GSAS-II {:.4} %), GOF {:.4}, {} cycles", f.rwp, g["Rwp"], f.gof, f.cycles.len());
    let mut far = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let of = |k: &str| g[k][n].as_f64().unwrap();
        let z = (f.values[i] - of("true")) / f.sigma[i];
        let dz = (f.values[i] - of("values")) / f.sigma[i];
        println!("{n:10} true {:>9.5} fit {:>10.5} sigma {:>9.2e} z {z:+.2} off GSAS-II {dz:+.3} sigma, sigma ratio {:.4}", of("true"), f.values[i], f.sigma[i], f.sigma[i] / of("sigma"));
        if z.abs() > 3.0 {
            far.push(*n);
        }
    }
    assert!(f.converged && !f.aborted);
    assert!((f.rwp - g["Rwp"].as_f64().unwrap()).abs() < 0.01);
    assert!(far.is_empty(), "more than 3 sigma from the truth: {far:?}");
}

/// The Zero column is differenced per reflection; it must equal a whole-pattern difference.
#[test]
fn zero_column_matches_a_difference() {
    let (p, obs) = start();
    let zero = ParamId::Inst(Inst::Zero);
    let mut fwd = Forward::new(&p, obs.x.clone()).unwrap();
    let j = jacobian(&mut fwd, &p, &[zero]).unwrap();
    let mut at = |dz: f64| {
        let mut q = p.clone();
        q.set(zero, p.get(zero).unwrap() + dz).unwrap();
        fwd.calc(&q).unwrap().ycalc
    };
    let (up, down) = (at(1e-3), at(-1e-3));
    let (mut num, mut den) = (0.0, 0.0);
    for ((a, b), c) in up.iter().zip(&down).zip(&j.columns[0]) {
        let d = (a - b) / 2e-3;
        num += (d - c).powi(2);
        den += d * d;
    }
    assert!((num / den).sqrt() < 1e-6, "{:e}", (num / den).sqrt());
}

#[test]
fn instrument_mistakes_are_errors() {
    let instprm = text("instrument_pnt.instprm");
    let no_difc: String = instprm.lines().filter(|l| !l.starts_with("difC")).map(|l| format!("{l}\n")).collect();
    let e = TofInstrument::from_instprm(&no_difc).unwrap_err();
    println!("{e}");
    assert!(e.contains("difC"), "{e}");

    let (p, _) = start();
    for bad in [":0:U", ":0:SH/L"] {
        assert!(p.get(ParamId::parse(bad).unwrap()).unwrap_err().contains("PNT"), "{bad}");
    }
    let edited = |f: &dyn Fn(&mut Value)| {
        let mut v = json("fit/start.json");
        f(&mut v["histogram"]);
        Project::from_json(&v.to_string()).map(|_| ()).unwrap_err()
    };
    let e = edited(&|h| drop(h["instrument"]["tof"].as_object_mut().unwrap().remove("difC")));
    assert!(e.contains("difC"), "{e}");
    let e = edited(&|h| drop(h["instrument"].as_object_mut().unwrap().remove("tof")));
    assert!(e.contains("tof"), "{e}");
    let e = edited(&|h| h["instrument"]["type"] = "PNC".into());
    assert!(e.contains("tof"), "{e}");
    let e = edited(&|h| h["geometry"] = "Bragg-Brentano".into());
    assert!(e.contains("Debye-Scherrer"), "{e}");
    let e = edited(&|h| h["instrument"] = serde_json::json!({ "type": "PXC", "lam": 1.5, "polariz": 0.5, "Zero": 0.0, "U": 1.0, "V": 0.0 }));
    assert!(e.contains("`W`"), "{e}");
    // A time-of-flight project survives a JSON round trip.
    let text = serde_json::to_string(&p).unwrap();
    let again = Project::from_json(&text).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), text);

    let x: Vec<f64> = (0..200).map(|i| 5000.0 + 10.0 * i as f64).collect();
    let wide = TofInstrument { sig_1: -50.0, ..bank() };
    assert!(simulate(&structure("Ih"), &wide, &Sample::default(), &x, 1.0).unwrap_err().contains("not positive"));
    assert!(simulate(&structure("Ih"), &bank(), &Sample::default(), &[2.0, 1.0], 1.0).is_err());
}
