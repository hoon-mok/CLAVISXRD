// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Placement of residue rigid bodies after GSAS-II 5.10.3 `GSASIImath.UpdateRBXYZ`, `QsymAxis`,
// `prodQQ`, `prodQVQ` and `AV2Q` (UChicago Argonne, LLC; see NOTICE).

//! Residue rigid bodies: atoms of a phase generated from a fixed molecule, its origin and its
//! orientation. Torsions and inversion are not supported.
//!
//! GSAS-II refines the four quaternion components. Here the quaternion stays fixed and a rotation
//! vector about the Cartesian axes (x ∥ a, y in the ab plane) turns the body from it, so three
//! independent angles are refined. Occupancy and ADPs stay with the atoms.

use serde::{Deserialize, Serialize};

use crate::cell::Cell;
use crate::refine::model::Phase;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigidBody {
    pub name: String,
    /// Cartesian atom positions in the body frame, Å.
    pub xyz: Vec<[f64; 3]>,
    /// Labels of the phase atoms the body places, in the order of `xyz`.
    pub atoms: Vec<String>,
    /// Body axis that GSAS-II turns onto the quaternion's rotation axis.
    #[serde(default = "z_axis")]
    pub sym_axis: [f64; 3],
    /// Fractional coordinates of the body origin.
    pub origin: [f64; 3],
    /// GSAS-II `Orient` quaternion r, i, j, k.
    pub orient: [f64; 4],
    /// Rotation vector applied after `orient`, degrees about the Cartesian axes.
    #[serde(default)]
    pub rotation: [f64; 3],
}

fn z_axis() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Grassmann product (`prodQQ`).
pub(crate) fn mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

/// q v q⁻¹ (`prodQVQ`).
pub(crate) fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let r = mul(mul(q, [0.0, v[0], v[1], v[2]]), [q[0], -q[1], -q[2], -q[3]]);
    [r[1], r[2], r[3]]
}

/// Quaternion of a rotation by `angle` (radians) about `axis` (`AV2Q`).
pub(crate) fn axis_angle(angle: f64, axis: [f64; 3]) -> [f64; 4] {
    let (s, c) = (angle / 2.0).sin_cos();
    let n = norm(&axis);
    [c, s * axis[0] / n, s * axis[1] / n, s * axis[2] / n]
}

/// The `Orient` quaternion whose body rotation ([`with_sym_axis`]) is `r`: the inverse of
/// `QsymAxis`. `r` turns `sym` onto some direction v; what is left after that turn is a rotation
/// about v, and that is the quaternion GSAS-II stores. With nothing left the answer carries a turn
/// of 2e-9 rad, as a zero turn has no axis to store v in. `sym` turned exactly onto −`sym` has no
/// such quaternion and comes back as it is.
pub(crate) fn orient_for(r: [f64; 4], sym: [f64; 3]) -> [f64; 4] {
    let ns = norm(&sym);
    let s = sym.map(|x| x / ns);
    let v = rotate(r, s);
    let cross = [s[1] * v[2] - s[2] * v[1], s[2] * v[0] - s[0] * v[2], s[0] * v[1] - s[1] * v[0]];
    if norm(&cross) < 1e-12 {
        return r;
    }
    let cos: f64 = s.iter().zip(&v).map(|(a, b)| a * b).sum();
    let t = axis_angle(cos.clamp(-1.0, 1.0).acos(), cross);
    let q = mul(r, [t[0], -t[1], -t[2], -t[3]]);
    if norm(&q[1..]) < 1e-9 {
        return axis_angle(2e-9, v);
    }
    // Q2AV reads the axis with sin(A/2) ≥ 0, so the vector part must point along v.
    if q[1] * v[0] + q[2] * v[1] + q[3] * v[2] < 0.0 {
        q.map(|x| -x)
    } else {
        q
    }
}

