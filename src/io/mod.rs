// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Readers and writers for detector images, calibration files, masks and projects.

pub mod bmpmask;
pub mod export;
pub mod gpx;
pub mod image;
pub mod imctrl;
pub mod pickle;
pub mod tiff;

/// `n` bytes of `data` at `at`, or an error naming the offset.
pub(crate) fn bytes<'a>(data: &'a [u8], at: usize, n: usize, what: &str) -> Result<&'a [u8], String> {
    at.checked_add(n)
        .and_then(|end| data.get(at..end))
        .ok_or_else(|| format!("{what} truncated: {n} bytes needed at offset {at}, file has {}", data.len()))
}

#[cfg(test)]
pub(crate) mod testdata {
    use serde_json::Value;

    /// One section of the reader golden, with the local files it describes; absent files print a skip line.
    pub fn local(section: &str) -> Vec<(String, Vec<u8>, Value)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let golden = std::fs::read_to_string(root.join("fixtures/golden/image/readers.json")).unwrap();
        let golden: Value = serde_json::from_str(&golden).unwrap();
        let mut out = Vec::new();
        for (rel, want) in golden[section].as_object().unwrap() {
            match std::fs::read(root.join(rel)) {
                Ok(b) => out.push((rel.clone(), b, want.clone())),
                Err(_) => println!("skipped: {rel} not present"),
            }
        }
        out
    }
}
