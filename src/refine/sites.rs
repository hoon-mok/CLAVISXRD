// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Where the atoms of a phase sit: number of sites per cell, site symmetry, Wyckoff letter and,
//! for a guest, the nearest cage centre. Unexpected counts come with their cause as a sentence.

use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::refine::guests::centres;
use crate::refine::model::{Phase, Project};
use crate::symmetry::{expand_site, space_group, SymOp};

const TABLE: &str = include_str!("../../fixtures/structures/wyckoff.json");
/// Fractional tolerance of a site, as the multiplicities of the engine.
const ON_SITE: f64 = 1e-4;
/// Å: an atom this near a site of higher symmetry is reported.
pub const NEAR: f64 = 0.05;
/// Å: two atoms of a molecule this near count as one position.
const SAME_ATOM: f64 = 0.02;

type Rot = [[i32; 3]; 3];

/// Point groups by their numbers of operations of each kind: -6, -4, -3, m, -1, 1, 2, 3, 4, 6.
const POINT_GROUPS: [(&str, [u8; 10]); 32] = [
    ("1", [0, 0, 0, 0, 0, 1, 0, 0, 0, 0]),
    ("-1", [0, 0, 0, 0, 1, 1, 0, 0, 0, 0]),
    ("2", [0, 0, 0, 0, 0, 1, 1, 0, 0, 0]),
    ("m", [0, 0, 0, 1, 0, 1, 0, 0, 0, 0]),
    ("2/m", [0, 0, 0, 1, 1, 1, 1, 0, 0, 0]),
    ("222", [0, 0, 0, 0, 0, 1, 3, 0, 0, 0]),
    ("mm2", [0, 0, 0, 2, 0, 1, 1, 0, 0, 0]),
    ("mmm", [0, 0, 0, 3, 1, 1, 3, 0, 0, 0]),
    ("4", [0, 0, 0, 0, 0, 1, 1, 0, 2, 0]),
    ("-4", [0, 2, 0, 0, 0, 1, 1, 0, 0, 0]),
    ("4/m", [0, 2, 0, 1, 1, 1, 1, 0, 2, 0]),
    ("422", [0, 0, 0, 0, 0, 1, 5, 0, 2, 0]),
    ("4mm", [0, 0, 0, 4, 0, 1, 1, 0, 2, 0]),
    ("-42m", [0, 2, 0, 2, 0, 1, 3, 0, 0, 0]),
    ("4/mmm", [0, 2, 0, 5, 1, 1, 5, 0, 2, 0]),
    ("3", [0, 0, 0, 0, 0, 1, 0, 2, 0, 0]),
    ("-3", [0, 0, 2, 0, 1, 1, 0, 2, 0, 0]),
    ("32", [0, 0, 0, 0, 0, 1, 3, 2, 0, 0]),
    ("3m", [0, 0, 0, 3, 0, 1, 0, 2, 0, 0]),
    ("-3m", [0, 0, 2, 3, 1, 1, 3, 2, 0, 0]),
    ("6", [0, 0, 0, 0, 0, 1, 1, 2, 0, 2]),
    ("-6", [2, 0, 0, 1, 0, 1, 0, 2, 0, 0]),
    ("6/m", [2, 0, 2, 1, 1, 1, 1, 2, 0, 2]),
    ("622", [0, 0, 0, 0, 0, 1, 7, 2, 0, 2]),
    ("6mm", [0, 0, 0, 6, 0, 1, 1, 2, 0, 2]),
    ("-6m2", [2, 0, 0, 4, 0, 1, 3, 2, 0, 0]),
    ("6/mmm", [2, 0, 2, 7, 1, 1, 7, 2, 0, 2]),
    ("23", [0, 0, 0, 0, 0, 1, 3, 8, 0, 0]),
    ("m-3", [0, 0, 8, 3, 1, 1, 3, 8, 0, 0]),
    ("432", [0, 0, 0, 0, 0, 1, 9, 8, 6, 0]),
    ("-43m", [0, 6, 0, 6, 0, 1, 3, 8, 0, 0]),
    ("m-3m", [0, 6, 8, 9, 1, 1, 9, 8, 6, 0]),
];

