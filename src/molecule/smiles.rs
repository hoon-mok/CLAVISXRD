// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! A SMILES reader for small guest molecules, and their first 3D geometry.
//!
//! The subset: organic-subset atoms (B C N O P S F Cl Br I and aromatic b c n o p s), bracket
//! atoms with an H count and a charge (isotopes, chirality and atom classes are read and dropped),
//! bonds `-` `=` `#` `:` (and `/` `\` as single bonds), branches, ring closures `1`–`9` and
//! `%nn`, and `.` between fragments. Aromatic rings become a Kekulé form. The geometry is built
//! atom by atom from ideal bond angles and lengths, then minimized with UFF from several starts
//! (the built one, and others with every open-chain single bond turned at random and every atom
//! shifted a little), keeping the lowest energy.

use super::edit::new_position;
use super::elements::{element, valences};
use super::optimize::{optimize, Optimized, Options};
use super::uff::ForceField;
use super::perceive::assign_free_orders;
use super::{add, cross, dot, norm, scale, sub, unit, Bond, Structure, MAX_ATOMS};

/// UFF minimizations from perturbed starts.
pub const STARTS: u64 = 8;
/// Largest perturbation of a start (Å).
const JIGGLE: f64 = 0.3;
/// Space between fragments of a dotted SMILES (Å).
const FRAGMENT_GAP: f64 = 5.0;