/// `QsymAxis`: `q` preceded by the rotation that turns `sym` onto the axis of `q`.
pub(crate) fn with_sym_axis(q: [f64; 4], sym: [f64; 3]) -> [f64; 4] {
    let v = [q[1], q[2], q[3]];
    let (nv, ns) = (norm(&v), norm(&sym));
    // sin(A/2) ≥ 0 in Q2AV, so the axis keeps the sign of (i, j, k).
    let cross = [sym[1] * v[2] - sym[2] * v[1], sym[2] * v[0] - sym[0] * v[2], sym[0] * v[1] - sym[1] * v[0]];
    if nv < 1e-12 || norm(&cross) < 1e-12 * nv * ns {
        return q;
    }
    let cos = v.iter().zip(&sym).map(|(a, b)| a * b).sum::<f64>() / (nv * ns);
    mul(q, axis_angle(cos.clamp(-1.0, 1.0).acos(), cross))
}

impl RigidBody {
    /// Check the shape and normalise the quaternion; a warning when it was not a unit one.
    pub(crate) fn prepare(&mut self) -> Result<Option<String>, String> {
        let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
        if self.xyz.is_empty() || self.atoms.len() != self.xyz.len() {
            return Err(format!("rigid body {}: {} positions for {} atoms", self.name, self.xyz.len(), self.atoms.len()));
        }
        if !(self.xyz.iter().all(|x| finite(x)) && finite(&self.origin) && finite(&self.orient) && finite(&self.rotation)) {
            return Err(format!("rigid body {}: values must be finite", self.name));
        }
        if norm(&self.sym_axis).is_nan() || norm(&self.sym_axis) < 1e-12 {
            return Err(format!("rigid body {}: symmetry axis has no direction", self.name));
        }
        let n = norm(&self.orient);
        if n < 1e-12 {
            return Err(format!("rigid body {}: zero orientation quaternion", self.name));
        }
        // A unit quaternion stays as it is, so that a project read twice is the same.
        if (n - 1.0).abs() > 1e-12 {
            self.orient = self.orient.map(|q| q / n);
        }
        Ok(((n - 1.0).abs() > 1e-6).then(|| format!("rigid body {}: orientation quaternion of length {n} normalised", self.name)))
    }

    /// Rotation from the body frame to the Cartesian crystal frame.
    pub fn orientation(&self) -> [f64; 4] {
        let q = with_sym_axis(self.orient, self.sym_axis);
        let angle = norm(&self.rotation).to_radians();
        if angle == 0.0 {
            q
        } else {
            mul(axis_angle(angle, self.rotation), q)
        }
    }

    /// The Cartesian axes a turn of this body can be refined about: none for a single atom; for
    /// a linear molecule the two that are least along it, as a turn about its own axis changes
    /// nothing; all three otherwise.
    pub(crate) fn turn_axes(&self) -> Vec<usize> {
        let far = self.xyz.iter().map(|x| std::array::from_fn::<f64, 3, _>(|k| x[k] - self.xyz[0][k])).max_by(|a, b| norm(a).total_cmp(&norm(b)));
        let Some(axis) = far.filter(|d| norm(d) > 1e-8) else { return Vec::new() };
        let off_axis = |x: &[f64; 3]| {
            let d: [f64; 3] = std::array::from_fn(|k| x[k] - self.xyz[0][k]);
            norm(&[d[1] * axis[2] - d[2] * axis[1], d[2] * axis[0] - d[0] * axis[2], d[0] * axis[1] - d[1] * axis[0]]) / norm(&axis)
        };
        if self.xyz.iter().any(|x| off_axis(x) > 1e-6) {
            return vec![0, 1, 2];
        }
        let along = rotate(self.orientation(), axis);
        let own = (0..3).max_by(|a, b| along[*a].abs().total_cmp(&along[*b].abs())).expect("three axes");
        (0..3).filter(|k| *k != own).collect()
    }

    /// Take a refined turn into the quaternion: the atoms stay where they are and `rotation`
    /// is zero again, so the next turn starts from here.
    pub(crate) fn fold_rotation(&mut self) {
        if self.rotation != [0.0; 3] {
            self.orient = orient_for(self.orientation(), self.sym_axis);
            self.rotation = [0.0; 3];
        }
    }

