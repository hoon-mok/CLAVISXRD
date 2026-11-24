// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! GROMACS `.gro` reader for MD frames: atoms with their X-ray element, and the periodic box.
//!
//! Format (per frame): title line, atom count, one fixed-column line per atom
//! (residue number 0–5, residue name 5–10, atom name 10–15, atom number 15–20, then x, y, z in nm
//! whose field width is the distance between their decimal points, usually 8), and a box line
//! with 3 values or 9 values `v1x v2y v3z v1y v1z v2x v2z v3x v3y` (nm).

use std::collections::BTreeMap;

use crate::cell::Cell;

/// One atom of a frame with its scattering element and fractional coordinates in [0, 1).
#[derive(Debug, Clone, PartialEq)]
pub struct MdAtom {
    pub element: &'static str,
    pub frac: [f64; 3],
}

#[derive(Debug, Clone)]
pub struct MdFrame {
    pub atoms: Vec<MdAtom>,
    pub cell: Cell,
    /// Massless virtual sites (e.g. the TIP4P `MW` charge site), which do not scatter.
    pub dropped_virtual: usize,
    /// Each distinct atom name and the element it was read as.
    pub names: BTreeMap<String, &'static str>,
}

const WATER_RESIDUES: [&str; 8] = ["SOL", "WAT", "HOH", "H2O", "TIP3", "TIP4", "TIP5", "SPC"];
/// Two-letter names that look like a supported element by their first letter but are not.
const NOT_FIRST_LETTER: [&str; 8] = ["NA", "CL", "CA", "CU", "HG", "NI", "CLA", "CAL"];

/// The X-ray element an atom name stands for, `None` for a virtual site.
pub fn element_for(atom_name: &str, residue_name: &str) -> Result<Option<&'static str>, String> {
    let letters: String = atom_name
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_uppercase();
    let water = WATER_RESIDUES.iter().any(|w| residue_name.trim().eq_ignore_ascii_case(w));
    if ["MW", "LP", "EP", "VS", "DUM"].iter().any(|p| letters.starts_with(p)) || (water && letters.starts_with('M')) {
        return Ok(None);
    }
    for (prefix, el) in [("XE", "Xe"), ("KR", "Kr"), ("AR", "Ar")] {
        if letters.starts_with(prefix) {
            return Ok(Some(el));
        }
    }
    if NOT_FIRST_LETTER.contains(&letters.as_str()) {
        return Err(format!("unsupported atom name {:?}", atom_name.trim()));
    }
    match letters.chars().next() {
        Some('O') => Ok(Some("O")),
        Some('H') => Ok(Some("H")),
        Some('C') => Ok(Some("C")),
        Some('N') => Ok(Some("N")),
        _ => Err(format!("unsupported atom name {:?}", atom_name.trim())),
    }
}

/// Line ranges of every complete frame: (first line, atom count).
fn frames(text: &str) -> Result<Vec<(usize, usize)>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i..].iter().all(|l| l.trim().is_empty()) {
            break;
        }
        let count_line = lines.get(i + 1).ok_or("GRO frame is missing its atom count line")?;
        let n: usize = count_line.trim().parse().map_err(|_| format!("invalid atom count {:?}", count_line.trim()))?;
        if n == 0 {
            return Err("GRO frame has no atoms".into());
        }
        if i + 3 + n > lines.len() {
            // A trajectory still being written ends mid-frame; keep the complete frames.
            if out.is_empty() {
                return Err("GRO file is truncated".into());
            }
            break;
        }
        out.push((i, n));
        i += n + 3;
    }
    if out.is_empty() {
        return Err("GRO file is empty".into());
    }
    Ok(out)
}

pub fn count_frames(text: &str) -> Result<usize, String> {
    Ok(frames(text)?.len())
}

pub(crate) fn coordinates(line: &str) -> Result<[f64; 3], String> {
    let tail = line.get(20..).ok_or_else(|| format!("atom line too short: {line:?}"))?;
    let dots: Vec<usize> = tail.match_indices('.').map(|(i, _)| i).take(2).collect();
    let width = match dots.as_slice() {
        [a, b] if b > a => b - a,
        _ => 8,
    };
    let mut xyz = [0.0; 3];
    for (k, v) in xyz.iter_mut().enumerate() {
        let field = tail.get(k * width..(k + 1) * width).ok_or_else(|| format!("atom line too short: {line:?}"))?;
        *v = field
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("bad coordinate {:?} in {line:?}", field.trim()))?;
    }
    Ok(xyz)
}