/// The Hermann–Mauguin symbol of the point group these rotation parts form, without a setting.
pub fn point_group(rotations: &[Rot]) -> String {
    let mut counts = [0u8; 10];
    for r in rotations {
        let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1]) - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
        let kind = match (det, r[0][0] + r[1][1] + r[2][2]) {
            (-1, -2) => 0,
            (-1, -1) => 1,
            (-1, 0) => 2,
            (-1, 1) => 3,
            (-1, -3) => 4,
            (1, 3) => 5,
            (1, -1) => 6,
            (1, 0) => 7,
            (1, 1) => 8,
            (1, 2) => 9,
            _ => return format!("{} operations", rotations.len()),
        };
        counts[kind] += 1;
    }
    POINT_GROUPS.iter().find(|(_, c)| *c == counts).map_or_else(|| format!("{} operations", rotations.len()), |(name, _)| name.to_string())
}

/// One Wyckoff position: its name (`6c`), multiplicity and representative point as a map of x, y, z.
struct Entry {
    name: String,
    mult: u32,
    point: SymOp,
}

/// The table's entries for a space group; empty for a group outside the table.
fn entries(symbol: &str) -> Vec<Entry> {
    #[derive(Deserialize)]
    struct Row {
        letter: String,
        mult: u32,
        point: String,
    }
    #[derive(Deserialize)]
    struct File {
        groups: std::collections::BTreeMap<String, Vec<Row>>,
    }
    let plain = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    let file: File = serde_json::from_str(TABLE).expect("wyckoff.json is checked by the tests");
    file.groups
        .into_iter()
        .find(|(name, _)| plain(name) == plain(symbol))
        .map(|(_, rows)| {
            rows.into_iter()
                .map(|r| Entry { name: format!("{}{}", r.mult, r.letter), mult: r.mult, point: SymOp::parse(&r.point.replace("2x", "x+x")).expect("wyckoff.json is checked by the tests") })
                .collect()
        })
        .unwrap_or_default()
}

/// Solve the small system `a q = b` (Gauss, with pivoting); None when it is singular.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let pivot = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[pivot][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, pivot);
        b.swap(c, pivot);
        for r in 0..n {
            if r != c {
                let f = a[r][c] / a[c][c];
                for k in c..n {
                    a[r][k] -= f * a[c][k];
                }
                b[r] -= f * b[c];
            }
        }
    }
    Some((0..n).map(|i| b[i] / a[i][i]).collect())
}

struct Group {
    ops: Vec<SymOp>,
    /// The cell vectors in Cartesian coordinates (Å).
    v: [[f64; 3]; 3],
    table: Vec<Entry>,
}

/// What the symmetry says about one position.
struct At {
    mult: u32,
    symmetry: String,
    wyckoff: Option<String>,
    near: Option<String>,
}

impl Group {
    fn new(symbol: &str, cell: [f64; 6]) -> Result<Self, String> {
        let [a, b, c, al, be, ga] = cell;
        let ops = space_group(symbol).ok_or_else(|| format!("unknown space group {symbol:?}"))?.full_ops();
        Ok(Group { ops, v: Cell::from_parameters(a, b, c, al, be, ga)?.vectors(), table: entries(symbol) })
    }

    fn of(ph: &Phase) -> Result<Self, String> {
        Group::new(&ph.space_group, ph.cell).map_err(|e| format!("phase {}: {e}", ph.name))
    }

    /// Length (Å) of a difference of fractional positions, the nearest image taken.
    fn length(&self, d: [f64; 3]) -> f64 {
        let d = d.map(|x| x - x.round());
        (0..3).map(|k| (d[0] * self.v[0][k] + d[1] * self.v[1][k] + d[2] * self.v[2][k]).powi(2)).sum::<f64>().sqrt()
    }

    fn apart(&self, a: [f64; 3], b: [f64; 3]) -> f64 {
        self.length(std::array::from_fn(|k| a[k] - b[k]))
    }

    /// The operations that leave `x` where it is.
    fn fixing(&self, x: [f64; 3]) -> Vec<&SymOp> {
        let moved = |op: &SymOp| op.apply(x).iter().zip(x).map(|(a, b)| (a - b - (a - b).round()).abs()).fold(0.0, f64::max);
        self.ops.iter().filter(|op| moved(op) < ON_SITE).collect()
    }

