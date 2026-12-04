// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Numeric MMFF types of nitrogen outside the aromatic rings. The rules follow MMFF94 (Halgren
//! 1996) as implemented in RDKit (BSD-3, commit 7b7a8a4e): the type follows from the number of
//! neighbours, the total bond order, and what the neighbouring carbon, nitrogen and sulfur
//! atoms carry (carbonyl, double bonds, terminal oxygens).

use super::graph::{Graph, Kind};

/// The type of a non-aromatic nitrogen, 0 when no rule matches (so no type is invented).
pub fn nitrogen_type(g: &Graph, i: usize) -> u8 {
    let (deg, val) = (g.deg(i), g.val(i));
    let term_o = g.count_nbrs(i, 8, 1);
    let mut sulfonamide = g.adj[i].iter().any(|&(nb, _)| val >= 3 && matches!(g.z[nb], 15 | 16) && g.count_nbrs(nb, 8, 1) >= 2);
    if deg == 4 {
        return if g.is_n_oxide(i) { 68 } else { 34 };
    }
    let found = match deg {
        3 => three_neighbours(g, i, val, term_o, &mut sulfonamide),
        2 => two_neighbours(g, i, val, term_o, sulfonamide),
        _ => None,
    };
    if let Some(t) = found {
        return t;
    }
    if sulfonamide {
        return 43;
    }
    if deg == 1 {
        let (nb, k) = g.adj[i][0];
        if g.kind(k) == Kind::Triple {
            return 42;
        }
        let azide = g.z[nb] == 7 && g.deg(nb) == 2 && g.adj[nb].iter().any(|&(n2, _)| (g.z[n2] == 7 && g.deg(n2) == 2) || (g.z[n2] == 6 && g.deg(n2) == 3));
        if azide {
            return 47;
        }
    }
    // Amine: a neutral nitrogen with three single bonds that no other rule took.
    if deg == 3 && val == 3 && g.chg(i) == 0 {
        8
    } else {
        0
    }
}

fn three_neighbours(g: &Graph, i: usize, val: u32, term_o: usize, sulfonamide: &mut bool) -> Option<u8> {
    if val >= 4 {
        let mut iminium = false;
        for &(nb, k) in &g.adj[i] {
            if g.kind(k) != Kind::Double {
                continue;
            }
            iminium = matches!(g.z[nb], 6 | 7);
            if g.z[nb] == 6 {
                iminium = g.adj[nb].iter().filter(|&&(n2, _)| n2 != i).all(|&(n2, _)| !(g.z[n2] == 7 && g.deg(n2) == 3));
            }
        }
        match (term_o, iminium) {
            (1, _) => return Some(67),
            (2.., _) => return Some(45),
            (_, true) => return Some(54),
            _ => {}
        }
    }
    if val < 3 {
        return None;
    }
    let mut c = CarbonScan::default();
    for &(nb, _) in &g.adj[i] {
        match g.z[nb] {
            6 => c.carbon(g, nb),
            7 => c.nitrogen(g, nb),
            _ => {}
        }
    }
    if c.next_to_carbon {
        if c.triple_to == 7 {
            *sulfonamide = true;
        }
        if c.amidinium {
            return Some(55);
        }
        if c.guanidinium {
            return Some(56);
        }
        let aniline_like = c.no_arom_os && c.next_to_benzene_c;
        if !c.carbonyl && !*sulfonamide && (aniline_like || matches!(c.double_to, 6 | 7 | 15) || c.triple_to == 6) {
            return Some(40);
        }
    }
    (!*sulfonamide && (c.carbonyl || c.azo)).then_some(10)
}