/// Box vectors (nm, as rows) of a box line.
pub(crate) fn box_vectors(line: &str) -> Result<[[f64; 3]; 3], String> {
    let v: Vec<f64> = line
        .split_whitespace()
        .map(|t| t.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("bad box value {t:?}")))
        .collect::<Result<_, _>>()?;
    let vectors = match v.as_slice() {
        [x, y, z] => [[*x, 0.0, 0.0], [0.0, *y, 0.0], [0.0, 0.0, *z]],
        [v1x, v2y, v3z, v1y, v1z, v2x, v2z, v3x, v3y] => [[*v1x, *v1y, *v1z], [*v2x, *v2y, *v2z], [*v3x, *v3y, *v3z]],
        _ => return Err(format!("box line needs 3 or 9 values, found {}", v.len())),
    };
    if vectors.iter().any(|r| r.iter().map(|x| x * x).sum::<f64>() <= 0.0) || v[..3].iter().any(|x| *x <= 0.0) {
        return Err("box lengths must be positive".into());
    }
    Ok(vectors)
}

fn box_cell(line: &str) -> Result<Cell, String> {
    Cell::from_vectors(box_vectors(line)?.map(|r| r.map(|x| x * 10.0)))
}

/// Read frame `idx` (0-based).
pub fn read_frame(text: &str, idx: usize) -> Result<MdFrame, String> {
    let all = frames(text)?;
    let &(start, n) = all.get(idx).ok_or_else(|| format!("frame {idx} requested; the file has {} frame(s)", all.len()))?;
    let lines: Vec<&str> = text.lines().skip(start).take(n + 3).collect();
    let cell = box_cell(lines[n + 2])?;
    let mut atoms = Vec::with_capacity(n);
    let mut names = BTreeMap::new();
    let mut unknown = std::collections::BTreeSet::new();
    let mut dropped_virtual = 0;
    for line in &lines[2..n + 2] {
        let residue = line.get(5..10).ok_or_else(|| format!("atom line too short: {line:?}"))?;
        let name = line.get(10..15).ok_or_else(|| format!("atom line too short: {line:?}"))?.trim();
        match element_for(name, residue) {
            Ok(None) => dropped_virtual += 1,
            Ok(Some(el)) => {
                let xyz = coordinates(line)?;
                let f = cell.fractional(xyz.map(|x| x * 10.0));
                atoms.push(MdAtom { element: el, frac: f.map(|x| x.rem_euclid(1.0)) });
                names.entry(name.to_string()).or_insert(el);
            }
            Err(_) => {
                unknown.insert(name.to_string());
            }
        }
    }
    if !unknown.is_empty() {
        let list: Vec<String> = unknown.into_iter().collect();
        return Err(format!(
            "atom names not recognised as H, C, N, O, Ar, Kr or Xe: {}",
            list.join(", ")
        ));
    }
    if atoms.is_empty() {
        return Err("frame has no scattering atoms".into());
    }
    Ok(MdFrame { atoms, cell, dropped_virtual, names })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/md/");

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{MD}{name}")).expect("md fixture")
    }

    fn counts(f: &MdFrame) -> BTreeMap<&'static str, usize> {
        let mut m = BTreeMap::new();
        for a in &f.atoms {
            *m.entry(a.element).or_default() += 1;
        }
        m
    }

    #[test]
    fn reads_cubic_genice_supercell() {
        let f = read_frame(&fixture("sI_222.gro"), 0).unwrap();
        assert_eq!(counts(&f), BTreeMap::from([("H", 736), ("O", 368)]));
        let p = f.cell.parameters();
        for v in &p[..3] {
            assert!((v - 24.0069773).abs() < 1e-6, "{p:?}");
        }
        for v in &p[3..] {
            assert!((v - 90.0).abs() < 1e-9, "{p:?}");
        }
        assert!(f.atoms.iter().all(|a| a.frac.iter().all(|x| (0.0..1.0).contains(x))));
        println!("sI_222: {:?} cell {p:?}", counts(&f));
    }

    #[test]
    fn reads_triclinic_box() {
        let f = read_frame(&fixture("sH_222.gro"), 0).unwrap();
        let p = f.cell.parameters();
        assert!((p[5] - 120.0).abs() < 1e-6, "{p:?}");
        assert!((p[3] - 90.0).abs() < 1e-6 && (p[4] - 90.0).abs() < 1e-6, "{p:?}");
        assert_eq!(counts(&f), BTreeMap::from([("H", 1088), ("O", 544)]));
        println!("sH_222: {:?} cell {p:?}", counts(&f));
        let ih = read_frame(&fixture("Ih_332.gro"), 0).unwrap();
        println!("Ih_332: {:?} cell {:?}", counts(&ih), ih.cell.parameters());
        let s2 = read_frame(&fixture("sII_222.gro"), 0).unwrap();
        println!("sII_222: {:?} cell {:?}", counts(&s2), s2.cell.parameters());
    }

    #[test]
    fn drops_tip4p_virtual_sites() {
        let f = read_frame(&fixture("222_S1_inputH2O.gro"), 0).unwrap();
        assert_eq!(f.dropped_virtual, 368);
        assert_eq!(counts(&f), BTreeMap::from([("H", 736), ("O", 368)]));
        println!("222_S1_inputH2O: {:?}, {} virtual dropped, names {:?}", counts(&f), f.dropped_virtual, f.names);
    }

    const TWO_FRAMES: &str = "t=0\n 2\n    1SOL     OW    1   0.100   0.200   0.300\n    1SOL    HW1    2   0.150   0.200   0.300\n   1.00000   1.00000   1.00000\nt=1\n 2\n    1SOL     OW    1   0.400   0.200   0.300\n    1SOL    HW1    2   0.450   0.200   0.300\n   1.00000   1.00000   1.00000\n";

    #[test]
    fn counts_and_reads_frames() {
        assert_eq!(count_frames(TWO_FRAMES).unwrap(), 2);
        let f = read_frame(TWO_FRAMES, 1).unwrap();
        assert!((f.atoms[0].frac[0] - 0.4).abs() < 1e-12);
        assert!(read_frame(TWO_FRAMES, 2).is_err());
        // A trajectory cut mid-frame keeps its complete frames.
        let cut = format!("{TWO_FRAMES}t\n 2\n    1SOL     OW    1   0.100   0.200   0.300\n");
        assert_eq!(count_frames(&cut).unwrap(), 2);
    }

    #[test]
    fn wraps_and_handles_wide_fields() {
        let t = "w\n 1\n    1SOL     OW    1  -0.10000   1.20000   0.50000\n   1.00000   1.00000   1.00000\n";
        let f = read_frame(t, 0).unwrap();
        let x = f.atoms[0].frac;
        assert!((x[0] - 0.9).abs() < 1e-12 && (x[1] - 0.2).abs() < 1e-12 && (x[2] - 0.5).abs() < 1e-12, "{x:?}");
    }

    #[test]
    fn element_mapping() {
        for (name, res, el) in [
            ("OW", "SOL", Some("O")),
            ("HW2", "SOL", Some("H")),
            ("OICE1", "H2O", Some("O")),
            ("MW4", "H2O", None),
            ("MW", "SOL", None),
            ("C", "CH4", Some("C")),
            ("H3", "CH4", Some("H")),
            ("XE", "XE", Some("Xe")),
            ("Kr", "KR", Some("Kr")),
            ("N1", "N2", Some("N")),
            ("1HC", "MET", Some("H")),
        ] {
            assert_eq!(element_for(name, res).unwrap(), el, "{name}");
        }
        assert!(element_for("NA", "NA").is_err());
        assert!(element_for("CL", "CL").is_err());
        assert!(element_for("CLA", "CLA").is_err());
        assert!(element_for("CAL", "CAL").is_err());
        assert!(element_for("S1", "SDS").is_err());
    }

    #[test]
    fn malformed_input_is_an_error() {
        let unknown = "u\n 2\n    1SOL     OW    1   0.100   0.200   0.300\n    1XXX    QQ1    2   0.150   0.200   0.300\n   1.0   1.0   1.0\n";
        let e = read_frame(unknown, 0).unwrap_err();
        assert!(e.contains("QQ1"), "{e}");
        assert!(read_frame("t\n 3\n    1SOL     OW    1   0.100   0.200   0.300\n   1.0 1.0 1.0\n", 0).is_err());
        let five = "t\n 1\n    1SOL     OW    1   0.100   0.200   0.300\n   1.0 1.0 1.0 0.0 0.0\n";
        assert!(read_frame(five, 0).is_err());
        let neg = "t\n 1\n    1SOL     OW    1   0.100   0.200   0.300\n   -1.0 1.0 1.0\n";
        assert!(read_frame(neg, 0).is_err());
        assert!(read_frame("", 0).is_err());
        assert!(read_frame("t\n x\n", 0).is_err());
        let bad_xyz = "t\n 1\n    1SOL     OW    1   0.1a0   0.200   0.300\n   1.0 1.0 1.0\n";
        assert!(read_frame(bad_xyz, 0).is_err());
    }
}
