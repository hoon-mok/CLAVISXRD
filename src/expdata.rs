// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Reader for experimental column files (`.xy`, `.xye`, `.dat`): 2θ, I and optional σ.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExpData {
    pub two_theta: Vec<f64>,
    pub intensity: Vec<f64>,
    /// Present only when a third column is finite and > 0 on every row; never derived from √I.
    pub sigma: Option<Vec<f64>>,
    /// Number of columns in the file (columns beyond the third are ignored).
    pub columns: usize,
}

fn numbers(line: &str) -> Option<Vec<f64>> {
    line.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<f64>().ok())
        .collect()
}

/// Parse whitespace- or comma-separated columns. Lines starting with `#`, `!` or `%` are
/// comments; non-numeric lines before the first data row are headers.
pub fn parse(text: &str) -> Result<ExpData, String> {
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(['#', '!', '%']) {
            continue;
        }
        match numbers(line) {
            Some(v) if rows.is_empty() && v.len() < 2 => {
                return Err(format!("line {}: need at least two columns (2θ, intensity)", n + 1))
            }
            Some(v) => {
                if let Some(first) = rows.first() {
                    if v.len() != first.len() {
                        return Err(format!("line {}: {} columns, expected {}", n + 1, v.len(), first.len()));
                    }
                }
                rows.push(v);
            }
            None if rows.is_empty() => continue,
            None => return Err(format!("line {}: not a numeric data row", n + 1)),
        }
    }
    if rows.len() < 2 {
        return Err("no numeric data rows found (expected columns 2θ, intensity[, σ])".into());
    }
    let columns = rows[0].len();
    let two_theta: Vec<f64> = rows.iter().map(|r| r[0]).collect();
    let intensity: Vec<f64> = rows.iter().map(|r| r[1]).collect();
    if let Some(i) = two_theta.iter().chain(&intensity).position(|v| !v.is_finite()) {
        return Err(format!("data row {}: non-finite value", i % rows.len() + 1));
    }
    if let Some(i) = two_theta.windows(2).position(|w| w[1] <= w[0]) {
        return Err(format!("2θ must increase: data row {} ({}) follows {}", i + 2, two_theta[i + 1], two_theta[i]));
    }
    let sigma = (columns >= 3 && rows.iter().all(|r| r[2].is_finite() && r[2] > 0.0))
        .then(|| rows.iter().map(|r| r[2]).collect());
    Ok(ExpData { two_theta, intensity, sigma, columns })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RA: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples/"
    );

    fn example(path: &str) -> ExpData {
        parse(&std::fs::read_to_string(format!("{RA}{path}")).expect("RA example file")).unwrap()
    }

    #[test]
    fn reads_ra_examples() {
        // The examples folder is git-ignored local data; a fresh clone does not have it.
        if !std::path::Path::new(RA).is_dir() {
            println!("skipped: {RA} not present");
            return;
        }
        let xe = example("05_Xe_NH_sH/raw_1D_Cuka/Xe_NH_LP_100s_0018.dat");
        assert_eq!((xe.two_theta.len(), xe.columns), (2571, 6));
        assert!(xe.sigma.is_some());
        assert_eq!(xe.intensity[0], 2436.59042369);
        let thf = example("02_THF/raw_1D_Cuka/pure_THF_0026.dat");
        assert_eq!((thf.two_theta.len(), thf.columns, thf.sigma.is_none()), (2560, 2, true));
        let ch4 = example("06_CH4_MCP_noIRF/raw_1D_Cuka/local_XY_original_sigma.xye");
        assert_eq!((ch4.two_theta.len(), ch4.columns), (2667, 3));
        assert_eq!(ch4.sigma.as_ref().unwrap()[0], 349.782_858);
    }

    #[test]
    fn headers_comments_and_commas() {
        let d = parse("# exported\n2theta, I, sigma\n10, 5, 1\n10.5, 6, 0\n").unwrap();
        assert_eq!(d.two_theta, vec![10.0, 10.5]);
        assert!(d.sigma.is_none(), "a zero sigma disables the sigma column");
    }

    #[test]
    fn bad_input_is_an_error() {
        for bad in ["a b c", "", "1 2\n1 3\n", "1 2\n2 3 4\n", "1 2\n2 x\n", "5\n6\n", "1 2\n2 NaN\n"] {
            assert!(parse(bad).is_err(), "{bad:?} should fail");
        }
    }
}
