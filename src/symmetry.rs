// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Space-group operators given as `x,y,z` strings, site expansion and reflection equivalence.

/// One symmetry operator: `x' = R x + t` in fractional coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SymOp {
    pub rot: [[i32; 3]; 3],
    pub trans: [f64; 3],
}

impl SymOp {
    /// Parse an operator such as `x-y,x,1/2+z` or `'-x+1/2, y, -z'`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let cleaned: String = text.chars().filter(|c| !c.is_whitespace() && *c != '\'' && *c != '"').collect();
        let parts: Vec<&str> = cleaned.split(',').collect();
        if parts.len() != 3 {
            return Err(format!("symmetry operator needs three components: {text:?}"));
        }
        let mut rot = [[0; 3]; 3];
        let mut trans = [0.0; 3];
        for (i, part) in parts.iter().enumerate() {
            let (r, t) = parse_component(part).map_err(|e| format!("{e} in {text:?}"))?;
            rot[i] = r;
            trans[i] = t;
        }
        Ok(Self { rot, trans })
    }

    /// Apply to a fractional position (no wrapping).
    pub fn apply(&self, x: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| {
            self.rot[i][0] as f64 * x[0] + self.rot[i][1] as f64 * x[1] + self.rot[i][2] as f64 * x[2] + self.trans[i]
        })
    }

    /// Image of Miller indices: h' = h R (row vector times rotation).
    pub fn apply_hkl(&self, h: [i32; 3]) -> [i32; 3] {
        [0, 1, 2].map(|j| h[0] * self.rot[0][j] + h[1] * self.rot[1][j] + h[2] * self.rot[2][j])
    }
}

fn parse_component(s: &str) -> Result<([i32; 3], f64), String> {
    if s.is_empty() {
        return Err("empty operator component".into());
    }
    let mut rot = [0; 3];
    let mut trans = 0.0;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let mut sign = 1.0;
        if bytes[i] == b'+' || bytes[i] == b'-' {
            if bytes[i] == b'-' {
                sign = -1.0;
            }
            i += 1;
        }
        if i >= bytes.len() {
            return Err("dangling sign".into());
        }
        let c = bytes[i].to_ascii_lowercase();
        if let Some(axis) = b"xyz".iter().position(|&a| a == c) {
            rot[axis] += sign as i32;
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b'/') {
            i += 1;
        }
        if start == i {
            return Err(format!("unexpected character {:?}", c as char));
        }
        let num = &s[start..i];
        let value = match num.split_once('/') {
            Some((n, d)) => {
                let (n, d): (f64, f64) = (n.parse().map_err(|_| "bad number")?, d.parse().map_err(|_| "bad number")?);
                if d == 0.0 {
                    return Err("division by zero".into());
                }
                n / d
            }
            None => num.parse().map_err(|_| "bad number")?,
        };
        // A coefficient times an axis, e.g. "2x", is not used by space-group operators.
        if i < bytes.len() && b"xyzXYZ".contains(&bytes[i]) {
            return Err("numeric coefficient on an axis is not supported".into());
        }
        trans += sign * value;
    }
    Ok((rot, trans))
}

#[inline]
fn wrap(v: f64) -> f64 {
    let w = v - v.floor();
    if w >= 1.0 - 1e-12 {
        0.0
    } else {
        w
    }
}

#[inline]
fn same_site(a: &[f64; 3], b: &[f64; 3], tol: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| {
        let d = (x - y).abs();
        d.min(1.0 - d) < tol
    })
}

/// Merge tolerance for site images (fractional), the 2e-4 GSAS-II `GenAtom` uses. CIF
/// coordinates written to 4–5 decimals put images of a special position ≤1e-4 apart;
/// disordered guests (THF in sII) have distinct images 9.4e-4 apart.
pub const SITE_TOL: f64 = 2e-4;

/// Distinct images of a site in the unit cell, merged within `tol` (see [`SITE_TOL`]).
pub fn expand_site(ops: &[SymOp], x: [f64; 3], tol: f64) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for op in ops {
        let p = op.apply(x).map(wrap);
        if !out.iter().any(|q| same_site(q, &p, tol)) {
            out.push(p);
        }
    }
    out
}

/// Laue-equivalent Miller indices of `h` (rotations and Friedel pairs), sorted and unique.
pub fn hkl_orbit(ops: &[SymOp], h: [i32; 3]) -> Vec<[i32; 3]> {
    let mut out: Vec<[i32; 3]> = Vec::new();
    for op in ops {
        let g = op.apply_hkl(h);
        for v in [g, g.map(|x| -x)] {
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out.sort();
    out
}

/// True when the space group forbids `h`: an operator with h R = h and h·t not an integer.
pub fn is_absent(ops: &[SymOp], h: [i32; 3]) -> bool {
    ops.iter().any(|op| {
        if op.apply_hkl(h) != h {
            return false;
        }
        let phase = h[0] as f64 * op.trans[0] + h[1] as f64 * op.trans[1] + h[2] as f64 * op.trans[2];
        (phase - phase.round()).abs() > 1e-6
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_operators() {
        let op = SymOp::parse("x-y,x,1/2+z").unwrap();
        assert_eq!(op.rot, [[1, -1, 0], [1, 0, 0], [0, 0, 1]]);
        assert_eq!(op.trans, [0.0, 0.0, 0.5]);
        let op = SymOp::parse("'-x+1/4, y+0.5, -z'").unwrap();
        assert_eq!(op.rot, [[-1, 0, 0], [0, 1, 0], [0, 0, -1]]);
        assert_eq!(op.trans, [0.25, 0.5, 0.0]);
    }

    #[test]
    fn rejects_malformed_operators() {
        for bad in ["x,y", "x,y,q", "x,y,1/0", "x,y,-", "2x,y,z", ""] {
            assert!(SymOp::parse(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn body_centring_absences() {
        let ops: Vec<SymOp> = ["x,y,z", "x+1/2,y+1/2,z+1/2"].iter().map(|s| SymOp::parse(s).unwrap()).collect();
        assert!(is_absent(&ops, [1, 0, 0]));
        assert!(!is_absent(&ops, [1, 1, 0]));
        assert_eq!(expand_site(&ops, [0.0, 0.0, 0.0], SITE_TOL).len(), 2);
    }
}
