// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Molecules with bonds, for the molecule builder: build or read a guest, optimize its geometry
//! with the UFF force field, and turn it into a rigid guest (`refine::guests::Molecule`).
//!
//! Coordinates are Cartesian Å. A bond joins two atoms with an order of 1, 2 or 3; aromatic rings
//! are kept in a Kekulé form and recognised again where the force field needs it.

pub mod edit;
pub mod elements;
pub mod io;
pub mod mmff;
pub mod optimize;
pub mod perceive;
pub mod smiles;
pub mod uff;

use serde::{Deserialize, Serialize};

use crate::refine::guests::Molecule;

/// Energy (kcal/mol) of a structure as it stands in `uff`, `mmff94` or `mmff94s`.
pub fn energy(s: &Structure, force_field: &str) -> Result<f64, String> {
    Ok(optimize::Field::new(s, force_field)?.energy_and_gradient(&s.xyz, None))
}

/// Largest molecule the builder takes, as a guest PDB.
pub const MAX_ATOMS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bond {
    pub a: usize,
    pub b: usize,
    pub order: u8,
}

/// Atoms, their positions and bonds. `charges` holds one formal charge per atom, or is empty for
/// a neutral molecule.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Structure {
    pub elements: Vec<String>,
    pub xyz: Vec<[f64; 3]>,
    #[serde(default)]
    pub bonds: Vec<Bond>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charges: Vec<i8>,
}

impl Structure {
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn charge(&self, i: usize) -> i8 {
        self.charges.get(i).copied().unwrap_or(0)
    }

    pub fn bond_between(&self, a: usize, b: usize) -> Option<usize> {
        self.bonds.iter().position(|x| (x.a == a && x.b == b) || (x.a == b && x.b == a))
    }

    pub fn neighbours(&self, i: usize) -> Vec<usize> {
        self.bonds.iter().filter_map(|x| if x.a == i { Some(x.b) } else if x.b == i { Some(x.a) } else { None }).collect()
    }

    /// Sum of the bond orders of an atom.
    pub fn valence(&self, i: usize) -> u32 {
        self.bonds.iter().filter(|x| x.a == i || x.b == i).map(|x| x.order as u32).sum()
    }

    pub fn distance(&self, a: usize, b: usize) -> f64 {
        dist(self.xyz[a], self.xyz[b])
    }

    /// Checks indices, orders, coordinates and elements; normalises element case.
    pub fn validate(&mut self) -> Result<(), String> {
        let n = self.elements.len();
        if n > MAX_ATOMS {
            return Err(format!("a molecule has at most {MAX_ATOMS} atoms, this one {n}"));
        }
        if self.xyz.len() != n {
            return Err(format!("{n} elements for {} positions", self.xyz.len()));
        }
        if !self.charges.is_empty() && self.charges.len() != n {
            return Err(format!("{n} atoms for {} charges", self.charges.len()));
        }
        if !self.xyz.iter().flatten().all(|v| v.is_finite()) {
            return Err("coordinates must be finite".into());
        }
        for e in &mut self.elements {
            let el = elements::element(e).ok_or_else(|| format!("unknown element {e:?}"))?;
            *e = el.symbol.into();
        }
        for (k, b) in self.bonds.iter().enumerate() {
            if b.a >= n || b.b >= n || b.a == b.b {
                return Err(format!("bond {k} joins atoms {} and {} of {n}", b.a, b.b));
            }
            if !(1..=3).contains(&b.order) {
                return Err(format!("bond {}-{} has order {}; orders are 1, 2 or 3", b.a, b.b, b.order));
            }
            if self.bonds[..k].iter().any(|x| (x.a == b.a && x.b == b.b) || (x.a == b.b && x.b == b.a)) {
                return Err(format!("atoms {} and {} are bonded twice", b.a, b.b));
            }
        }
        if self.charges.iter().all(|&c| c == 0) {
            self.charges.clear();
        }
        Ok(())
    }

    /// A built-in or saved guest with bonds found from its coordinates.
    pub fn from_guest(m: &Molecule) -> Structure {
        let mut s = Structure { elements: m.elements.clone(), xyz: m.xyz.clone(), ..Default::default() };
        perceive::perceive(&mut s);
        s
    }

    /// The rigid guest of this molecule, about its centre of mass; the bonds are not kept.
    pub fn to_guest(&self, name: &str, title: &str) -> Result<Molecule, String> {
        let mut m = Molecule::new(name, self.elements.clone(), self.xyz.clone())?;
        m.title = title.into();
        m.centre_on_mass();
        Ok(m)
    }

    /// Molecular formula in Hill order (C, H, then the others alphabetically).
    pub fn formula(&self) -> String {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for e in &self.elements {
            match counts.iter_mut().find(|(s, _)| s == e) {
                Some((_, c)) => *c += 1,
                None => counts.push((e.clone(), 1)),
            }
        }
        let has_c = counts.iter().any(|(s, _)| s == "C");
        counts.sort_by(|(a, _), (b, _)| {
            let rank = |s: &str| if has_c && s == "C" { 0 } else if has_c && s == "H" { 1 } else { 2 };
            rank(a).cmp(&rank(b)).then(a.cmp(b))
        });
        counts.iter().map(|(s, c)| if *c == 1 { s.clone() } else { format!("{s}{c}") }).collect()
    }
}

pub(crate) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = norm(a);
    if n < 1e-12 {
        [0.0; 3]
    } else {
        scale(a, 1.0 / n)
    }
}

pub(crate) fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    norm(sub(a, b))
}

/// Angle a-b-c in degrees.
pub fn angle(s: &Structure, a: usize, b: usize, c: usize) -> f64 {
    let u = unit(sub(s.xyz[a], s.xyz[b]));
    let v = unit(sub(s.xyz[c], s.xyz[b]));
    dot(u, v).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Dihedral a-b-c-d in degrees, in (-180, 180].
pub fn dihedral(s: &Structure, a: usize, b: usize, c: usize, d: usize) -> f64 {
    let b1 = sub(s.xyz[b], s.xyz[a]);
    let b2 = sub(s.xyz[c], s.xyz[b]);
    let b3 = sub(s.xyz[d], s.xyz[c]);
    let n1 = cross(b1, b2);
    let n2 = cross(b2, b3);
    let m = cross(n1, unit(b2));
    dot(m, n2).atan2(dot(n1, n2)).to_degrees()
}
