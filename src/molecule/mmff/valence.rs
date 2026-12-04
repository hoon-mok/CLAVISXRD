// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The checks that run before any atom is typed: every atom's bond-order sum must be one of the
//! valences its element has at its formal charge. MMFF94 has no types for an atom with too few
//! bonds (hydrogens missing) or too many (an N with four single bonds and no charge, an O with
//! three, a C with five); typing such an atom by its neighbours would give it a type that means
//! something else.

use crate::molecule::elements::valences;
use crate::molecule::Structure;

pub fn no_type(i: usize, el: &str) -> String {
    format!("MMFF94 has no type for atom {i} ({el}); use UFF")
}

/// Chlorine of a perchlorate: four oxygens, seven bonds. The only halogen with more than one bond
/// that MMFF94 types (type 77).
fn perchlorate_chlorine(s: &Structure, i: usize, val: u32) -> bool {
    let oxygens = s.neighbours(i).iter().filter(|&&j| s.elements[j] == "O").count();
    s.elements[i] == "Cl" && s.charge(i) == 0 && oxygens == 4 && s.neighbours(i).len() == 4 && val == 7
}

/// Fails on the first atom (0-based) whose valence its element cannot have at its charge.
pub fn check(s: &Structure) -> Result<(), String> {
    for i in 0..s.len() {
        let el = s.elements[i].as_str();
        let (val, allowed) = (s.valence(i), valences(el, s.charge(i)));
        let Some(&least) = allowed.first() else { continue };
        if val < least {
            return Err(format!("atom {i} ({el}) has {val} of its {least} bonds; add hydrogens first"));
        }
        if !allowed.contains(&val) && !perchlorate_chlorine(s, i, val) {
            return Err(no_type(i, el));
        }
    }
    Ok(())
}
