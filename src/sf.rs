// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Structure factors |F(hkl)|² from the full unit-cell contents.

use std::f64::consts::PI;

use crate::cif::Structure;
use crate::scatter::{element, ElementData};
use crate::symmetry::{expand_site, SITE_TOL};

/// One operator image of a site.
#[derive(Debug, Clone)]
pub struct Atom {
    pub frac: [f64; 3],
    /// occupancy · site multiplicity / number of operators.
    pub weight: f64,
    pub u_iso: f64,
    /// Index into [`UnitCell::elements`].
    pub element: usize,
}

/// Every operator image of every site, with the element tables they use.
///
/// Like GSAS-II `StructureFactor2`, each site contributes all of its operator images
/// weighted by multiplicity/operators, instead of one copy per distinct position. The two
/// agree for exact special positions; for CIF coordinates rounded to 5 decimals (0.33333)
/// averaging the near-coincident images is what GSAS-II computes.
#[derive(Debug, Clone)]
pub struct UnitCell {
    pub atoms: Vec<Atom>,
    pub elements: Vec<&'static ElementData>,
}

impl UnitCell {
    pub fn from_structure(s: &Structure) -> Result<Self, String> {
        let mut elements: Vec<&'static ElementData> = Vec::new();
        let mut atoms = Vec::new();
        for site in &s.sites {
            let data = element(&site.element)?;
            let idx = match elements.iter().position(|e| std::ptr::eq(*e, data)) {
                Some(i) => i,
                None => {
                    elements.push(data);
                    elements.len() - 1
                }
            };
            let mult = expand_site(&s.ops, site.frac, SITE_TOL).len() as f64;
            let weight = site.occupancy * mult / s.ops.len() as f64;
            for op in &s.ops {
                atoms.push(Atom { frac: op.apply(site.frac), weight, u_iso: site.u_iso, element: idx });
            }
        }
        Ok(Self { atoms, elements })
    }

    /// (f′, f″) of each element at `lambda`, in [`UnitCell::elements`] order.
    pub fn dispersion(&self, lambda: f64) -> Vec<(f64, f64)> {
        self.elements.iter().map(|e| e.fprime(lambda)).collect()
    }

    /// |F|² with f = f0(s²) + f′ + i f″ and isotropic Debye–Waller exp(−8π²U s²), s = 1/(2d).
    pub fn f_squared(&self, hkl: [i32; 3], d: f64, dispersion: &[(f64, f64)]) -> f64 {
        let sq = 1.0 / (2.0 * d).powi(2);
        let f0: Vec<f64> = self.elements.iter().map(|e| e.f0(sq)).collect();
        let h = hkl.map(|v| v as f64);
        let (mut re, mut im) = (0.0, 0.0);
        for a in &self.atoms {
            let (fp, fpp) = dispersion[a.element];
            let biso = -8.0 * PI * PI * a.u_iso * sq;
            let w = a.weight * if biso < 1.0 { biso.exp() } else { 1.0 };
            let (fr, fi) = ((f0[a.element] + fp) * w, fpp * w);
            let phase = 2.0 * PI * (h[0] * a.frac[0] + h[1] * a.frac[1] + h[2] * a.frac[2]);
            let (sin, cos) = phase.sin_cos();
            re += fr * cos - fi * sin;
            im += fr * sin + fi * cos;
        }
        re * re + im * im
    }
}
