// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Port of GSAS-II 5.10.3 `GSASIImapvars` (`GenerateConstraints`, `CheckEquivalences`, `Map2Dict`,
// `Dict2Map`, `Dict2Deriv`, `ComputeDepESD`; UChicago Argonne, LLC, see NOTICE).

//! Constraints: a vary list and the project's constraint rows become independent values x and the
//! linear map `parameter = c + T·x` for every parameter that moves.
//!
//! Differences from GSAS-II: an undefined parameter, a malformed row and a `newvar` row are errors,
//! and an equivalence uses its multiplier m in the derivative (`Dict2Deriv` divides by m).
//! Coordinates (`Ax`, `dAx`) enter as shifts from their values when the map is built.

use crate::refine::lsq::Dependent;
use crate::refine::model::{Constraint, Project};
use crate::refine::params::ParamId;

/// One refined value: a parameter of the vary list, or a degree of freedom generated from a group
/// of equations (`::constr0`, ...).
#[derive(Debug, Clone, PartialEq)]
pub struct Independent {
    pub name: String,
    pub start: f64,
}

/// A parameter set from the independent values.
#[derive(Debug, Clone)]
struct Moved {
    id: ParamId,
    c: f64,
    /// (index into the independents, coefficient)
    t: Vec<(usize, f64)>,
    dependent: bool,
}

#[derive(Debug, Clone)]
pub struct ConstraintMap {
    pub independent: Vec<Independent>,
    moved: Vec<Moved>,
    /// What was ignored, held, converted or revised, as GSAS-II's warnings.
    pub warnings: Vec<String>,
}

/// Σ mult·var = total, terms in input order.
#[derive(Debug, Clone, PartialEq)]
struct Equation {
    terms: Vec<(ParamId, f64)>,
    total: f64,
}

/// dep = mult·ind for every dependent.
#[derive(Debug, Clone)]
struct Equivalence {
    ind: ParamId,
    deps: Vec<(ParamId, f64)>,
}

impl Equation {
    fn mult(&self, id: ParamId) -> f64 {
        self.terms.iter().find(|t| t.0 == id).map_or(0.0, |t| t.1)
    }

    fn show(&self) -> String {
        let mut s = String::new();
        for (k, (id, m)) in self.terms.iter().enumerate() {
            let sign = match (k, *m < 0.0) {
                (0, false) => "",
                (0, true) => "-",
                (_, false) => " + ",
                (_, true) => " - ",
            };
            let mult = if m.abs() == 1.0 { String::new() } else { format!("{}*", m.abs()) };
            s += &format!("{sign}{mult}{}", id.name());
        }
        format!("{s} = {}", self.total)
    }
}

impl Equivalence {
    fn show(&self) -> String {
        let deps: Vec<String> = self.deps.iter().map(|(d, m)| format!("{} = {m}*{}", d.name(), self.ind.name())).collect();
        deps.join(", ")
    }

    fn all(&self) -> impl Iterator<Item = ParamId> + '_ {
        self.deps.iter().map(|d| d.0).chain([self.ind])
    }
}

fn names(ids: &[ParamId]) -> String {
    ids.iter().map(|i| i.name()).collect::<Vec<_>>().join(", ")
}

/// Holds, equivalences and equations.
type Rows = (Vec<ParamId>, Vec<Equivalence>, Vec<Equation>);

/// Constraint rows as GSAS-II `ProcessConstraints`.
fn read_rows(project: &Project, rows: &[Constraint]) -> Result<Rows, String> {
    let (mut holds, mut equivs, mut eqns) = (Vec::new(), Vec::new(), Vec::new());
    for (k, row) in rows.iter().enumerate() {
        let label = || format!("constraint {k} ({} {})", row.kind, row.vars.join(", "));
        let ids = row.vars.iter().map(|v| ParamId::parse(v)).collect::<Result<Vec<_>, _>>().map_err(|e| format!("{}: {e}", label()))?;
        for (i, id) in ids.iter().enumerate() {
            project.get(*id).map_err(|e| format!("{}: {e}", label()))?;
            if ids[..i].contains(id) {
                return Err(format!("{}: {} appears twice", label(), id.name()));
            }
        }
        if ids.is_empty() || row.mults.len() != ids.len() || row.mults.iter().any(|m| !m.is_finite()) {
            return Err(format!("{}: needs one finite multiplier per variable", label()));
        }
        match row.kind.as_str() {
            "hold" => holds.extend(ids),
            "equiv" => {
                if ids.len() < 2 || row.mults.contains(&0.0) {
                    return Err(format!("{}: needs two variables and non-zero multipliers", label()));
                }
                let deps = ids[1..].iter().zip(&row.mults[1..]).map(|(&d, m)| (d, row.mults[0] / m)).collect();
                equivs.push(Equivalence { ind: ids[0], deps });
            }
            "equation" => {
                let total = row.total.filter(|t| t.is_finite()).ok_or_else(|| format!("{}: equation without a total", label()))?;
                eqns.push(Equation { terms: ids.into_iter().zip(row.mults.iter().copied()).collect(), total });
            }
            other => return Err(format!("{}: kind {other:?} not supported", label())),
        }
    }
    Ok((holds, equivs, eqns))
}

