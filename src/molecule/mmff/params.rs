// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! MMFF94 parameter tables, read from `data/*.par`. The rules follow MMFF94 (Halgren 1996) as
//! implemented in RDKit (BSD-3, commit 7b7a8a4e); the values are the tables RDKit embeds.
//!
//! Each file is parsed once. Comment lines start with `*` or `$`, a line starting with `EOS` ends
//! a file, columns are whitespace separated. Keys are stored exactly as the file lists them (no
//! canonical ordering of atom types); when a key appears twice the first row wins, as in RDKit.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::OnceLock;

/// MMFFPROP: element and bonding properties of a numeric atom type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prop {
    pub atno: u8,
    pub crd: u8,
    pub val: u8,
    pub pilp: u8,
    pub mltb: u8,
    pub arom: u8,
    pub linh: u8,
    pub sbmb: u8,
}

/// MMFFPBCI: partial bond charge increment and formal-charge adjustment factor of a type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pbci {
    pub pbci: f64,
    pub fcadj: f64,
}

/// MMFFVDW row: polarizability, effective electron number, A and G scale factors, and the
/// donor/acceptor flag (`-`, `A` or `D`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vdw {
    pub alpha: f64,
    pub n: f64,
    pub a: f64,
    pub g: f64,
    pub da: char,
}

/// The constants of the buffered 14-7 form: power, B, beta, DARAD and DAEPS.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VdwConsts {
    pub power: f64,
    pub b: f64,
    pub beta: f64,
    pub darad: f64,
    pub daeps: f64,
}

pub type Key2 = (u8, u8);
pub type Key3 = (u8, u8, u8);
pub type Key4 = (u8, u8, u8, u8);
pub type Key5 = (u8, u8, u8, u8, u8);

#[derive(Debug, Default)]
pub struct Tables {
    /// Equivalence levels 2 to 5 per atom type; the first MMFFDEF row of a type wins.
    pub def: HashMap<u8, [u8; 4]>,
    pub prop: HashMap<u8, Prop>,
    pub pbci: HashMap<u8, Pbci>,
    /// (bond type, type i, type j) with i <= j: bond charge increment.
    pub chg: HashMap<Key3, f64>,
    /// (bond type, i, j): (kb, r0).
    pub bond: HashMap<Key3, (f64, f64)>,
    /// (atomic number i, j): (r0, kb) reference values of the empirical bond rule.
    pub bndk: HashMap<Key2, (f64, f64)>,
    /// (row i, row j): (a, d, dp) of Badger's rule.
    pub hl: HashMap<Key2, (f64, f64, f64)>,
    /// atomic number: (covalent radius, Pauling electronegativity).
    pub covrad: HashMap<u8, (f64, f64)>,
    /// (angle type, i, j, k): (ka, theta0).
    pub ang: HashMap<Key4, (f64, f64)>,
    /// (stretch-bend type, i, j, k): (kba IJK, kba KJI).
    pub stbn: HashMap<Key4, (f64, f64)>,
    /// (row i, row j, row k): default stretch-bend factors (F IJK, F KJI).
    pub dfsb: HashMap<Key3, (f64, f64)>,
    /// Out-of-plane koop, MMFF94 then MMFF94s: (i, j, k, l) with j the central atom.
    pub oop: [HashMap<Key4, f64>; 2],
    /// Torsion (V1, V2, V3), MMFF94 then MMFF94s: (torsion type, i, j, k, l).
    pub tor: [HashMap<Key5, (f64, f64, f64)>; 2],
    pub vdw_consts: VdwConsts,
    pub vdw: HashMap<u8, Vdw>,
}

fn rows(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    text.lines()
        .take_while(|l| !l.trim_start().starts_with("EOS"))
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .filter(|c| !c.is_empty() && !c[0].starts_with(['*', '$']))
}

/// The first `N` columns of a row as numbers, or None when one is missing or not a number.
fn cols<const N: usize>(row: &[&str]) -> Option<[f64; N]> {
    let mut out = [0.0; N];
    for (k, o) in out.iter_mut().enumerate() {
        *o = row.get(k)?.parse().ok()?;
    }
    Some(out)
}

