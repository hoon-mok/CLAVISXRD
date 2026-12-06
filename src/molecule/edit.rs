// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Edits of the molecule builder, as Avogadro's draw tool makes them: a new atom goes where its
//! bond to an existing atom points in the ideal geometry of that atom (linear, trigonal or
//! tetrahedral), at the sum of the covalent radii.

use serde::{Deserialize, Serialize};

use super::elements::{element, is_metal, is_noble, valences};
use super::{add, cross, dot, norm, scale, sub, unit, Bond, Structure, MAX_ATOMS};

/// Tetrahedral angle (degrees).
const TETRAHEDRAL: f64 = 109.471_220_634_490_7;
/// A double bond is about this much shorter than a single one, a triple twice as much (Å).
const ORDER_SHORTENING: f64 = 0.17;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// A free atom at a position.
    AddAtom { element: String, at: [f64; 3] },
    /// A new atom bonded to atom `to`, placed by the ideal geometry of `to`.
    AddBonded { element: String, to: usize, order: u8 },
    /// Atoms and their bonds go; the others are numbered again in order.
    Delete { atoms: Vec<usize> },
    SetElement { atom: usize, element: String },
    SetCharge { atom: usize, charge: i8 },
    /// Order 0 removes the bond; 1 to 3 makes or changes it.
    SetBond { a: usize, b: usize, order: u8 },
    /// Hydrogens on every atom with a free valence.
    AddHydrogens,
    RemoveHydrogens,
}

/// Applies an edit; returns the indices of the atoms it added.
pub fn apply(s: &mut Structure, edit: &Edit) -> Result<Vec<usize>, String> {
    let n = s.len();
    let atom = |i: usize| if i < n { Ok(i) } else { Err(format!("no atom {i}; the molecule has {n}")) };
    let symbol = |e: &str| element(e).map(|x| x.symbol.to_string()).ok_or_else(|| format!("unknown element {e:?}"));
    let room = |k: usize| if n + k > MAX_ATOMS { Err(format!("a molecule has at most {MAX_ATOMS} atoms")) } else { Ok(()) };
    match edit {
        Edit::AddAtom { element, at } => {
            room(1)?;
            if !at.iter().all(|v| v.is_finite()) {
                return Err("the position must be finite".into());
            }
            push(s, symbol(element)?, *at);
            Ok(vec![n])
        }
        Edit::AddBonded { element, to, order } => {
            room(1)?;
            let to = atom(*to)?;
            let el = symbol(element)?;
            if !(1..=3).contains(order) {
                return Err(format!("order {order}; orders are 1, 2 or 3"));
            }
            if is_noble(&el) || is_noble(&s.elements[to]) {
                return Err("a noble gas takes no bond".into());
            }
            if is_metal(&el) || is_metal(&s.elements[to]) {
                return Err("a metal takes no bond; it enters as an ion".into());
            }
            let at = new_position(s, to, &el, *order);
            push(s, el, at);
            s.bonds.push(Bond { a: to, b: n, order: *order });
            Ok(vec![n])
        }
        Edit::Delete { atoms } => {
            for &i in atoms {
                atom(i)?;
            }
            delete(s, atoms);
            Ok(vec![])
        }
        Edit::SetElement { atom: i, element } => {
            let i = atom(*i)?;
            let el = symbol(element)?;
            if is_noble(&el) && !s.neighbours(i).is_empty() {
                return Err("a noble gas takes no bond; delete its bonds first".into());
            }
            if is_metal(&el) && !s.neighbours(i).is_empty() {
                return Err("a metal takes no bond; delete its bonds first".into());
            }
            s.elements[i] = el;
            Ok(vec![])
        }
        Edit::SetCharge { atom: i, charge } => {
            let i = atom(*i)?;
            if !(-3..=3).contains(charge) {
                return Err(format!("charge {charge}; charges are -3 to 3"));
            }
            if s.charges.is_empty() {
                s.charges = vec![0; n];
            }
            s.charges[i] = *charge;
            if s.charges.iter().all(|&c| c == 0) {
                s.charges.clear();
            }
            Ok(vec![])
        }
        Edit::SetBond { a, b, order } => {
            let (a, b) = (atom(*a)?, atom(*b)?);
            if a == b {
                return Err("an atom cannot bond to itself".into());
            }
            if *order > 3 {
                return Err(format!("order {order}; orders are 0 to 3"));
            }
            match (s.bond_between(a, b), order) {
                (Some(k), 0) => {
                    s.bonds.remove(k);
                }
                (Some(k), o) => s.bonds[k].order = *o,
                (None, 0) => {}
                (None, o) => {
                    if is_noble(&s.elements[a]) || is_noble(&s.elements[b]) {
                        return Err("a noble gas takes no bond".into());
                    }
                    if is_metal(&s.elements[a]) || is_metal(&s.elements[b]) {
                        return Err("a metal takes no bond; it enters as an ion".into());
                    }
                    s.bonds.push(Bond { a, b, order: *o });
                }
            }
            Ok(vec![])
        }
        Edit::AddHydrogens => add_hydrogens(s),
        Edit::RemoveHydrogens => {
            let h: Vec<usize> = (0..n).filter(|&i| s.elements[i] == "H").collect();
            delete(s, &h);
            Ok(vec![])
        }
    }
}