/// Equivalences that share a parameter with an equation, repeat a dependent or chain become
/// equations; returns the ones that stay (`CheckEquivalences`).
fn convert_equivalences(equivs: Vec<Equivalence>, eqns: &mut Vec<Equation>, warnings: &mut Vec<String>) -> Vec<Equivalence> {
    let in_eqns: Vec<ParamId> = eqns.iter().flat_map(|e| e.terms.iter().map(|t| t.0)).collect();
    let independents: Vec<ParamId> = equivs.iter().map(|e| e.ind).collect();
    let all_deps: Vec<ParamId> = equivs.iter().flat_map(|e| e.deps.iter().map(|d| d.0)).collect();
    let repeated = |id: ParamId| all_deps.iter().filter(|d| **d == id).count() > 1;
    let mut convert = vec![false; equivs.len()];
    loop {
        let used: Vec<ParamId> =
            in_eqns.iter().copied().chain(equivs.iter().zip(&convert).filter(|(_, c)| **c).flat_map(|(e, _)| e.all())).collect();
        let next: Vec<bool> = equivs
            .iter()
            .zip(&convert)
            .map(|(e, &c)| {
                c || e.all().any(|v| used.contains(&v))
                    || e.deps.iter().any(|(d, _)| repeated(*d) || independents.contains(d))
            })
            .collect();
        if next == convert {
            break;
        }
        convert = next;
    }
    let mut kept = Vec::new();
    for (e, c) in equivs.into_iter().zip(convert) {
        if c {
            warnings.push(format!("equivalence {} shares parameters with another constraint; used as equations", e.show()));
            eqns.extend(e.deps.iter().map(|&(d, m)| Equation { terms: vec![(e.ind, -1.0), (d, 1.0 / m)], total: 0.0 }));
        } else {
            kept.push(e);
        }
    }
    kept
}

/// Equivalences with a held or an unvaried member are dropped and their other members held.
fn usable_equivalences(equivs: Vec<Equivalence>, vary: &[ParamId], holds: &mut Vec<ParamId>, warnings: &mut Vec<String>) -> Vec<Equivalence> {
    let mut kept = Vec::new();
    for e in equivs {
        let held = e.all().any(|v| holds.contains(&v));
        let varied: Vec<ParamId> = e.all().filter(|v| vary.contains(v)).collect();
        if !held && varied.len() == e.deps.len() + 1 {
            kept.push(e);
            continue;
        }
        let why = if held { "has a held parameter" } else { "is not fully varied" };
        let rest: Vec<ParamId> = varied.into_iter().filter(|v| !holds.contains(v)).collect();
        warnings.push(if rest.is_empty() {
            format!("equivalence {} {why}; ignored", e.show())
        } else {
            format!("equivalence {} {why}; ignored, holding {}", e.show(), names(&rest))
        });
        holds.extend(rest);
    }
    kept
}

/// Held and unvaried terms go into the total; equations without a refined parameter are dropped.
/// Coordinates are shifts, 0 when not refined.
fn revise_equations(
    project: &Project,
    eqns: Vec<Equation>,
    vary: &[ParamId],
    holds: &[ParamId],
    warnings: &mut Vec<String>,
) -> Result<Vec<Equation>, String> {
    let mut kept: Vec<Equation> = Vec::new();
    for e in eqns {
        let (refined, fixed): (Vec<_>, Vec<_>) =
            e.terms.iter().copied().partition(|(id, m)| *m != 0.0 && vary.contains(id) && !holds.contains(id));
        let mut total = e.total;
        for &(id, m) in &fixed {
            if !matches!(id, ParamId::Pos(..)) {
                total -= m * project.get(id)?;
            }
        }
        if refined.is_empty() {
            if total.abs() > 1e-8 {
                warnings.push(format!("constraint {} has no refined parameter and is not met", e.show()));
            }
            continue;
        }
        if total != e.total {
            total = (total * 1e12).round() / 1e12;
        }
        let revised = Equation { terms: refined, total };
        if !fixed.is_empty() {
            warnings.push(format!("constraint {} revised to {}", e.show(), revised.show()));
        }
        kept.push(revised);
    }
    Ok(kept)
}

