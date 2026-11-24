// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Hold the Uiso of an MD table in a refinement.

use std::collections::BTreeMap;

use serde::Serialize;

use super::uiso::Table;
use super::{cartesian, norm, standard_cages, sub};
use crate::cell::Cell;
use crate::refine::model::{Constraint, Phase, Project};
use crate::refine::params::ParamId;
use crate::symmetry::{expand_site, space_group, SITE_TOL};
use crate::traj::topo::Periodic;

/// Relative difference accepted between the cell of the table and that of the phase.
const CELL_TOL: f64 = 0.03;

/// What [`apply_md_uiso`] did.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub phase: String,
    /// Atoms that got the Uiso of the table.
    pub sites: Vec<String>,
    /// Atoms (hydrogens, usually) that follow them by a constraint of the project.
    pub followers: Vec<String>,
    pub warnings: Vec<String>,
}

/// Set and hold the Uiso of the atoms that `table` names. Sites without a counterpart are listed in
/// the warnings and left as they are.
pub fn apply_md_uiso(project: &mut Project, table: &Table) -> Result<Applied, String> {
    let mut p = project.clone();
    let i = phase_of(&p, table)?;
    let phase = &mut p.phases[i];
    let mut out = Applied { phase: phase.name.clone(), sites: Vec::new(), followers: Vec::new(), warnings: Vec::new() };
    let mut values: BTreeMap<usize, f64> = BTreeMap::new();
    for r in &table.rows {
        let what = format!("{} {} ({}, {})", r.residue, r.site, r.cage, r.element);
        let found = phase.atoms.iter().position(|a| r.mapped && a.label == r.site && a.element == r.element);
        let Some(k) = found else {
            out.warnings.push(format!("{what}: no such atom in phase {}; not used", phase.name));
            continue;
        };
        if let Some(cage) = cage_at(phase, phase.atoms[k].xyz)?.filter(|c| *c != r.cage) {
            out.warnings.push(format!("{what}: the atom is in cage {cage}; not used"));
            continue;
        }
        if phase.atoms[k].adp != "I" {
            out.warnings.push(format!("{what}: the atom is anisotropic; left as it is"));
            continue;
        }
        if !(r.uiso.is_finite() && r.uiso > 0.0) {
            return Err(format!("{what}: Uiso {} is not a displacement parameter", r.uiso));
        }
        if values.insert(k, r.uiso).is_some() {
            return Err(format!("{what}: the table gives this atom twice"));
        }
    }
    if values.is_empty() {
        return Err(format!("no site of the table is an atom of phase {}", phase.name));
    }
    out.sites = values.keys().map(|k| phase.atoms[*k].label.clone()).collect();
    let mut rows = std::mem::take(&mut p.constraints);
    // A Uiso equation left with one unknown gives its value; those between known values are dropped.
    loop {
        let before = values.len();
        rows.retain(|c| !follow(c, i, &p, &mut values));
        if values.len() == before {
            break;
        }
    }
    let phase = &mut p.phases[i];
    for (k, u) in &values {
        phase.atoms[*k].uiso = Some(*u);
        if !out.sites.contains(&phase.atoms[*k].label) {
            out.followers.push(phase.atoms[*k].label.clone());
        }
    }
    let rest: Vec<&str> = (0..phase.atoms.len()).filter(|k| !values.contains_key(k)).map(|k| phase.atoms[k].label.as_str()).collect();
    if !rest.is_empty() {
        out.warnings.push(format!("not in the table, Uiso as it was: {}", rest.join(", ")));
    }
    let vars: Vec<String> = values.keys().map(|k| ParamId::Uiso(i, *k).name()).collect();
    p.refine.retain(|n| !vars.contains(n));
    rows.push(Constraint { kind: "hold".into(), mults: vec![1.0; vars.len()], vars, total: None });
    p.constraints = rows;
    *project = p;
    Ok(out)
}

