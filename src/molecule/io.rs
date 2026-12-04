// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Reading and writing molecules: XYZ, MOL/SDF (V2000, the first record) and PDB with CONECT.
//!
//! A file without bonds (XYZ, a PDB without CONECT) gets them from the coordinates
//! (`perceive::perceive`). A PDB lists a double bond twice in CONECT, as Open Babel and Avogadro
//! write it; a MOL aromatic bond (type 4) is turned into a Kekulé form.

use super::elements::element;
use super::perceive::{assign_free_orders, assign_orders, perceive};
use super::{Bond, Structure, MAX_ATOMS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Xyz,
    Mol,
    Pdb,
}

impl Format {
    /// `xyz`, `mol`, `sdf` or `pdb`, also as a file extension with its dot.
    pub fn parse(name: &str) -> Result<Format, String> {
        match name.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "xyz" => Ok(Format::Xyz),
            "mol" | "sdf" | "sd" => Ok(Format::Mol),
            "pdb" | "ent" => Ok(Format::Pdb),
            other => Err(format!("unknown molecule format {other:?}; use xyz, mol, sdf or pdb")),
        }
    }
}

/// What a file held besides the atoms: its title, and whether the bonds had to be guessed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    pub structure: Structure,
    pub title: String,
    pub perceived: bool,
    /// False when the bond orders could not give every atom a valence; the bonds stay single.
    pub orders_ok: bool,
}

pub fn read(text: &str, format: Format) -> Result<Read, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut r = match format {
        Format::Xyz => read_xyz(text)?,
        Format::Mol => read_mol(text)?,
        Format::Pdb => read_pdb(text)?,
    };
    if r.structure.is_empty() {
        return Err("the file holds no atoms".into());
    }
    r.structure.validate()?;
    Ok(r)
}

pub fn write(s: &Structure, format: Format, title: &str) -> String {
    match format {
        Format::Xyz => write_xyz(s, title),
        Format::Mol => write_mol(s, title),
        Format::Pdb => write_pdb(s, title),
    }
}

fn number(field: &str, what: &str, line: usize) -> Result<f64, String> {
    field.trim().parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("line {line}: {what} {:?} is not a number", field.trim()))
}

fn known(symbol: &str, line: usize) -> Result<String, String> {
    element(symbol).map(|e| e.symbol.to_string()).ok_or_else(|| format!("line {line}: unknown element {:?}", symbol.trim()))
}

fn check_size(n: usize) -> Result<(), String> {
    if n > MAX_ATOMS {
        return Err(format!("a molecule has at most {MAX_ATOMS} atoms, the file {n}"));
    }
    Ok(())
}

fn read_xyz(text: &str) -> Result<Read, String> {
    let lines: Vec<&str> = text.lines().collect();
    let count: usize = lines
        .first()
        .and_then(|l| l.trim().parse().ok())
        .ok_or_else(|| "line 1: an XYZ file starts with the number of atoms".to_string())?;
    check_size(count)?;
    if lines.len() < count + 2 {
        return Err(format!("the XYZ file announces {count} atoms but has {} atom lines", lines.len().saturating_sub(2)));
    }
    let mut s = Structure::default();
    for (k, line) in lines[2..2 + count].iter().enumerate() {
        let no = k + 3;
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 4 {
            return Err(format!("line {no}: expected an element and three coordinates"));
        }
        s.elements.push(known(f[0], no)?);
        s.xyz.push([number(f[1], "x", no)?, number(f[2], "y", no)?, number(f[3], "z", no)?]);
    }
    let orders_ok = perceive(&mut s);
    Ok(Read { structure: s, title: lines[1].trim().into(), perceived: true, orders_ok })
}

