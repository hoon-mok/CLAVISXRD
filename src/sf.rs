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
            let (t_re, t_im) = a.term(&h, sq, f);
            re += t_re;
            im += t_im;
        }
        (re, im)
    }

    /// |F|² of the reflections `(hkl, d)` with the scattering of [`UnitCell::dispersion`] (`xray`)
    /// or of [`UnitCell::neutron_lengths`]. `kept` holds every atom's term of every reflection
    /// from the last call: an atom that is the same to the last bit is not computed again, and
    /// the terms are summed in the order of the atoms as [`UnitCell::f_complex`] sums them, so
    /// the values are those of [`UnitCell::f_squared`] to the last bit. At most `max` terms are
    /// kept (16 bytes each); a larger structure is computed as before.
    pub(crate) fn f_squared_kept(&self, reflections: &[([i32; 3], f64)], xray: bool, scatter: &[(f64, f64)], kept: &mut Option<KeptTerms>, max: usize) -> Vec<f64> {
        let n = self.atoms.len();
        if n == 0 || reflections.len() > max / n {
            *kept = None;
            return reflections.iter().map(|&(hkl, d)| if xray { self.f_squared(hkl, d, scatter) } else { self.f_squared_neutron(hkl, d, scatter) }).collect();
        }
        let same_bits = |a: &[(f64, f64)], b: &[(f64, f64)]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.0.to_bits() == q.0.to_bits() && p.1.to_bits() == q.1.to_bits());
        let usable = kept.as_ref().is_some_and(|k| {
            k.xray == xray
                && k.atoms.len() == n
                && k.elements == self.elements
                && same_bits(&k.scatter, scatter)
                && k.reflections.len() == reflections.len()
                && k.reflections.iter().zip(reflections).all(|(p, q)| p.0 == q.0 && p.1.to_bits() == q.1.to_bits())
        });
        let changed: Vec<usize> = match (usable, kept.as_ref()) {
            (true, Some(k)) => (0..n).filter(|&j| !k.atoms[j].same_bits(&self.atoms[j])).collect(),
            _ => (0..n).collect(),
        };
        if !usable {
            *kept = Some(KeptTerms { xray, atoms: Vec::new(), elements: self.elements.clone(), scatter: scatter.to_vec(), reflections: reflections.to_vec(), terms: vec![(0.0, 0.0); n * reflections.len()] });
        }
        let k = kept.as_mut().expect("set above");
        k.atoms = self.atoms.clone();
        let mut out = Vec::with_capacity(reflections.len());
        for (&(hkl, d), terms) in reflections.iter().zip(k.terms.chunks_mut(n)) {
            let sq = 1.0 / (2.0 * d).powi(2);
            if !changed.is_empty() {
                let h = hkl.map(|v| v as f64);
                let f: Vec<(f64, f64)> = match xray {
                    true => self.elements.iter().zip(scatter).map(|(e, (fp, fpp))| (e.f0(sq) + fp, *fpp)).collect(),
                    false => scatter.to_vec(),
                };
                for &j in &changed {
                    terms[j] = self.atoms[j].term(&h, sq, &f);
                }
            }
            let (mut re, mut im) = (0.0, 0.0);
            for t in terms.iter() {
                re += t.0;
                im += t.1;
            }
            out.push(re * re + im * im);
        }
        out
    }
}

/// What [`UnitCell::f_squared_kept`] keeps between two calls.
#[derive(Debug, Clone)]
pub(crate) struct KeptTerms {
    xray: bool,
    atoms: Vec<Atom>,
    elements: Vec<Species>,
    scatter: Vec<(f64, f64)>,
    reflections: Vec<([i32; 3], f64)>,
    /// Row by row: the term of every atom for one reflection.
    terms: Vec<(f64, f64)>,
}

impl Atom {
    /// f w T exp(2πi h·x) of this image, with the complex f of its element.
    fn term(&self, h: &[f64; 3], sq: f64, f: &[(f64, f64)]) -> (f64, f64) {
        let (f_re, f_im) = f[self.element];
        let arg = match self.beta {
            Some(b) => -(h[0] * h[0] * b[0] + h[1] * h[1] * b[1] + h[2] * h[2] * b[2])
                - 2.0 * (h[0] * h[1] * b[3] + h[0] * h[2] * b[4] + h[1] * h[2] * b[5]),
            None => -8.0 * PI * PI * self.u_iso * sq,
        };
        let w = self.weight * if arg < 1.0 { arg.exp() } else { 1.0 };
        let (fr, fi) = (f_re * w, f_im * w);
        let phase = 2.0 * PI * (h[0] * self.frac[0] + h[1] * self.frac[1] + h[2] * self.frac[2]);
        let (sin, cos) = phase.sin_cos();
        (fr * cos - fi * sin, fr * sin + fi * cos)
    }

