// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Names follow the GSAS-II 5.10.3 parameter dictionary (`GSASIIstrIO`, `GSASIIobj.CompileVarDesc`;
// UChicago Argonne, LLC, see NOTICE). One histogram, numbered 0.

//! Named refinable parameters of a [`Project`] and their get/set.

use crate::refine::forward::SCALE_FLOOR;
use crate::refine::model::{a_to_cell, cell_to_a, laue_ties, InstrumentParams, Project};

/// Instrument profile and position terms, the last eleven of time-of-flight instruments only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Inst {
    Zero,
    U,
    V,
    W,
    X,
    Y,
    Z,
    ShL,
    DifC,
    DifA,
    DifB,
    Alpha,
    Beta0,
    Beta1,
    BetaQ,
    Sig0,
    Sig1,
    Sig2,
    SigQ,
}

const INST: [(Inst, &str); 19] = [
    (Inst::Zero, "Zero"),
    (Inst::U, "U"),
    (Inst::V, "V"),
    (Inst::W, "W"),
    (Inst::X, "X"),
    (Inst::Y, "Y"),
    (Inst::Z, "Z"),
    (Inst::ShL, "SH/L"),
    (Inst::DifC, "difC"),
    (Inst::DifA, "difA"),
    (Inst::DifB, "difB"),
    (Inst::Alpha, "alpha"),
    (Inst::Beta0, "beta-0"),
    (Inst::Beta1, "beta-1"),
    (Inst::BetaQ, "beta-q"),
    (Inst::Sig0, "sig-0"),
    (Inst::Sig1, "sig-1"),
    (Inst::Sig2, "sig-2"),
    (Inst::SigQ, "sig-q"),
];

impl Inst {
    pub fn from_key(key: &str) -> Option<Self> {
        INST.iter().find(|(_, s)| *s == key).map(|(i, _)| *i)
    }

    /// The value it names, if the instrument has it.
    fn of(self, i: &mut InstrumentParams) -> Option<&mut f64> {
        Some(match (&mut i.tof, self) {
            (Some(t), Inst::Zero) => &mut t.zero,
            (Some(t), Inst::X) => &mut t.x,
            (Some(t), Inst::Y) => &mut t.y,
            (Some(t), Inst::Z) => &mut t.z,
            (Some(t), Inst::DifC) => &mut t.dif_c,
            (Some(t), Inst::DifA) => &mut t.dif_a,
            (Some(t), Inst::DifB) => &mut t.dif_b,
            (Some(t), Inst::Alpha) => &mut t.alpha,
            (Some(t), Inst::Beta0) => &mut t.beta_0,
            (Some(t), Inst::Beta1) => &mut t.beta_1,
            (Some(t), Inst::BetaQ) => &mut t.beta_q,
            (Some(t), Inst::Sig0) => &mut t.sig_0,
            (Some(t), Inst::Sig1) => &mut t.sig_1,
            (Some(t), Inst::Sig2) => &mut t.sig_2,
            (Some(t), Inst::SigQ) => &mut t.sig_q,
            (None, Inst::Zero) => &mut i.zero,
            (None, Inst::U) => &mut i.u,
            (None, Inst::V) => &mut i.v,
            (None, Inst::W) => &mut i.w,
            (None, Inst::X) => &mut i.x,
            (None, Inst::Y) => &mut i.y,
            (None, Inst::Z) => &mut i.z,
            (None, Inst::ShL) => &mut i.shl,
            _ => return None,
        })
    }
}

/// One refinable parameter. `p` is the phase index, `a` the atom index in that phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParamId {
    /// `:0:Scale`
    HistScale,
    /// `:0:Back;n`
    Back(usize),
    /// `:0:Zero`, `:0:U`, ...
    Inst(Inst),
    /// `:0:Shift` (Bragg–Brentano), `:0:DisplaceX`, `:0:DisplaceY` (Debye–Scherrer)
    Shift,
    DisplaceX,
    DisplaceY,
    /// `p:0:Scale`
    PhaseScale(usize),
    /// `p::A0` .. `p::A5`; setting a free term updates the terms tied to it by the Laue class.
    A(usize, usize),
    /// `p:0:Size;i`, `p:0:Mustrain;i`
    Size(usize),
    Mustrain(usize),
    /// `p:0:Size;mx`, `p:0:Mustrain;mx`: the Lorentzian fraction of each
    SizeMix(usize),
    MustrainMix(usize),
    /// `:0:BkPkpos;n`, `:0:BkPkint;n`, `:0:BkPksig;n`, `:0:BkPkgam;n`: term k of background peak n
    BkPk(usize, usize),
    /// `p::Ax:a`, `p::Ay:a`, `p::Az:a` (absolute fractional coordinates)
    Pos(usize, usize, usize),
    /// `p::Afrac:a`
    Frac(usize, usize),
    /// `p::AUiso:a`
    Uiso(usize, usize),
    /// `p::AU11:a` .. `p::AU23:a`
    Uij(usize, usize, usize),
    /// `p::RBRPx:b`, `p::RBRPy:b`, `p::RBRPz:b`: origin of rigid body b
    RbOrigin(usize, usize, usize),
    /// `p::RBRrotx:b`, ...: rotation of body b about a Cartesian axis, degrees (not a GSAS-II name)
    RbRot(usize, usize, usize),
}

