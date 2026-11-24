// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The residue lists and the guest rule (neither water nor ion nor metal) are ported from ClavisCage
// `wasm-engine/src/parser.rs`, `frontend/src/app/lib/residues/classification.ts` and
// `frontend/src/app/lib/guests/guestMolecules.ts` (same authors, who license this copy under
// Apache-2.0; see NOTICE). Minimum images use the full box here.

//! Which atoms of a trajectory are water, guest or ion, and how they group into molecules.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::gro::element_for;

const WATER: [&str; 22] = [
    "SOL", "HOH", "WAT", "H2O", "TIP", "TIP3", "TIP3P", "TIP4", "TIP4P", "TIP5", "TIP5P", "SPC", "SPCE", "SPC/E", "HSL", "ICE",
    "HYD", "HYW", "CAGE", "WCL", "WATC", "SW",
];
const IONS: [&str; 24] = [
    "NA", "NA+", "CL", "CL-", "K", "K+", "LI", "LI+", "F", "F-", "BR", "BR-", "I", "I-", "MG", "MG2+", "CA", "CA2+", "ZN", "ZN2+",
    "SOD", "CLA", "POT", "IB+",
];
const SOLIDS: [&str; 21] = [
    "FE", "CR", "NI", "CU", "AL", "SLAB", "STEEL", "METAL", "MMT", "MONT", "MON", "CLAY", "SIL", "SIO", "SIO2", "QUARTZ", "KAO",
    "KAOL", "ILL", "BRUC", "IB",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Water,
    Guest,
    Ion,
    /// Metals, minerals and residues whose atoms are not recognised.
    Other,
}

/// Class of a residue by name; `Guest` is everything that is not listed.
pub fn class_of(residue: &str) -> Class {
    let name = residue.trim().to_ascii_uppercase();
    let is = |list: &[&str]| list.contains(&name.as_str());
    if is(&WATER) {
        Class::Water
    } else if is(&IONS) {
        Class::Ion
    } else if is(&SOLIDS) {
        Class::Other
    } else {
        Class::Guest
    }
}

/// Element of an atom; `Ok(None)` is a massless site, `Err` a name that is not recognised.
fn element_of(name: &str, residue: &str, class: Class) -> Result<Option<&'static str>, String> {
    let key = name.trim().trim_start_matches(|c: char| c.is_ascii_digit()).to_ascii_uppercase();
    let letters: &str = key.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("");
    if class == Class::Ion {
        for (from, el) in [
            ("NA", "Na"), ("SOD", "Na"), ("CL", "Cl"), ("K", "K"), ("POT", "K"), ("LI", "Li"), ("F", "F"), ("BR", "Br"), ("I", "I"),
            ("MG", "Mg"), ("CA", "Ca"), ("ZN", "Zn"),
        ] {
            if letters == from {
                return Ok(Some(el));
            }
        }
        if letters == "CLA" {
            return Ok(Some("Cl"));
        }
    }
    for (from, el) in [("CL", "Cl"), ("BR", "Br"), ("P", "P"), ("S", "S"), ("F", "F"), ("NE", "Ne")] {
        if class == Class::Guest && letters == from {
            return Ok(Some(el));
        }
    }
    element_for(name, residue)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Atom {
    pub name: String,
    /// `None` for massless sites and for atoms that are not recognised.
    pub element: Option<&'static str>,
    pub molecule: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Molecule {
    pub residue: String,
    pub class: Class,
    pub first: usize,
    pub count: usize,
}

/// Number of molecules of one residue name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResidueCount {
    pub class: Class,
    pub molecules: usize,
    pub atoms: usize,
}

#[derive(Debug, Clone)]
pub struct Topology {
    pub atoms: Vec<Atom>,
    pub molecules: Vec<Molecule>,
    pub residues: BTreeMap<String, ResidueCount>,
    /// Residues that could not be read in full.
    pub warnings: Vec<String>,
}