#[derive(Debug, Clone)]
struct Atom {
    symbol: String,
    aromatic: bool,
    charge: i8,
    /// H count of a bracket atom; None for the organic subset (implicit hydrogens).
    hydrogens: Option<u32>,
    /// The atom it was written after, which it is placed from.
    parent: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
struct ParsedBond {
    a: usize,
    b: usize,
    /// 0: not written (single, or aromatic between aromatic atoms).
    order: u8,
    aromatic: bool,
}

fn parse(smiles: &str) -> Result<(Vec<Atom>, Vec<ParsedBond>), String> {
    let chars: Vec<char> = smiles.trim().chars().collect();
    if chars.is_empty() {
        return Err("empty SMILES".into());
    }
    let mut atoms: Vec<Atom> = Vec::new();
    let mut bonds: Vec<ParsedBond> = Vec::new();
    let mut stack: Vec<Option<usize>> = Vec::new();
    let mut prev: Option<usize> = None;
    let mut pending: Option<(u8, bool)> = None;
    let mut rings: std::collections::HashMap<u32, (usize, Option<(u8, bool)>)> = Default::default();
    let mut i = 0;
    let at = |i: usize| format!("at position {}", i + 1);
    while i < chars.len() {
        let c = chars[i];
        match c {
            '(' => {
                if prev.is_none() {
                    return Err(format!("a branch with no atom before it {}", at(i)));
                }
                stack.push(prev);
                i += 1;
            }
            ')' => {
                prev = stack.pop().ok_or_else(|| format!("unmatched ')' {}", at(i)))?;
                i += 1;
            }
            '-' | '/' | '\\' => {
                pending = Some((1, false));
                i += 1;
            }
            '=' => {
                pending = Some((2, false));
                i += 1;
            }
            '#' => {
                pending = Some((3, false));
                i += 1;
            }
            ':' => {
                pending = Some((1, true));
                i += 1;
            }
            '.' => {
                prev = None;
                pending = None;
                i += 1;
            }
            '0'..='9' | '%' => {
                let Some(here) = prev else { return Err(format!("a ring number with no atom {}", at(i))) };
                let (num, len) = if c == '%' {
                    let d: String = chars.get(i + 1..i + 3).map(|s| s.iter().collect()).unwrap_or_default();
                    let digits = d.len() == 2 && d.chars().all(|c| c.is_ascii_digit());
                    let n = d.parse::<u32>().ok().filter(|_| digits).ok_or_else(|| format!("'%' needs two digits {}", at(i)))?;
                    (n, 3)
                } else {
                    (c.to_digit(10).unwrap(), 1)
                };
                match rings.remove(&num) {
                    Some((other, first_bond)) => {
                        if other == here {
                            return Err(format!("ring {num} closes on its own atom {}", at(i)));
                        }
                        let (order, aromatic) = pending.or(first_bond).unwrap_or((0, false));
                        bonds.push(ParsedBond { a: other, b: here, order, aromatic });
                    }
                    None => {
                        rings.insert(num, (here, pending));
                    }
                }
                pending = None;
                i += len;
            }
            '[' => {
                let end = chars[i..].iter().position(|&x| x == ']').ok_or_else(|| format!("unclosed '[' {}", at(i)))? + i;
                let atom = bracket(&chars[i + 1..end]).map_err(|e| format!("{e} {}", at(i)))?;
                add_atom(&mut atoms, &mut bonds, atom, &mut prev, &mut pending);
                i = end + 1;
            }
            _ => {
                let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
                let (symbol, aromatic, len) = if two == "Cl" || two == "Br" {
                    (two, false, 2)
                } else if matches!(c, 'B' | 'C' | 'N' | 'O' | 'P' | 'S' | 'F' | 'I') {
                    (c.to_string(), false, 1)
                } else if matches!(c, 'b' | 'c' | 'n' | 'o' | 'p' | 's') {
                    (c.to_ascii_uppercase().to_string(), true, 1)
                } else {
                    return Err(format!("unexpected '{c}' {}", at(i)));
                };
                let atom = Atom { symbol, aromatic, charge: 0, hydrogens: None, parent: None };
                add_atom(&mut atoms, &mut bonds, atom, &mut prev, &mut pending);
                i += len;
            }
        }
        if atoms.len() > MAX_ATOMS {
            return Err(format!("a molecule has at most {MAX_ATOMS} atoms"));
        }
    }
    if !stack.is_empty() {
        return Err("unclosed '('".into());
    }
    if atoms.is_empty() {
        return Err("the SMILES has no atoms".into());
    }
    if let Some(n) = rings.keys().min() {
        return Err(format!("ring {n} is never closed"));
    }
    if pending.is_some() {
        return Err("a bond at the end of the SMILES".into());
    }
    Ok((atoms, bonds))
}

fn add_atom(atoms: &mut Vec<Atom>, bonds: &mut Vec<ParsedBond>, mut atom: Atom, prev: &mut Option<usize>, pending: &mut Option<(u8, bool)>) {
    let k = atoms.len();
    if let Some(p) = *prev {
        let (order, aromatic) = pending.take().unwrap_or((0, false));
        bonds.push(ParsedBond { a: p, b: k, order, aromatic });
        atom.parent = Some(p);
    }
    *pending = None;
    atoms.push(atom);
    *prev = Some(k);
}

fn bracket(body: &[char]) -> Result<Atom, String> {
    let mut i = 0;
    while i < body.len() && body[i].is_ascii_digit() {
        i += 1;
    }
    let rest: String = body[i..].iter().collect();
    let (symbol, aromatic, len) = if let Some(c) = rest.chars().next().filter(|c| c.is_ascii_lowercase()) {
        if !matches!(c, 'b' | 'c' | 'n' | 'o' | 'p' | 's') {
            return Err(format!("unknown aromatic atom '{c}'"));
        }
        (c.to_ascii_uppercase().to_string(), true, 1)
    } else {
        let two: String = rest.chars().take(2).collect();
        let one: String = rest.chars().take(1).collect();
        if two.len() == 2 && two.chars().nth(1).is_some_and(|c| c.is_ascii_lowercase()) && element(&two).is_some() {
            (two, false, 2)
        } else if element(&one).is_some() {
            (one, false, 1)
        } else {
            return Err(format!("unknown element in [{}]", body.iter().collect::<String>()));
        }
    };
    i += len;
    while i < body.len() && body[i] == '@' {
        i += 1;
    }
    let mut hydrogens = 0;
    if i < body.len() && body[i] == 'H' {
        i += 1;
        hydrogens = 1;
        if i < body.len() && body[i].is_ascii_digit() {
            hydrogens = body[i].to_digit(10).unwrap();
            i += 1;
        }
    }
    let mut charge: i32 = 0;
    if i < body.len() && matches!(body[i], '+' | '-') {
        let sign = if body[i] == '+' { 1 } else { -1 };
        i += 1;
        if i < body.len() && body[i].is_ascii_digit() {
            charge = sign * body[i].to_digit(10).unwrap() as i32;
            i += 1;
        } else {
            charge = sign;
            while i < body.len() && body[i] == if sign > 0 { '+' } else { '-' } {
                charge += sign;
                i += 1;
            }
        }
    }
    if i < body.len() && body[i] == ':' && i + 1 < body.len() && body[i + 1..].iter().all(|c| c.is_ascii_digit()) {
        i = body.len();
    }
    if i != body.len() {
        return Err(format!("cannot read [{}]", body.iter().collect::<String>()));
    }
    if charge.abs() > 3 {
        return Err(format!("charge {charge:+} in [{}]; at most ±3", body.iter().collect::<String>()));
    }
    Ok(Atom { symbol, aromatic, charge: charge as i8, hydrogens: Some(hydrogens), parent: None })
}

/// The molecule a SMILES describes, with hydrogens and Kekulé bond orders, every atom at the
/// origin.
pub fn topology(smiles: &str) -> Result<(Structure, Vec<Option<usize>>), String> {
    let (atoms, pbonds) = parse(smiles)?;
    let mut s = Structure { elements: vec![], xyz: vec![], bonds: vec![], charges: vec![] };
    let mut parents: Vec<Option<usize>> = Vec::new();
    for a in &atoms {
        s.elements.push(a.symbol.clone());
        s.xyz.push([0.0; 3]);
        parents.push(a.parent);
    }
    if atoms.iter().any(|a| a.charge != 0) {
        s.charges = atoms.iter().map(|a| a.charge).collect();
    }
    let mut free = Vec::new();
    for b in &pbonds {
        if s.bond_between(b.a, b.b).is_some() {
            return Err(format!("atoms {} and {} are bonded twice", b.a + 1, b.b + 1));
        }
        let aromatic = b.aromatic || (b.order == 0 && atoms[b.a].aromatic && atoms[b.b].aromatic);
        s.bonds.push(Bond { a: b.a, b: b.b, order: b.order.max(1) });
        free.push(aromatic);
    }
    for (k, a) in atoms.iter().enumerate() {
        let have = s.valence(k);
        let h = match a.hydrogens {
            Some(h) => h,
            None => {
                let wanted = have + a.aromatic as u32;
                let usual = valences(&a.symbol, a.charge);
                // An aromatic atom fills only its smallest valence: thiophene's S takes no H.
                let v = if a.aromatic { usual.first().copied() } else { usual.into_iter().find(|&v| v >= wanted) };
                v.map_or(0, |v| v.saturating_sub(wanted))
            }
        };
        for _ in 0..h {
            if s.len() >= MAX_ATOMS {
                return Err(format!("a molecule has at most {MAX_ATOMS} atoms"));
            }
            s.elements.push("H".into());
            s.xyz.push([0.0; 3]);
            if !s.charges.is_empty() {
                s.charges.push(0);
            }
            s.bonds.push(Bond { a: k, b: s.len() - 1, order: 1 });
            free.push(false);
            parents.push(Some(k));
        }
    }
    if free.iter().any(|&f| f) && !assign_free_orders(&mut s, &free) {
        return Err("the aromatic rings have no Kekulé form (an aromatic N needs its H written, as [nH])".into());
    }
    Ok((s, parents))
}

/// The rings a SMILES closes: for each bond outside the written tree, the tree path between its
/// atoms.
fn closed_rings(s: &Structure, parents: &[Option<usize>]) -> Vec<Vec<usize>> {
    let up = |mut i: usize| {
        let mut path = vec![i];
        while let Some(p) = parents[i] {
            path.push(p);
            i = p;
        }
        path
    };
    s.bonds
        .iter()
        .filter(|b| parents[b.a] != Some(b.b) && parents[b.b] != Some(b.a))
        .map(|b| {
            let (pa, pb) = (up(b.a), up(b.b));
            let common = pa.iter().position(|x| pb.contains(x)).unwrap_or(pa.len() - 1);
            let meet = pa[common];
            let mut ring: Vec<usize> = pa[..=common].to_vec();
            ring.extend(pb.iter().take_while(|&&x| x != meet));
            ring
        })
        .collect()
}

/// First coordinates: each atom placed from the atom it was written after, at the ideal angle and
/// bond length; fragments side by side. A ring atom whose parent has a single placed neighbour is
/// placed cis, at the interior angle of the regular ring, so that the ring closes.
fn build(s: &Structure, parents: &[Option<usize>]) -> Structure {
    let rings = closed_rings(s, parents);
    let mut placed = Structure { elements: vec![], xyz: vec![], bonds: vec![], charges: vec![] };
    let mut fragment_x = 0.0;
    for k in 0..s.len() {
        let at = match parents[k] {
            Some(p) => {
                let order = s.bond_between(p, k).map_or(1, |b| s.bonds[b].order);
                let plain = new_position(&placed, p, &s.elements[k], order);
                let near = placed.neighbours(p);
                let cis = (near.len() == 1)
                    .then(|| near[0])
                    .and_then(|g| {
                        let ring = rings.iter().find(|r| r.contains(&k) && r.contains(&p) && r.contains(&g))?;
                        let r = placed.neighbours(g).into_iter().find(|&x| x != p && ring.contains(&x))?;
                        Some((g, r, ring.len()))
                    })
                    .map(|(g, r, n)| {
                        let v = unit(sub(placed.xyz[g], placed.xyz[p]));
                        let w = sub(placed.xyz[r], placed.xyz[g]);
                        let side = unit(sub(w, scale(v, dot(w, v))));
                        let theta = std::f64::consts::PI * (1.0 - 2.0 / n as f64);
                        let length = norm(sub(plain, placed.xyz[p]));
                        add(placed.xyz[p], scale(add(scale(v, theta.cos()), scale(side, theta.sin())), length))
                    });
                cis.unwrap_or(plain)
            }
            None => {
                let x = fragment_x;
                fragment_x += FRAGMENT_GAP;
                [x, 0.0, 0.0]
            }
        };
        placed.elements.push(s.elements[k].clone());
        placed.xyz.push(at);
        placed.bonds.extend(s.bonds.iter().filter(|b| b.a.max(b.b) == k).copied());
    }
    placed.charges = s.charges.clone();
    placed
}

/// Deterministic numbers in [-1, 1) (xorshift64*).
fn jiggle(seed: u64) -> impl FnMut() -> f64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (r >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// Atoms on `b`'s side of bond a–b, or None when the bond is in a ring.
fn side(s: &Structure, a: usize, b: usize) -> Option<Vec<usize>> {
    let mut seen = vec![false; s.len()];
    seen[b] = true;
    let mut stack = vec![b];
    while let Some(i) = stack.pop() {
        for j in s.neighbours(i) {
            if i == b && j == a {
                continue;
            }
            if j == a {
                return None;
            }
            if !seen[j] {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    Some((0..s.len()).filter(|&i| seen[i]).collect())
}

/// Turns every single bond outside a ring by a random angle, so that starts differ in their
/// conformation and not only by small shifts: a methyl next to C=O sits in a UFF minimum that
/// small shifts do not leave.
fn turn_rotors(s: &mut Structure, r: &mut impl FnMut() -> f64) {
    for k in 0..s.bonds.len() {
        let Bond { a, b, order } = s.bonds[k];
        if order != 1 || s.neighbours(a).len() < 2 || s.neighbours(b).len() < 2 {
            continue;
        }
        let Some(moving) = side(s, a, b) else { continue };
        let axis = unit(sub(s.xyz[b], s.xyz[a]));
        let (sin, cos) = (std::f64::consts::PI * r()).sin_cos();
        let origin = s.xyz[b];
        for i in moving {
            let v = sub(s.xyz[i], origin);
            let rotated = add(add(scale(v, cos), scale(cross(axis, v), sin)), scale(axis, dot(axis, v) * (1.0 - cos)));
            s.xyz[i] = add(origin, rotated);
        }
    }
}

/// A molecule from SMILES with hydrogens and a built 3D geometry, not minimized.
pub fn embed_smiles(smiles: &str) -> Result<Optimized, String> {
    let (s, parents) = topology(smiles)?;
    let structure = build(&s, &parents);
    let ff = ForceField::new(&structure)?;
    let mut g = vec![[0.0; 3]; structure.len()];
    let energy = ff.energy_and_gradient(&structure.xyz, Some(&mut g));
    let max_gradient = g
        .iter()
        .flat_map(|p| p.iter())
        .fold(0.0f64, |m, v| if v.is_nan() || m.is_nan() { f64::NAN } else { m.max(v.abs()) });
    if !energy.is_finite() || !max_gradient.is_finite() {
        return Err("the UFF energy of this geometry is not finite".into());
    }
    Ok(Optimized {
        structure,
        energy,
        steps: 0,
        converged: false,
        reason: "embed".into(),
        max_gradient,
        force_field: "uff".into(),
        estimated: vec![],
    })
}

/// A molecule from SMILES with a UFF-minimized geometry: the lowest of the starts, with its
/// energy (kcal/mol) and whether it converged.
pub fn from_smiles(smiles: &str) -> Result<Optimized, String> {
    let (s, parents) = topology(smiles)?;
    let start = build(&s, &parents);
    let options = Options { max_steps: 2000, ..Options::default() };
    let mut best: Option<Optimized> = None;
    let mut failure = None;
    for seed in 0..STARTS {
        let mut trial = start.clone();
        if seed > 0 {
            let mut r = jiggle(seed);
            turn_rotors(&mut trial, &mut r);
            for p in &mut trial.xyz {
                for v in p.iter_mut() {
                    *v += JIGGLE * r();
                }
            }
        }
        // A start can fail on its own (two atoms placed together); the others still count.
        match optimize(&trial, &options) {
            Ok(out) if out.energy.is_finite() => {
                if best.as_ref().is_none_or(|b| out.energy < b.energy - 1e-9) {
                    best = Some(out);
                }
            }
            Ok(_) => {}
            Err(e) => failure = Some(e),
        }
    }
    best.ok_or_else(|| failure.unwrap_or_else(|| "no start reached a finite energy".into()))
}