const RB_ORIGIN: [&str; 3] = ["RBRPx", "RBRPy", "RBRPz"];
const RB_ROT: [&str; 3] = ["RBRrotx", "RBRroty", "RBRrotz"];
const UIJ: [&str; 6] = ["AU11", "AU22", "AU33", "AU12", "AU13", "AU23"];
const POS: [&str; 3] = ["Ax", "Ay", "Az"];
const BKPK: [&str; 4] = ["BkPkpos", "BkPkint", "BkPksig", "BkPkgam"];

impl ParamId {
    pub fn name(&self) -> String {
        match *self {
            ParamId::HistScale => ":0:Scale".into(),
            ParamId::Back(n) => format!(":0:Back;{n}"),
            ParamId::Inst(k) => format!(":0:{}", INST.iter().find(|(i, _)| *i == k).expect("all keys listed").1),
            ParamId::Shift => ":0:Shift".into(),
            ParamId::DisplaceX => ":0:DisplaceX".into(),
            ParamId::DisplaceY => ":0:DisplaceY".into(),
            ParamId::PhaseScale(p) => format!("{p}:0:Scale"),
            ParamId::A(p, i) => format!("{p}::A{i}"),
            ParamId::Size(p) => format!("{p}:0:Size;i"),
            ParamId::Mustrain(p) => format!("{p}:0:Mustrain;i"),
            ParamId::SizeMix(p) => format!("{p}:0:Size;mx"),
            ParamId::MustrainMix(p) => format!("{p}:0:Mustrain;mx"),
            ParamId::BkPk(n, k) => format!(":0:{};{n}", BKPK[k]),
            ParamId::Pos(p, a, k) => format!("{p}::{}:{a}", POS[k]),
            ParamId::Frac(p, a) => format!("{p}::Afrac:{a}"),
            ParamId::Uiso(p, a) => format!("{p}::AUiso:{a}"),
            ParamId::Uij(p, a, k) => format!("{p}::{}:{a}", UIJ[k]),
            ParamId::RbOrigin(p, b, k) => format!("{p}::{}:{b}", RB_ORIGIN[k]),
            ParamId::RbRot(p, b, k) => format!("{p}::{}:{b}", RB_ROT[k]),
        }
    }

    /// Parse a GSAS-II-style name (`dAx` is read as `Ax`).
    pub fn parse(name: &str) -> Result<Self, String> {
        let bad = || format!("unknown parameter name {name:?}");
        let parts: Vec<&str> = name.split(':').collect();
        let idx = |s: &str| s.parse::<usize>().map_err(|_| bad());
        match parts.as_slice() {
            ["", "0", key] => {
                if let Some(n) = key.strip_prefix("Back;") {
                    return Ok(ParamId::Back(idx(n)?));
                }
                if let Some((k, n)) = key.split_once(';').and_then(|(t, n)| Some((BKPK.iter().position(|s| *s == t)?, n))) {
                    return Ok(ParamId::BkPk(idx(n)?, k));
                }
                match *key {
                    "Scale" => Ok(ParamId::HistScale),
                    "Shift" => Ok(ParamId::Shift),
                    "DisplaceX" => Ok(ParamId::DisplaceX),
                    "DisplaceY" => Ok(ParamId::DisplaceY),
                    k => Inst::from_key(k).map(ParamId::Inst).ok_or_else(bad),
                }
            }
            [p, "0", key] => {
                let p = idx(p)?;
                match *key {
                    "Scale" => Ok(ParamId::PhaseScale(p)),
                    "Size;i" => Ok(ParamId::Size(p)),
                    "Mustrain;i" => Ok(ParamId::Mustrain(p)),
                    "Size;mx" => Ok(ParamId::SizeMix(p)),
                    "Mustrain;mx" => Ok(ParamId::MustrainMix(p)),
                    _ => Err(bad()),
                }
            }
            [p, "", key] => {
                let i = key.strip_prefix('A').ok_or_else(bad).and_then(idx)?;
                if i > 5 {
                    return Err(bad());
                }
                Ok(ParamId::A(idx(p)?, i))
            }
            [p, "", key, a] => {
                let (p, a) = (idx(p)?, idx(a)?);
                let key = key.strip_prefix('d').filter(|k| POS.contains(k)).unwrap_or(key);
                if let Some(k) = POS.iter().position(|s| *s == key) {
                    return Ok(ParamId::Pos(p, a, k));
                }
                if let Some(k) = UIJ.iter().position(|s| *s == key) {
                    return Ok(ParamId::Uij(p, a, k));
                }
                if let Some(k) = RB_ORIGIN.iter().position(|s| *s == key) {
                    return Ok(ParamId::RbOrigin(p, a, k));
                }
                if let Some(k) = RB_ROT.iter().position(|s| *s == key) {
                    return Ok(ParamId::RbRot(p, a, k));
                }
                match key {
                    "Afrac" => Ok(ParamId::Frac(p, a)),
                    "AUiso" => Ok(ParamId::Uiso(p, a)),
                    _ => Err(bad()),
                }
            }
            _ => Err(bad()),
        }
    }
}