fn read_mol(text: &str) -> Result<Read, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 4 {
        return Err("a MOL file has three header lines and a counts line".into());
    }
    let counts = lines[3];
    if counts.contains("V3000") {
        return Err("line 4: MOL V3000 is not read; save as V2000".into());
    }
    let field = |l: &str, a: usize, b: usize| l.get(a..b.min(l.len())).unwrap_or("").to_string();
    let n: usize = field(counts, 0, 3).trim().parse().map_err(|_| "line 4: no atom count".to_string())?;
    let m: usize = field(counts, 3, 6).trim().parse().map_err(|_| "line 4: no bond count".to_string())?;
    check_size(n)?;
    if lines.len() < 4 + n + m {
        return Err(format!("the MOL file announces {n} atoms and {m} bonds but is shorter"));
    }
    let mut s = Structure { charges: vec![0; n], ..Default::default() };
    for k in 0..n {
        let no = 5 + k;
        let l = lines[4 + k];
        s.xyz.push([number(&field(l, 0, 10), "x", no)?, number(&field(l, 10, 20), "y", no)?, number(&field(l, 20, 30), "z", no)?]);
        s.elements.push(known(&field(l, 31, 34), no)?);
        s.charges[k] = match field(l, 36, 39).trim() {
            "1" => 3,
            "2" => 2,
            "3" => 1,
            "5" => -1,
            "6" => -2,
            "7" => -3,
            _ => 0,
        };
    }
    let mut aromatic = Vec::with_capacity(m);
    for k in 0..m {
        let no = 5 + n + k;
        let l = lines[4 + n + k];
        let idx = |a: usize, b: usize| -> Result<usize, String> {
            let v: usize = field(l, a, b).trim().parse().map_err(|_| format!("line {no}: bad atom number"))?;
            if v == 0 || v > n {
                return Err(format!("line {no}: atom {v} of {n}"));
            }
            Ok(v - 1)
        };
        let (a, b) = (idx(0, 3)?, idx(3, 6)?);
        let order = match field(l, 6, 9).trim() {
            "1" | "4" => 1,
            "2" => 2,
            "3" => 3,
            t => return Err(format!("line {no}: bond type {t:?} is not read (1, 2, 3 or 4)")),
        };
        aromatic.push(field(l, 6, 9).trim() == "4");
        s.bonds.push(Bond { a, b, order });
    }
    let mut charges_from_block = false;
    for l in &lines[4 + n + m..] {
        if l.starts_with("M  END") || l.starts_with("$$$$") {
            break;
        }
        if let Some(rest) = l.strip_prefix("M  CHG") {
            if !charges_from_block {
                s.charges.iter_mut().for_each(|c| *c = 0);
                charges_from_block = true;
            }
            let f: Vec<&str> = rest.split_whitespace().collect();
            for pair in f.get(1..).unwrap_or(&[]).chunks(2) {
                if let [atom, charge] = pair {
                    if let (Ok(a), Ok(c)) = (atom.parse::<usize>(), charge.parse::<i8>()) {
                        if (1..=n).contains(&a) {
                            s.charges[a - 1] = c;
                        }
                    }
                }
            }
        }
    }
    let orders_ok = if aromatic.contains(&true) { assign_free_orders(&mut s, &aromatic) } else { true };
    Ok(Read { structure: s, title: lines[0].trim().into(), perceived: false, orders_ok })
}

