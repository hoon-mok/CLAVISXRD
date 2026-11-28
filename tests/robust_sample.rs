// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! P3-A Todo 3: crystallite size, microstrain and the Lorentzian fraction refined from GSAS-II's
//! defaults, against GSAS-II run through the same four stages on the same simulated pattern.

mod common;

use clavisxrd::refine::lsq::Controls;
use clavisxrd::refine::params::ParamId;
use clavisxrd::refine::recipe::{run, vary_list, Recipe, Stage};
use common::{robust_json, robust_project};

fn stage(name: &str, blocks: &[&str]) -> Stage {
    Stage { name: name.into(), blocks: blocks.iter().map(|b| b.to_string()).collect() }
}

/// The stage list of `SAMPLE_STAGES` in make_golden_robust.py; phase 0 is sI, phase 1 ice.
fn stages() -> Vec<Stage> {
    vec![
        stage("mustrain", &["mustrain"]),
        stage("size", &["size@0"]),
        stage("mustrain_size", &["mustrain", "size@0"]),
        stage("lgmix", &["mustrain", "size@0", "lgmix@0"]),
    ]
}

#[test]
fn size_and_microstrain_match_gsas() {
    let golden = robust_json("sample_stages.json");
    let (mut p, obs) = robust_project("sample_start.json");
    // The stages run one after the other, as in GSAS-II: size and strain share a shallow valley
    // (stage 3 stops at Rwp 5.51 on the way to 5.36), so where a stage stops depends on its path.
    for (n, g) in golden.as_array().unwrap().iter().enumerate() {
        let s = &stages()[n];
        let vary = vary_list(&p, &s.blocks).unwrap();
        let c = Controls { max_cyc: 20, ..Controls::default() };
        let f = clavisxrd::refine::lsq::refine(&mut p, &obs, &vary, &c, &mut |_| true).unwrap();
        let rwp = g["Rwp"].as_f64().unwrap();
        println!("{:14} Rwp {:.4} GSAS-II {rwp:.4}", s.name, f.rwp);
        assert!((f.rwp - rwp).abs() < 0.3, "{}", s.name);
        for (name, sigma) in g["sigma"].as_object().unwrap() {
            let id = ParamId::parse(name).unwrap();
            let (ours, theirs, s) = (p.get(id).unwrap(), g["values"][name].as_f64().unwrap(), sigma.as_f64().unwrap());
            let our_sigma = f.sigma[f.names.iter().position(|x| x == name).unwrap()];
            println!("  {name:18} {ours:12.5} ± {our_sigma:.5}   GSAS-II {theirs:12.5} ± {s:.5}");
            assert!((ours - theirs).abs() <= 2.0 * s, "{} {name}: {ours} vs {theirs} ± {s}", s);
        }
    }
}

/// The whole list as one recipe from the defaults ends near the simulated truth.
#[test]
fn recipe_recovers_the_simulated_broadening() {
    let (mut p, obs) = robust_project("sample_start.json");
    let recipe = Recipe { name: "sample".into(), stages: stages(), max_cycles: 20, options: None, stop_drwp: 0.002, max_loops: 6 };
    let r = run(&mut p, &obs, &recipe, &mut |_| true).unwrap();
    for s in &r.stages {
        println!("{:14} Rwp {:.4} cycles {}", s.stage, s.rwp, s.cycles);
    }
    let truth = robust_json("truth.json");
    let t = |i: usize, k: &str| truth["phases"][i][k]["value"].as_f64().unwrap();
    println!("sI size {:.4} (true {}), strain {:.0} (true {}), ice strain {:.0} (true {})", p.phases[0].size.value, t(0, "size"), p.phases[0].mustrain.value, t(0, "mustrain"), p.phases[1].mustrain.value, t(1, "mustrain"));
    assert!((p.phases[0].size.value / t(0, "size") - 1.0).abs() < 0.3);
    assert!((p.phases[0].mustrain.value / t(0, "mustrain") - 1.0).abs() < 0.5);
    assert!(r.fit.rwp < truth["Rwp"].as_f64().unwrap() + 0.3);
}

#[test]
fn a_block_for_a_missing_phase_is_an_error() {
    let (p, _) = robust_project("sample_start.json");
    let e = vary_list(&p, &["size@7".to_string()]).unwrap_err();
    println!("{e}");
    assert!(e.contains("no such phase"));
    assert!(vary_list(&p, &["background@0".to_string()]).unwrap_err().contains("not per phase"));
}