    /// Fractional atom positions (`UpdateRBXYZ`).
    pub fn positions(&self, cell: &Cell) -> Vec<[f64; 3]> {
        let q = self.orientation();
        self.xyz
            .iter()
            .map(|&x| {
                let f = cell.fractional(rotate(q, x));
                std::array::from_fn(|i| f[i] + self.origin[i])
            })
            .collect()
    }
}

impl Phase {
    /// Check every body and that each atom label is placed by one body only; returns warnings.
    pub(crate) fn prepare_bodies(&mut self) -> Result<Vec<String>, String> {
        let mut warnings = Vec::new();
        let mut used: Vec<&str> = Vec::new();
        for b in &mut self.bodies {
            let label = format!("phase {}: ", self.name);
            warnings.extend(b.prepare().map_err(|e| label.clone() + &e)?.map(|w| label.clone() + &w));
        }
        for b in &self.bodies {
            for a in &b.atoms {
                if self.atoms.iter().filter(|x| x.label == *a).count() != 1 {
                    return Err(format!("phase {}: rigid body {}: atom {a} must appear once in the phase", self.name, b.name));
                }
                if used.contains(&a.as_str()) {
                    return Err(format!("phase {}: atom {a} is in more than one rigid body", self.name));
                }
                used.push(a);
            }
        }
        self.place_bodies()?;
        Ok(warnings)
    }

    /// Set the coordinates of every body atom from its body and the current cell.
    pub(crate) fn place_bodies(&mut self) -> Result<(), String> {
        if self.bodies.is_empty() {
            return Ok(());
        }
        let [a, b, c, al, be, ga] = self.cell;
        let cell = Cell::from_parameters(a, b, c, al, be, ga).map_err(|e| format!("phase {}: {e}", self.name))?;
        for body in &self.bodies {
            for (label, x) in body.atoms.iter().zip(body.positions(&cell)) {
                let at = self.atoms.iter_mut().find(|at| at.label == *label).expect("labels checked in prepare_bodies");
                at.xyz = x;
            }
        }
        Ok(())
    }

