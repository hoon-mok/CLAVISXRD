// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! CIF reader: cell, symmetry (an operator loop, or a space-group symbol looked up in the
//! GSAS-II table) and the `_atom_site_` and `_atom_site_aniso_` loops of one data block.

use std::f64::consts::PI;

use crate::cell::Cell;
use crate::scatter::Species;
use crate::symmetry::{space_group, SymOp};

/// One crystallographic site.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub label: String,
    /// A species name that [`Species::resolve`] accepts: `O`, `O-2`, `Wa`, `2H`.
    pub element: String,
    pub frac: [f64; 3],
    pub occupancy: f64,
    /// Isotropic U (Å²); Ueq when the site is anisotropic.
    pub u_iso: f64,
    /// Anisotropic U11, U22, U33, U12, U13, U23 (Å²), when the CIF gives them.
    pub u_aniso: Option<[f64; 6]>,
    /// The number of sites per cell the occupancy refers to, when it is not to be counted at
    /// `frac`: an atom of a rigid body keeps its count while a fit moves it across a special
    /// position, so that the model stays continuous.
    pub sites_per_cell: Option<f64>,
}

/// A crystal structure read from CIF.
#[derive(Debug, Clone)]
pub struct Structure {
    pub name: String,
    /// a, b, c (Å), α, β, γ (degrees)
    pub parameters: [f64; 6],
    pub cell: Cell,
    pub ops: Vec<SymOp>,
    pub sites: Vec<Site>,
    /// The GSAS-II space-group symbol, when the CIF names a group the table knows.
    pub space_group: Option<String>,
    /// Defaults the reader applied (missing displacement, ion form factor fallback, ...).
    pub warnings: Vec<String>,
}

fn tokenize(text: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(first) = line.strip_prefix(';') {
            let mut field = vec![first.to_string()];
            let mut closed = false;
            for l in lines.by_ref() {
                if l.starts_with(';') {
                    closed = true;
                    break;
                }
                field.push(l.to_string());
            }
            if !closed {
                return Err("unterminated semicolon text field".into());
            }
            tokens.push(field.join("\n").trim().to_string());
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c.is_whitespace() {
                i += 1;
            } else if c == '#' {
                break;
            } else if c == '\'' || c == '"' {
                // A quote closes only when followed by whitespace or end of line (CIF 1.1).
                let mut j = i + 1;
                while j < chars.len() && !(chars[j] == c && (j + 1 == chars.len() || chars[j + 1].is_whitespace())) {
                    j += 1;
                }
                if j >= chars.len() {
                    return Err(format!("unterminated quoted value: {line}"));
                }
                tokens.push(chars[i + 1..j].iter().collect());
                i = j + 1;
            } else {
                let start = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                tokens.push(chars[start..i].iter().collect());
            }
        }
    }
    Ok(tokens)
}

/// Parse a CIF number, dropping a standard uncertainty such as `4.50266(3)`.
fn number(s: &str) -> Result<f64, String> {
    let core = s.split('(').next().unwrap_or("");
    core.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("not a finite number: {s:?}"))
}

/// `?` and `.` mark an unknown or inapplicable value.
fn is_null(s: &str) -> bool {
    s == "?" || s == "."
}

fn is_tag(t: &str) -> bool {
    t.starts_with('_')
}

fn is_reserved(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    l == "loop_" || l.starts_with("data_") || l.starts_with("save_") || l == "global_" || l == "stop_"
}

