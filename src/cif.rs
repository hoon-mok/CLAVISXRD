// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Minimal CIF reader: cell, symmetry operators and the `_atom_site_` loop of one data block.

use crate::cell::Cell;
use crate::symmetry::SymOp;

/// One crystallographic site.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub label: String,
    pub element: String,
    pub frac: [f64; 3],
    pub occupancy: f64,
    pub u_iso: f64,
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
}

fn tokenize(text: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with(';') {
            // Semicolon text field: skip to the closing line; its content is not needed here.
            let mut closed = false;
            for l in lines.by_ref() {
                if l.starts_with(';') {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err("unterminated semicolon text field".into());
            }
            tokens.push(String::new());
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

fn is_tag(t: &str) -> bool {
    t.starts_with('_')
}

fn is_reserved(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    l == "loop_" || l.starts_with("data_") || l.starts_with("save_") || l == "global_" || l == "stop_"
}

/// Element symbol from a CIF type symbol such as `O2-`, `Xe` or `H1+`.
fn element(type_symbol: &str) -> String {
    let letters: String = type_symbol.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let mut out = String::new();
    for (i, c) in letters.chars().take(2).enumerate() {
        out.push(if i == 0 { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
    }
    out
}

pub fn parse_cif(text: &str) -> Result<Structure, String> {
    let tokens = tokenize(text)?;
    let mut items: Vec<(String, String)> = Vec::new();
    let mut loops: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    let mut name = String::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("data_") {
            if !name.is_empty() {
                break; // only the first data block is read
            }
            name = t[5..].to_string();
            i += 1;
        } else if lower == "loop_" {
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
                return Err("loop_ values do not fill its columns".into());
            }
            loops.push((tags, values));
        } else if is_tag(t) {
            let value = tokens.get(i + 1).ok_or_else(|| format!("tag {t} has no value"))?;
            items.push((lower, value.clone()));
            i += 2;
        } else {
            i += 1;
        }
    }

    let item = |tag: &str| items.iter().find(|(k, _)| k == tag).map(|(_, v)| v.as_str());
    let mut parameters = [0.0; 6];
    for (k, tag) in ["_cell_length_a", "_cell_length_b", "_cell_length_c", "_cell_angle_alpha", "_cell_angle_beta", "_cell_angle_gamma"]
        .iter()
        .enumerate()
    {
        parameters[k] = number(item(tag).ok_or_else(|| format!("missing {tag}"))?)?;
    }
    let cell = Cell::from_parameters(parameters[0], parameters[1], parameters[2], parameters[3], parameters[4], parameters[5])?;

    let column = |tags: &[String], name: &str| tags.iter().position(|t| t == name);
    let mut ops = Vec::new();
    for (tags, values) in &loops {
        let col = column(tags, "_space_group_symop_operation_xyz").or_else(|| column(tags, "_symmetry_equiv_pos_as_xyz"));
        if let Some(col) = col {
            for row in values.chunks(tags.len()) {
                ops.push(SymOp::parse(&row[col])?);
            }
        }
    }
    if ops.is_empty() {
        return Err("no symmetry operators (_space_group_symop_operation_xyz)".into());
    }
    // 192 is the largest space-group order in a conventional cell (F m -3 m).
    if ops.len() > 192 {
        return Err(format!("{} symmetry operators; a space group has at most 192", ops.len()));
    }

    let (tags, values) = loops
        .iter()
        .find(|(tags, _)| tags.iter().any(|t| t == "_atom_site_fract_x"))
        .ok_or("no _atom_site_ loop")?;
    let need = |n: &str| column(tags, n).ok_or_else(|| format!("missing {n}"));
    let (cl, cx, cy, cz) = (need("_atom_site_label")?, need("_atom_site_fract_x")?, need("_atom_site_fract_y")?, need("_atom_site_fract_z")?);
    let ct = column(tags, "_atom_site_type_symbol");
    let co = column(tags, "_atom_site_occupancy");
    let cu = column(tags, "_atom_site_u_iso_or_equiv");
    let cb = column(tags, "_atom_site_b_iso_or_equiv");
    let mut sites = Vec::new();
    for row in values.chunks(tags.len()) {
        let label = row[cl].clone();
        let element = element(ct.map(|c| row[c].as_str()).unwrap_or(&label));
        if element.is_empty() {
            return Err(format!("site {label}: no element symbol"));
        }
        let u_iso = match (cu, cb) {
            (Some(c), _) if row[c] != "?" && row[c] != "." => number(&row[c])?,
            (_, Some(c)) if row[c] != "?" && row[c] != "." => number(&row[c])? / (8.0 * std::f64::consts::PI.powi(2)),
            _ => return Err(format!("site {label}: no U_iso or B_iso")),
        };
        let occupancy = match co {
            Some(c) if row[c] != "?" && row[c] != "." => number(&row[c])?,
            _ => 1.0,
        };
        sites.push(Site { label, element, frac: [number(&row[cx])?, number(&row[cy])?, number(&row[cz])?], occupancy, u_iso });
    }
    Ok(Structure { name, parameters, cell, ops, sites })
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
        assert_eq!(s.sites[0].element, "O");
        assert_eq!(s.sites[0].occupancy, 1.0);
        assert!((s.sites[0].u_iso - 0.01).abs() < 1e-6);
        assert!((s.parameters[0] - 4.0).abs() < 1e-12);
    }

    #[test]
    fn malformed_input_is_an_error() {
        assert!(parse_cif("data_x\n_cell_length_a 4\n").is_err());
        assert!(parse_cif(&MINI.replace("'-x, -y, -z'", "'-x, -y'")).is_err());
        assert!(parse_cif(&MINI.replace("0.3 0.789568", "0.3")).is_err());
        assert!(parse_cif(&MINI.replace("'x, y, z'", "'x, y, z")).is_err());
    }
}