fn no_inst(id: ParamId, i: &InstrumentParams) -> String {
    format!("{}: not a parameter of a {} instrument", id.name(), i.kind)
}

impl Project {
    pub fn get(&self, id: ParamId) -> Result<f64, String> {
        let h = &self.histogram;
        let atom = |p: usize, a: usize| {
            self.phases.get(p).and_then(|ph| ph.atoms.get(a)).ok_or_else(|| format!("{}: no such atom", id.name()))
        };
        let phase = |p: usize| self.phases.get(p).ok_or_else(|| format!("{}: no such phase", id.name()));
        let body = |p: usize, b: usize| {
            self.phases.get(p).and_then(|ph| ph.bodies.get(b)).ok_or_else(|| format!("{}: no such rigid body", id.name()))
        };
        Ok(match id {
            ParamId::HistScale => h.scale,
            ParamId::Back(n) => *h.background.coeffs.get(n).ok_or_else(|| format!("{}: no such term", id.name()))?,
            ParamId::Inst(k) => *k.of(&mut h.instrument.clone()).ok_or_else(|| no_inst(id, &h.instrument))?,
            ParamId::Shift => h.displacement.shift,
            ParamId::DisplaceX => h.displacement.displace_x,
            ParamId::DisplaceY => h.displacement.displace_y,
            ParamId::PhaseScale(p) => phase(p)?.scale,
            ParamId::A(p, i) => cell_to_a(&phase(p)?.cell)?[i],
            ParamId::Size(p) => phase(p)?.size.value,
            ParamId::Mustrain(p) => phase(p)?.mustrain.value,
            ParamId::SizeMix(p) => phase(p)?.size.mix,
            ParamId::MustrainMix(p) => phase(p)?.mustrain.mix,
            ParamId::BkPk(n, k) => h.background.peaks.get(n).ok_or_else(|| format!("{}: no such background peak", id.name()))?.term(k),
            ParamId::Pos(p, a, k) => atom(p, a)?.xyz[k],
            ParamId::Frac(p, a) => atom(p, a)?.occ,
            ParamId::Uiso(p, a) => atom(p, a)?.uiso.ok_or_else(|| format!("{}: atom is anisotropic", id.name()))?,
            ParamId::Uij(p, a, k) => atom(p, a)?.uij.ok_or_else(|| format!("{}: atom is isotropic", id.name()))?[k],
            ParamId::RbOrigin(p, b, k) => body(p, b)?.origin[k],
            ParamId::RbRot(p, b, k) => body(p, b)?.rotation[k],
        })
    }

    /// Coordinates of atom `a` of phase `p` that its site leaves free, the first of every tied set.
    pub fn free_coordinates(&self, p: usize, a: usize) -> Result<Vec<usize>, String> {
        let missing = || format!("{p}::Ax:{a}: no such phase or atom");
        let ph = self.phases.get(p).ok_or_else(missing)?;
        let x = ph.atoms.get(a).ok_or_else(missing)?.xyz;
        let ops = crate::symmetry::space_group(&ph.space_group).ok_or_else(missing)?.full_ops();
        Ok(site_basis(&ops, x).into_iter().map(|(k, _)| k).collect())
    }