fn push(s: &mut Structure, element: String, at: [f64; 3]) {
    s.elements.push(element);
    s.xyz.push(at);
    if !s.charges.is_empty() {
        s.charges.push(0);
    }
}

fn delete(s: &mut Structure, atoms: &[usize]) {
    let n = s.len();
    let gone: Vec<bool> = (0..n).map(|i| atoms.contains(&i)).collect();
    let mut new_index = vec![usize::MAX; n];
    let mut next = 0;
    for i in 0..n {
        if !gone[i] {
            new_index[i] = next;
            next += 1;
        }
    }
    keep(&mut s.elements, &gone);
    keep(&mut s.xyz, &gone);
    if !s.charges.is_empty() {
        keep(&mut s.charges, &gone);
    }
    s.bonds.retain(|b| !gone[b.a] && !gone[b.b]);
    for b in &mut s.bonds {
        b.a = new_index[b.a];
        b.b = new_index[b.b];
    }
}

fn keep<T>(v: &mut Vec<T>, gone: &[bool]) {
    let mut i = 0;
    v.retain(|_| {
        i += 1;
        !gone[i - 1]
    });
}

/// Hydrogens on every atom whose bonds do not reach its smallest possible valence.
fn add_hydrogens(s: &mut Structure) -> Result<Vec<usize>, String> {
    let n = s.len();
    let mut added = Vec::new();
    for i in 0..n {
        if s.elements[i] == "H" || is_noble(&s.elements[i]) {
            continue;
        }
        let have = s.valence(i);
        let Some(target) = valences(&s.elements[i], s.charge(i)).into_iter().find(|&v| v >= have) else { continue };
        for _ in have..target {
            if s.len() >= MAX_ATOMS {
                return Err(format!("a molecule has at most {MAX_ATOMS} atoms"));
            }
            let at = new_position(s, i, "H", 1);
            push(s, "H".into(), at);
            s.bonds.push(Bond { a: i, b: s.len() - 1, order: 1 });
            added.push(s.len() - 1);
        }
    }
    Ok(added)
}

/// Bond angle of an atom about to get one more bond of `order`: 180° with a triple bond or two
/// double bonds, 120° with one double bond, the tetrahedral angle otherwise.
fn ideal_angle(s: &Structure, to: usize, order: u8) -> f64 {
    let mut orders: Vec<u8> = s.bonds.iter().filter(|b| b.a == to || b.b == to).map(|b| b.order).collect();
    orders.push(order);
    let doubles = orders.iter().filter(|&&o| o == 2).count();
    if orders.contains(&3) || doubles >= 2 {
        180.0
    } else if doubles == 1 {
        120.0
    } else {
        TETRAHEDRAL
    }
}

/// A unit vector perpendicular to `v`.
fn perpendicular(v: [f64; 3]) -> [f64; 3] {
    let axis = if v[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    unit(cross(v, axis))
}

/// Where a new atom of `element` bonded to `to` with `order` goes.
pub(crate) fn new_position(s: &Structure, to: usize, element_symbol: &str, order: u8) -> [f64; 3] {
    let centre = s.xyz[to];
    let radius = |e: &str| element(e).map_or(0.76, |x| x.radius);
    let length = radius(&s.elements[to]) + radius(element_symbol) - ORDER_SHORTENING * (order as f64 - 1.0);
    let others = s.neighbours(to);
    let v: Vec<[f64; 3]> = others.iter().map(|&j| unit(sub(s.xyz[j], centre))).collect();
    let theta = ideal_angle(s, to, order).to_radians();
    let dir = match v.len() {
        0 => [1.0, 0.0, 0.0],
        1 => {
            // In the plane of a neighbour's own neighbour, on the far side: a zigzag chain.
            let j = others[0];
            let p = s
                .neighbours(j)
                .into_iter()
                .find(|&k| k != to)
                .map(|k| {
                    let w = sub(s.xyz[k], s.xyz[j]);
                    unit(sub(w, scale(v[0], dot(w, v[0]))))
                })
                .filter(|p| norm(*p) > 0.5)
                .map(|p| scale(p, -1.0))
                .unwrap_or_else(|| perpendicular(v[0]));
            add(scale(v[0], theta.cos()), scale(p, theta.sin()))
        }
        2 => {
            let sum = add(v[0], v[1]);
            let b = if norm(sum) < 1e-6 { perpendicular(v[0]) } else { unit(scale(sum, -1.0)) };
            if theta < 2.0 {
                // Tetrahedral: out of the plane of the two bonds.
                let half = (TETRAHEDRAL / 2.0).to_radians();
                let nrm = unit(cross(v[0], v[1]));
                if norm(nrm) < 0.5 {
                    b
                } else {
                    add(scale(b, half.cos()), scale(nrm, half.sin()))
                }
            } else {
                b
            }
        }
        _ => {
            let sum = v.iter().fold([0.0; 3], |acc, x| add(acc, *x));
            if norm(sum) < 1e-6 {
                unit(cross(v[0], v[1]))
            } else {
                unit(scale(sum, -1.0))
            }
        }
    };
    add(centre, scale(unit(dir), length))
}
