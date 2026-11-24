// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Pixel masks from .bmp files, with the rule of the ACELAB GSAS-II add-on (`bmp_mask.py`): black
//! pixels are excluded, white pixels are used, any other colour is an error, and the mask has the
//! size and orientation of the image. The first mask row is the first image row.

use super::bytes;

#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    /// Row order, true = excluded.
    pub excluded: Vec<bool>,
}

impl Mask {
    pub fn count(&self) -> usize {
        self.excluded.iter().filter(|&&e| e).count()
    }
}

pub fn parse_bmp_mask(data: &[u8]) -> Result<Mask, String> {
    if data.get(..2) != Some(b"BM") {
        return Err("not a BMP file".into());
    }
    let u16 = |at: usize| bytes(data, at, 2, "BMP").map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let i32 = |at: usize| bytes(data, at, 4, "BMP").map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let len = |at: usize| i32(at).and_then(|v| usize::try_from(v).map_err(|_| format!("BMP bad size at offset {at}")));
    let start = len(10)?;
    let header = len(14)?;
    if header < 40 {
        return Err(format!("BMP header of {header} bytes unsupported"));
    }
    let (width, rows) = (len(18)?, i32(22)?);
    let height = rows.unsigned_abs() as usize;
    let bits = u16(28)?;
    if !matches!(bits, 1 | 8 | 24) {
        return Err(format!("BMP {bits}-bit unsupported"));
    }
    match i32(30)? {
        0 => {}
        c => return Err(format!("BMP compression {c} unsupported")),
    }
    let total = width.checked_mul(height).filter(|&n| n > 0).ok_or("BMP has no pixels")?;
    let stride = width.checked_mul(bits).ok_or("BMP too wide")?.div_ceil(32) * 4;
    bytes(data, start, stride.checked_mul(height).ok_or("BMP too large")?, "BMP")?;

    let shade = |c: &[u8]| match c {
        [0, 0, 0] => Ok(true),
        [255, 255, 255] => Ok(false),
        _ => Err(format!("BMP mask has a pixel that is neither black nor white (B, G, R = {c:?})")),
    };
    let palette: Vec<Result<bool, String>> = if bits == 24 {
        Vec::new()
    } else {
        let used = match len(46)? {
            0 => 1 << bits,
            n if n <= 1 << bits => n,
            n => return Err(format!("BMP palette of {n} colours unsupported")),
        };
        let at = 14usize.checked_add(header).ok_or("BMP header too large")?;
        bytes(data, at, 4 * used, "BMP")?.chunks(4).map(|c| shade(&c[..3])).collect()
    };
    let mut excluded = Vec::with_capacity(total);
    for y in 0..height {
        let row = &data[start + stride * if rows > 0 { height - 1 - y } else { y }..][..stride];
        for x in 0..width {
            excluded.push(match bits {
                24 => shade(&row[3 * x..3 * x + 3])?,
                _ => {
                    let i = if bits == 8 { row[x] } else { row[x / 8] >> (7 - x % 8) & 1 } as usize;
                    palette.get(i).ok_or_else(|| format!("BMP palette index {i} out of range"))?.clone()?
                }
            });
        }
    }
    Ok(Mask { width, height, excluded })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::io::testdata::local;

    /// A BMP whose pixel (x, y) is black where `black` says so.
    pub fn write(w: usize, h: usize, bits: u16, top_down: bool, black: &dyn Fn(usize, usize) -> bool) -> Vec<u8> {
        let colours = if bits == 24 { 0 } else { 1usize << bits };
        let stride = (w * bits as usize).div_ceil(32) * 4;
        let start = 54 + 4 * colours;
        let mut out = Vec::from(*b"BM");
        out.extend(((start + stride * h) as u32).to_le_bytes());
        out.extend([0; 4]);
        out.extend((start as u32).to_le_bytes());
        out.extend(40u32.to_le_bytes());
        out.extend((w as i32).to_le_bytes());
        out.extend((if top_down { -(h as i32) } else { h as i32 }).to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend([0; 24]);
        for i in 0..colours {
            let v = (i * 255 / (colours - 1)) as u8;
            out.extend([v, v, v, 0]);
        }
        for r in 0..h {
            let y = if top_down { r } else { h - 1 - r };
            let mut row = vec![0u8; stride];
            for x in (0..w).filter(|&x| !black(x, y)) {
                match bits {
                    1 => row[x / 8] |= 0x80 >> (x % 8),
                    8 => row[x] = 255,
                    _ => row[3 * x..3 * x + 3].fill(255),
                }
            }
            out.extend(row);
        }
        out
    }

    #[test]
    fn black_is_excluded_in_every_depth_and_direction() {
        let black = |x: usize, y: usize| (x * 3 + y * 5) % 7 < 2;
        for bits in [1, 8, 24] {
            for top_down in [false, true] {
                let m = parse_bmp_mask(&write(13, 5, bits, top_down, &black)).unwrap();
                assert_eq!((m.width, m.height), (13, 5));
                for y in 0..5 {
                    for x in 0..13 {
                        assert_eq!(m.excluded[y * 13 + x], black(x, y), "{bits} {top_down} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn bad_files_are_errors() {
        let good = write(13, 5, 8, false, &|x, _| x == 0);
        let mut grey = good.clone();
        let n = grey.len();
        grey[n - 1 - 3] = 128;
        assert!(parse_bmp_mask(&grey).unwrap_err().contains("neither black nor white"));
        let mut deep = good.clone();
        deep[28] = 32;
        assert_eq!(parse_bmp_mask(&deep).unwrap_err(), "BMP 32-bit unsupported");
        let mut rle = good.clone();
        rle[30] = 1;
        assert_eq!(parse_bmp_mask(&rle).unwrap_err(), "BMP compression 1 unsupported");
        assert_eq!(parse_bmp_mask(b"II").unwrap_err(), "not a BMP file");
        for n in 0..good.len() {
            assert!(parse_bmp_mask(&good[..n]).is_err(), "{n}");
        }
        for at in 0..60 {
            for v in [0u8, 1, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[at] = v;
                let _ = parse_bmp_mask(&bad);
            }
        }
    }

    #[test]
    fn lab_masks_match_python() {
        for (rel, data, want) in local("bmp") {
            let m = parse_bmp_mask(&data).unwrap();
            let (mut rows, mut cols) = (0u64, 0u64);
            for (i, _) in m.excluded.iter().enumerate().filter(|(_, &e)| e) {
                rows += (i / m.width) as u64;
                cols += (i % m.width) as u64;
            }
            assert_eq!(m.count() as u64, want["excluded"].as_u64().unwrap(), "{rel}");
            assert_eq!((rows, cols), (want["row_sum"].as_u64().unwrap(), want["column_sum"].as_u64().unwrap()), "{rel}");
        }
    }
}