    /// Set one value; a scale stops at its floor, as GSAS-II keeps it in its parameter table.
    pub fn set(&mut self, id: ParamId, v: f64) -> Result<(), String> {
        let name = id.name();
        let missing = || format!("{name}: no such phase, atom or term");
        let h = &mut self.histogram;
        match id {
            ParamId::HistScale => h.scale = v.max(SCALE_FLOOR),
            ParamId::Back(n) => *h.background.coeffs.get_mut(n).ok_or_else(missing)? = v,
            ParamId::Inst(k) => {
                let e = no_inst(id, &h.instrument);
                *k.of(&mut h.instrument).ok_or(e)? = v
            }
            ParamId::Shift => h.displacement.shift = v,
            ParamId::DisplaceX => h.displacement.displace_x = v,
            ParamId::DisplaceY => h.displacement.displace_y = v,
            ParamId::PhaseScale(p) => self.phases.get_mut(p).ok_or_else(missing)?.scale = v.max(SCALE_FLOOR),
            ParamId::A(p, i) => {
                let ph = self.phases.get_mut(p).ok_or_else(missing)?;
                let laue = crate::symmetry::space_group(&ph.space_group).ok_or_else(missing)?.laue;
                let ties = laue_ties(laue, &ph.cell);
                if !ties.free.contains(&i) {
                    return Err(format!("{name}: not a free cell term for Laue class {laue}"));
                }
                let mut a = cell_to_a(&ph.cell)?;
                a[i] = v;
                for (dep, src, c) in ties.tied {
                    if src == i {
                        a[dep] = c * v;
                    }
                }
                ph.cell = a_to_cell(&a)?;
                ph.place_bodies()?;
            }
            ParamId::Size(p) => self.phases.get_mut(p).ok_or_else(missing)?.size.value = v,
            ParamId::Mustrain(p) => self.phases.get_mut(p).ok_or_else(missing)?.mustrain.value = v,
            ParamId::SizeMix(p) => self.phases.get_mut(p).ok_or_else(missing)?.size.mix = v,
            ParamId::MustrainMix(p) => self.phases.get_mut(p).ok_or_else(missing)?.mustrain.mix = v,
            ParamId::BkPk(n, k) => *h.background.peaks.get_mut(n).ok_or_else(missing)?.term_mut(k) = v,
            ParamId::Pos(p, a, k) => {
                let ph = self.phases.get_mut(p).ok_or_else(missing)?;
                if let Some(b) = ph.body_of(a) {
                    return Err(format!("{name}: placed by rigid body {}", b.name));
                }
                let ops = crate::symmetry::space_group(&ph.space_group).ok_or_else(missing)?.full_ops();
                let at = ph.atoms.get_mut(a).ok_or_else(missing)?;
                let basis = site_basis(&ops, at.xyz);
                let dir = basis
                    .iter()
                    .find(|(free, _)| *free == k)
                    .or_else(|| basis.iter().find(|(_, d)| d[k].abs() > 1e-8))
                    .ok_or_else(|| format!("{name}: coordinate fixed by site symmetry"))?
                    .1;
                let shift = (v - at.xyz[k]) / dir[k];
                for (x, d) in at.xyz.iter_mut().zip(dir) {
                    *x += shift * d;
                }
                at.xyz[k] = v;
            }
            ParamId::RbOrigin(p, b, k) | ParamId::RbRot(p, b, k) => {
                let ph = self.phases.get_mut(p).ok_or_else(missing)?;
                let body = ph.bodies.get_mut(b).ok_or_else(missing)?;
                match id {
                    ParamId::RbOrigin(..) => body.origin[k] = v,
                    _ => body.rotation[k] = v,
                }
                ph.place_bodies()?;
            }
            ParamId::Frac(p, a) | ParamId::Uiso(p, a) | ParamId::Uij(p, a, _) => {
                let at = self.phases.get_mut(p).and_then(|ph| ph.atoms.get_mut(a)).ok_or_else(missing)?;
                match id {
                    ParamId::Frac(..) => at.occ = v,
                    ParamId::Uiso(..) => *at.uiso.as_mut().ok_or_else(|| format!("{name}: atom is anisotropic"))? = v,
                    ParamId::Uij(_, _, k) => at.uij.as_mut().ok_or_else(|| format!("{name}: atom is isotropic"))?[k] = v,
                    _ => unreachable!("outer arm lists only atom parameters"),
                }
            }
        }
        Ok(())
    }
}