/// Equations that share parameters, in input order, with their sorted parameter names.
fn group_equations(eqns: &[Equation]) -> Vec<(Vec<usize>, Vec<ParamId>)> {
    let mut assigned = vec![false; eqns.len()];
    let mut groups = Vec::new();
    for i in 0..eqns.len() {
        if assigned[i] {
            continue;
        }
        assigned[i] = true;
        let mut group = vec![i];
        let mut vars: Vec<ParamId> = eqns[i].terms.iter().map(|t| t.0).collect();
        loop {
            let mut grew = false;
            for (j, e) in eqns.iter().enumerate() {
                if !assigned[j] && e.terms.iter().any(|t| vars.contains(&t.0)) {
                    assigned[j] = true;
                    grew = true;
                    group.push(j);
                    vars.extend(e.terms.iter().map(|t| t.0));
                }
            }
            if !grew {
                break;
            }
        }
        group.sort_unstable();
        vars.sort_by_key(|v| v.name());
        vars.dedup();
        groups.push((group, vars));
    }
    groups
}

fn is_zero(v: f64) -> bool {
    v.abs() <= 1e-8
}

/// `_RowEchelon` on the first rows: index of the first row that depends on the rows above it.
fn first_dependent_row(rows: &[Vec<f64>]) -> Option<usize> {
    let mut a = rows.to_vec();
    for i in 0..a.len() {
        let Some(p) = (i..a[i].len()).find(|&j| !is_zero(a[i][j])) else {
            return Some(i);
        };
        for row in a.iter_mut() {
            row.swap(i, p);
        }
        let pivot = a[i][i];
        a[i].iter_mut().for_each(|v| *v /= pivot);
        let (top, below) = a.split_at_mut(i + 1);
        for row in below {
            let f = row[i];
            row.iter_mut().zip(&top[i]).for_each(|(v, t)| *v -= f * t);
        }
    }
    None
}

/// `_FillArray`: the constraint rows completed to a non-singular square matrix.
fn fill(mut rows: Vec<Vec<f64>>, n: usize) -> Option<Vec<Vec<f64>>> {
    for i in rows.len()..n {
        let mut unit = vec![0.0; n];
        unit[i] = 1.0;
        rows.push(unit);
        if first_dependent_row(&rows).is_none() {
            continue;
        }
        let mut ok = false;
        'other: for j in (0..n).filter(|&j| j != i) {
            for v in [1.0, -1.0] {
                rows[i][j] = v;
                if first_dependent_row(&rows).is_none() {
                    ok = true;
                    break 'other;
                }
            }
            rows[i][j] = 0.0;
        }
        if !ok {
            return None;
        }
    }
    Some(rows)
}

/// `GramSchmidtOrtho` on the rows from `keep` on.
fn orthogonalise(a: &mut [Vec<f64>], keep: usize) -> Option<()> {
    let dot = |x: &[f64], y: &[f64]| -> f64 { x.iter().zip(y).map(|(p, q)| p * q).sum() };
    for j in keep..a.len() {
        let (done, rest) = a.split_at_mut(j);
        let row = &mut rest[0];
        for r in done.iter() {
            let f = dot(r, row) / dot(r, r);
            row.iter_mut().zip(r).for_each(|(v, p)| *v -= p * f);
        }
        let norm = dot(row, row).sqrt();
        if is_zero(norm) {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= norm);
    }
    Some(())
}

