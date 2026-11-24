// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Baseline TIFF: one uncompressed grey channel in strips or tiles. Values are kept as stored;
//! GSAS-II `GetTifData` truncates float images to int32 (`imports/G2img_1TIF.py:257`), which
//! [`Image::truncated`] reproduces.

use super::bytes;

/// Pixels in row order, the first row first in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<f64>,
    pub description: Option<String>,
}

impl Image {
    pub fn truncated(mut self) -> Image {
        self.pixels.iter_mut().for_each(|v| *v = v.trunc());
        self
    }
}

#[derive(Clone, Copy)]
struct Reader<'a> {
    data: &'a [u8],
    little: bool,
}

/// One directory entry: value type, count, and the offset of its values.
#[derive(Clone, Copy)]
struct Entry {
    tag: u16,
    kind: u16,
    count: usize,
    at: usize,
}

impl Reader<'_> {
    fn u16(&self, at: usize) -> Result<u16, String> {
        let b = bytes(self.data, at, 2, "TIFF")?;
        let b = [b[0], b[1]];
        Ok(if self.little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    fn u32(&self, at: usize) -> Result<u32, String> {
        let b = bytes(self.data, at, 4, "TIFF")?;
        let b = [b[0], b[1], b[2], b[3]];
        Ok(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    }

    fn entry(&self, at: usize) -> Result<Entry, String> {
        let (tag, kind, count) = (self.u16(at)?, self.u16(at + 2)?, self.u32(at + 4)? as usize);
        let size = match kind {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            5 | 10 | 12 => 8,
            _ => 4,
        };
        let inline = count.checked_mul(size).is_some_and(|n| n <= 4);
        Ok(Entry { tag, kind, count, at: if inline { at + 8 } else { self.u32(at + 8)? as usize } })
    }

    fn values(&self, e: Entry) -> Result<Vec<usize>, String> {
        let size = match e.kind {
            1 => 1,
            3 => 2,
            4 => 4,
            k => return Err(format!("TIFF tag {} has unsupported value type {k}", e.tag)),
        };
        let total = e.count.checked_mul(size).ok_or_else(|| format!("TIFF tag {} count {} too large", e.tag, e.count))?;
        bytes(self.data, e.at, total, "TIFF")?;
        (0..e.count)
            .map(|i| match size {
                1 => Ok(self.data[e.at + i] as usize),
                2 => self.u16(e.at + 2 * i).map(usize::from),
                _ => self.u32(e.at + 4 * i).map(|v| v as usize),
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
enum Sample {
    U8,
    U16,
    U32,
    I32,
    F32,
}

impl Sample {
    fn new(bits: usize, format: usize) -> Result<Sample, String> {
        match (bits, format) {
            (8, 1) => Ok(Sample::U8),
            (16, 1) => Ok(Sample::U16),
            (32, 1) => Ok(Sample::U32),
            (32, 2) => Ok(Sample::I32),
            (32, 3) => Ok(Sample::F32),
            _ => Err(format!("TIFF {bits}-bit sample format {format} unsupported")),
        }
    }

    fn size(self) -> usize {
        match self {
            Sample::U8 => 1,
            Sample::U16 => 2,
            _ => 4,
        }
    }

    fn get(self, r: Reader, at: usize) -> Result<f64, String> {
        Ok(match self {
            Sample::U8 => bytes(r.data, at, 1, "TIFF")?[0] as f64,
            Sample::U16 => r.u16(at)? as f64,
            Sample::U32 => r.u32(at)? as f64,
            Sample::I32 => r.u32(at)? as i32 as f64,
            Sample::F32 => f32::from_bits(r.u32(at)?) as f64,
        })
    }
}

pub fn parse_tiff(data: &[u8]) -> Result<Image, String> {
    let little = match data.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return Err("not a TIFF file".into()),
    };
    let r = Reader { data, little };
    match r.u16(2)? {
        42 => {}
        v => return Err(format!("TIFF version {v} unsupported")),
    }
    let dir = r.u32(4)? as usize;
    let n = r.u16(dir)? as usize;
    bytes(data, dir + 2, 12 * n, "TIFF")?;
    let entries: Vec<Entry> = (0..n).map(|i| r.entry(dir + 2 + 12 * i)).collect::<Result<_, _>>()?;
    let find = |tag: u16| entries.iter().copied().find(|e| e.tag == tag);
    let list = |tag: u16| find(tag).map(|e| r.values(e)).transpose();
    let one = |tag: u16, default: Option<usize>| -> Result<usize, String> {
        match list(tag)? {
            Some(v) if !v.is_empty() => Ok(v[0]),
            _ => default.ok_or_else(|| format!("TIFF tag {tag} missing")),
        }
    };
    let (width, height) = (one(256, None)?, one(257, None)?);
    match one(259, Some(1))? {
        1 => {}
        c => return Err(format!("TIFF compression {c} unsupported")),
    }
    match one(277, Some(1))? {
        1 => {}
        s => return Err(format!("TIFF with {s} samples per pixel unsupported")),
    }
    let sample = Sample::new(one(258, Some(1))?, one(339, Some(1))?)?;
    let size = sample.size();
    let total = width.checked_mul(height).ok_or("TIFF size too large")?;
    if total == 0 {
        return Err("TIFF has no pixels".into());
    }
    let tiled = find(322).is_some();
    let (bw, bh) = if tiled { (one(322, None)?, one(323, None)?) } else { (width, one(278, Some(height))?.min(height)) };
    if bw == 0 || bh == 0 {
        return Err("TIFF block of zero size".into());
    }
    let offsets = list(if tiled { 324 } else { 273 })?.ok_or("TIFF block offsets missing")?;
    let across = width.div_ceil(bw);
    let down = height.div_ceil(bh);
    if offsets.len() != across * down {
        return Err(format!("TIFF has {} blocks, {} needed", offsets.len(), across * down));
    }
    if total.checked_mul(size).is_none_or(|n| n > data.len()) {
        let (at, end) = (offsets[0], data.len());
        return Err(format!("TIFF truncated: {width} x {height} pixels of {size} bytes from offset {at}, file ends at offset {end}"));
    }
    let mut pixels = vec![0.0; total];
    for (k, &at) in offsets.iter().enumerate() {
        let (x0, y0) = ((k % across) * bw, (k / across) * bh);
        for y in y0..(y0 + bh).min(height) {
            for x in x0..(x0 + bw).min(width) {
                let i = (y - y0).checked_mul(bw).and_then(|v| v.checked_add(x - x0)).and_then(|v| v.checked_mul(size));
                let pos = i.and_then(|i| i.checked_add(at)).ok_or("TIFF block offset too large")?;
                pixels[y * width + x] = sample.get(r, pos)?;
            }
        }
    }
    let description = match find(270) {
        Some(e) => {
            let b = bytes(data, e.at, e.count, "TIFF")?;
            Some(String::from_utf8_lossy(b).trim_end_matches('\0').to_string())
        }
        None => None,
    };
    Ok(Image { width, height, pixels, description })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::io::testdata::local;

    pub struct Spec {
        pub little: bool,
        pub bits: u16,
        pub format: u16,
        pub compression: u16,
        pub tile: Option<(usize, usize)>,
        pub rows_per_strip: usize,
    }

    impl Default for Spec {
        fn default() -> Self {
            Spec { little: true, bits: 32, format: 3, compression: 1, tile: None, rows_per_strip: 1 << 20 }
        }
    }

    /// A TIFF writer for the tests: header, pixel blocks, directory, value arrays.
    pub fn write(w: usize, h: usize, px: &[f64], s: &Spec) -> Vec<u8> {
        let u16b = |v: u16| if s.little { v.to_le_bytes() } else { v.to_be_bytes() };
        let u32b = |v: u32| if s.little { v.to_le_bytes() } else { v.to_be_bytes() };
        let mut out = Vec::from(if s.little { *b"II" } else { *b"MM" });
        out.extend(u16b(42));
        out.extend(u32b(0));
        let (bw, bh) = s.tile.unwrap_or((w, s.rows_per_strip.min(h)));
        let mut offsets = Vec::new();
        for y0 in (0..h).step_by(bh) {
            for x0 in (0..w).step_by(bw) {
                offsets.push(out.len() as u32);
                let rows = if s.tile.is_some() { bh } else { bh.min(h - y0) };
                for y in y0..y0 + rows {
                    for x in x0..x0 + bw {
                        let v = if x < w && y < h { px[y * w + x] } else { 99.0 };
                        match (s.bits, s.format) {
                            (8, _) => out.push(v as u8),
                            (16, _) => out.extend(u16b(v as u16)),
                            (32, 2) => out.extend(u32b(v as i32 as u32)),
                            (32, 3) => out.extend(u32b((v as f32).to_bits())),
                            _ => out.extend(u32b(v as u32)),
                        }
                    }
                }
            }
        }
        let text = b"made by the test\0";
        let text_at = out.len() as u32;
        out.extend(text);
        let offsets_at = out.len() as u32;
        offsets.iter().for_each(|&o| out.extend(u32b(o)));
        let dir = out.len() as u32;
        out[4..8].copy_from_slice(&u32b(dir));
        let n_off = offsets.len() as u32;
        let off = if n_off == 1 { offsets[0] } else { offsets_at };
        let mut tags: Vec<(u16, u16, u32, u32)> = vec![
            (256, 4, 1, w as u32),
            (257, 4, 1, h as u32),
            (258, 3, 1, s.bits as u32),
            (259, 3, 1, s.compression as u32),
            (270, 2, text.len() as u32, text_at),
        ];
        match s.tile {
            None => tags.extend([(273, 4, n_off, off), (278, 4, 1, bh as u32)]),
            Some(_) => tags.extend([(322, 4, 1, bw as u32), (323, 4, 1, bh as u32), (324, 4, n_off, off)]),
        }
        tags.push((339, 3, 1, s.format as u32));
        out.extend(u16b(tags.len() as u16));
        for (tag, kind, count, v) in tags {
            out.extend(u16b(tag));
            out.extend(u16b(kind));
            out.extend(u32b(count));
            if kind == 3 {
                out.extend(u16b(v as u16));
                out.extend([0, 0]);
            } else {
                out.extend(u32b(v));
            }
        }
        out.extend(u32b(0));
        out
    }

    fn ramp(n: usize, bits: u16, format: u16) -> Vec<f64> {
        (0..n)
            .map(|i| match (bits, format) {
                (8, _) => (i * 7 % 256) as f64,
                (16, _) => (i * 977 % 65536) as f64,
                (32, 1) => (i as f64) * 1.0e6 + 3.0e9,
                (32, 2) => (i as f64) * 1.0e6 - 1.5e7,
                _ => i as f64 * 0.25 - 3.0,
            })
            .collect()
    }

    #[test]
    fn every_supported_type_round_trips() {
        let (w, h) = (13, 9);
        for little in [true, false] {
            for (bits, format) in [(8, 1), (16, 1), (32, 1), (32, 2), (32, 3)] {
                for (tile, rows_per_strip) in [(None, 1 << 20), (None, 4), (Some((8, 4)), 0)] {
                    let px = ramp(w * h, bits, format);
                    let s = Spec { little, bits, format, tile, rows_per_strip, ..Spec::default() };
                    let im = parse_tiff(&write(w, h, &px, &s)).unwrap();
                    assert_eq!((im.width, im.height), (w, h));
                    assert_eq!(im.pixels, px, "little {little} {bits}/{format} tile {tile:?} rows {rows_per_strip}");
                    assert_eq!(im.description.as_deref(), Some("made by the test"));
                }
            }
        }
    }

    #[test]
    fn unsupported_files_are_named_errors() {
        let px = ramp(16, 32, 3);
        let tif = |s: Spec| parse_tiff(&write(4, 4, &px, &s)).unwrap_err();
        assert_eq!(tif(Spec { compression: 5, ..Spec::default() }), "TIFF compression 5 unsupported");
        assert_eq!(tif(Spec { bits: 16, format: 2, ..Spec::default() }), "TIFF 16-bit sample format 2 unsupported");
        assert_eq!(parse_tiff(b"BM").unwrap_err(), "not a TIFF file");
        assert_eq!(parse_tiff(b"II\x2b\0\x08\0\0\0").unwrap_err(), "TIFF version 43 unsupported");
    }

    #[test]
    fn truncated_files_name_the_offset_and_never_panic() {
        let good = write(4, 4, &ramp(16, 32, 3), &Spec::default());
        for n in 0..good.len() - 4 {
            let e = parse_tiff(&good[..n]).unwrap_err();
            assert!(n < 2 || e.contains("offset"), "{n}: {e}");
        }
        for at in 0..good.len() {
            for v in [0u8, 1, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[at] = v;
                let _ = parse_tiff(&bad);
            }
        }
    }

    #[test]
    fn lab_images_match_gsas() {
        for (rel, data, want) in local("tif") {
            let im = parse_tiff(&data).unwrap();
            assert_eq!(vec![im.height as u64, im.width as u64], serde_json::from_value::<Vec<u64>>(want["shape"].clone()).unwrap());
            let sum: f64 = im.pixels.iter().sum();
            let lib = want["sum_library"].as_f64().unwrap();
            assert!((sum - lib).abs() <= 1e-6 * lib, "{rel}: {sum} vs {lib}");
            for s in want["spots"].as_array().unwrap() {
                let at = s[0].as_u64().unwrap() as usize * im.width + s[1].as_u64().unwrap() as usize;
                assert_eq!(im.pixels[at], s[3].as_f64().unwrap(), "{rel} {s}");
            }
            let im = im.truncated();
            assert_eq!(im.pixels.iter().map(|&v| v as i64).sum::<i64>(), want["sum_getifdata"].as_i64().unwrap(), "{rel}");
        }
    }
}