/// The free coordinates of a site at `x` and how the site moves with each: the reduced basis of
/// the directions left unchanged by the operators that map `x` onto itself (mod 1). The first
/// coordinate of a tied set is the free one, as GSAS-II `GetCSxinel`: (x, 2x, z) gives x with
/// (1, 2, 0) and z with (0, 0, 1).
pub(crate) fn site_basis(ops: &[crate::symmetry::SymOp], x: [f64; 3]) -> Vec<(usize, [f64; 3])> {
    // Rows are the images of the axes under the mean rotation, which projects onto the directions.
    let mut rows = [[0.0; 3]; 3];
    let mut n = 0.0;
    for op in ops {
        let y = op.apply(x);
        if (0..3).all(|i| (y[i] - x[i] - (y[i] - x[i]).round()).abs() < 1e-4) {
            for (k, row) in rows.iter_mut().enumerate() {
                for (i, s) in row.iter_mut().enumerate() {
                    *s += op.rot[i][k] as f64;
                }
            }
            n += 1.0;
        }
    }
    let mut rows = rows.map(|r| r.map(|v| v / n)).to_vec();
    let mut basis: Vec<(usize, [f64; 3])> = Vec::new();
    for k in 0..3 {
        let Some(p) = rows.iter().position(|r| r[k].abs() > 1e-8) else {
            continue;
        };
        let pivot = rows.remove(p);
        let pivot = pivot.map(|v| v / pivot[k]);
        let clear = |r: &mut [f64; 3]| {
            let f = r[k];
            r.iter_mut().zip(pivot).for_each(|(v, q)| *v -= f * q);
        };
        rows.iter_mut().for_each(clear);
        basis.iter_mut().for_each(|(_, d)| clear(d));
        basis.push((k, pivot));
    }
    basis
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        let ids = [
            ParamId::HistScale,
            ParamId::Back(3),
            ParamId::Inst(Inst::ShL),
            ParamId::Inst(Inst::Zero),
            ParamId::Shift,
            ParamId::DisplaceY,
            ParamId::PhaseScale(1),
            ParamId::A(0, 2),
            ParamId::Size(0),
            ParamId::Mustrain(1),
            ParamId::SizeMix(1),
            ParamId::MustrainMix(0),
            ParamId::BkPk(1, 0),
            ParamId::BkPk(0, 3),
            ParamId::Pos(0, 7, 2),
            ParamId::Frac(0, 9),
            ParamId::Uiso(1, 0),
            ParamId::Uij(0, 4, 5),
            ParamId::RbOrigin(0, 1, 2),
            ParamId::RbRot(1, 0, 0),
        ];
        for id in ids {
            assert_eq!(ParamId::parse(&id.name()).unwrap(), id, "{}", id.name());
        }
        assert_eq!(ParamId::parse("0::dAx:5").unwrap(), ParamId::Pos(0, 5, 0));
        for bad in ["", ":0:Nope", "0::A6", "x::Afrac:1", "0::Afrac"] {
            assert!(ParamId::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn special_positions_keep_their_symmetry() {
        let ops = crate::symmetry::space_group("P m -3 n").unwrap().full_ops();
        // 16i (x, x, x): all three move together.
        assert_eq!(site_basis(&ops, [0.18, 0.18, 0.18]), [(0, [1.0, 1.0, 1.0])]);
        // 6c (1/4, 0, 1/2): fixed.
        assert_eq!(site_basis(&ops, [0.25, 0.0, 0.5]), []);
        // 24k (0, y, z).
        assert_eq!(site_basis(&ops, [0.0, 0.31, 0.12]), [(1, [0.0, 1.0, 0.0]), (2, [0.0, 0.0, 1.0])]);
        let hex = crate::symmetry::space_group("P 6/m m m").unwrap().full_ops();
        // 12o (x, 2x, z), 12n (0, y, z) and (x, 0, z), 12p (x, y, 0).
        assert_eq!(site_basis(&hex, [0.2, 0.4, 0.1]), [(0, [1.0, 2.0, 0.0]), (2, [0.0, 0.0, 1.0])]);
        assert_eq!(site_basis(&hex, [0.0, 0.38, 0.36]), [(1, [0.0, 1.0, 0.0]), (2, [0.0, 0.0, 1.0])]);
        assert_eq!(site_basis(&hex, [0.38, 0.0, 0.36]), [(0, [1.0, 0.0, 0.0]), (2, [0.0, 0.0, 1.0])]);
        assert_eq!(site_basis(&hex, [0.1, 0.3, 0.0]), [(0, [1.0, 0.0, 0.0]), (1, [0.0, 1.0, 0.0])]);
    }
}
