// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! MD frames as P1 supercells: the periodic box is the unit cell and every atom is one site.

use std::f64::consts::PI;

use crate::cell::Cell;
use crate::cif::{Site, Structure};
use crate::gro::MdFrame;
use crate::reflections::generate;
use crate::scatter::{element, ElementData};
use crate::symmetry::SymOp;

/// Largest isotropic displacement accepted for MD atoms, Å².
pub const MAX_UISO: f64 = 0.1;

/// A P1 structure holding every scattering atom of `frame` with occupancy 1 and `u_iso`.
/// `include_h = false` leaves the hydrogens out (an O-only water framework).
pub fn structure_from_frame(frame: &MdFrame, include_h: bool, u_iso: f64) -> Result<Structure, String> {
    if !(u_iso.is_finite() && (0.0..=MAX_UISO).contains(&u_iso)) {
        return Err(format!("Uiso must be within 0–{MAX_UISO} Å²"));
    }
    let mut counts = std::collections::HashMap::new();
    let sites: Vec<Site> = frame
        .atoms
        .iter()
        .filter(|a| include_h || a.element != "H")
        .map(|a| {
            let n = counts.entry(a.element).or_insert(0usize);
            *n += 1;
            Site {
                label: format!("{}{}", a.element, n),
                element: a.element.to_string(),
                frac: a.frac,
                occupancy: 1.0,
                u_iso,
                u_aniso: None,
                sites_per_cell: None,
            }
        })
        .collect();
    if sites.is_empty() {
        return Err("no atoms left to scatter".into());
    }
    Ok(Structure {
        name: "md".into(),
        parameters: frame.cell.parameters(),
        cell: frame.cell,
        ops: vec![SymOp::parse("x,y,z")?],
        sites,
        space_group: None,
        warnings: Vec::new(),
    })
}

/// Relative d difference below which reflections make one peak. GROMACS writes box vectors
/// to 8 digits, so the hexagonal equivalents of an sH box differ by ~1e-9 in d; at 1e-8 the
/// merged peak moves by under 1e-6° 2θ, far below any profile width.
pub const SAME_D: f64 = 1e-8;

/// One group of reflections at the same d, summed: it makes one peak.
#[derive(Debug, Clone, PartialEq)]
pub struct MdPeak {
    /// Indices of the strongest member.
    pub hkl: [i32; 3],
    /// Scaled d, Å.
    pub d: f64,
    /// Σ |F|² · multiplicity over the group.
    pub f2_mult: f64,
}

/// The geometric part of an MD frame's structure factors, computed once.
///
/// All atoms of a frame share occupancy 1 and one Uiso, so per element `e`
/// F(h) = Σ_e (f0_e + f′_e + i f″_e) · T(s) · S_e(h), with S_e(h) = Σ_{j∈e} exp(2πi h·x_j).
/// The sums S_e depend only on positions; wavelength, lattice scale and Uiso only re-weight
/// them, so a slider move costs one pass over the reflections instead of atoms × reflections.
#[derive(Debug, Clone)]
pub struct MdModel {
    pub cell: Cell,
    pub atoms: usize,
    /// Smallest unscaled d the sums cover.
    pub d0_min: f64,
    elements: Vec<&'static ElementData>,
    /// (hkl, multiplicity, unscaled d), by decreasing d.
    refl: Vec<([i32; 3], u32, f64)>,
    /// S_e(h), `refl.len() × elements.len()`, reflection-major.
    sums: Vec<(f64, f64)>,
}

impl MdModel {
    pub fn new(frame: &MdFrame, include_h: bool, d0_min: f64) -> Result<Self, String> {
        let s = structure_from_frame(frame, include_h, 0.0)?;
        let refl: Vec<([i32; 3], u32, f64)> =
            generate(&s, d0_min, f64::INFINITY)?.into_iter().map(|r| (r.hkl, r.multiplicity, r.d)).collect();
        let (elements, sums) = geometry_sums(&s, &refl)?;
        Ok(Self { cell: s.cell, atoms: s.sites.len(), d0_min, elements, refl, sums })
    }

    /// Make this model the mean of `n` frames, `frame` being the last of them; the order of the atoms
    /// must not change. Call [`MdModel::settle`] after the last one.
    pub(crate) fn average(&mut self, frame: &MdFrame, include_h: bool, n: usize) -> Result<(), String> {
        let s = structure_from_frame(frame, include_h, 0.0)?;
        let (elements, sums) = geometry_sums(&s, &self.refl)?;
        if s.sites.len() != self.atoms || !elements.iter().zip(&self.elements).all(|(a, b)| std::ptr::eq(*a, *b)) {
            return Err("the frames do not hold the same atoms".into());
        }
        let n = n as f64;
        for (m, v) in self.sums.iter_mut().zip(&sums) {
            m.0 += (v.0 - m.0) / n;
            m.1 += (v.1 - m.1) / n;
        }
        let (mut cell, new) = (self.cell.vectors(), s.cell.vectors());
        cell.iter_mut().flatten().zip(new.iter().flatten()).for_each(|(m, v)| *m += (v - *m) / n);
        self.cell = Cell::from_vectors(cell)?;
        Ok(())
    }

    /// Spacings of the mean cell, and the reflections in their order.
    pub(crate) fn settle(&mut self) {
        let ne = self.elements.len();
        let mut order: Vec<usize> = (0..self.refl.len()).collect();
        for r in &mut self.refl {
            r.2 = self.cell.d_spacing(r.0);
        }
        order.sort_by(|a, b| self.refl[*b].2.total_cmp(&self.refl[*a].2));
        self.sums = order.iter().flat_map(|r| self.sums[r * ne..(r + 1) * ne].to_vec()).collect();
        self.refl = order.iter().map(|r| self.refl[*r]).collect();
    }