fn invert(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> =
        a.iter().enumerate().map(|(i, r)| r.iter().copied().chain((0..n).map(|j| if i == j { 1.0 } else { 0.0 })).collect()).collect();
    for i in 0..n {
        let p = (i..n).max_by(|&x, &y| m[x][i].abs().total_cmp(&m[y][i].abs()))?;
        if m[p][i].abs() < 1e-14 {
            return None;
        }
        m.swap(i, p);
        let d = m[i][i];
        m[i].iter_mut().for_each(|v| *v /= d);
        let pivot = m[i].clone();
        for (k, row) in m.iter_mut().enumerate() {
            if k != i {
                let f = row[i];
                row.iter_mut().zip(&pivot).for_each(|(v, q)| *v -= f * q);
            }
        }
    }
    Some(m.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// The equations of `rows` (first dependent row at `bad`) that cannot hold together.
fn conflict(eqns: &[&Equation], rows: &[Vec<f64>], bad: usize) -> String {
    let involved: Vec<String> = (0..=bad)
        .filter(|&k| {
            let rest: Vec<Vec<f64>> = (0..=bad).filter(|&i| i != k).map(|i| rows[i].clone()).collect();
            first_dependent_row(&rest).is_none()
        })
        .map(|k| eqns[k].show())
        .collect();
    format!("conflicting or redundant constraints: {}", involved.join("; "))
}

impl ConstraintMap {
    /// Map for `vary` under `project.constraints`.
    pub fn new(project: &Project, vary: &[ParamId]) -> Result<Self, String> {
        let mut warnings = Vec::new();
        let (mut holds, equivs, mut eqns) = read_rows(project, &project.constraints)?;
        let equivs = convert_equivalences(equivs, &mut eqns, &mut warnings);
        let equivs = usable_equivalences(equivs, vary, &mut holds, &mut warnings);
        let mut eqns = revise_equations(project, eqns, vary, &holds, &mut warnings)?;
        let mut seen: Vec<Equation> = Vec::new();
        eqns.retain(|e| {
            let sorted = |e: &Equation| {
                let mut t = e.terms.clone();
                t.sort_by_key(|t| t.0.name());
                (t, e.total)
            };
            let duplicate = seen.iter().any(|s| sorted(s) == sorted(e));
            if duplicate {
                warnings.push(format!("duplicate constraint {} ignored", e.show()));
            } else {
                seen.push(e.clone());
            }
            !duplicate
        });

        let dependent: Vec<ParamId> =
            equivs.iter().flat_map(|e| e.deps.iter().map(|d| d.0)).chain(eqns.iter().flat_map(|e| e.terms.iter().map(|t| t.0))).collect();
        let mut independent = Vec::new();
        let mut moved = Vec::new();
        for &id in vary.iter().filter(|id| !holds.contains(id) && !dependent.contains(id)) {
            moved.push(Moved { id, c: 0.0, t: vec![(independent.len(), 1.0)], dependent: false });
            independent.push(Independent { name: id.name(), start: project.get(id)? });
        }
        let base = |id: ParamId| if matches!(id, ParamId::Pos(..)) { project.get(id) } else { Ok(0.0) };
        for e in &equivs {
            let i = moved.iter().find(|m| m.id == e.ind).expect("kept equivalences vary their independent").t[0].0;
            for &(d, m) in &e.deps {
                moved.push(Moved { id: d, c: base(d)? - m * base(e.ind)?, t: vec![(i, m)], dependent: true });
            }
        }
        let mut generated = 0;
        for (group, vars) in group_equations(&eqns) {
            let members: Vec<&Equation> = group.iter().map(|&g| &eqns[g]).collect();
            let rows: Vec<Vec<f64>> = members.iter().map(|e| vars.iter().map(|&v| e.mult(v)).collect()).collect();
            if let Some(bad) = first_dependent_row(&rows) {
                return Err(conflict(&members, &rows, bad));
            }
            let singular = || format!("constraints cannot be solved: {}", members.iter().map(|e| e.show()).collect::<Vec<_>>().join("; "));
            let mut a = fill(rows, vars.len()).ok_or_else(singular)?;
            orthogonalise(&mut a, group.len()).ok_or_else(singular)?;
            let inv = invert(&a).ok_or_else(singular)?;
            let first = independent.len();
            let shifts = vars.iter().map(|&v| Ok(project.get(v)? - base(v)?)).collect::<Result<Vec<f64>, String>>()?;
            for row in &a[group.len()..] {
                let start = row.iter().zip(&shifts).map(|(m, v)| m * v).sum();
                independent.push(Independent { name: format!("::constr{generated}"), start });
                generated += 1;
            }
            for (row, &id) in inv.iter().zip(&vars) {
                let c = base(id)? + row.iter().zip(&members).map(|(r, e)| r * e.total).sum::<f64>();
                let t = row[group.len()..].iter().enumerate().filter(|(_, r)| **r != 0.0).map(|(k, r)| (first + k, *r)).collect();
                moved.push(Moved { id, c, t, dependent: true });
            }
        }
        Ok(ConstraintMap { independent, moved, warnings })
    }

    pub fn start(&self) -> Vec<f64> {
        self.independent.iter().map(|i| i.start).collect()
    }

    /// Set every moved parameter of `project` from the independent values (`Dict2Map`).
    pub fn apply(&self, project: &mut Project, x: &[f64]) -> Result<(), String> {
        self.moved.iter().try_for_each(|m| project.set(m.id, m.value(x)))
    }

    /// Parameters whose derivative is needed, one per column for [`ConstraintMap::columns`].
    pub fn parameters(&self) -> Vec<ParamId> {
        self.moved.iter().filter(|m| !m.t.is_empty()).map(|m| m.id).collect()
    }

    /// ∂/∂x from the derivatives of [`ConstraintMap::parameters`] (`Dict2Deriv`).
    pub fn columns(&self, d: &[Vec<f64>]) -> Vec<Vec<f64>> {
        let n = d.first().map_or(0, Vec::len);
        let mut out = vec![vec![0.0; n]; self.independent.len()];
        for (m, col) in self.moved.iter().filter(|m| !m.t.is_empty()).zip(d) {
            for &(i, f) in &m.t {
                out[i].iter_mut().zip(col).for_each(|(o, v)| *o += f * v);
            }
        }
        out
    }

    /// The dependent parameters at `x` with covariance `cov` of the independent values
    /// (`ComputeDepESD`: σ² = t·C·tᵀ).
    pub fn dependents(&self, x: &[f64], cov: &[Vec<f64>]) -> Vec<Dependent> {
        self.moved
            .iter()
            .filter(|m| m.dependent)
            .map(|m| {
                let var: f64 = m.t.iter().flat_map(|&(i, a)| m.t.iter().map(move |&(j, b)| a * b * cov[i][j])).sum();
                Dependent { name: m.id.name(), value: m.value(x), sigma: var.max(0.0).sqrt(), gradient: m.t.clone() }
            })
            .collect()
    }
}

impl Moved {
    fn value(&self, x: &[f64]) -> f64 {
        self.c + self.t.iter().map(|&(i, f)| f * x[i]).sum::<f64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expdata;
    use crate::refine::lsq::{fit, Controls, Observed};
    use serde_json::Value;
    use std::path::PathBuf;

    fn file(name: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(name)).unwrap()
    }

    fn project(constraints: Vec<Constraint>) -> Project {
        let mut p = Project::from_json(&file("syn_si_ch4/start.json")).unwrap();
        p.constraints = constraints;
        p
    }

    fn row(kind: &str, vars: &[&str], mults: &[f64], total: Option<f64>) -> Constraint {
        Constraint { kind: kind.into(), vars: vars.iter().map(|v| v.to_string()).collect(), mults: mults.to_vec(), total }
    }

    fn ids(names: &[&str]) -> Vec<ParamId> {
        names.iter().map(|n| ParamId::parse(n).unwrap()).collect()
    }

    /// The truth model of the synthetic sI case and its data.
    fn truth() -> (Project, Observed) {
        let mut v: Value = serde_json::from_str(&file("syn_si_ch4/start.json")).unwrap();
        let mut hist = v["truth"]["histogram"].clone();
        hist["data"] = v["histogram"]["data"].clone();
        v["histogram"] = hist;
        v["phases"] = v["truth"]["phases"].clone();
        v["constraints"] = Value::Array(vec![]);
        let p = Project::from_json(&v.to_string()).unwrap();
        let d = expdata::parse(&file("syn_si_ch4/data.csv")).unwrap();
        let [lo, hi] = p.histogram.limits;
        let sigma = d.sigma.unwrap();
        let keep: Vec<usize> = (0..d.two_theta.len()).filter(|&i| d.two_theta[i] >= lo && d.two_theta[i] <= hi).collect();
        let pick = |v: &[f64]| keep.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        let obs = Observed::from_sigma(pick(&d.two_theta), pick(&d.intensity), &pick(&sigma));
        (p, obs)
    }

    /// Every constraint set of `constraints.json` against GSAS-II `GSASIImapvars`.
    #[test]
    fn maps_match_gsas() {
        let golden: Value = serde_json::from_str(&file("constraints.json")).unwrap();
        for (case, g) in golden.as_object().unwrap() {
            let rows: Vec<Constraint> = serde_json::from_value(g["constraints"].clone()).unwrap();
            let mut p = project(rows);
            let vary: Vec<ParamId> = g["vary"].as_array().unwrap().iter().map(|n| ParamId::parse(n.as_str().unwrap()).unwrap()).collect();
            let map = ConstraintMap::new(&p, &vary);
            if !g["error"].as_str().unwrap().is_empty() {
                println!("{case}: {}", map.as_ref().unwrap_err());
                assert!(map.is_err(), "{case}");
                continue;
            }
            let map = map.unwrap();
            println!("{case}: {:?}", map.warnings);
            let got: Vec<&str> = map.independent.iter().map(|i| i.name.as_str()).collect();
            let want: Vec<&str> = g["independent"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
            assert_eq!(got, want, "{case}");
            assert_eq!(!map.warnings.is_empty(), !g["warning"].as_str().unwrap().is_empty(), "{case}: {:?}", map.warnings);
            let check = |p: &Project, x: &[f64], want: &Value, what: &str| {
                for (n, v) in want.as_object().unwrap() {
                    let have = match got.iter().position(|g| g == n) {
                        Some(i) => x[i],
                        None => p.get(ParamId::parse(n).unwrap()).unwrap(),
                    };
                    assert!((have - v.as_f64().unwrap()).abs() < 1e-11, "{case} {what} {n}: {have} vs {v}");
                }
            };
            let mut x = map.start();
            map.apply(&mut p, &x).unwrap();
            check(&p, &x, &g["values"], "start");
            x.iter_mut().enumerate().for_each(|(k, v)| *v += 0.001 * (k + 1) as f64);
            map.apply(&mut p, &x).unwrap();
            check(&p, &x, &g["shifted"], "shifted");
            let n = x.len();
            let cov: Vec<Vec<f64>> = (0..n)
                .map(|i| (0..n).map(|j| 1e-6 * (i.min(j) + 1) as f64 * if i == j { 2.0 } else { 0.5 }).collect())
                .collect();
            let deps = map.dependents(&x, &cov);
            let esd = g["dep_esd"].as_object().unwrap();
            assert_eq!(deps.len(), esd.len(), "{case}");
            for Dependent { name, sigma: s, .. } in deps {
                let w = esd[&name].as_f64().unwrap();
                assert!((s - w).abs() < 1e-11, "{case} σ {name}: {s} vs {w}");
            }
        }
    }

    /// The carbon atoms of both cages forced to one occupancy, from different start values.
    #[test]
    fn equivalent_occupancies_stay_equal_after_a_fit() {
        let (mut p, obs) = truth();
        p.constraints = vec![row("equiv", &["0::Afrac:9", "0::Afrac:14"], &[1.0, 1.0], None)];
        p.set(ParamId::Frac(0, 14), 0.7).unwrap();
        let f = fit(&mut p, &obs, &ids(&[":0:Scale", "0::Afrac:9", "0::Afrac:14"]), &Controls::default()).unwrap();
        assert_eq!(f.names, [":0:Scale", "0::Afrac:9"]);
        assert!(f.converged);
        assert_eq!(p.get(ParamId::Frac(0, 9)).unwrap(), p.get(ParamId::Frac(0, 14)).unwrap());
        assert_eq!(f.dependent[0].name, "0::Afrac:14");
        assert!((f.dependent[0].sigma - f.sigma[1]).abs() < 1e-15 && f.sigma[1] > 0.0);
    }

    #[test]
    fn sum_of_occupancies_holds_after_a_fit() {
        let (mut p, obs) = truth();
        let (sc, lc) = (ParamId::Frac(0, 9), ParamId::Frac(0, 14));
        p.constraints = vec![row("equation", &["0::Afrac:9", "0::Afrac:14"], &[1.0, 1.0], Some(1.0))];
        p.set(sc, 0.3).unwrap();
        let before = p.get(sc).unwrap() + p.get(lc).unwrap();
        assert!((before - 1.0).abs() > 0.1, "the start must break the equation, sum {before}");
        let f = fit(&mut p, &obs, &[ParamId::HistScale, sc, lc], &Controls::default()).unwrap();
        let sum = p.get(sc).unwrap() + p.get(lc).unwrap();
        println!("occ {} + {} = {sum}, {} cycles, Rwp {:.3}", p.get(sc).unwrap(), p.get(lc).unwrap(), f.cycles.len(), f.rwp);
        assert!((sum - 1.0).abs() < 1e-10, "sum {sum}");
        assert_eq!(f.names, [":0:Scale", "::constr0"]);
        // occ_SC = 1 − occ_LC: both move with the one degree of freedom, with equal σ.
        assert!((f.dependent[0].sigma - f.dependent[1].sigma).abs() < 1e-12 && f.dependent[0].sigma > 0.0);
    }

    /// One-direction cases by hand; with two free directions J is read off by unit steps of x and
    /// σ² = J·C·Jᵀ is written out term by term.
    #[test]
    fn dependent_sigma_is_j_c_jt() {
        let p = project(vec![row("equation", &["0::Afrac:9", "0::Afrac:10"], &[2.0, -48.0], Some(0.0))]);
        let map = ConstraintMap::new(&p, &ids(&["0::Afrac:9", "0::Afrac:10"])).unwrap();
        // 2a = 48b leaves one direction: (a, b) = x·(24, 1)/‖·‖, names sorted ":10" before ":9".
        let len = (24.0f64 * 24.0 + 1.0).sqrt();
        let var = 4e-6;
        let deps = map.dependents(&map.start(), &[vec![var]]);
        assert_eq!(deps[0].name, "0::Afrac:10");
        assert!((deps[0].sigma - var.sqrt() / len).abs() < 1e-15);
        assert!((deps[1].sigma - 24.0 * var.sqrt() / len).abs() < 1e-15);
        // Equivalence b = 2a with a correlated neighbour: σ_b = 2σ_a, the neighbour drops out.
        let p = project(vec![row("equiv", &["0::AUiso:0", "0::AUiso:1"], &[2.0, 1.0], None)]);
        let map = ConstraintMap::new(&p, &ids(&["0::AUiso:0", "0::AUiso:1", "0::AUiso:3"])).unwrap();
        let deps = map.dependents(&map.start(), &[vec![9e-6, 1e-6], vec![1e-6, 5e-6]]);
        assert!((deps[0].sigma - 2.0 * 3e-3).abs() < 1e-15, "{deps:?}");
        // Two free directions: a = t1·x with C, against the sum written out.
        let p = project(vec![row("equation", &["0::Afrac:9", "0::Afrac:10", "0::Afrac:11"], &[1.0, 1.0, 1.0], Some(1.2))]);
        let map = ConstraintMap::new(&p, &ids(&["0::Afrac:9", "0::Afrac:10", "0::Afrac:11"])).unwrap();
        let c = [[4e-6, -1e-6], [-1e-6, 2e-6]];
        let at = |x: [f64; 2]| -> Vec<f64> { map.moved.iter().map(|m| m.value(&x)).collect() };
        let (o, e0, e1) = (at([0.0, 0.0]), at([1.0, 0.0]), at([0.0, 1.0]));
        for (k, d) in map.dependents(&[0.0, 0.0], &[c[0].to_vec(), c[1].to_vec()]).iter().enumerate() {
            let (j0, j1) = (e0[k] - o[k], e1[k] - o[k]);
            let want = (j0 * j0 * c[0][0] + 2.0 * j0 * j1 * c[0][1] + j1 * j1 * c[1][1]).sqrt();
            assert!((d.sigma - want).abs() < 1e-15, "{}: {} vs {want}", d.name, d.sigma);
        }
    }

    /// The equivalence derivative carries its multiplier: columns of the map equal a difference of
    /// the model along the independent value.
    #[test]
    fn mapped_columns_match_differences() {
        let (mut p, obs) = truth();
        p.constraints = vec![
            row("equiv", &["0::AUiso:9", "0::AUiso:10", "0::AUiso:11"], &[1.5, 1.0, 1.0], None),
            row("equation", &["0::Afrac:9", "0::Afrac:14"], &[1.0, 1.0], Some(1.7)),
        ];
        let vary = ids(&["0::AUiso:9", "0::AUiso:10", "0::AUiso:11", "0::Afrac:9", "0::Afrac:14"]);
        let map = ConstraintMap::new(&p, &vary).unwrap();
        let x0 = map.start();
        map.apply(&mut p, &x0).unwrap();
        let mut fwd = crate::refine::forward::Forward::new(&p, obs.x.clone()).unwrap();
        let jac = crate::refine::jacobian::jacobian(&mut fwd, &p, &map.parameters()).unwrap();
        for (i, col) in map.columns(&jac.columns).iter().enumerate() {
            let h = 1e-5;
            let mut y = [h, -h].map(|s| {
                let mut x = x0.clone();
                x[i] += s;
                let mut q = p.clone();
                map.apply(&mut q, &x).unwrap();
                fwd.calc(&q).unwrap().ycalc
            });
            let down = std::mem::take(&mut y[1]);
            let fd: Vec<f64> = y[0].iter().zip(&down).map(|(a, b)| (a - b) / (2.0 * h)).collect();
            let num: f64 = col.iter().zip(&fd).map(|(a, b)| (a - b).powi(2)).sum();
            let den: f64 = fd.iter().map(|v| v * v).sum();
            let r = (num / den).sqrt();
            println!("{:12} mapped column vs difference {r:.2e}", map.independent[i].name);
            assert!(r < 1e-4, "{}: {r:e}", map.independent[i].name);
        }
    }

    #[test]
    fn holds_and_fixed_values() {
        let (mut p, obs) = truth();
        let held = p.get(ParamId::Uiso(0, 9)).unwrap();
        p.constraints = vec![row("hold", &["0::AUiso:9"], &[1.0], None), row("equation", &["0::Afrac:9"], &[1.0], Some(0.6))];
        let f = fit(&mut p, &obs, &ids(&[":0:Scale", "0::AUiso:9", "0::Afrac:9"]), &Controls::default()).unwrap();
        assert_eq!(f.names, [":0:Scale"]);
        assert_eq!(p.get(ParamId::Uiso(0, 9)).unwrap(), held);
        assert_eq!(p.get(ParamId::Frac(0, 9)).unwrap(), 0.6);
        assert_eq!((f.dependent[0].name.as_str(), f.dependent[0].sigma), ("0::Afrac:9", 0.0));
    }

    /// Coordinates tie as shifts: atoms at different y move together and keep their distance.
    #[test]
    fn coordinates_tie_as_shifts() {
        let mut p = project(vec![row("equiv", &["0::dAz:10", "0::dAz:15"], &[1.0, 1.0], None)]);
        let (a, b) = (ParamId::Pos(0, 10, 2), ParamId::Pos(0, 15, 2));
        let (za, zb) = (p.get(a).unwrap(), p.get(b).unwrap());
        let map = ConstraintMap::new(&p, &[a, b]).unwrap();
        map.apply(&mut p, &[za + 0.01]).unwrap();
        assert!((p.get(a).unwrap() - za - 0.01).abs() < 1e-12 && (p.get(b).unwrap() - zb - 0.01).abs() < 1e-12);
        p.constraints = vec![row("equation", &["0::dAz:10", "0::dAz:15"], &[1.0, 1.0], Some(0.0))];
        let map = ConstraintMap::new(&p, &[a, b]).unwrap();
        let (za, zb) = (p.get(a).unwrap(), p.get(b).unwrap());
        let x = map.start();
        assert!(x[0].abs() < 1e-12);
        map.apply(&mut p, &[0.01]).unwrap();
        let (da, db) = (p.get(a).unwrap() - za, p.get(b).unwrap() - zb);
        assert!(da.abs() > 1e-3 && (da + db).abs() < 1e-12, "opposite shifts {da} {db}");
    }

    #[test]
    fn conflicts_and_bad_rows_name_their_parameters() {
        let vary = ids(&["0::Afrac:9", "0::Afrac:10", "0::Afrac:14"]);
        let sum = |total| row("equation", &["0::Afrac:9", "0::Afrac:14"], &[1.0, 1.0], Some(total));
        let err = |rows| ConstraintMap::new(&project(rows), &vary).expect_err("must fail");
        let e = err(vec![row("equation", &["0::Afrac:10", "0::Afrac:14"], &[1.0, 2.0], Some(1.0)), sum(1.0), sum(2.0)]);
        println!("{e}");
        assert!(e.contains("0::Afrac:9 + 0::Afrac:14 = 1;") && e.contains("0::Afrac:9 + 0::Afrac:14 = 2"), "{e}");
        assert!(!e.contains("Afrac:10"), "only the conflicting pair: {e}");
        for (rows, want) in [
            (vec![row("equation", &["0::Afrac:9", "0::Afrac:99"], &[1.0, 1.0], Some(1.0))], "0::Afrac:99"),
            (vec![row("equation", &["0::Afrac:9"], &[1.0], None)], "without a total"),
            (vec![row("equation", &["0::Afrac:9", "0::Afrac:10"], &[1.0], Some(1.0))], "multiplier"),
            (vec![row("newvar", &["0::Afrac:9"], &[1.0], None)], "not supported"),
            (vec![row("equiv", &["0::Afrac:9", "0::Afrac:9"], &[1.0, 1.0], None)], "twice"),
        ] {
            let e = err(rows);
            println!("{e}");
            assert!(e.contains(want), "{e}");
        }
    }
}