    /// Is `p` on the position `e`, for some value of its free coordinates?
    fn on(&self, e: &Entry, p: [f64; 3]) -> bool {
        let free: Vec<usize> = (0..3).filter(|&j| (0..3).any(|i| e.point.rot[i][j] != 0)).collect();
        let m = |i: usize, j: usize| e.point.rot[i][j] as f64;
        (0..27).any(|n| {
            let shift = [n % 3, n / 3 % 3, n / 9].map(|s| s as f64 - 1.0);
            let t: [f64; 3] = std::array::from_fn(|i| p[i] + shift[i] - e.point.trans[i]);
            let normal = free.iter().map(|&a| free.iter().map(|&b| (0..3).map(|i| m(i, a) * m(i, b)).sum()).collect()).collect();
            let rhs = free.iter().map(|&a| (0..3).map(|i| m(i, a) * t[i]).sum()).collect();
            let Some(q) = solve(normal, rhs) else { return false };
            let rest: [f64; 3] = std::array::from_fn(|i| free.iter().zip(&q).map(|(&j, v)| m(i, j) * v).sum::<f64>() - t[i]);
            (0..3).map(|k| (rest[0] * self.v[0][k] + rest[1] * self.v[1][k] + rest[2] * self.v[2][k]).powi(2)).sum::<f64>().sqrt() < 0.005
        })
    }

    fn wyckoff(&self, x: [f64; 3], mult: u32) -> Option<String> {
        let images = expand_site(&self.ops, x, ON_SITE);
        self.table.iter().filter(|e| e.mult == mult).find(|e| images.iter().any(|p| self.on(e, *p))).map(|e| e.name.clone())
    }

    fn at(&self, x: [f64; 3]) -> At {
        let rotations = |ops: &[&SymOp]| ops.iter().map(|op| op.rot).collect::<Vec<_>>();
        let fixed = self.fixing(x);
        let mult = expand_site(&self.ops, x, ON_SITE).len() as u32;
        // Operations that nearly keep the atom mark a site of higher symmetry next to it: their
        // images of the atom have that site as their mean.
        let step = |op: &SymOp| -> [f64; 3] {
            let y = op.apply(x);
            std::array::from_fn(|k| y[k] - x[k] - (y[k] - x[k]).round())
        };
        let almost: Vec<&SymOp> = self.ops.iter().filter(|op| self.length(step(op)) < 2.0 * NEAR).collect();
        let near = (almost.len() > fixed.len())
            .then(|| {
                let site: [f64; 3] = std::array::from_fn(|k| x[k] + almost.iter().map(|op| step(op)[k]).sum::<f64>() / almost.len() as f64);
                let (off, there) = (self.apart(site, x), expand_site(&self.ops, site, ON_SITE).len() as u32);
                let name = self.wyckoff(site, there).unwrap_or_else(|| format!("a site of symmetry {}", point_group(&rotations(&almost))));
                (off <= NEAR && there < mult).then(|| format!("{off:.2} Å off {name}: counted {mult} times (the site has {there}), occupancy scaled"))
            })
            .flatten();
        At { mult, symmetry: point_group(&rotations(&fixed)), wyckoff: self.wyckoff(x, mult), near }
    }
}

/// One atom of the site table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiteRow {
    pub label: String,
    pub element: String,
    /// Sites per cell at the atom's position.
    pub mult: u32,
    /// Sites per cell the project stores for the atom.
    pub stored_mult: u32,
    pub site_symmetry: String,
    /// Absent for a space group outside `fixtures/structures/wyckoff.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wyckoff: Option<String>,
    /// For an atom of a guest: the nearest cage centre and how far it is (Å).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cage_distance: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// The site table of one phase.