    /// Peaks at wavelength `lam1`, lattice scale `scale` and isotropic `u_iso`, for unscaled
    /// d ≥ `d0_min` (which must not be below [`MdModel::d0_min`]), by decreasing d.
    /// Reflections at the same d (within [`SAME_D`] relative) share a profile and are summed.
    pub fn peaks(&self, lam1: f64, scale: f64, u_iso: f64, d0_min: f64) -> Vec<MdPeak> {
        let disp: Vec<(f64, f64)> = self.elements.iter().map(|e| e.fprime(lam1)).collect();
        let mut out: Vec<MdPeak> = Vec::new();
        let mut best = 0.0;
        for (r, &(hkl, mult, d0)) in self.refl.iter().enumerate() {
            if d0 < d0_min {
                break;
            }
            let d = d0 * scale;
            let sq = 1.0 / (2.0 * d).powi(2);
            let biso = -8.0 * PI * PI * u_iso * sq;
            let t = if biso < 1.0 { biso.exp() } else { 1.0 };
            let (mut re, mut im) = (0.0, 0.0);
            for (e, el) in self.elements.iter().enumerate() {
                let (fr, fi) = ((el.f0(sq) + disp[e].0) * t, disp[e].1 * t);
                let (sr, si) = self.sums[r * self.elements.len() + e];
                re += fr * sr - fi * si;
                im += fr * si + fi * sr;
            }
            let f2m = (re * re + im * im) * mult as f64;
            match out.last_mut() {
                Some(p) if (p.d - d).abs() <= SAME_D * d => {
                    p.f2_mult += f2m;
                    if f2m > best {
                        best = f2m;
                        p.hkl = hkl;
                    }
                }
                _ => {
                    best = f2m;
                    out.push(MdPeak { hkl, d, f2_mult: f2m });
                }
            }
        }
        out
    }
}

/// The elements of a P1 structure and S_e(h) of every reflection.
#[allow(clippy::type_complexity)]
fn geometry_sums(s: &Structure, refl: &[([i32; 3], u32, f64)]) -> Result<(Vec<&'static ElementData>, Vec<(f64, f64)>), String> {
    let mut elements: Vec<&'static ElementData> = Vec::new();
    let mut index = Vec::with_capacity(s.sites.len());
    for site in &s.sites {
        let e = element(&site.element)?;
        let i = elements.iter().position(|x| std::ptr::eq(*x, e)).unwrap_or_else(|| {
            elements.push(e);
            elements.len() - 1
        });
        index.push(i);
    }
    let ne = elements.len();
    let lim = refl.iter().fold([0i32; 3], |m, (h, ..)| [0, 1, 2].map(|i| m[i].max(h[i].abs())));
    let mut sums = vec![(0.0, 0.0); refl.len() * ne];
    // exp(2πi n x) for n in -lim..=lim on each axis, rebuilt per atom.
    let mut tables: [Vec<(f64, f64)>; 3] = lim.map(|l| vec![(0.0, 0.0); 2 * l as usize + 1]);
    for (site, &e) in s.sites.iter().zip(&index) {
        for (axis, table) in tables.iter_mut().enumerate() {
            let l = lim[axis];
            for (n, slot) in (-l..=l).zip(table.iter_mut()) {
                let (sin, cos) = (2.0 * PI * n as f64 * site.frac[axis]).sin_cos();
                *slot = (cos, sin);
            }
        }
        for (r, (h, ..)) in refl.iter().enumerate() {
            let a = tables[0][(h[0] + lim[0]) as usize];
            let b = tables[1][(h[1] + lim[1]) as usize];
            let c = tables[2][(h[2] + lim[2]) as usize];
            let ab = (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            let acc = &mut sums[r * ne + e];
            acc.0 += ab.0 * c.0 - ab.1 * c.1;
            acc.1 += ab.0 * c.1 + ab.1 * c.0;
        }
    }
    Ok((elements, sums))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gro::read_frame;
    use crate::sf::UnitCell;

    /// The cached sums give the same |F|² as the direct atom loop of `sf`, for C, H and O.
    #[test]
    fn model_matches_direct_structure_factors() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/md/sI_CH4_222.gro")).unwrap();
        let frame = read_frame(&text, 0).unwrap();
        let (lam, u, scale) = (1.540598, 0.012, 1.01);
        let s = structure_from_frame(&frame, true, u).unwrap();
        let model = MdModel::new(&frame, true, 2.5).unwrap();
        let cell = UnitCell::from_structure(&s).unwrap();
        let disp = cell.dispersion(lam);
        let direct: Vec<(f64, f64)> = generate(&s, 2.5, f64::INFINITY)
            .unwrap()
            .iter()
            .map(|r| (r.d * scale, cell.f_squared(r.hkl, r.d * scale, &disp) * r.multiplicity as f64))
            .collect();
        let peaks = model.peaks(lam, scale, u, 2.5);
        let total: f64 = direct.iter().map(|p| p.1).sum();
        let grouped: f64 = peaks.iter().map(|p| p.f2_mult).sum();
        assert!(((grouped - total) / total).abs() < 1e-10, "{grouped} vs {total}");
        // Per peak: the direct values at that d, summed.
        let mut worst = 0.0f64;
        for p in &peaks {
            let want: f64 = direct.iter().filter(|q| (q.0 - p.d).abs() <= SAME_D * p.d).map(|q| q.1).sum();
            worst = worst.max((p.f2_mult - want).abs() / want.max(1e-6 * total / peaks.len() as f64));
        }
        assert!(worst < 1e-9, "worst rel diff {worst:e}");
        assert!(peaks.len() < direct.len(), "equal-d reflections were not grouped");
    }
}