impl Topology {
    /// `rows`: residue name, atom name and molecule key of every atom; a new key starts a molecule.
    pub fn build<'a, K: PartialEq>(rows: impl Iterator<Item = (&'a str, &'a str, K)>) -> Result<Self, String> {
        let mut t = Topology { atoms: Vec::new(), molecules: Vec::new(), residues: BTreeMap::new(), warnings: Vec::new() };
        let mut unknown: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut key: Option<K> = None;
        for (residue, name, k) in rows {
            let (residue, name) = (residue.trim(), name.trim());
            if key.as_ref() != Some(&k) {
                key = Some(k);
                t.molecules.push(Molecule { residue: residue.into(), class: class_of(residue), first: t.atoms.len(), count: 0 });
            }
            let m = t.molecules.last_mut().expect("pushed above");
            m.count += 1;
            let element = element_of(name, &m.residue, m.class).unwrap_or_else(|_| {
                let names = unknown.entry(m.residue.clone()).or_default();
                if !names.iter().any(|n| n == name) {
                    names.push(name.into());
                }
                None
            });
            t.atoms.push(Atom { name: name.into(), element, molecule: t.molecules.len() - 1 });
        }
        if t.atoms.is_empty() {
            return Err("the topology has no atoms".into());
        }
        for (residue, names) in &unknown {
            t.warnings.push(format!("residue {residue}: atoms {} not recognised; its molecules are class \"other\"", names.join(", ")));
        }
        for m in &mut t.molecules {
            if unknown.contains_key(&m.residue) {
                m.class = Class::Other;
            }
            let r = t.residues.entry(m.residue.clone()).or_insert(ResidueCount { class: m.class, molecules: 0, atoms: 0 });
            r.molecules += 1;
            r.atoms += m.count;
        }
        Ok(t)
    }

    /// From the first frame of a `.gro` text; a molecule is a run of one residue number and name.
    pub fn from_gro(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().skip(1);
        let count = lines.next().ok_or("GRO file is empty")?.trim();
        let n: usize = count.parse().map_err(|_| format!("invalid atom count {count:?}"))?;
        let rows = lines
            .take(n)
            .map(|l| {
                let field = |a, b| l.get(a..b).ok_or_else(|| format!("atom line too short: {l:?}"));
                Ok((field(5, 10)?, field(10, 15)?, field(0, 10)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        if rows.len() != n {
            return Err("GRO file is truncated".into());
        }
        Self::build(rows.into_iter())
    }

    /// Atom indices of water oxygen.
    pub fn water_oxygen(&self) -> Vec<usize> {
        self.atoms
            .iter()
            .enumerate()
            .filter(|(_, a)| a.element == Some("O") && self.molecules[a.molecule].class == Class::Water)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn guests(&self) -> impl Iterator<Item = (usize, &Molecule)> {
        self.molecules.iter().enumerate().filter(|(_, m)| m.class == Class::Guest)
    }

    /// The same atoms in the same order (names and molecule borders).
    pub fn same_atoms(&self, other: &Topology) -> Result<(), String> {
        if self.atoms.len() != other.atoms.len() {
            return Err(format!("{} atoms against {}", self.atoms.len(), other.atoms.len()));
        }
        match self.atoms.iter().zip(&other.atoms).position(|(a, b)| a != b) {
            Some(i) => Err(format!("atom {} is {} here and {} there", i + 1, self.atoms[i].name, other.atoms[i].name)),
            None => Ok(()),
        }
    }
}

/// Periodic box of one frame with its inverse, nm.
#[derive(Debug, Clone, Copy)]
pub struct Periodic {
    pub cell: [[f64; 3]; 3],
    inverse: [[f64; 3]; 3],
    skewed: bool,
}

impl Periodic {
    pub fn new(cell: [[f64; 3]; 3]) -> Result<Self, String> {
        let inverse = crate::cell::Cell::from_vectors(cell)?.reciprocal();
        let skewed = (0..3).any(|i| (0..3).any(|j| i != j && cell[i][j] != 0.0));
        Ok(Self { cell, inverse, skewed })
    }

    pub fn fractional(&self, x: [f64; 3]) -> [f64; 3] {
        self.inverse.map(|r| r[0] * x[0] + r[1] * x[1] + r[2] * x[2])
    }

    pub fn cartesian(&self, f: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|c| f[0] * self.cell[0][c] + f[1] * self.cell[1][c] + f[2] * self.cell[2][c])
    }

    /// The shortest image of a difference vector.
    pub fn min_image(&self, d: [f64; 3]) -> [f64; 3] {
        let f = self.fractional(d).map(|v| v - v.round());
        let d = self.cartesian(f);
        if !self.skewed {
            return d;
        }
        let mut best = (d, norm2(d));
        for i in [-1.0, 0.0, 1.0] {
            for j in [-1.0, 0.0, 1.0] {
                for k in [-1.0, 0.0, 1.0] {
                    let e = self.cartesian([f[0] + i, f[1] + j, f[2] + k]);
                    let n = norm2(e);
                    if n < best.1 {
                        best = (e, n);
                    }
                }
            }
        }
        best.0
    }

    /// Positions of a molecule's atoms, each the image nearest to the first.
    pub fn whole(&self, x: &[[f32; 3]]) -> Vec<[f64; 3]> {
        let first = x[0].map(f64::from);
        x.iter()
            .map(|p| {
                let d = self.min_image([0, 1, 2].map(|c| f64::from(p[c]) - first[c]));
                [0, 1, 2].map(|c| first[c] + d[c])
            })
            .collect()
    }
}

fn norm2(v: [f64; 3]) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = env!("CARGO_MANIFEST_DIR");

    #[test]
    fn topo_classifies_the_gro_fixtures() {
        for (file, waters, guests) in [
            ("sI_222.gro", 368, 0),
            ("sH_222.gro", 544, 0),
            ("sII_222.gro", 1088, 0),
            ("Ih_332.gro", 288, 0),
            ("222_S1_inputH2O.gro", 368, 0),
            ("sI_CH4_222.gro", 368, 64),
        ] {
            let t = Topology::from_gro(&std::fs::read_to_string(format!("{ROOT}/fixtures/md/{file}")).unwrap()).unwrap();
            let count = |c: Class| t.molecules.iter().filter(|m| m.class == c).count();
            assert_eq!((count(Class::Water), count(Class::Guest), t.molecules.len()), (waters, guests, waters + guests), "{file}");
            assert_eq!(t.water_oxygen().len(), waters);
            assert!(t.warnings.is_empty());
        }
    }

    #[test]
    fn topo_etoh60_counts_and_tpr_order() {
        let Some(gro) = crate::traj::etoh60("prod.gro") else { return };
        let t = Topology::from_gro(&std::fs::read_to_string(gro).unwrap()).unwrap();
        let n = |r: &str| t.residues[r].molecules;
        assert_eq!((n("SOL"), n("CO2"), n("UNK"), t.residues.len()), (1242, 103, 97, 3));
        assert_eq!(t.atoms.iter().filter(|a| a.element.is_none()).count(), 1242);
        assert!(t.atoms.iter().all(|a| a.element.is_some() || a.name == "M"));
        assert_eq!(t.guests().count(), 200);
        let tpr = crate::traj::tpr::read(&std::fs::read(crate::traj::etoh60("prod.tpr").unwrap()).unwrap()).unwrap();
        t.same_atoms(&tpr).unwrap();
        assert_eq!(t.residues, tpr.residues);
        println!("EtOH60: {:?}", t.residues);
    }

    #[test]
    fn topo_unknown_residue_is_named() {
        let rows = [("SOL", "OW", 1), ("SOL", "HW1", 1), ("XYZ", "QQ1", 2), ("XYZ", "C1", 2), ("BR-", "BR", 3), ("TBP", "P1", 4)];
        let t = Topology::build(rows.into_iter()).unwrap();
        assert_eq!(t.warnings.len(), 1);
        assert!(t.warnings[0].contains("XYZ") && t.warnings[0].contains("QQ1"));
        assert_eq!(t.molecules.iter().map(|m| m.class).collect::<Vec<_>>(), [Class::Water, Class::Other, Class::Ion, Class::Guest]);
        assert_eq!(t.atoms[4].element, Some("Br"));
        assert_eq!(t.atoms[5].element, Some("P"));
        assert_eq!(t.residues["XYZ"].atoms, 2);
        assert!(Topology::from_gro("t\n 2\n    1SOL     OW    1   0.1   0.2   0.3\n").unwrap_err().contains("truncated"));
    }

    #[test]
    fn topo_minimum_image_uses_the_full_box() {
        // A hexagonal box: the plain rounding of each fractional coordinate is not the shortest image.
        let p = Periodic::new([[2.0, 0.0, 0.0], [-1.0, 3f64.sqrt(), 0.0], [0.0, 0.0, 2.0]]).unwrap();
        for d in [[1.1, 0.9, 0.0], [0.9, -1.2, 0.7], [3.2, 4.1, -5.0]] {
            let m = p.min_image(d);
            let mut best = f64::MAX;
            for i in -4..=4 {
                for j in -4..=4 {
                    for k in -4..=4 {
                        let s = p.cartesian([f64::from(i), f64::from(j), f64::from(k)]);
                        best = best.min(norm2([0, 1, 2].map(|c| d[c] + s[c])));
                    }
                }
            }
            assert!((norm2(m) - best).abs() < 1e-12, "{d:?} -> {m:?}");
        }
        let w = Periodic::new([[3.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 3.0]]).unwrap().whole(&[[2.9, 0.1, 0.0], [0.1, 2.9, 0.1]]);
        assert!((w[1][0] - 3.1).abs() < 1e-6 && (w[1][1] + 0.1).abs() < 1e-6);
    }
}
