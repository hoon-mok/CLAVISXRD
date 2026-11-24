// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P2-2 Todo 4: Levenberg–Marquardt on `syn_si_ch4` against GSAS-II `HessianLSQ` on the same
//! fit (`fixtures/golden/refine/syn_si_ch4/lsq.json`): truth model, 20 plain parameters
//! perturbed, no constraints.

use std::path::PathBuf;

use clavisxrd::expdata;
use clavisxrd::refine::lsq::{fit, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::ParamId;
use serde_json::Value;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine/syn_si_ch4")
}

fn json(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
}

/// The truth model of `start.json` with the data reference of its start model, no constraints.
fn truth_project() -> Project {
    let mut v = json("start.json");
    let mut hist = v["truth"]["histogram"].clone();
    hist["data"] = v["histogram"]["data"].clone();
    v["histogram"] = hist;
    v["phases"] = v["truth"]["phases"].clone();
    v["constraints"] = Value::Array(vec![]);
    Project::from_json(&v.to_string()).unwrap()
}

fn observed(p: &Project) -> Observed {
    let d = expdata::parse(&std::fs::read_to_string(dir().join("data.csv")).unwrap()).unwrap();
    let [lo, hi] = p.histogram.limits;
    let sigma = d.sigma.expect("sigma column");
    let keep: Vec<usize> = (0..d.two_theta.len()).filter(|&i| d.two_theta[i] >= lo && d.two_theta[i] <= hi).collect();
    Observed::from_sigma(
        keep.iter().map(|&i| d.two_theta[i]).collect(),
        keep.iter().map(|&i| d.intensity[i]).collect(),
        &keep.iter().map(|&i| sigma[i]).collect::<Vec<_>>(),
    )
}

fn controls(g: &Value) -> Controls {
    let c = &g["controls"];
    Controls {
        max_cyc: c["max cyc"].as_u64().unwrap() as usize,
        ftol: c["min dM/M"].as_f64().unwrap(),
        xtol: c["SVDtol"].as_f64().unwrap(),
        lamda: c["Marquardt"].as_i64().unwrap() as i32,
    }
}

#[test]
fn recovers_synthetic_truth_with_gsas_sigma() {
    let g = json("lsq.json");
    let mut p = truth_project();
    let obs = observed(&p);
    let names: Vec<String> = g["vary"].as_array().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
    let vary: Vec<ParamId> = names.iter().map(|n| ParamId::parse(n).unwrap()).collect();
    for (id, n) in vary.iter().zip(&names) {
        p.set(*id, g["start"][n].as_f64().unwrap()).unwrap();
    }
    let f = fit(&mut p, &obs, &vary, &controls(&g)).unwrap();
    println!("cycle  chi^2        Rwp %    Rp %     GOF     lambda   delta     SVD0");
    for c in &f.cycles {
        println!(
            "{:5}  {:<11.6} {:<8.4} {:<8.4} {:<7.4} {:<8.1e} {:<9.2e} {}",
            c.cycle, c.chisq, c.rwp, c.rp, c.gof, c.lambda, c.delta, c.svd_zeros
        );
    }
    println!("final Rwp {:.4} % (GSAS-II {:.4} %), GOF {:.4} (GSAS-II {:.4})", f.rwp, g["Rwp"], f.gof, g["GOF"]);
    println!(
        "{:12} {:>12} {:>12} {:>10} {:>6} {:>10} {:>7} {:>10} {:>7}",
        "param", "true", "fit", "sigma", "z", "sig_gsas", "ratio", "sig_tied", "ratio"
    );
    let mut far = Vec::new();
    let mut sig_off = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let truth = g["true"][n].as_f64().unwrap();
        let sg = g["sigma"][n].as_f64().unwrap();
        let st = g["sigma_tied_a0"][n].as_f64().unwrap();
        let z = (f.values[i] - truth) / f.sigma[i];
        let (ratio, ratio_tied) = (f.sigma[i] / sg, f.sigma[i] / st);
        println!(
            "{n:12} {truth:>12.6} {:>12.6} {:>10.3e} {z:>+6.2} {sg:>10.3e} {ratio:>7.4} {st:>10.3e} {ratio_tied:>7.4}",
            f.values[i], f.sigma[i]
        );
        if z.abs() > 3.0 {
            far.push(n.clone());
        }
        // GSAS-II's reported σ of the Laue-tied A0 and of Zero, its strongest correlate, come
        // from dervRefine's partial A0 derivative; those two compare with GSAS-II's σ
        // recomputed with the tied A0 column (`sigma_tied_a0`), every other term with both.
        let partial = n == "0::A0" || n == ":0:Zero";
        if (ratio_tied - 1.0).abs() > 0.10 || (!partial && (ratio - 1.0).abs() > 0.10) {
            sig_off.push((n.clone(), ratio, ratio_tied));
        }
    }
    assert!(f.converged && !f.aborted, "fit did not converge");
    assert!((f.rwp - g["Rwp"].as_f64().unwrap()).abs() < 0.01, "Rwp {} vs GSAS-II {}", f.rwp, g["Rwp"]);
    assert!(far.is_empty(), "more than 3 sigma from the truth: {far:?}");
    assert!(sig_off.is_empty(), "sigma more than 10 % off GSAS-II: {sig_off:?}");
}

/// From Y = 100 the fit ends where Y has no effect on the pattern (presumably below zero, on the
/// Lorentzian width floor): the fit is reported, not returned with a zero or NaN σ.
#[test]
fn term_stuck_on_the_width_floor_is_reported() {
    let g = json("lsq.json");
    let mut p = truth_project();
    let obs = observed(&p);
    let y = ParamId::Inst(clavisxrd::refine::params::Inst::Y);
    p.set(y, 100.0).unwrap();
    let err = fit(&mut p, &obs, &[y, ParamId::HistScale], &controls(&g)).expect_err("Y without effect");
    println!("{err}");
    assert!(err.contains(":0:Y has no effect"), "{err}");
}

#[test]
fn singular_vary_list_is_reported() {
    let g = json("lsq.json");
    let mut p = truth_project();
    let obs = observed(&p);
    let c = Controls { max_cyc: 2, ..controls(&g) };
    for vary in [vec![ParamId::HistScale, ParamId::HistScale], vec![ParamId::HistScale, ParamId::PhaseScale(0)]] {
        let err = fit(&mut p, &obs, &vary, &c).expect_err("singular vary list must be an error");
        println!("{err}");
        assert!(err.contains("singular") && err.contains(":0:Scale"), "{err}");
    }
}