/// Element letters from a label such as `O1`, `WA2` or `xe`: at most two, case-normalised.
fn label_element(label: &str) -> String {
    let letters: String = label.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let mut out = String::new();
    for (i, c) in letters.chars().take(2).enumerate() {
        out.push(if i == 0 { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
    }
    out
}

/// One data block: its name, single items and loops (tags lower-cased).
struct Block {
    name: String,
    items: Vec<(String, String)>,
    loops: Vec<(Vec<String>, Vec<String>)>,
}

impl Block {
    fn item(&self, tag: &str) -> Option<&str> {
        self.items.iter().find(|(k, _)| k == tag).map(|(_, v)| v.as_str())
    }

    fn has_atoms(&self) -> bool {
        self.loops.iter().any(|(tags, _)| tags.iter().any(|t| t == "_atom_site_fract_x"))
    }
}

fn blocks(text: &str) -> Result<Vec<Block>, String> {
    let tokens = tokenize(text)?;
    let mut out: Vec<Block> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("data_") {
            out.push(Block { name: t[5..].to_string(), items: Vec::new(), loops: Vec::new() });
            i += 1;
            continue;
        }
        let Some(block) = out.last_mut() else {
            i += 1;
            continue;
        };
        if lower == "loop_" {
            i += 1;
            let mut tags = Vec::new();
            while i < tokens.len() && is_tag(&tokens[i]) {
                tags.push(tokens[i].to_ascii_lowercase());
                i += 1;
            }
            let mut values = Vec::new();
            while i < tokens.len() && !is_tag(&tokens[i]) && !is_reserved(&tokens[i]) {
                values.push(tokens[i].clone());
                i += 1;
            }
            if tags.is_empty() || values.len() % tags.len() != 0 {
                return Err(format!("data_{}: loop_ values do not fill its columns", block.name));
            }
            block.loops.push((tags, values));
        } else if is_tag(t) {
            let value = tokens.get(i + 1).filter(|v| !is_tag(v) && !is_reserved(v)).ok_or_else(|| format!("tag {t} has no value"))?;
            block.items.push((lower, value.clone()));
            i += 2;
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// Names of the data blocks in a CIF, in file order.
pub fn block_names(text: &str) -> Result<Vec<String>, String> {
    Ok(blocks(text)?.into_iter().map(|b| b.name).collect())
}

/// Read the first data block that has an `_atom_site_` loop.
pub fn parse_cif(text: &str) -> Result<Structure, String> {
    parse_cif_block(text, None)
}

const SYMBOL_TAGS: [&str; 6] = [
    "_space_group_name_h-m_alt",
    "_symmetry_space_group_name_h-m",
    "_space_group_name_h-m_ref",
    "_space_group_name_hall",
    "_symmetry_space_group_name_hall",
    "_space_group.name_h-m_alt",
];

/// Read the data block `name` (case-insensitive), or the first block with atoms when `None`.
pub fn parse_cif_block(text: &str, name: Option<&str>) -> Result<Structure, String> {
    let all = blocks(text)?;
    let block = match name {
        Some(n) => all.iter().find(|b| b.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("no data block data_{n}"))?,
        None => all.iter().find(|b| b.has_atoms()).ok_or("no data block with an _atom_site_ loop")?,
    };
    let mut warnings = Vec::new();

    let mut parameters = [0.0; 6];
    for (k, tag) in ["_cell_length_a", "_cell_length_b", "_cell_length_c", "_cell_angle_alpha", "_cell_angle_beta", "_cell_angle_gamma"]
        .iter()
        .enumerate()
    {
        parameters[k] = number(block.item(tag).ok_or_else(|| format!("missing {tag}"))?)?;
    }
    let cell = Cell::from_parameters(parameters[0], parameters[1], parameters[2], parameters[3], parameters[4], parameters[5])?;

    let column = |tags: &[String], name: &str| tags.iter().position(|t| t == name);
    let mut ops = Vec::new();
    for (tags, values) in &block.loops {
        let col = column(tags, "_space_group_symop_operation_xyz").or_else(|| column(tags, "_symmetry_equiv_pos_as_xyz"));
        if let Some(col) = col {
            for row in values.chunks(tags.len()) {
                ops.push(SymOp::parse(&row[col])?);
            }
        }
    }
    let symbol = SYMBOL_TAGS.iter().find_map(|t| block.item(t)).filter(|s| !is_null(s));
    let (group, origin1) = match symbol {
        Some(s) => lookup_symbol(s),
        None => (None, false),
    };
    if ops.is_empty() {
        let g = match (symbol, group) {
            (_, Some(g)) => g,
            (Some(s), None) => return Err(format!("space group {s:?} is not in the GSAS-II table and no operators are given")),
            (None, None) => {
                return Err("no symmetry: neither _space_group_symop_operation_xyz nor _symmetry_space_group_name_H-M is given".into())
            }
        };
        ops = g.full_ops();
    }
    // 192 is the largest space-group order in a conventional cell (F m -3 m).
    if ops.len() > 192 {
        return Err(format!("{} symmetry operators; a space group has at most 192", ops.len()));
    }
    let shift = match group.and_then(|g| g.origin1_shift) {
        Some(t) if origin1 && block_has_no_ops(block) => {
            warnings.push(format!("origin choice 1 converted to the GSAS-II setting of {}", group.map(|g| g.symbol).unwrap_or("")));
            t.map(|v| v as f64 / 24.0)
        }
        _ => [0.0; 3],
    };

    let (tags, values) = block.loops.iter().find(|(tags, _)| tags.iter().any(|t| t == "_atom_site_fract_x")).ok_or("no _atom_site_ loop")?;
    let need = |n: &str| column(tags, n).ok_or_else(|| format!("missing {n}"));
    let (cl, cx, cy, cz) = (need("_atom_site_label")?, need("_atom_site_fract_x")?, need("_atom_site_fract_y")?, need("_atom_site_fract_z")?);
    let ct = column(tags, "_atom_site_type_symbol");
    let co = column(tags, "_atom_site_occupancy");
    let cu = column(tags, "_atom_site_u_iso_or_equiv");
    let cb = column(tags, "_atom_site_b_iso_or_equiv");
    let mut sites = Vec::new();
    let mut no_u = Vec::new();
    for row in values.chunks(tags.len()) {
        let label = row[cl].clone();
        let xyz = [cx, cy, cz].map(|c| &row[c]);
        if xyz.iter().any(|v| is_null(v)) {
            warnings.push(format!("site {label}: no coordinates, skipped"));
            continue;
        }
        let type_symbol = ct.map(|c| row[c].as_str()).filter(|s| !is_null(s));
        let resolved = Species::resolve(&type_symbol.map(str::to_string).unwrap_or_else(|| label_element(&label)));
        let (species, warn) = resolved.map_err(|e| format!("site {label}: {e}"))?;
        warnings.extend(warn.map(|w| format!("site {label}: {w}")));
        let u_iso = match (cu, cb) {
            (Some(c), _) if !is_null(&row[c]) => Some(number(&row[c])?),
            (_, Some(c)) if !is_null(&row[c]) => Some(number(&row[c])? / (8.0 * PI * PI)),
            _ => None,
        };
        if u_iso.is_none() {
            no_u.push(sites.len());
        }
        let occupancy = match co {
            Some(c) if !is_null(&row[c]) => number(&row[c])?,
            _ => 1.0,
        };
        let frac = [number(xyz[0])? + shift[0], number(xyz[1])? + shift[1], number(xyz[2])? + shift[2]];
        sites.push(Site { label, element: species.name(), frac, occupancy, u_iso: u_iso.unwrap_or(0.0), u_aniso: None, sites_per_cell: None });
    }
    if sites.is_empty() {
        return Err("the _atom_site_ loop has no usable rows".into());
    }

    if let Some((tags, values)) = block.loops.iter().find(|(tags, _)| tags.iter().any(|t| t == "_atom_site_aniso_label")) {
        let cl = column(tags, "_atom_site_aniso_label").unwrap_or(0);
        let names = ["11", "22", "33", "12", "13", "23"];
        let (cols, scale) = match names.map(|n| column(tags, &format!("_atom_site_aniso_u_{n}"))) {
            c if c.iter().all(Option::is_some) => (c, 1.0),
            _ => (names.map(|n| column(tags, &format!("_atom_site_aniso_b_{n}"))), 1.0 / (8.0 * PI * PI)),
        };
        if cols.iter().any(Option::is_none) {
            return Err("_atom_site_aniso_ loop needs all six U_ij (or B_ij) columns".into());
        }
        for row in values.chunks(tags.len()) {
            let label = &row[cl];
            let Some(site) = sites.iter_mut().find(|s| &s.label == label) else {
                warnings.push(format!("aniso row {label}: no such site, ignored"));
                continue;
            };
            let mut u = [0.0; 6];
            for (k, c) in cols.iter().enumerate() {
                u[k] = number(&row[c.unwrap()])? * scale;
            }
            site.u_aniso = Some(u);
        }
    }
    for (i, site) in sites.iter_mut().enumerate() {
        if let Some(u) = site.u_aniso {
            if no_u.contains(&i) {
                site.u_iso = ueq(&cell, &u);
            }
        } else if no_u.contains(&i) {
            warnings.push(format!("site {}: no displacement parameter, U set to 0", site.label));
        }
    }

    Ok(Structure {
        name: block.name.clone(),
        parameters,
        cell,
        ops,
        sites,
        space_group: group.map(|g| g.symbol.to_string()),
        warnings,
    })
}

fn block_has_no_ops(block: &Block) -> bool {
    !block.loops.iter().any(|(tags, _)| tags.iter().any(|t| t == "_space_group_symop_operation_xyz" || t == "_symmetry_equiv_pos_as_xyz"))
}

/// Space group for a CIF symbol, and whether it asked for origin choice 1. Origin suffixes
/// `:1`, `:2`, `:H` and `:R` are understood; GSAS-II tabulates origin 2 and hexagonal axes.
fn lookup_symbol(s: &str) -> (Option<&'static crate::symmetry::SpaceGroupData>, bool) {
    let (base, suffix) = match s.rsplit_once(':') {
        Some((b, x)) => (b, x.trim().to_ascii_lowercase()),
        None => (s, String::new()),
    };
    let group = match suffix.as_str() {
        "r" => space_group(&format!("{base} r")).or_else(|| space_group(base)),
        _ => space_group(base).or_else(|| space_group(s)),
    };
    (group, suffix == "1")
}

/// Ueq = (1/3) Σij Uij a*i a*j (ai · aj), Trueblood et al. (1996), doi:10.1107/S0108767396005697.
pub fn ueq(cell: &Cell, u: &[f64; 6]) -> f64 {
    let a = cell.vectors();
    let r = cell.reciprocal();
    let len = |v: &[f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let astar = [len(&r[0]), len(&r[1]), len(&r[2])];
    let m = [[u[0], u[3], u[4]], [u[3], u[1], u[5]], [u[4], u[5], u[2]]];
    let mut s = 0.0;
    for i in 0..3 {
        for j in 0..3 {
            let dot = a[i][0] * a[j][0] + a[i][1] * a[j][1] + a[i][2] * a[j][2];
            s += m[i][j] * astar[i] * astar[j] * dot;
        }
    }
    s / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI: &str = "data_test\n_cell_length_a 4.0(1)\n_cell_length_b 4.0\n_cell_length_c 4.0\n\
        _cell_angle_alpha 90\n_cell_angle_beta 90\n_cell_angle_gamma 90\n\
        loop_\n_symmetry_equiv_pos_as_xyz\n'x, y, z'\n'-x, -y, -z'\n\
        loop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n\
        _atom_site_fract_z\n_atom_site_B_iso_or_equiv\nO1 O2- 0.1 0.2 0.3 0.789568\n";

    #[test]
    fn reads_minimal_cif() {
        let s = parse_cif(MINI).unwrap();
        assert_eq!(s.name, "test");
        assert_eq!(s.ops.len(), 2);
        assert_eq!(s.sites[0].element, "O-2");
        assert_eq!(s.sites[0].occupancy, 1.0);
        assert!((s.sites[0].u_iso - 0.789568 / (8.0 * PI * PI)).abs() < 1e-9, "B -> U");
        assert!((s.parameters[0] - 4.0).abs() < 1e-12);
        assert!(s.warnings.is_empty());
    }

    #[test]
    fn malformed_input_is_an_error() {
        assert!(parse_cif("data_x\n_cell_length_a 4\n").is_err());
        assert!(parse_cif(&MINI.replace("'-x, -y, -z'", "'-x, -y'")).is_err());
        assert!(parse_cif(&MINI.replace("0.3 0.789568", "0.3")).is_err());
        assert!(parse_cif(&MINI.replace("'x, y, z'", "'x, y, z")).is_err());
        assert!(parse_cif(&MINI.replace("O2-", "Qz")).unwrap_err().contains("O1"));
    }

    fn symbol_only(symbol: &str, atoms: &str) -> String {
        format!(
            "data_sym\n_cell_length_a 5.6\n_cell_length_b 5.6\n_cell_length_c 5.6\n_cell_angle_alpha 90\n\
             _cell_angle_beta 90\n_cell_angle_gamma 90\n_symmetry_space_group_name_H-M '{symbol}'\n\
             loop_\n_atom_site_label\n_atom_site_type_symbol\n_atom_site_fract_x\n_atom_site_fract_y\n\
             _atom_site_fract_z\n_atom_site_U_iso_or_equiv\n{atoms}"
        )
    }

    #[test]
    fn cif_symbol_only_uses_the_gsas2_table() {
        let pa3 = parse_cif(&symbol_only("P a -3", "C1 C 0 0 0 0.02\nO1 O 0.118 0.118 0.118 0.03\n")).unwrap();
        assert_eq!((pa3.ops.len(), pa3.space_group.as_deref()), (24, Some("P a -3")));
        let pmma = parse_cif(&symbol_only("Pmma", "O1 O 0.1 0.2 0.3 0.01\n")).unwrap();
        assert_eq!((pmma.ops.len(), pmma.space_group.as_deref()), (8, Some("P m m a")));
        let fd3m = parse_cif(&symbol_only("F d -3 m :2", "O1 O 0.125 0.125 0.125 0.01\n")).unwrap();
        assert_eq!(fd3m.ops.len(), 192);
        let o1 = parse_cif(&symbol_only("F d -3 m:1", "O1 O 0 0 0 0.01\n")).unwrap();
        let p = o1.sites[0].frac;
        assert!(p.iter().all(|v| (v - 0.875).abs() < 1e-12), "origin 1 shifted by -1/8: {p:?}");
        assert!(o1.warnings[0].contains("origin choice 1"));
        let none = parse_cif(&symbol_only("Q 9 9", "O1 O 0 0 0 0.01\n")).unwrap_err();
        assert!(none.contains("Q 9 9"), "{none}");
        let missing = parse_cif(&symbol_only("P 1", "O1 O 0 0 0 0.01\n").replace("_symmetry_space_group_name_H-M 'P 1'\n", "")).unwrap_err();
        assert!(missing.contains("_space_group_symop_operation_xyz") && missing.contains("H-M"), "{missing}");
    }

    #[test]
    fn cif_blocks_text_fields_and_defaults() {
        let text = format!(
            "data_global\n_publ_section_title\n;\nA title\nover lines\n;\n_journal_year 2013\n{}\n\
             data_second\n_cell_length_a 3\n_cell_length_b 3\n_cell_length_c 3\n_cell_angle_alpha 90\n\
             _cell_angle_beta 90\n_cell_angle_gamma 90\n_space_group_name_H-M_alt 'P 1'\n\
             loop_\n_atom_site_label\n_atom_site_fract_x\n_atom_site_fract_y\n_atom_site_fract_z\n\
             Xe1 0 0 0\nWa1 0.5 0.5 0.5\nC9 ? ? ?\n",
            MINI
        );
        assert_eq!(block_names(&text).unwrap(), ["global", "test", "second"]);
        assert_eq!(parse_cif(&text).unwrap().name, "test", "first block with atoms");
        let s = parse_cif_block(&text, Some("SECOND")).unwrap();
        assert_eq!(s.sites.iter().map(|x| x.element.as_str()).collect::<Vec<_>>(), ["Xe", "Wa"]);
        assert!(s.sites.iter().all(|x| x.occupancy == 1.0 && x.u_iso == 0.0));
        assert!(s.warnings.iter().any(|w| w.contains("C9") && w.contains("skipped")));
        assert!(s.warnings.iter().any(|w| w.contains("Xe1") && w.contains("U set to 0")));
        assert!(parse_cif_block(&text, Some("nope")).is_err());
    }

    #[test]
    fn cif_aniso_loop() {
        let text = symbol_only("P m m a", "O1 O 0.1 0.2 0.3 ?\nC1 C 0.25 0 0.4 0.02\n").replace("5.6\n_cell_length_c 5.6", "6.0\n_cell_length_c 7.0")
            + "loop_\n_atom_site_aniso_label\n_atom_site_aniso_U_11\n_atom_site_aniso_U_22\n_atom_site_aniso_U_33\n\
               _atom_site_aniso_U_12\n_atom_site_aniso_U_13\n_atom_site_aniso_U_23\nO1 0.01 0.02 0.03 0.001 0 -0.002\nZZ 1 1 1 0 0 0\n";
        let s = parse_cif(&text).unwrap();
        let o1 = &s.sites[0];
        assert_eq!(o1.u_aniso, Some([0.01, 0.02, 0.03, 0.001, 0.0, -0.002]));
        assert!((o1.u_iso - 0.02).abs() < 1e-12, "orthogonal Ueq is the mean diagonal");
        assert_eq!(s.sites[1].u_aniso, None);
        assert!(s.warnings.iter().any(|w| w.contains("ZZ")));
        let b = text.replace("_U_", "_B_");
        let sb = parse_cif(&b).unwrap();
        assert!((sb.sites[0].u_aniso.unwrap()[0] - 0.01 / (8.0 * PI * PI)).abs() < 1e-12);
    }

    #[test]
    fn ueq_monoclinic_matches_trace_form() {
        let cell = Cell::from_parameters(5.0, 6.0, 7.0, 90.0, 110.0, 90.0).unwrap();
        // An isotropic tensor written as Uij = U a*i a*j g*ij/(a*i a*j) must give Ueq = U.
        let r = cell.reciprocal();
        let dot = |i: usize, j: usize| r[i][0] * r[j][0] + r[i][1] * r[j][1] + r[i][2] * r[j][2];
        let len = |i: usize| dot(i, i).sqrt();
        let u = 0.015;
        let t = |i, j| u * dot(i, j) / (len(i) * len(j));
        let uij = [t(0, 0), t(1, 1), t(2, 2), t(0, 1), t(0, 2), t(1, 2)];
        assert!((ueq(&cell, &uij) - u).abs() < 1e-12, "{}", ueq(&cell, &uij));
    }
}