    /// The body that places atom `a`, if any.
    pub(crate) fn body_of(&self, a: usize) -> Option<&RigidBody> {
        let label = &self.atoms.get(a)?.label;
        self.bodies.iter().find(|b| b.atoms.contains(label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::forward::Forward;
    use crate::refine::lsq::{fit, Controls, Observed};
    use crate::refine::model::Project;
    use crate::refine::params::ParamId;
    use serde_json::{json, Value};
    use std::path::PathBuf;

    fn file(name: &str) -> Value {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/refine").join(name);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// GSAS-II `UpdateRBXYZ` on the THF body of the sII example: as stored, and in other
    /// orientations, cells and symmetry axes.
    #[test]
    fn thf_positions_match_gsas() {
        let mut worst: f64 = 0.0;
        for row in file("rigid_thf.json").as_array().unwrap() {
            let n = row["types"].as_array().unwrap().len();
            let mut v = row.clone();
            v["atoms"] = json!((0..n).map(|i| format!("a{i}")).collect::<Vec<_>>());
            let mut body: RigidBody = serde_json::from_value(v).unwrap();
            assert_eq!(body.prepare().unwrap(), None);
            let c: [f64; 6] = serde_json::from_value(row["cell"].clone()).unwrap();
            let cell = Cell::from_parameters(c[0], c[1], c[2], c[3], c[4], c[5]).unwrap();
            let want: Vec<[f64; 3]> = serde_json::from_value(row["fractional"].clone()).unwrap();
            let m = cell.vectors();
            for (x, w) in body.positions(&cell).iter().zip(&want) {
                let d: [f64; 3] = std::array::from_fn(|i| x[i] - w[i]);
                let cart: [f64; 3] = std::array::from_fn(|k| (0..3).map(|i| d[i] * m[i][k]).sum());
                worst = worst.max(norm(&cart));
                assert!(norm(&cart) < 1e-6, "{}: off by {} Å", row["name"], norm(&cart));
            }
        }
        println!("largest distance to GSAS-II {worst:.1e} Å");
    }

    /// `orient_for` undoes `with_sym_axis` for rotations all over the sphere and three body axes.
    #[test]
    fn orient_for_is_the_inverse_of_the_symmetry_axis_step() {
        let mut worst: f64 = 0.0;
        for sym in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, -2.0, 0.5]] {
            for n in 0..400 {
                let t = n as f64;
                let q = [(0.37 * t).cos(), (1.3 * t).sin(), (0.71 * t + 1.0).cos(), (2.9 * t).sin()];
                let len = norm(&q);
                let r = q.map(|x| x / len);
                let back = with_sym_axis(orient_for(r, sym), sym);
                let same = r.iter().zip(&back).map(|(a, b)| a * b).sum::<f64>().abs();
                worst = worst.max(1.0 - same);
                assert!(1.0 - same < 1e-12, "{r:?} came back as {back:?}");
            }
        }
        println!("largest 1 − |r·r′| {worst:.1e}");
        assert_eq!(orient_for([1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0, 0.0]);
    }

    /// A CH4 tetrahedron (C–H 1.09 Å) as the large-cage guest of the synthetic sI truth model.
    fn with_ch4(rotation: [f64; 3]) -> Project {
        let mut v = file("syn_si_ch4/start.json");
        let mut hist = v["truth"]["histogram"].clone();
        hist["data"] = v["histogram"]["data"].clone();
        v["histogram"] = hist;
        v["phases"] = v["truth"]["phases"].clone();
        v["constraints"] = json!([]);
        let h = 1.09 / 3.0_f64.sqrt();
        v["phases"][0]["bodies"] = json!([{
            "name": "CH4", "atoms": ["LMC", "LMH1", "LMH2", "LMH3", "LMH4"],
            "xyz": [[0.0, 0.0, 0.0], [h, h, h], [h, -h, -h], [-h, h, -h], [-h, -h, h]],
            "origin": [0.0, 0.25, 0.5], "orient": [0.8, 0.2, -0.4, 0.4], "rotation": rotation,
        }]);
        Project::from_json(&v.to_string()).unwrap()
    }

    const ROT: [ParamId; 3] = [ParamId::RbRot(0, 0, 0), ParamId::RbRot(0, 0, 1), ParamId::RbRot(0, 0, 2)];

    /// Angle (degrees) of the rotation between two orientations.
    fn misorientation(a: [f64; 4], b: [f64; 4]) -> f64 {
        2.0 * a.iter().zip(&b).map(|(x, y)| x * y).sum::<f64>().abs().min(1.0).acos().to_degrees()
    }

    /// Fit the orientation of `start` to a pattern calculated from `truth`, with Gaussian noise of
    /// `noise` × sqrt(y): (misorientation before, after, σ scaled to GOF 1).
    fn recover(truth: &Project, mut start: Project, noise: f64) -> (f64, f64, Vec<f64>) {
        let [lo, hi] = truth.histogram.limits;
        let x: Vec<f64> = (0..).map(|i| lo + 0.02 * i as f64).take_while(|&t| t <= hi).collect();
        let mut y = Forward::new(truth, x.clone()).unwrap().calc(truth).unwrap().ycalc;
        let sigma: Vec<f64> = y.iter().map(|v| v.max(1.0).sqrt()).collect();
        let mut state = 20261125_u64;
        let mut uniform = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        };
        for (v, s) in y.iter_mut().zip(&sigma) {
            let (u1, u2) = (uniform(), uniform());
            *v += noise * s * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        }
        let peak = y.iter().fold(0.0_f64, |m, v| m.max(*v));
        let obs = Observed::from_sigma(x, y, &sigma);
        let q0 = truth.phases[0].bodies[0].orientation();
        let before = misorientation(start.phases[0].bodies[0].orientation(), q0);
        let f = fit(&mut start, &obs, &ROT, &Controls { max_cyc: 50, ftol: 1e-10, ..Controls::default() }).unwrap();
        let after = misorientation(start.phases[0].bodies[0].orientation(), q0);
        let esd: Vec<f64> = f.sigma.iter().map(|s| s / f.gof).collect();
        println!(
            "peak {peak:.0} counts, misorientation {before:.3}° -> {after:.5}°, σ at GOF 1 {esd:.3?}°, GOF {:.2e}, {} cycles",
            f.gof,
            f.cycles.len()
        );
        (before, after, esd)
    }

    /// X-ray, noise-free. With counting noise the orientation would be lost: the hydrogen atoms
    /// scatter too weakly (σ tens of degrees at these counts).
    #[test]
    fn fit_recovers_a_rotated_ch4_body() {
        let (before, after, _) = recover(&with_ch4([0.0; 3]), with_ch4([7.0, -6.0, 5.0]), 0.0);
        assert!(before > 9.0 && after < 1.0, "{before} -> {after}");
    }

    /// The same body in a fully deuterated neutron pattern with counting noise, peak 6e5 counts.
    #[test]
    fn noisy_neutron_fit_recovers_a_rotated_cd4_body() {
        let cd4 = |rot| {
            let mut p = with_ch4(rot);
            p.histogram.instrument.kind = "PNC".into();
            p.histogram.scale *= 2000.0;
            for a in p.phases[0].atoms.iter_mut().filter(|a| a.element == "H") {
                a.element = "D".into();
            }
            p
        };
        let (before, after, esd) = recover(&cd4([0.0; 3]), cd4([7.0, -6.0, 5.0]), 1.0);
        assert!(before > 9.0 && after < 1.0, "{before} -> {after}, σ {esd:?}");
    }

    #[test]
    fn body_atoms_follow_the_cell_and_refuse_their_own_coordinates() {
        let mut p = with_ch4([0.0; 3]);
        let dist = |p: &Project| {
            let ph = &p.phases[0];
            let [a, b, c, al, be, ga] = ph.cell;
            let m = Cell::from_parameters(a, b, c, al, be, ga).unwrap().vectors();
            let d: [f64; 3] = std::array::from_fn(|i| ph.atoms[15].xyz[i] - ph.atoms[14].xyz[i]);
            norm(&std::array::from_fn::<f64, 3, _>(|k| (0..3).map(|i| d[i] * m[i][k]).sum()))
        };
        assert!((dist(&p) - 1.09).abs() < 1e-12);
        let a0 = ParamId::A(0, 0);
        p.set(a0, p.get(a0).unwrap() * 0.98).unwrap();
        assert!((dist(&p) - 1.09).abs() < 1e-12, "C-H {} after a cell change", dist(&p));
        let e = p.set(ParamId::Pos(0, 15, 0), 0.1).unwrap_err();
        assert!(e.contains("rigid body CH4"), "{e}");
        let o = ParamId::RbOrigin(0, 0, 2);
        p.set(o, p.get(o).unwrap() + 0.01).unwrap();
        assert!((p.phases[0].atoms[14].xyz[2] - 0.51).abs() < 1e-12 && (dist(&p) - 1.09).abs() < 1e-12);
    }

    #[test]
    fn unnormalised_quaternion_is_normalised_with_a_warning() {
        let unit = with_ch4([0.0; 3]);
        assert!(unit.warnings.is_empty(), "{:?}", unit.warnings);
        let mut v = serde_json::to_value(&unit).unwrap();
        v["phases"][0]["bodies"][0]["orient"] = json!([1.6, 0.4, -0.8, 0.8]);
        let p = Project::from_json(&v.to_string()).unwrap();
        println!("{:?}", p.warnings);
        assert!(p.warnings.len() == 1 && p.warnings[0].contains("CH4") && p.warnings[0].contains("normalised"));
        for (a, b) in p.phases[0].atoms.iter().zip(&unit.phases[0].atoms) {
            assert!((0..3).all(|k| (a.xyz[k] - b.xyz[k]).abs() < 1e-12));
        }
        for (key, bad, want) in [
            ("orient", json!([0.0, 0.0, 0.0, 0.0]), "zero orientation"),
            ("atoms", json!(["LMC"]), "5 positions for 1 atoms"),
            ("atoms", json!(["LMC", "LMH1", "LMH2", "LMH3", "nope"]), "atom nope"),
        ] {
            let mut v = serde_json::to_value(&unit).unwrap();
            v["phases"][0]["bodies"][0][key] = bad;
            let e = Project::from_json(&v.to_string()).unwrap_err();
            assert!(e.contains(want), "{e}");
        }
    }
}