fn table<K: Hash + Eq, V>(text: &'static str, parse: impl Fn(&[&str]) -> Option<(K, V)>) -> HashMap<K, V> {
    let mut map = HashMap::new();
    for row in rows(text) {
        if let Some((k, v)) = parse(&row) {
            map.entry(k).or_insert(v);
        }
    }
    map
}

fn u(x: f64) -> u8 {
    x as u8
}

fn build() -> Tables {
    let oop = |t| table(t, |r| cols::<5>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2]), u(c[3])), c[4])));
    let tor = |t| table(t, |r| cols::<8>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2]), u(c[3]), u(c[4])), (c[5], c[6], c[7]))));
    let vdw_rows: Vec<Vec<&str>> = rows(include_str!("data/mmffvdw.par")).collect();
    Tables {
        def: table(include_str!("data/mmffdef.par"), |r| cols::<5>(r.get(1..)?).map(|c| (u(c[0]), [u(c[1]), u(c[2]), u(c[3]), u(c[4])]))),
        prop: table(include_str!("data/mmffprop.par"), |r| {
            cols::<9>(r).map(|c| (u(c[0]), Prop { atno: u(c[1]), crd: u(c[2]), val: u(c[3]), pilp: u(c[4]), mltb: u(c[5]), arom: u(c[6]), linh: u(c[7]), sbmb: u(c[8]) }))
        }),
        pbci: table(include_str!("data/mmffpbci.par"), |r| cols::<4>(r).map(|c| (u(c[1]), Pbci { pbci: c[2], fcadj: c[3] }))),
        chg: table(include_str!("data/mmffchg.par"), |r| cols::<4>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2])), c[3]))),
        bond: table(include_str!("data/mmffbond.par"), |r| cols::<5>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2])), (c[3], c[4])))),
        bndk: table(include_str!("data/mmffbndk.par"), |r| cols::<4>(r).map(|c| ((u(c[0]), u(c[1])), (c[2], c[3])))),
        hl: table(include_str!("data/mmffhl.par"), |r| cols::<5>(r).map(|c| ((u(c[0]), u(c[1])), (c[2], c[3], c[4])))),
        covrad: table(include_str!("data/mmffcovrad.par"), |r| cols::<3>(r).map(|c| (u(c[0]), (c[1], c[2])))),
        ang: table(include_str!("data/mmffang.par"), |r| cols::<6>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2]), u(c[3])), (c[4], c[5])))),
        stbn: table(include_str!("data/mmffstbn.par"), |r| cols::<6>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2]), u(c[3])), (c[4], c[5])))),
        dfsb: table(include_str!("data/mmffdfsb.par"), |r| cols::<5>(r).map(|c| ((u(c[0]), u(c[1]), u(c[2])), (c[3], c[4])))),
        oop: [oop(include_str!("data/mmffoop.par")), oop(include_str!("data/mmffsoop.par"))],
        tor: [tor(include_str!("data/mmfftor.par")), tor(include_str!("data/mmffstor.par"))],
        vdw_consts: vdw_rows
            .iter()
            .find(|r| r.len() == 5)
            .and_then(|r| cols::<5>(r))
            .map(|c| VdwConsts { power: c[0], b: c[1], beta: c[2], darad: c[3], daeps: c[4] })
            .unwrap_or_default(),
        vdw: table(include_str!("data/mmffvdw.par"), |r| {
            let c = cols::<5>(r)?;
            let da = r.get(5)?.chars().next()?;
            (r.len() > 5).then_some((u(c[0]), Vdw { alpha: c[1], n: c[2], a: c[3], g: c[4], da }))
        }),
    }
}

/// All tables, parsed on first use.
pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build)
}

/// Whether the numeric type is an aromatic one in MMFF's sense (RDKit's MMFFAROM list; it adds
/// types 76 and 80 to the MMFFPROP `arom` flag).
pub fn is_aromatic_type(t: u8) -> bool {
    matches!(t, 37 | 38 | 39 | 44 | 58 | 59 | 63..=66 | 69 | 76 | 78..=82)
}