pub fn site_table(project: &Project, phase: &str) -> Result<Vec<SiteRow>, String> {
    let ph = project.phases.iter().find(|ph| ph.name == phase).ok_or_else(|| format!("no phase {phase:?}"))?;
    let g = Group::of(ph)?;
    let cages: Vec<(&str, [f64; 3])> = ph
        .framework
        .as_deref()
        .and_then(centres)
        .unwrap_or_default()
        .iter()
        .flat_map(|(name, x)| expand_site(&g.ops, *x, ON_SITE).into_iter().map(move |image| (*name, image)))
        .collect();
    let guest = |label: &String| project.cages.iter().any(|c| c.phase == phase && c.atoms.contains(label));
    let mut rows: Vec<SiteRow> = ph
        .atoms
        .iter()
        .map(|a| {
            let at = g.at(a.xyz);
            let nearest = guest(&a.label).then(|| cages.iter().map(|(name, x)| (*name, g.apart(a.xyz, *x))).min_by(|p, q| p.1.total_cmp(&q.1))).flatten();
            let mut notes = Vec::new();
            if a.mult != at.mult {
                notes.push(format!("{} sites are stored where the position has {}: its occupancy counts {:.3} times", a.mult, at.mult, a.mult as f64 / at.mult as f64));
            }
            notes.extend(at.near);
            SiteRow {
                label: a.label.clone(),
                element: a.element.clone(),
                mult: at.mult,
                stored_mult: a.mult,
                site_symmetry: at.symmetry,
                wyckoff: at.wyckoff,
                cage: nearest.map(|n| n.0.to_string()),
                cage_distance: nearest.map(|n| n.1),
                notes,
            }
        })
        .collect();
    for body in &ph.bodies {
        let fixed = g.fixing(body.origin);
        let atoms: Vec<_> = body.atoms.iter().filter_map(|l| ph.atoms.iter().find(|a| a.label == *l)).collect();
        let kept = fixed.iter().filter(|op| atoms.iter().all(|a| atoms.iter().any(|b| b.element == a.element && g.apart(op.apply(a.xyz), b.xyz) < SAME_ATOM))).count();
        if kept < fixed.len() {
            let at = g.at(body.origin);
            let site = at.wyckoff.unwrap_or_else(|| "a special position".into());
            let note = format!(
                "molecule {} sits on {site} (site symmetry {}) and has {kept} of its {} operations: {} orientations share the site (orientational disorder)",
                body.name,
                at.symmetry,
                fixed.len(),
                fixed.len() / kept.max(1)
            );
            if let Some(row) = rows.iter_mut().find(|r| Some(&r.label) == body.atoms.first()) {
                row.notes.push(note);
            }
        }
    }
    Ok(rows)
}

/// An atom whose site is another one after a fit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SiteChange {
    pub label: String,
    /// Å between the two positions.
    pub moved: f64,
    pub note: String,
}