/// The phase with the framework of the table.
fn phase_of(p: &Project, table: &Table) -> Result<usize, String> {
    let same = |ph: &Phase| {
        space_group(&ph.space_group).is_some_and(|s| s.symbol == table.space_group)
            && ph.cell.iter().zip(&table.cell).all(|(a, b)| (a / b - 1.0).abs() <= CELL_TOL)
    };
    let hits: Vec<usize> = (0..p.phases.len()).filter(|&i| same(&p.phases[i])).collect();
    match hits[..] {
        [i] => Ok(i),
        [] => Err(format!(
            "the table is for {} with cell {:.3?}; no phase of the project has this framework",
            table.space_group, table.cell
        )),
        _ => Err(format!("{} phases of the project have the framework of the table", hits.len())),
    }
}

/// Cage nearest to a site, where the cages of the setting are known.
fn cage_at(phase: &Phase, x: [f64; 3]) -> Result<Option<String>, String> {
    let sg = space_group(&phase.space_group).ok_or("unknown space group")?;
    let [a, b, c, al, be, ga] = phase.cell;
    let m = Cell::from_parameters(a, b, c, al, be, ga)?.vectors();
    let p = Periodic::new(m)?;
    let ops = sg.full_ops();
    let mut best: Option<(f64, String)> = None;
    for k in standard_cages(sg.symbol) {
        for centre in expand_site(&ops, k.centre, SITE_TOL) {
            let d = norm(p.min_image(cartesian(&m, sub(x, centre))));
            if best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, k.cage.clone()));
            }
        }
    }
    Ok(best.map(|b| b.1))
}