fn two_neighbours(g: &Graph, i: usize, val: u32, term_o: usize, sulfonamide: bool) -> Option<u8> {
    if val == 4 {
        return Some(if g.adj[i].iter().any(|&(_, k)| g.kind(k) == Kind::Triple) { 61 } else { 53 });
    }
    if val == 3 {
        let (mut nitroso, mut imine) = (false, false);
        for &(nb, k) in &g.adj[i] {
            if g.kind(k) == Kind::Double {
                nitroso = g.z[nb] == 8 && term_o == 1;
                imine = matches!(g.z[nb], 6 | 7);
            }
        }
        if nitroso && !imine {
            return Some(46);
        }
        if imine {
            return Some(9);
        }
    }
    if val >= 2 {
        if g.adj[i].iter().any(|&(nb, _)| g.z[nb] == 16 && g.count_nbrs(nb, 8, 1) == 1) {
            return Some(48);
        }
        if !sulfonamide && g.chg(i) == -1 {
            return Some(62);
        }
    }
    None
}

/// What the carbon and nitrogen neighbours of a trivalent nitrogen carry. Several values keep the
/// last one seen across neighbours, as in RDKit.
#[derive(Default)]
struct CarbonScan {
    next_to_carbon: bool,
    next_to_benzene_c: bool,
    carbonyl: bool,
    azo: bool,
    amidinium: bool,
    guanidinium: bool,
    double_to: u8,
    triple_to: u8,
    no_arom_os: bool,
}

impl CarbonScan {
    fn carbon(&mut self, g: &Graph, c: usize) {
        self.next_to_carbon = true;
        if g.atom_arom[c] && g.in_ring_size(c, 6) {
            self.next_to_benzene_c = true;
        }
        let (mut n2, mut n3, mut arom_o, mut arom_s, mut charged, mut in6) = (0, 0, 0, 0, 0, 0);
        for &(x, k) in &g.adj[c] {
            let kind = g.kind(k);
            if kind == Kind::Double && matches!(g.z[x], 8 | 16) {
                self.carbonyl = true;
            }
            if kind == Kind::Double || (kind == Kind::Aromatic && (g.z[x] == 6 || (g.z[x] == 7 && g.n_rings(x) == 1))) {
                self.double_to = g.z[x];
            }
            if kind == Kind::Triple {
                self.triple_to = g.z[x];
            }
            if g.z[x] == 7 && g.deg(x) == 3 {
                charged += usize::from(g.chg(x) == 1);
                in6 += usize::from(g.in_arom_ring_size(c, 6));
                if g.adj[x].iter().filter(|&&(y, _)| g.z[y] == 8).count() < 2 {
                    n3 += 1;
                }
            }
            if g.z[x] == 7 && g.deg(x) == 2 && matches!(kind, Kind::Double | Kind::Aromatic) {
                n2 += 1;
            }
            if g.atom_arom[x] {
                arom_o += usize::from(g.z[x] == 8);
                arom_s += usize::from(g.z[x] == 16);
            }
        }
        self.no_arom_os = arom_o == 0 && arom_s == 0;
        if self.double_to == 7 {
            self.amidinium |= n3 == 2 && n2 == 0 && charged > 0 && in6 == 0 && g.deg(c) < 4;
            self.guanidinium |= n3 == 3;
        }
    }

    /// An N=N or N=C double bond on a neighbouring nitrogen, away from a benzene carbon.
    fn nitrogen(&mut self, g: &Graph, n: usize) {
        let (mut by_n, mut by_o, mut by_s) = (0, 0, 0);
        for &(x, k) in &g.adj[n] {
            if g.kind(k) != Kind::Double {
                continue;
            }
            if g.z[x] == 6 {
                for &(y, _) in g.adj[x].iter().filter(|&&(y, _)| y != n) {
                    match g.z[y] {
                        7 => by_n += 1,
                        8 => by_o += 1,
                        16 => by_s += 1,
                        _ => {}
                    }
                }
                if by_n + by_o + by_s == 0 && !self.next_to_benzene_c {
                    self.azo = true;
                }
            }
            if g.z[x] == 7 && !self.next_to_benzene_c {
                self.azo = true;
            }
        }
    }
}
