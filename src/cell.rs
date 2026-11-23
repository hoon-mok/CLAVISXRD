// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// `Cell` core copied from ClavisCage clavis-wasm 0.3.18 geometry.rs; lattice-parameter
// constructor, reciprocal lattice and d-spacing added for diffraction.

//! Unit cell geometry.

/// Unit cell represented by three Cartesian basis vectors `a`, `b`, `c`.
///
/// Cartesian coordinates are `f0*a + f1*b + f2*c`. The rows of `inverse` are the
/// reciprocal vectors `a*`, `b*`, `c*` (crystallographic convention, no 2π).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    vectors: [[f64; 3]; 3],
    inverse: [[f64; 3]; 3],
}

impl Cell {
    /// Build a cell from Cartesian basis vectors `a`, `b`, `c`.
    pub fn from_vectors(vectors: [[f64; 3]; 3]) -> Result<Self, String> {
        if !vectors.iter().flatten().all(|v| v.is_finite()) {
            return Err("cell vectors must be finite".to_string());
        }
        let m = [
            [vectors[0][0], vectors[1][0], vectors[2][0]],
            [vectors[0][1], vectors[1][1], vectors[2][1]],
            [vectors[0][2], vectors[1][2], vectors[2][2]],
        ];
        let det = determinant3(&m);
        if det.abs() < 1e-12 {
            return Err("cell vectors must form a non-degenerate cell".to_string());
        }
        Ok(Self {
            vectors,
            inverse: invert3(&m, det),
        })
    }

    /// Build a cell from lattice parameters (Å, degrees), with `a` along x and `b` in the xy plane.
    pub fn from_parameters(a: f64, b: f64, c: f64, alpha: f64, beta: f64, gamma: f64) -> Result<Self, String> {
        if [a, b, c].iter().any(|v| v.is_nan() || *v <= 0.0) {
            return Err("cell lengths must be positive".to_string());
        }
        let (ca, cb, cg) = (alpha.to_radians().cos(), beta.to_radians().cos(), gamma.to_radians().cos());
        let sg = gamma.to_radians().sin();
        let cx = c * cb;
        let cy = c * (ca - cb * cg) / sg;
        let cz2 = c * c - cx * cx - cy * cy;
        if cz2.is_nan() || cz2 <= 0.0 {
            return Err("cell angles do not form a valid cell".to_string());
        }
        Self::from_vectors([[a, 0.0, 0.0], [b * cg, b * sg, 0.0], [cx, cy, cz2.sqrt()]])
    }

    #[inline]
    pub fn vectors(&self) -> [[f64; 3]; 3] {
        self.vectors
    }

    /// Reciprocal vectors `a*`, `b*`, `c*` as rows (Å⁻¹, no 2π).
    #[inline]
    pub fn reciprocal(&self) -> [[f64; 3]; 3] {
        self.inverse
    }

    /// Fractional coordinates of a Cartesian point (not wrapped).
    pub fn fractional(&self, cart: [f64; 3]) -> [f64; 3] {
        self.inverse.map(|r| dot3(&r, &cart))
    }

    /// a, b, c (Å) and α, β, γ (degrees) of the basis vectors.
    pub fn parameters(&self) -> [f64; 6] {
        let [a, b, c] = self.vectors;
        let angle = |u: &[f64; 3], v: &[f64; 3]| (dot3(u, v) / (norm3(u) * norm3(v))).clamp(-1.0, 1.0).acos().to_degrees();
        [norm3(&a), norm3(&b), norm3(&c), angle(&b, &c), angle(&a, &c), angle(&a, &b)]
    }

    /// Cell volume in Å³.
    pub fn volume(&self) -> f64 {
        let [a, b, c] = self.vectors;
        dot3(&a, &cross3(&b, &c)).abs()
    }

    /// Length of the reciprocal-lattice vector `h a* + k b* + l c*` (1/d, Å⁻¹).
    pub fn d_star(&self, hkl: [i32; 3]) -> f64 {
        let r = &self.inverse;
        let v = [
            hkl[0] as f64 * r[0][0] + hkl[1] as f64 * r[1][0] + hkl[2] as f64 * r[2][0],
            hkl[0] as f64 * r[0][1] + hkl[1] as f64 * r[1][1] + hkl[2] as f64 * r[2][1],
            hkl[0] as f64 * r[0][2] + hkl[1] as f64 * r[1][2] + hkl[2] as f64 * r[2][2],
        ];
        dot3(&v, &v).sqrt()
    }

    /// Interplanar spacing d(hkl) in Å.
    pub fn d_spacing(&self, hkl: [i32; 3]) -> f64 {
        1.0 / self.d_star(hkl)
    }

    /// Largest |h|, |k|, |l| that can reach `d_min` (h = r·a with |r| = 1/d, so |h| <= |a|/d_min).
    /// Saturates for tiny or non-finite `d_min`; callers cap the resulting search box.
    pub fn index_limits(&self, d_min: f64) -> [i32; 3] {
        self.vectors.map(|v| {
            let lim = (norm3(&v) / d_min).floor();
            if lim.is_finite() && lim < 1e6 {
                lim as i32 + 1
            } else {
                1_000_000
            }
        })
    }
}

#[inline]
fn determinant3(m: &[[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

#[inline]
fn invert3(m: &[[f64; 3]; 3], det: f64) -> [[f64; 3]; 3] {
    let inv_det = 1.0 / det;
    [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv_det,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv_det,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv_det,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv_det,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv_det,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv_det,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv_det,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv_det,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv_det,
        ],
    ]
}

#[inline]
fn dot3(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: &[f64; 3], b: &[f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
fn norm3(a: &[f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn cubic_d_spacing() {
        let c = Cell::from_parameters(10.0, 10.0, 10.0, 90.0, 90.0, 90.0).unwrap();
        close(c.d_spacing([1, 0, 0]), 10.0);
        close(c.d_spacing([1, 1, 1]), 10.0 / 3f64.sqrt());
        close(c.volume(), 1000.0);
    }

    #[test]
    fn hexagonal_d_spacing() {
        let c = Cell::from_parameters(4.5, 4.5, 7.33, 90.0, 90.0, 120.0).unwrap();
        close(c.d_spacing([1, 0, 0]), 4.5 * 3f64.sqrt() / 2.0);
        close(c.d_spacing([0, 0, 2]), 7.33 / 2.0);
        // 1/d² = 4/3 (h²+hk+k²)/a² + l²/c²
        let inv: f64 = 4.0 / 3.0 * (1.0 + 1.0 + 1.0) / (4.5 * 4.5) + 1.0 / (7.33 * 7.33);
        close(c.d_spacing([1, 1, 1]), 1.0 / inv.sqrt());
    }

    #[test]
    fn rejects_bad_parameters() {
        assert!(Cell::from_parameters(-1.0, 1.0, 1.0, 90.0, 90.0, 90.0).is_err());
        assert!(Cell::from_parameters(1.0, 1.0, 1.0, 10.0, 170.0, 90.0).is_err());
    }
}