/// True when row `c` ties Uiso of phase `i` that are all known now; the last unknown one is added.
fn follow(c: &Constraint, i: usize, p: &Project, values: &mut BTreeMap<usize, f64>) -> bool {
    let atoms: Option<Vec<usize>> = c
        .vars
        .iter()
        .map(|v| match ParamId::parse(v) {
            Ok(ParamId::Uiso(q, k)) if q == i && k < p.phases[i].atoms.len() => Some(k),
            _ => None,
        })
        .collect();
    let Some(atoms) = atoms.filter(|a| a.len() == c.mults.len() && a.iter().any(|k| values.contains_key(k))) else { return false };
    let unknown: Vec<usize> = (0..atoms.len()).filter(|&k| !values.contains_key(&atoms[k])).collect();
    match c.kind.as_str() {
        "hold" => false,
        "equiv" => {
            // Every term times its multiplier is the same; where the known ones differ, nothing follows.
            let terms: Vec<f64> = (0..atoms.len()).filter_map(|k| Some(values.get(&atoms[k])? * c.mults[k])).collect();
            let common = terms[0];
            if terms.iter().any(|t| (t / common - 1.0).abs() > 1e-6) {
                return unknown.is_empty();
            }
            for u in unknown {
                values.insert(atoms[u], common / c.mults[u]);
            }
            true
        }
        _ => match unknown[..] {
            [] => true,
            [u] => {
                let known: f64 = (0..atoms.len()).filter(|k| *k != u).map(|k| c.mults[k] * values[&atoms[k]]).sum();
                let v = (c.total.unwrap_or(0.0) - known) / c.mults[u];
                let good = v.is_finite() && v > 0.0;
                if good {
                    values.insert(atoms[u], v);
                }
                good
            }
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md_thermal::uiso::Row;

    fn start() -> Project {
        let path = format!("{}/fixtures/golden/refine/syn_si_ch4/start.json", env!("CARGO_MANIFEST_DIR"));
        Project::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn table(p: &Project) -> Table {
        let row = |site: &str, cage: &str, uiso: f64| Row {
            site: site.into(),
            cage: cage.into(),
            residue: "CH4".into(),
            element: "C".into(),
            uiso,
            uij: [uiso, uiso, uiso, 0.0, 0.0, 0.0],
            biso: 0.0,
            n: 1,
            molecules: 1,
            replicates: vec![Some(uiso)],
            mapped: true,
        };
        Table {
            space_group: space_group(&p.phases[0].space_group).unwrap().symbol.into(),
            cell: p.phases[0].cell,
            md_cell: p.phases[0].cell,
            rows: vec![row("SMC", "SC", 0.021), row("LMC", "LC", 0.044)],
            frames: vec![1],
            site_moves: vec![0],
            cage_changes: vec![0],
            warnings: vec![],
            notes: vec![],
        }
    }

    #[test]
    fn values_are_set_held_and_followed_by_the_hydrogens() {
        let mut p = start();
        p.refine = vec!["0::AUiso:0".into()];
        let t = table(&p);
        let index = |l: &str| p.phases[0].atoms.iter().position(|a| a.label == l).unwrap();
        let (c, h) = (index("LMC"), index("LMH1"));
        p.refine.push(ParamId::Uiso(0, c).name());
        let done = apply_md_uiso(&mut p, &t).unwrap();
        println!("{done:?}");
        assert_eq!(done.sites.len(), 2);
        assert!(done.followers.iter().any(|l| l == "LMH1") && done.followers.iter().any(|l| l.starts_with("SMH")));
        let u = |k: usize| p.phases[0].atoms[k].uiso.unwrap();
        assert!((u(c) - 0.044).abs() < 1e-15 && (u(h) - 0.066).abs() < 1e-12, "{} {}", u(c), u(h));
        let held = p.constraints.last().unwrap();
        assert!(held.kind == "hold" && held.vars.contains(&ParamId::Uiso(0, c).name()) && held.vars.contains(&ParamId::Uiso(0, h).name()));
        assert_eq!(p.refine, ["0::AUiso:0"]);
        assert!(done.warnings.len() == 1 && done.warnings[0].contains("Uiso as it was"), "{:?}", done.warnings);
        crate::refine::constraints::ConstraintMap::new(&p, &[ParamId::Uiso(0, c), ParamId::Frac(0, c)]).unwrap();
    }

    #[test]
    fn atoms_tied_to_different_values_keep_theirs() {
        let mut p = start();
        let t = table(&p);
        let var = |l: &str| ParamId::Uiso(0, p.phases[0].atoms.iter().position(|a| a.label == l).unwrap()).name();
        let vars = vec![var("SMC"), var("LMC"), var("O1")];
        p.constraints.push(Constraint { kind: "equiv".into(), mults: vec![1.0; 3], vars, total: None });
        let before = p.phases[0].atoms[0].clone();
        assert_eq!(before.label, "O1");
        let done = apply_md_uiso(&mut p, &t).unwrap();
        assert_eq!(p.phases[0].atoms[0], before);
        assert!(done.warnings[0].contains("O1,"));
    }

    #[test]
    fn unmapped_sites_are_listed_and_not_guessed() {
        let mut p = start();
        let before = p.phases.clone();
        let mut t = table(&p);
        t.rows[0].mapped = false;
        t.rows.push(Row { site: "X9".into(), ..t.rows[1].clone() });
        t.rows[1].cage = "SC".into();
        let e = apply_md_uiso(&mut p, &t).unwrap_err();
        assert!(e.contains("no site of the table"), "{e}");
        assert_eq!(p.phases, before);
        t.rows[1].cage = "LC".into();
        let done = apply_md_uiso(&mut p, &t).unwrap();
        assert_eq!(done.sites, ["LMC"]);
        assert!(done.warnings.iter().any(|w| w.contains("X9")) && done.warnings.iter().any(|w| w.contains("SMC") && w.contains("not used")));
        assert!(done.warnings.last().unwrap().contains("SMC"));
        assert_eq!(p.phases[0].atoms.iter().find(|a| a.label == "SMC"), before[0].atoms.iter().find(|a| a.label == "SMC"));
    }

    #[test]
    fn another_framework_is_an_error() {
        let mut p = start();
        let before = p.clone();
        let mut t = table(&p);
        t.cell = t.cell.map(|v| if v < 80.0 { 17.2 } else { v });
        assert!(apply_md_uiso(&mut p, &t).unwrap_err().contains("no phase of the project has this framework"));
        let mut t = table(&p);
        t.space_group = "F d -3 m".into();
        assert!(apply_md_uiso(&mut p, &t).unwrap_err().contains("framework"));
        let mut t = table(&p);
        t.rows.push(t.rows[0].clone());
        assert!(apply_md_uiso(&mut p, &t).unwrap_err().contains("twice"));
        let mut t = table(&p);
        t.rows[0].uiso = f64::NAN;
        assert!(apply_md_uiso(&mut p, &t).unwrap_err().contains("not a displacement"));
        assert_eq!(p, before);
    }
}
