// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Uiso from MD held in the fit of the lab's EtOH60 pattern (`CLAVISXRD_ETOH60`).

mod md_lab;

use clavisxrd::md_thermal::apply::apply_md_uiso;
use clavisxrd::md_thermal::uiso::{table, Collector, Options, Table};
use clavisxrd::md_thermal::Setup;
use clavisxrd::refine::lsq::{refine, Controls, Observed};
use clavisxrd::refine::model::Project;
use clavisxrd::refine::params::ParamId;
use clavisxrd::traj::topo::Topology;
use clavisxrd::traj::{decode, Kind};

fn md_table(lab: &md_lab::Lab, project: &Project) -> Table {
    let reference = lab.reference(project);
    let mut setup = None;
    let replicates: Vec<_> = (0..3)
        .map(|rep| {
            let topology = Topology::from_gro(&std::fs::read_to_string(lab.run(rep, "prod.gro")).unwrap()).unwrap();
            let align = decode(Kind::Gro, &std::fs::read(lab.run(rep, "finalbox.gro")).unwrap()).unwrap();
            let s = Setup::new(reference.clone(), &topology, &align).unwrap();
            let mut c = Collector::new(&s, Options { start: 400.0, end: 2000.0, ..Options::default() });
            lab.frames(rep, |t| t >= 400.0, |f| c.push(&f).unwrap());
            let r = c.finish().unwrap();
            setup.get_or_insert(s.clone());
            r
        })
        .collect();
    table(&setup.unwrap(), &replicates).unwrap()
}

fn observed(p: &Project) -> Observed {
    let d = p.histogram.data.points.as_ref().unwrap();
    let keep: Vec<usize> =
        (0..d.two_theta.len()).filter(|&i| (p.histogram.limits[0]..=p.histogram.limits[1]).contains(&d.two_theta[i])).collect();
    let sigma: Vec<f64> = keep.iter().map(|&i| d.sigma.as_ref().unwrap()[i]).collect();
    Observed::from_sigma(keep.iter().map(|&i| d.two_theta[i]).collect(), keep.iter().map(|&i| d.intensity[i]).collect(), &sigma)
}

#[test]
fn etoh60_fit_with_md_uiso_held_matches_the_lab() {
    let Some(lab) = md_lab::etoh60() else { return };
    let mut p = lab.project("results/offcenter.gpx");
    let t = md_table(&lab, &p);
    let done = apply_md_uiso(&mut p, &t).unwrap();
    println!("set: {}", done.sites.join(" "));
    println!("followers: {}", done.followers.join(" "));
    for w in &done.warnings {
        println!("warning: {w}");
    }
    assert_eq!(done.sites.len(), 9);
    let phase = p.phases.iter().position(|ph| ph.name == done.phase).unwrap();
    let held: Vec<(String, f64)> =
        p.phases[phase].atoms.iter().filter(|a| done.sites.contains(&a.label)).map(|a| (a.label.clone(), a.uiso.unwrap())).collect();
    for r in &t.rows {
        assert_eq!(held.iter().find(|h| h.0 == r.site).unwrap().1, r.uiso);
    }

    let want = md_lab::goldens()["lst_final_rwp"]["offcenter_MD"][0].as_f64().unwrap();
    let obs = observed(&p);
    // The flags of the lab's fit: guest occupancies, which the constraints tie to two. The second run
    // also flags the held Uiso, which must not move.
    let lab_fit = lab.gpx("2_Uiso_screening/offcenter_MD.gpx");
    let few: Vec<ParamId> = lab_fit.refine.iter().map(|n| ParamId::parse(n).unwrap()).collect();
    let mut same = lab_fit.clone();
    let f = refine(&mut same, &obs, &few, &Controls::default(), &mut |_| true).unwrap();
    println!("the lab's own model and Uiso: Rwp {:.4} %", f.rwp);
    let mut more = few.clone();
    more.extend((0..p.histogram.background.coeffs.len()).map(ParamId::Back));
    more.extend(p.phases[phase].atoms.iter().enumerate().filter(|(_, a)| a.label.starts_with("Rb")).map(|(k, _)| ParamId::Uiso(phase, k)));
    for (name, vary) in [("occupancies", few), ("occupancies, background, guest Uiso", more)] {
        let mut q = p.clone();
        let f = refine(&mut q, &obs, &vary, &Controls::default(), &mut |_| true).unwrap();
        println!("{name}: Rwp {:.4} % with {} parameters (lab {want} %), converged {}", f.rwp, f.names.len(), f.converged);
        for l in ["RbC11", "RbC14", "RbC17"] {
            let occ = |p: &Project| p.phases[phase].atoms.iter().find(|a| a.label == l).unwrap().occ;
            println!("  {l} occupancy {:.4} (lab {:.4})", occ(&q), occ(&lab_fit));
            println!("    with the lab's Uiso {:.4}", occ(&same));
        }
        assert!((f.rwp - want).abs() <= 0.3, "{}", f.rwp);
        assert!(f.converged);
        for (label, u) in &held {
            assert_eq!(q.phases[phase].atoms.iter().find(|a| a.label == *label).unwrap().uiso, Some(*u), "{label} moved");
        }
    }
}

#[test]
fn a_table_of_another_framework_is_an_error() {
    let Some(lab) = md_lab::etoh60() else { return };
    let mut p = lab.project("results/offcenter.gpx");
    let mut t = md_table(&lab, &p);
    p.phases.retain(|ph| !ph.name.starts_with("sI"));
    let before = p.clone();
    let e = apply_md_uiso(&mut p, &t).unwrap_err();
    println!("{e}");
    assert!(e.contains("framework"));
    t.space_group = "F d -3 m".into();
    assert!(apply_md_uiso(&mut lab.project("results/offcenter.gpx"), &t).is_err());
    assert_eq!(p, before);
}
