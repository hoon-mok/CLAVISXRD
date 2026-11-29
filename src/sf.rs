// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Structure factors |F(hkl)|² from the full unit-cell contents.

use std::f64::consts::PI;

use crate::cif::Structure;
use crate::scatter::Species;
use crate::symmetry::{expand_site, SITE_TOL};

/// One operator image of a site.
#[derive(Debug, Clone)]
pub struct Atom {
    pub frac: [f64; 3],
    /// occupancy · site multiplicity / number of operators.
    pub weight: f64,
    pub u_iso: f64,
    /// Anisotropic exponent of this image: 2π² R B Rᵀ with B_ij = a*_i a*_j U_ij, stored as
    /// (11, 22, 33, 12, 13, 23), so T = exp(−Σ h_i h_j β_ij). `None` for isotropic sites.
    pub beta: Option<[f64; 6]>,
    /// Index into [`UnitCell::elements`].
    pub element: usize,
}

/// 2π² R B Rᵀ for one operator rotation `rot` (x' = R x), as GSAS-II `StructureFactor2` applies
/// U_ij to the rotated indices h R.
fn rotated_beta(u: &[f64; 6], astar: &[f64; 3], rot: &[[i32; 3]; 3]) -> [f64; 6] {
    let um = [[u[0], u[3], u[4]], [u[3], u[1], u[5]], [u[4], u[5], u[2]]];
    let b = |i: usize, j: usize| 2.0 * PI * PI * astar[i] * astar[j] * um[i][j];
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            for k in 0..3 {
                for l in 0..3 {
                    *v += rot[i][k] as f64 * b(k, l) * rot[j][l] as f64;
                }
            }
        }
    }
    [out[0][0], out[1][1], out[2][2], out[0][1], out[0][2], out[1][2]]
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
    pub elements: Vec<Species>,
}

impl UnitCell {
    pub fn from_structure(s: &Structure) -> Result<Self, String> {
        let mut elements: Vec<Species> = Vec::new();
        let mut atoms = Vec::new();
        let r = s.cell.reciprocal();
        let astar = r.map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
        for site in &s.sites {
            let data = Species::resolve(&site.element).map_err(|e| format!("site {}: {e}", site.label))?.0;
            let idx = match elements.iter().position(|e| *e == data) {
                Some(i) => i,
                None => {
                    elements.push(data);
                    elements.len() - 1
                }
            };
            let mult = site.sites_per_cell.unwrap_or_else(|| expand_site(&s.ops, site.frac, SITE_TOL).len() as f64);
            let weight = site.occupancy * mult / s.ops.len() as f64;
            for op in &s.ops {
                let beta = site.u_aniso.map(|u| rotated_beta(&u, &astar, &op.rot));
                atoms.push(Atom { frac: op.apply(site.frac), weight, u_iso: site.u_iso, beta, element: idx });
            }
        }
        Ok(Self { atoms, elements })
    }

    /// (f′, f″) of each element at `lambda`, in [`UnitCell::elements`] order.
    pub fn dispersion(&self, lambda: f64) -> Vec<(f64, f64)> {
        self.elements.iter().map(|e| e.fprime(lambda)).collect()
    }

    /// Neutron scattering lengths (b, b″) of each element, 1e-12 cm. As GSAS-II `BlenResCW`
    /// does for non-resonant nuclei, b″ is the tabulated imaginary part.
    pub fn neutron_lengths(&self) -> Result<Vec<(f64, f64)>, String> {
        self.elements.iter().map(|e| e.b_neutron_complex()).collect()
    }

    /// X-ray |F|² with f = f0(s²) + f′ + i f″, s = 1/(2d), and the Debye–Waller factor
    /// exp(−8π²U s²) or, for anisotropic sites, exp(−Σ h_i h_j β_ij).
    pub fn f_squared(&self, hkl: [i32; 3], d: f64, dispersion: &[(f64, f64)]) -> f64 {
        let sq = 1.0 / (2.0 * d).powi(2);
        let f: Vec<(f64, f64)> = self.elements.iter().zip(dispersion).map(|(e, (fp, fpp))| (e.f0(sq) + fp, *fpp)).collect();
        self.f_squared_with(hkl, sq, &f)
    }

    /// Neutron |F|² with f = b + i b″ from [`UnitCell::neutron_lengths`].
    pub fn f_squared_neutron(&self, hkl: [i32; 3], d: f64, lengths: &[(f64, f64)]) -> f64 {
        self.f_squared_with(hkl, 1.0 / (2.0 * d).powi(2), lengths)
    }

    fn f_squared_with(&self, hkl: [i32; 3], sq: f64, f: &[(f64, f64)]) -> f64 {
        let (re, im) = self.f_complex(hkl, sq, f);
        re * re + im * im
    }

    /// Σ f w T exp(2πi h·x) with per-element complex f, at sq = 1/(2d)².
    pub(crate) fn f_complex(&self, hkl: [i32; 3], sq: f64, f: &[(f64, f64)]) -> (f64, f64) {
        let h = hkl.map(|v| v as f64);
        let (mut re, mut im) = (0.0, 0.0);
        for a in &self.atoms {
            let (f_re, f_im) = f[a.element];
            let arg = match a.beta {
                Some(b) => -(h[0] * h[0] * b[0] + h[1] * h[1] * b[1] + h[2] * h[2] * b[2])
                    - 2.0 * (h[0] * h[1] * b[3] + h[0] * h[2] * b[4] + h[1] * h[2] * b[5]),
                None => -8.0 * PI * PI * a.u_iso * sq,
            };
            let w = a.weight * if arg < 1.0 { arg.exp() } else { 1.0 };
            let (fr, fi) = (f_re * w, f_im * w);
            let phase = 2.0 * PI * (h[0] * a.frac[0] + h[1] * a.frac[1] + h[2] * a.frac[2]);
            let (sin, cos) = phase.sin_cos();
            re += fr * cos - fi * sin;
            im += fr * sin + fi * cos;
        }
        (re, im)
    }
}
