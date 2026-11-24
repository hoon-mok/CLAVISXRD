// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Port of GSAS-II 5.10.3 `GSASIIstrMath.calcMassFracs` (UChicago Argonne, LLC; see NOTICE).

//! Phase weight fractions.

use serde::Serialize;

use crate::refine::lsq::Fit;
use crate::refine::model::{Phase, Project};
use crate::refine::params::ParamId;
use crate::scatter::Species;

#[derive(Debug, Clone, Serialize)]
pub struct WeightRow {
    pub phase: String,
    pub fraction: f64,
    /// None without a fit.
    pub sigma: Option<f64>,
}

/// Mass of the atoms in one cell, g/mol.
fn cell_mass(ph: &Phase) -> Result<f64, String> {
    ph.atoms.iter().try_fold(0.0, |sum, a| Ok(sum + Species::resolve(&a.element)?.0.mass()? * a.mult as f64 * a.occ))
}

/// Weight fraction of every phase, cell mass × phase scale over their sum. As in GSAS-II, σ come
/// from the phase scales alone: the cell masses count as exact.
pub fn weight_fractions(project: &Project, fit: Option<&Fit>) -> Result<Vec<WeightRow>, String> {
    let mass = project.phases.iter().map(cell_mass).collect::<Result<Vec<_>, _>>()?;
    let total: f64 = mass.iter().zip(&project.phases).map(|(m, ph)| m * ph.scale).sum();
    if !total.is_finite() || total == 0.0 {
        return Err(format!("weight fractions: total mass {total}"));
    }
    Ok(project
        .phases
        .iter()
        .enumerate()
        .map(|(j, ph)| {
            let fraction = mass[j] * ph.scale / total;
            let sigma = fit.map(|f| {
                let mut d = Vec::new();
                for (i, m) in mass.iter().enumerate() {
                    let own = if i == j { m / total } else { 0.0 };
                    let g = f.gradient(&ParamId::PhaseScale(i).name()).unwrap_or_default();
                    d.extend(g.into_iter().map(|(k, v)| (k, v * (own - fraction * m / total))));
                }
                f.propagate(&d)
            });
            WeightRow { phase: ph.name.clone(), fraction, sigma }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The golden fractions of every multiphase case at its GSAS-II final model.
    #[test]
    fn fractions_match_the_golden_models() {
        for case in ["syn_two_phase", "ra01_ch4", "ra02_thf", "ra03_r22n2_si", "ra04_r22n2_sii", "ra05_xe_nh_sh"] {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(case).join("final.json");
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            v["name"] = v["case"].clone();
            let p = Project::from_json(&v.to_string()).unwrap();
            for r in weight_fractions(&p, None).unwrap() {
                let want = v["weight_fractions"][&r.phase].as_f64().unwrap();
                println!("{case} {} {:.6} GSAS-II {want:.6}", r.phase, r.fraction);
                assert!((r.fraction - want).abs() < 1e-9, "{case} {}: {} vs {want}", r.phase, r.fraction);
            }
        }
    }

    #[test]
    fn masses() {
        let m = |s: &str| Species::resolve(s).unwrap().0.mass().unwrap();
        assert!((m("O") - 15.999).abs() < 1e-9 && (m("O-2") - 15.999).abs() < 1e-9 && (m("2H") - 2.014).abs() < 1e-9);
        assert!((m("D") - 2.014).abs() < 1e-9 && (m("Wa") - 18.015).abs() < 1e-9, "{}", m("Wa"));
    }
}
