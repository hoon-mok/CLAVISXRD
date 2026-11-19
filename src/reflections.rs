// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Unique powder reflections with multiplicities.

use crate::cif::Structure;
use crate::symmetry::{hkl_orbit, is_absent};

#[derive(Debug, Clone, PartialEq)]
pub struct Reflection {
    /// Representative indices: the largest member of the Laue orbit in lexicographic order.
    pub hkl: [i32; 3],
    /// Number of Laue-equivalent indices, Friedel pairs included.
    pub multiplicity: u32,
    pub d: f64,
}

/// Upper bound on the hkl search box, so user input cannot request unbounded work.
const MAX_BOX: f64 = 2.0e7;

/// All allowed reflections with `d_min <= d <= d_max`, sorted by decreasing d.
pub fn generate(structure: &Structure, d_min: f64, d_max: f64) -> Result<Vec<Reflection>, String> {
    if !(d_min.is_finite() && d_min > 0.0) {
        return Err(format!("d_min must be positive and finite, got {d_min}"));
    }
    let lim = structure.cell.index_limits(d_min);
    let volume: f64 = lim.iter().map(|l| 2.0 * *l as f64 + 1.0).product();
    if volume > MAX_BOX {
        return Err(format!("d_min {d_min:.4} Å needs a {volume:.1e}-point hkl search; cell or 2θ range too large"));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for h in -lim[0]..=lim[0] {
        for k in -lim[1]..=lim[1] {
            for l in -lim[2]..=lim[2] {
                let hkl = [h, k, l];
                if hkl == [0, 0, 0] || seen.contains(&hkl) {
                    continue;
                }
                let d = structure.cell.d_spacing(hkl);
                if d < d_min || d > d_max {
                    continue;
                }
                let orbit = hkl_orbit(&structure.ops, hkl);
                for m in &orbit {
                    seen.insert(*m);
                }
                if is_absent(&structure.ops, hkl) {
                    continue;
                }
                let rep = *orbit.last().expect("orbit contains hkl itself");
                out.push(Reflection { hkl: rep, multiplicity: orbit.len() as u32, d });
            }
        }
    }
    out.sort_by(|a, b| b.d.total_cmp(&a.d).then(b.hkl.cmp(&a.hkl)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cif::parse_cif;

    fn p1(a: f64, gamma: f64) -> Structure {
        parse_cif(&format!(
            "data_t\n_cell_length_a {a}\n_cell_length_b {a}\n_cell_length_c 5\n_cell_angle_alpha 90\n\
             _cell_angle_beta 90\n_cell_angle_gamma {gamma}\nloop_\n_symmetry_equiv_pos_as_xyz\nx,y,z\n\
             loop_\n_atom_site_label\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n\
             _atom_site_U_iso_or_equiv\nO1 0 0 0 0.01\n"
        ))
        .unwrap()
    }

    #[test]
    fn oblique_cell_reaches_every_index() {
        // (19,-9,0) has d = 1.052 Å in a = b = 20 Å, γ = 120°; a plane-spacing bound misses it.
        let r = generate(&p1(20.0, 120.0), 1.0, f64::INFINITY).unwrap();
        assert!(r.iter().any(|x| x.hkl == [19, -9, 0] || x.hkl == [-19, 9, 0]));
    }

    #[test]
    fn unbounded_searches_are_errors() {
        let s = p1(20.0, 90.0);
        for d_min in [0.0, -1.0, f64::NAN, 1e-4] {
            assert!(generate(&s, d_min, f64::INFINITY).is_err(), "d_min {d_min}");
        }
    }
}