/// The atoms of `phase` whose number of sites, site symmetry or Wyckoff letter differ between two
/// projects, in the order of `after`.
pub fn site_changes(before: &Project, after: &Project, phase: &str) -> Result<Vec<SiteChange>, String> {
    let (old, new) = (site_table(before, phase)?, site_table(after, phase)?);
    let ph = |p: &Project| p.phases.iter().find(|ph| ph.name == phase).cloned().expect("site_table found it");
    let (was, is) = (ph(before), ph(after));
    let g = Group::of(&is)?;
    let name = |r: &SiteRow| format!("{} ({} sites, {})", r.wyckoff.as_deref().unwrap_or("a site"), r.mult, r.site_symmetry);
    let mut out = Vec::new();
    for r in &new {
        let Some(o) = old.iter().find(|o| o.label == r.label) else { continue };
        if (o.mult, &o.site_symmetry, &o.wyckoff) == (r.mult, &r.site_symmetry, &r.wyckoff) {
            continue;
        }
        let xyz = |p: &Phase| p.atoms.iter().find(|a| a.label == r.label).map(|a| a.xyz).expect("the row comes from this phase");
        let moved = g.apart(xyz(&is), xyz(&was));
        out.push(SiteChange { label: r.label.clone(), moved, note: format!("{}: {} became {}, {moved:.2} Å from where it was", r.label, name(o), name(r)) });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::path::PathBuf;

    fn file(rel: &str) -> String {
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
    }

    /// A cell of the right shape for each group of the table; the lengths are those of the
    /// shipped frameworks to the first decimals.
    const CELLS: [(&str, [f64; 6]); 5] = [
        ("P m -3 n", [11.89, 11.89, 11.89, 90.0, 90.0, 90.0]),
        ("F d -3 m", [17.2, 17.2, 17.2, 90.0, 90.0, 90.0]),
        ("P 6/m m m", [12.2, 12.2, 10.0, 90.0, 90.0, 120.0]),
        ("P -4", [23.5, 23.5, 12.5, 90.0, 90.0, 90.0]),
        ("P m m a", [21.0, 12.6, 12.0, 90.0, 90.0, 90.0]),
    ];

    fn group(symbol: &str) -> Group {
        Group::new(symbol, CELLS.iter().find(|c| c.0 == symbol).unwrap().1).unwrap()
    }

    #[test]
    fn sites_match_gsas_on_every_golden_point() {
        let golden: Value = serde_json::from_str(&file("fixtures/golden/sites/points.json")).unwrap();
        let (mut points, mut near) = (0, 0);
        for (symbol, entry) in golden["groups"].as_object().unwrap() {
            let g = group(symbol);
            for p in entry["points"].as_array().unwrap() {
                let x: [f64; 3] = std::array::from_fn(|k| p["xyz"][k].as_f64().unwrap());
                let at = g.at(x);
                let what = format!("{symbol} {} at {x:?}", p["wyckoff"]);
                assert_eq!(at.mult as u64, p["mult"].as_u64().unwrap(), "{what}");
                assert_eq!(at.wyckoff.as_deref(), p["wyckoff"].as_str(), "{what}");
                // GSAS-II writes the setting behind the symbol and spells two groups its own way.
                let theirs = p["site_symmetry"].as_str().unwrap().split('(').next().unwrap();
                let theirs = match theirs {
                    "m3" => "m-3",
                    "-4m2" => "-42m",
                    other => other,
                };
                assert_eq!(at.symmetry, theirs, "{what}");
                points += 1;
                match p["near"].as_str() {
                    None => assert_eq!(at.near, None, "{what}"),
                    Some(site) => {
                        let offset: [f64; 3] = std::array::from_fn(|k| golden["near_offset"][k].as_f64().unwrap());
                        let off = g.length(offset);
                        if off < 0.9 * NEAR {
                            let note = at.near.unwrap_or_else(|| panic!("{what}: {off:.3} Å off {site} is not reported"));
                            // The part of the offset along a free coordinate of the site does not count.
                            let (told, rest) = note.split_once(" Å off ").unwrap();
                            assert!(told.parse::<f64>().unwrap() <= off + 0.005, "{what}: {note}");
                            assert!(rest.starts_with(&format!("{site}: counted {} times", at.mult)), "{what}: {note}");
                            near += 1;
                        }
                    }
                }
            }
        }
        println!("{points} points equal GSAS-II in multiplicity, site symmetry and letter; {near} of them next to a special position are reported");
        assert!(points > 100 && near > 30);
    }

    #[test]
    fn sites_table_entries_agree_with_the_operators() {
        let table: Value = serde_json::from_str(TABLE).unwrap();
        let mut checked = 0;
        for (symbol, rows) in table["groups"].as_object().unwrap() {
            let g = group(symbol);
            let general = g.table.last().unwrap().mult;
            assert_eq!(g.table.len(), rows.as_array().unwrap().len());
            for e in &g.table {
                let x = e.point.apply([0.1837, 0.3101, 0.1163]);
                let at = g.at(x);
                assert_eq!((at.mult, at.wyckoff.as_deref()), (e.mult, Some(e.name.as_str())), "{symbol} {}", e.name);
                assert_eq!(at.mult as usize * g.fixing(x).len(), g.ops.len(), "{symbol} {}", e.name);
                checked += 1;
            }
            assert_eq!(general as usize, expand_site(&g.ops, [0.1837, 0.3101, 0.1163], ON_SITE).len());
        }
        println!("{checked} Wyckoff positions of 5 space groups");
        assert_eq!(checked, 59);
        assert!(entries("P 63/m m c").is_empty());
    }

    #[test]
    fn sites_of_the_shipped_frameworks() {
        use crate::refine::builder::{build, BuildRequest};
        let empty = || {
            let mut p = Project::from_json(&file("fixtures/golden/guests/a_truth.json")).unwrap();
            (p.phases, p.cages, p.constraints) = (Vec::new(), Vec::new(), Vec::new());
            p
        };
        let expected: [(&str, &[(&str, &str)], &[(&str, &str)]); 3] = [
            ("sI", &[("O1", "16i"), ("O4", "24k"), ("O8", "6c")], &[("SC", "2a"), ("LC", "6d")]),
            ("sII", &[("O1", "8a"), ("O3", "32e"), ("O6", "96g")], &[("SC", "16c"), ("LC", "8b")]),
            ("sH", &[("O1", "12n"), ("O2", "4h"), ("O3", "12o"), ("O4", "6l")], &[("SC", "3f"), ("MC", "2d"), ("LC", "1b")]),
        ];
        for (framework, host, cages) in expected {
            let mut p = empty();
            build(&mut p, &BuildRequest { framework: framework.into(), ..BuildRequest::default() }, &[]).unwrap();
            let rows = site_table(&p, framework).unwrap();
            let g = Group::of(&p.phases[0]).unwrap();
            for (label, letter) in host {
                let r = rows.iter().find(|r| r.label == *label).unwrap();
                println!("{framework} {label}: {} {} ({} sites)", r.wyckoff.as_deref().unwrap(), r.site_symmetry, r.mult);
                assert_eq!((r.wyckoff.as_deref(), r.mult, r.notes.len()), (Some(*letter), r.stored_mult, 0), "{framework} {label}");
            }
            for (cage, letter) in cages {
                let at = g.at(crate::refine::guests::centre(framework, cage).unwrap());
                println!("{framework} {cage} centre: {} {}", at.wyckoff.as_deref().unwrap(), at.symmetry);
                assert_eq!(at.wyckoff.as_deref(), Some(*letter), "{framework} {cage}");
            }
            assert!(rows.iter().all(|r| r.cage.is_none()), "no guests, so no cage column");
        }
        // A phase of a group outside the table has no letters.
        let mut p = empty();
        build(&mut p, &BuildRequest { framework: "sI".into(), ..BuildRequest::default() }, &[]).unwrap();
        p.phases[0].space_group = "P m -3 m".into();
        assert!(site_table(&p, "sI").unwrap().iter().all(|r| r.wyckoff.is_none() && !r.site_symmetry.is_empty()));
    }

    #[test]
    fn sites_give_the_cause_of_an_unexpected_count() {
        // A stored count that is not the position's (the lab file of P2-3 had 8 for a 6-fold site).
        let mut p = Project::from_json(&file("fixtures/golden/guests/a_truth.json")).unwrap();
        let o8 = p.phases[0].atoms.iter_mut().find(|a| a.label == "O8").unwrap();
        o8.mult = 8;
        // A host atom 0.03 Å off its mirror plane.
        let o4 = p.phases[0].atoms.iter_mut().find(|a| a.label == "O4").unwrap();
        o4.xyz[0] += 0.03 / 11.8857;
        let rows = site_table(&p, "sI").unwrap();
        let notes = |label: &str| rows.iter().find(|r| r.label == label).unwrap().notes.clone();
        println!("{:#?}", [notes("O8"), notes("O4")]);
        assert_eq!(notes("O8"), ["8 sites are stored where the position has 6: its occupancy counts 1.333 times"]);
        assert_eq!(notes("O4"), ["24 sites are stored where the position has 48: its occupancy counts 0.500 times", "0.03 Å off 24k: counted 48 times (the site has 24), occupancy scaled"]);
        assert!(notes("O1").is_empty());
        // A guest atom knows its cage.
        let r22 = rows.iter().find(|r| r.label.starts_with("R22_LC")).unwrap();
        let n2 = rows.iter().find(|r| r.label.starts_with("N2_SC")).unwrap();
        println!("{} is {:.2} Å from an {} centre, {} {:.2} Å from an {} centre", r22.label, r22.cage_distance.unwrap(), r22.cage.as_deref().unwrap(), n2.label, n2.cage_distance.unwrap(), n2.cage.as_deref().unwrap());
        assert_eq!((r22.cage.as_deref(), n2.cage.as_deref()), (Some("LC"), Some("SC")));
        assert!(r22.cage_distance.unwrap() < 3.0 && n2.cage_distance.unwrap() < 1.5);

        // A linear molecule on the centre of the small cage has fewer operations than the site.
        let start = Project::from_json(&file("fixtures/golden/sites/offcentre_start.json")).unwrap();
        let rows = site_table(&start, "sI").unwrap();
        let c = rows.iter().find(|r| r.label == "CO2_SC_C1").unwrap();
        println!("{:#?}", c.notes);
        assert_eq!((c.wyckoff.as_deref(), c.mult, c.site_symmetry.as_str()), (Some("2a"), 2, "m-3"));
        assert_eq!(c.notes.len(), 1);
        assert!(c.notes[0].starts_with("molecule CO2_SC sits on 2a (site symmetry m-3) and has 2 of its 24 operations: 12 orientations share the site"), "{}", c.notes[0]);

        // After the fit the molecule is off the centre: the report names what changed and how far.
        let truth = Project::from_json(&file("fixtures/golden/sites/offcentre_truth.json")).unwrap();
        let changes = site_changes(&start, &truth, "sI").unwrap();
        println!("{:#?}", changes.iter().map(|c| &c.note).collect::<Vec<_>>());
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].note, "CO2_SC_C1: 2a (2 sites, m-3) became 48l (48 sites, 1), 0.44 Å from where it was");
        assert!(site_changes(&truth, &truth, "sI").unwrap().is_empty());
        assert!(site_table(&truth, "sII").unwrap_err().contains("no phase"));
    }
}