    fn same_bits(&self, o: &Atom) -> bool {
        let bits = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(p, q)| p.to_bits() == q.to_bits());
        // Named one by one, so that a field added to `Atom` cannot be left out here.
        let Atom { frac, weight, u_iso, beta, element } = self;
        *element == o.element
            && bits(frac, &o.frac)
            && bits(&[*weight, *u_iso], &[o.weight, o.u_iso])
            && match (beta, &o.beta) {
                (Some(a), Some(b)) => bits(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl KeptTerms {
    /// Terms held.
    pub(crate) fn len(&self) -> usize {
        self.terms.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kept terms give |F|² of the plain sum to the last bit, for X-rays and neutrons, with
    /// isotropic and anisotropic atoms: on the first call, on a repeat, after a move of one atom,
    /// of its Uiso, its weight and its anisotropic term, after another list of reflections and
    /// other scattering values, and when the terms do not fit under the limit.
    #[test]
    fn kept_terms_give_the_same_bits() {
        let elements: Vec<Species> = ["O", "C"].iter().map(|s| Species::resolve(s).unwrap().0).collect();
        let atom = |k: usize| Atom {
            frac: [0.11 * k as f64 + 0.03, 0.07 * k as f64 + 0.2, 0.13 * k as f64 + 0.4],
            weight: 0.25 + 0.1 * k as f64,
            u_iso: 0.02 + 0.005 * k as f64,
            beta: (k % 3 == 0).then(|| [0.004, 0.005, 0.006, 0.001, -0.001, 0.0005]),
            element: k % 2,
        };
        let base = UnitCell { atoms: (0..7).map(atom).collect(), elements };
        let list = |a: f64| -> Vec<([i32; 3], f64)> {
            let mut out = Vec::new();
            for h in 0..4 {
                for k in 0..3 {
                    for l in 1..3 {
                        out.push(([h, k, l], a / ((h * h + k * k + l * l) as f64).sqrt()));
                    }
                }
            }
            out
        };
        let moves: [&dyn Fn(&mut UnitCell); 5] =
            [&|_| {}, &|c| c.atoms[2].frac[1] += 0.01, &|c| c.atoms[4].u_iso *= 1.3, &|c| c.atoms[5].weight *= 0.9, &|c| c.atoms[3].beta.as_mut().unwrap()[4] += 0.002];
        for xray in [true, false] {
            let scatter = |c: &UnitCell, lam: f64| if xray { c.dispersion(lam) } else { c.neutron_lengths().unwrap() };
            let plain = |c: &UnitCell, refl: &[([i32; 3], f64)], s: &[(f64, f64)]| -> Vec<u64> {
                refl.iter().map(|&(hkl, d)| if xray { c.f_squared(hkl, d, s) } else { c.f_squared_neutron(hkl, d, s) }.to_bits()).collect()
            };
            for max in [usize::MAX, 7 * 24, 7 * 24 - 1, 0] {
                let mut kept = None;
                let mut calls = Vec::new();
                for (a, lam) in [(11.9, 1.5406), (11.9, 1.5406), (12.0, 1.5406), (12.0, 0.7093), (11.9, 1.5406)] {
                    for m in moves {
                        let mut cell = base.clone();
                        m(&mut cell);
                        calls.push((cell, list(a), lam));
                    }
                }
                for (cell, refl, lam) in &calls {
                    let s = scatter(cell, *lam);
                    let got: Vec<u64> = cell.f_squared_kept(refl, xray, &s, &mut kept, max).iter().map(|v| v.to_bits()).collect();
                    assert!(got == plain(cell, refl, &s), "xray {xray}, limit {max}");
                    assert_eq!(kept.is_some(), max >= 7 * 24, "limit {max}");
                }
            }
        }
        assert!(base.f_squared_kept(&[], true, &base.dispersion(1.5406), &mut None, usize::MAX).is_empty());
        let empty = UnitCell { atoms: Vec::new(), elements: Vec::new() };
        assert_eq!(empty.f_squared_kept(&list(12.0), false, &[], &mut None, usize::MAX), vec![0.0; 24]);
    }
}
