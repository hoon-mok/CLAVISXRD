// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The elements the molecule builder knows: covalent radii and usual valences. The metals are
//! here as the ions MMFF94 types (Li+, Na+, K+, Mg2+, Ca2+, Fe2+, Fe3+, Cu+, Cu2+, Zn2+).
//!
//! Radii are the single-bond covalent radii of Cordero et al., Dalton Trans. 2832 (2008)
//! (carbon: its sp3 value). Every element here has UFF parameters.

pub struct Element {
    pub symbol: &'static str,
    pub z: u8,
    /// Covalent radius (Å).
    pub radius: f64,
    /// Valences of the neutral atom, smallest first; empty for a noble gas or a metal, which get
    /// no hydrogens and no bonds from coordinates.
    pub valences: &'static [u32],
}

pub const ELEMENTS: &[Element] = &[
    Element { symbol: "H", z: 1, radius: 0.31, valences: &[1] },
    Element { symbol: "He", z: 2, radius: 0.28, valences: &[] },
    Element { symbol: "Li", z: 3, radius: 1.28, valences: &[] },
    Element { symbol: "B", z: 5, radius: 0.84, valences: &[3] },
    Element { symbol: "C", z: 6, radius: 0.76, valences: &[4] },
    Element { symbol: "N", z: 7, radius: 0.71, valences: &[3] },
    Element { symbol: "O", z: 8, radius: 0.66, valences: &[2] },
    Element { symbol: "F", z: 9, radius: 0.57, valences: &[1] },
    Element { symbol: "Ne", z: 10, radius: 0.58, valences: &[] },
    Element { symbol: "Na", z: 11, radius: 1.66, valences: &[] },
    Element { symbol: "Mg", z: 12, radius: 1.41, valences: &[] },
    Element { symbol: "Si", z: 14, radius: 1.11, valences: &[4] },
    Element { symbol: "P", z: 15, radius: 1.07, valences: &[3, 5] },
    Element { symbol: "S", z: 16, radius: 1.05, valences: &[2, 4, 6] },
    Element { symbol: "Cl", z: 17, radius: 1.02, valences: &[1] },
    Element { symbol: "Ar", z: 18, radius: 1.06, valences: &[] },
    Element { symbol: "K", z: 19, radius: 2.03, valences: &[] },
    Element { symbol: "Ca", z: 20, radius: 1.76, valences: &[] },
    Element { symbol: "Fe", z: 26, radius: 1.32, valences: &[] },
    Element { symbol: "Cu", z: 29, radius: 1.32, valences: &[] },
    Element { symbol: "Zn", z: 30, radius: 1.22, valences: &[] },
    Element { symbol: "Br", z: 35, radius: 1.20, valences: &[1] },
    Element { symbol: "Kr", z: 36, radius: 1.16, valences: &[] },
    Element { symbol: "I", z: 53, radius: 1.39, valences: &[1] },
    Element { symbol: "Xe", z: 54, radius: 1.40, valences: &[] },
];

/// The element of a symbol in any letter case.
pub fn element(symbol: &str) -> Option<&'static Element> {
    ELEMENTS.iter().find(|e| e.symbol.eq_ignore_ascii_case(symbol.trim()))
}

pub fn by_z(z: u8) -> Option<&'static Element> {
    ELEMENTS.iter().find(|e| e.z == z)
}

pub fn is_noble(symbol: &str) -> bool {
    matches!(symbol, "He" | "Ne" | "Ar" | "Kr" | "Xe")
}

pub fn is_metal(symbol: &str) -> bool {
    matches!(symbol, "Li" | "Na" | "K" | "Mg" | "Ca" | "Fe" | "Cu" | "Zn")
}

/// Valences an atom may have with a formal charge: N+ and B- have four bonds, O+ three, O- one,
/// a charged carbon three.
pub fn valences(symbol: &str, charge: i8) -> Vec<u32> {
    let Some(e) = element(symbol) else { return Vec::new() };
    let shift = |by: i32| e.valences.iter().map(|&v| (v as i32 + by).max(0) as u32).collect();
    match (e.symbol, charge) {
        (_, 0) => e.valences.to_vec(),
        ("C", _) => vec![3],
        ("B", _) => shift(-(charge as i32)),
        ("N" | "P" | "O" | "S" | "F" | "Cl" | "Br" | "I", _) => shift(charge as i32),
        _ => e.valences.to_vec(),
    }
}