fn read_pdb(text: &str) -> Result<Read, String> {
    let mut s = Structure::default();
    let mut serials: Vec<i64> = Vec::new();
    let mut conect: Vec<(i64, i64)> = Vec::new();
    let mut title = String::new();
    let mut in_first_model = true;
    for (k, line) in text.lines().enumerate() {
        let no = k + 1;
        let record = line.get(..6).unwrap_or(line).trim();
        match record {
            "ENDMDL" => in_first_model = false,
            "COMPND" | "TITLE" if title.is_empty() => title = line.get(10..).unwrap_or("").trim().into(),
            "ATOM" | "HETATM" if in_first_model => {
                if !matches!(line.get(16..17), None | Some(" " | "A")) {
                    continue;
                }
                let col = |a: usize, b: usize, what: &str| number(line.get(a..b.min(line.len())).unwrap_or(""), what, no);
                let column = line.get(76..78).map(str::trim).unwrap_or("");
                let from_name: String = line.get(12..14).unwrap_or("").chars().filter(|c| c.is_ascii_alphabetic()).collect();
                s.elements.push(known(if column.is_empty() { &from_name } else { column }, no)?);
                s.xyz.push([col(30, 38, "x")?, col(38, 46, "y")?, col(46, 54, "z")?]);
                serials.push(line.get(6..11).and_then(|v| v.trim().parse().ok()).unwrap_or(s.elements.len() as i64));
                check_size(s.elements.len())?;
            }
            "CONECT" => {
                let field = |a: usize| line.get(a..(a + 5).min(line.len())).and_then(|v| v.trim().parse::<i64>().ok());
                if let Some(from) = field(6) {
                    for a in [11, 16, 21, 26] {
                        if let Some(to) = field(a) {
                            conect.push((from, to));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let index = |serial: i64| serials.iter().position(|&x| x == serial);
    let mut listed: Vec<((usize, usize), [u8; 2])> = Vec::new();
    for (from, to) in conect {
        let (Some(a), Some(b)) = (index(from), index(to)) else { continue };
        if a == b {
            continue;
        }
        let key = (a.min(b), a.max(b));
        let side = usize::from(a > b);
        match listed.iter_mut().find(|(k, _)| *k == key) {
            Some((_, c)) => c[side] = c[side].saturating_add(1),
            None => {
                let mut c = [0u8; 2];
                c[side] = 1;
                listed.push((key, c));
            }
        }
    }
    let (perceived, orders_ok) = if listed.is_empty() {
        (true, perceive(&mut s))
    } else {
        s.bonds = listed.iter().map(|((a, b), c)| Bond { a: *a, b: *b, order: c[0].max(c[1]).clamp(1, 3) }).collect();
        let all_single = s.bonds.iter().all(|b| b.order == 1);
        (false, if all_single { assign_orders(&mut s) } else { true })
    };
    Ok(Read { structure: s, title, perceived, orders_ok })
}

fn write_xyz(s: &Structure, title: &str) -> String {
    let mut out = format!("{}\n{}\n", s.len(), title.lines().next().unwrap_or(""));
    for (e, p) in s.elements.iter().zip(&s.xyz) {
        out += &format!("{e:<2} {:>12.6} {:>12.6} {:>12.6}\n", p[0], p[1], p[2]);
    }
    out
}

fn write_mol(s: &Structure, title: &str) -> String {
    let mut out = format!("{}\n  CLAVISXRD\n\n", title.lines().next().unwrap_or(""));
    out += &format!("{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n", s.len(), s.bonds.len());
    for (e, p) in s.elements.iter().zip(&s.xyz) {
        out += &format!("{:>10.4}{:>10.4}{:>10.4} {e:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n", p[0], p[1], p[2]);
    }
    for b in &s.bonds {
        out += &format!("{:>3}{:>3}{:>3}  0\n", b.a + 1, b.b + 1, b.order);
    }
    let charged: Vec<(usize, i8)> = (0..s.len()).map(|i| (i, s.charge(i))).filter(|&(_, c)| c != 0).collect();
    for chunk in charged.chunks(8) {
        out += &format!("M  CHG{:>3}", chunk.len());
        for (i, c) in chunk {
            out += &format!(" {:>3} {:>3}", i + 1, c);
        }
        out += "\n";
    }
    out + "M  END\n"
}

fn write_pdb(s: &Structure, title: &str) -> String {
    let mut out = String::new();
    if let Some(t) = title.lines().next().filter(|t| !t.is_empty()) {
        out += &format!("COMPND    {t}\n");
    }
    let mut count: Vec<(String, usize)> = Vec::new();
    for (i, (e, p)) in s.elements.iter().zip(&s.xyz).enumerate() {
        let n = match count.iter_mut().find(|(x, _)| x == e) {
            Some((_, c)) => {
                *c += 1;
                *c
            }
            None => {
                count.push((e.clone(), 1));
                1
            }
        };
        let name = format!("{e}{n}");
        let name = if e.len() == 1 && name.len() < 4 { format!(" {name:<3}") } else { format!("{name:<4}") };
        out += &format!(
            "HETATM{:>5} {name} MOL     1    {:>8.3}{:>8.3}{:>8.3}  1.00  0.00          {e:>2}\n",
            i + 1,
            p[0],
            p[1],
            p[2]
        );
    }
    for i in 0..s.len() {
        let mut partners: Vec<usize> = Vec::new();
        for b in &s.bonds {
            let other = if b.a == i { b.b } else if b.b == i { b.a } else { continue };
            partners.extend(std::iter::repeat(other).take(b.order as usize));
        }
        for chunk in partners.chunks(4) {
            out += &format!("CONECT{:>5}", i + 1);
            for p in chunk {
                out += &format!("{:>5}", p + 1);
            }
            out += "\n";
        }
    }
    out + "END\n"
}
