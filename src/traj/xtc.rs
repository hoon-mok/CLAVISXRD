// SPDX-License-Identifier: Apache-2.0 AND MIT
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
//
// The decompression (`MAGIC_INTS`, `Bits`, `size_of_int`, `size_of_ints`, `decode`) is ported from
// Mol* 5.9.0 `mol-io/reader/xtc/parser`, changed to Rust with bounds checks:
//
//   Copyright (c) 2020 mol* contributors, licensed under MIT, See LICENSE file for more info.
//   Adapted from NGL.
//   @author David Sehnal <david.sehnal@gmail.com>
//   @author Alexander Rose <alexander.rose@weirdbyte.de>
//
// The MIT licence text is in NOTICE. The header layout follows `indexXtcFrames` of ClavisCage
// `gromacsDecoder.ts` (same authors as this crate; see NOTICE).

//! GROMACS `.xtc` frames.

use super::{checked, Frame, Xdr, MAX_ATOMS};

const MAGIC: i32 = 1995;
/// Bytes that hold every header.
pub const HEADER_BYTES: u64 = 92;
/// Frames of at most this many atoms are stored as plain floats.
const PLAIN_ATOMS: usize = 9;

const MAGIC_INTS: [u32; 73] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 10, 12, 16, 20, 25, 32, 40, 50, 64, 80, 101, 128, 161, 203, 256, 322, 406, 512, 645, 812, 1024,
    1290, 1625, 2048, 2580, 3250, 4096, 5060, 6501, 8192, 10321, 13003, 16384, 20642, 26007, 32768, 41285, 52015, 65536, 82570,
    104031, 131072, 165140, 208063, 262144, 330280, 416127, 524287, 660561, 832255, 1048576, 1321122, 1664510, 2097152, 2642245,
    3329021, 4194304, 5284491, 6658042, 8388607, 10568983, 13316085, 16777216,
];
const FIRST_IDX: usize = 9;

#[derive(Debug, Clone)]
pub struct Header {
    pub atoms: usize,
    pub step: i64,
    pub time: f64,
    pub cell: [[f64; 3]; 3],
    len: usize,
    payload: usize,
    packed: Option<Packed>,
}

#[derive(Debug, Clone)]
struct Packed {
    precision: f32,
    min: [i32; 3],
    max: [i32; 3],
    small_idx: i32,
}

impl Header {
    pub fn frame_len(&self) -> u64 {
        (self.len + self.payload) as u64
    }
}

pub fn header(bytes: &[u8]) -> Result<Header, String> {
    let cut = || "XTC frame header is truncated".to_string();
    let mut r = Xdr::new(bytes);
    let magic = r.i32().ok_or_else(cut)?;
    if magic != MAGIC {
        return Err(format!("not an XTC frame (magic number {magic}, expected {MAGIC})"));
    }
    let atoms = r.i32().ok_or_else(cut)?;
    if atoms < 1 || atoms as usize > MAX_ATOMS {
        return Err(format!("XTC frame with {atoms} atoms"));
    }
    let atoms = atoms as usize;
    let step = r.i32().ok_or_else(cut)?.into();
    let time = r.f32().ok_or_else(cut)?.into();
    let cell = r.cell(4).ok_or_else(cut)?;
    let count = r.i32().ok_or_else(cut)?;
    if count as i64 != atoms as i64 {
        return Err(format!("XTC coordinate block of {count} atoms in a frame of {atoms}"));
    }
    if atoms <= PLAIN_ATOMS {
        return Ok(Header { atoms, step, time, cell, len: r.pos, payload: 12 * atoms, packed: None });
    }
    let precision = r.f32().ok_or_else(cut)?;
    let mut ints = [0i32; 8];
    for v in &mut ints {
        *v = r.i32().ok_or_else(cut)?;
    }
    let [a, b, c, d, e, f, small_idx, size] = ints;
    if size < 0 || precision.is_nan() || precision <= 0.0 {
        return Err(format!("XTC coordinate block of {size} bytes, precision {precision}"));
    }
    Ok(Header {
        atoms,
        step,
        time,
        cell,
        len: r.pos,
        payload: (size as usize).next_multiple_of(4),
        packed: Some(Packed { precision, min: [a, b, c], max: [d, e, f], small_idx }),
    })
}

/// Bits from the high end of each byte.
struct Bits<'a> {
    bytes: &'a [u8],
    pos: usize,
    last_bits: u32,
    last_byte: u32,
}

impl Bits<'_> {
    fn next(&mut self) -> Result<(), String> {
        let b = *self.bytes.get(self.pos).ok_or("XTC coordinates are truncated")?;
        self.last_byte = (self.last_byte << 8) | u32::from(b);
        self.pos += 1;
        Ok(())
    }

    fn bits(&mut self, count: u32) -> Result<u32, String> {
        let mut left = count;
        let mut num = 0u64;
        while left >= 8 {
            self.next()?;
            num |= u64::from((self.last_byte >> self.last_bits) & 0xff) << (left - 8);
            left -= 8;
        }
        if left > 0 {
            if self.last_bits < left {
                self.last_bits += 8;
                self.next()?;
            }
            self.last_bits -= left;
            num |= u64::from((self.last_byte >> self.last_bits) & ((1 << left) - 1));
        }
        Ok((num & ((1u64 << count) - 1)) as u32)
    }

    /// Three integers below `sizes` packed into `count` bits.
    fn ints(&mut self, count: u32, sizes: [u32; 3]) -> Result<[i64; 3], String> {
        let mut bytes = [0u32; 32];
        let (mut n, mut left) = (0, count);
        while left > 8 {
            bytes[n] = self.bits(8)?;
            n += 1;
            left -= 8;
        }
        if left > 0 {
            bytes[n] = self.bits(left)?;
            n += 1;
        }
        let mut out = [0i64; 3];
        for i in (1..3).rev() {
            let mut num = 0u64;
            for b in bytes[..n].iter_mut().rev() {
                num = (num << 8) | u64::from(*b);
                *b = (num / u64::from(sizes[i])) as u32;
                num %= u64::from(sizes[i]);
            }
            out[i] = num as i64;
        }
        out[0] = i64::from(bytes[0] | (bytes[1] << 8) | (bytes[2] << 16) | (bytes[3] << 24));
        Ok(out)
    }
}

fn size_of_int(size: u32) -> u32 {
    32 - size.leading_zeros()
}

/// Bits that hold any triple below `sizes`.
fn size_of_ints(sizes: [u32; 3]) -> u32 {
    let product: u128 = sizes.iter().map(|s| u128::from(*s)).product();
    128 - product.leading_zeros()
}

pub fn decode(bytes: &[u8]) -> Result<Frame, String> {
    let h = header(bytes)?;
    let body = bytes.get(h.len..h.len + h.payload).ok_or_else(|| format!("XTC frame at step {} is truncated", h.step))?;
    let x = match &h.packed {
        None => body.chunks_exact(12).map(|c| [0, 4, 8].map(|k| f32::from_be_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]))).collect(),
        Some(p) => unpack(body, p, h.atoms)?,
    };
    checked(Frame { step: h.step, time: h.time, cell: h.cell, x }, "XTC")
}

fn unpack(body: &[u8], p: &Packed, atoms: usize) -> Result<Vec<[f32; 3]>, String> {
    let magic = |i: usize| -> Result<u32, String> {
        MAGIC_INTS.get(i).copied().filter(|m| *m > 0).ok_or_else(|| format!("XTC packing index {i} is out of range"))
    };
    let mut sizes = [0u32; 3];
    for (s, (lo, hi)) in sizes.iter_mut().zip(p.min.iter().zip(&p.max)) {
        let n = i64::from(*hi) - i64::from(*lo) + 1;
        *s = u32::try_from(n).ok().filter(|n| (1..=i32::MAX as u32).contains(n)).ok_or("XTC coordinate range is not valid")?;
    }
    let large = sizes.iter().any(|s| *s > 0xff_ffff);
    let wide = sizes.map(size_of_int);
    let packed_bits = if large { 0 } else { size_of_ints(sizes) };
    let mut idx = usize::try_from(p.small_idx).map_err(|_| "XTC packing index is negative")?;
    let mut small_num = i64::from(magic(idx)? / 2);
    let mut smaller = i64::from(magic(FIRST_IDX.max(idx - 1))? / 2);
    let mut small = magic(idx)?;
    let mut bits = Bits { bytes: body, pos: 0, last_bits: 0, last_byte: 0 };
    let inv = 1.0 / f64::from(p.precision);
    let mut out: Vec<[f32; 3]> = Vec::with_capacity(atoms);
    let push = |out: &mut Vec<[f32; 3]>, v: [i64; 3]| -> Result<(), String> {
        if out.len() == atoms {
            return Err("XTC frame unpacks to more atoms than it declares".into());
        }
        out.push(v.map(|c| (c as f64 * inv) as f32));
        Ok(())
    };
    let mut run = 0u32;
    while out.len() < atoms {
        let raw = if large {
            let mut v = [0i64; 3];
            for (v, w) in v.iter_mut().zip(wide) {
                *v = i64::from(bits.bits(w)?);
            }
            v
        } else {
            bits.ints(packed_bits, sizes)?
        };
        let mut prev = [0, 1, 2].map(|k| raw[k] + i64::from(p.min[k]));
        let mut change = 0i32;
        if bits.bits(1)? == 1 {
            run = bits.bits(5)?;
            change = (run % 3) as i32 - 1;
            run -= run % 3;
        }
        if run == 0 {
            push(&mut out, prev)?;
        }
        for k in 0..run / 3 {
            let d = bits.ints(idx as u32, [small; 3])?;
            let this = [0, 1, 2].map(|a| d[a] + prev[a] - small_num);
            push(&mut out, this)?;
            if k == 0 {
                // The first two atoms are stored swapped (water packs better that way).
                push(&mut out, prev)?;
            }
            prev = this;
        }
        if change < 0 {
            idx -= 1;
            small_num = smaller;
            smaller = if idx > FIRST_IDX { i64::from(magic(idx - 1)? / 2) } else { 0 };
        } else if change > 0 {
            idx += 1;
            smaller = small_num;
            small_num = i64::from(magic(idx)? / 2);
        }
        small = magic(idx)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traj::{index::index_bytes, Kind};

    const MD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/md/");

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{MD}{name}")).expect("md fixture")
    }

    fn all(file: &[u8]) -> Vec<Frame> {
        let idx = index_bytes(Kind::Xtc, file).unwrap();
        assert!(idx.cut.is_none(), "{:?}", idx.cut);
        assert_eq!(idx.frames.last().unwrap().end, file.len() as u64);
        idx.frames.iter().map(|r| decode(&file[r.start as usize..r.end as usize]).unwrap()).collect()
    }

    /// `native_pair` holds the same three frames as `.trr` and `.xtc` (plain floats, 3 atoms).
    #[test]
    fn xtc_native_pair_matches_the_trr() {
        let xtc = all(&fixture("native_pair.xtc"));
        let trr = fixture("native_pair.trr");
        let idx = index_bytes(Kind::Trr, &trr).unwrap();
        assert_eq!((xtc.len(), idx.frames.len()), (3, 3));
        for (a, r) in xtc.iter().zip(&idx.frames) {
            let b = crate::traj::trr::decode(&trr[r.start as usize..r.end as usize]).unwrap();
            assert_eq!((a.time, a.cell, a.x.len()), (b.time, b.cell, b.x.len()));
            for (p, q) in a.x.iter().flatten().zip(b.x.iter().flatten()) {
                assert!((p - q).abs() < 1e-6);
            }
        }
    }

    /// `gmx trjconv` frames of `sH_222.gro`, coordinates moved by known thousandths of nm.
    #[test]
    fn xtc_packed_frames_match_their_source() {
        let source = String::from_utf8(fixture("sH_222.gro")).unwrap();
        let first = crate::traj::gro::decode(source.as_bytes()).unwrap();
        let frames = all(&fixture("sH_222.xtc"));
        assert_eq!(frames.len(), 3);
        for (k, f) in frames.iter().enumerate() {
            assert_eq!(f.x.len(), 1632);
            assert_eq!(f.time, k as f64);
            for (a, b) in f.cell.iter().flatten().zip(first.cell.iter().flatten()) {
                assert!((a - b).abs() < 1e-6);
            }
            for (i, (p, q)) in f.x.iter().zip(&first.x).enumerate() {
                for c in 0..3 {
                    let want = (f64::from(q[c]) * 1000.0).round() + ((i * 13 * k + 5 * c * k) % 97) as f64;
                    assert!((f64::from(p[c]) * 1000.0 - want).abs() < 2e-3, "frame {k} atom {i}: {p:?}, {q:?}");
                }
            }
        }
    }

    /// Coordinate ranges above 2^24 steps use one bit field per axis.
    #[test]
    fn xtc_wide_range_matches_its_source() {
        let frames = all(&fixture("wide.xtc"));
        assert_eq!(frames.len(), 1);
        for (i, p) in frames[0].x.iter().enumerate() {
            let want = [i as f64 * 1.9, 37.0 - i as f64 * 0.731, (i * i % 23) as f64 * 1.5];
            for c in 0..3 {
                assert!((f64::from(p[c]) - want[c]).abs() < 5e-6, "atom {i}: {p:?} {want:?}");
            }
        }
    }

    #[test]
    fn xtc_corrupt_files_are_errors() {
        let good = fixture("sH_222.xtc");
        let idx = index_bytes(Kind::Xtc, &good).unwrap();
        let mut bad = good.clone();
        bad[3] ^= 1;
        assert!(index_bytes(Kind::Xtc, &bad).unwrap_err().contains("magic"));
        assert!(decode(&bad).unwrap_err().contains("magic"));
        let second = idx.frames[1].start as usize;
        let mut later = good.clone();
        later[second] = 9;
        let cut = index_bytes(Kind::Xtc, &later).unwrap();
        assert_eq!(cut.frames.len(), 1);
        assert!(cut.cut.unwrap().contains("frame 1"));
        let part = index_bytes(Kind::Xtc, &good[..good.len() - 1]).unwrap();
        assert_eq!(part.frames.len(), 2);
        assert!(decode(&good[..200]).unwrap_err().contains("truncated"));
        // No input may panic, whatever it decodes to.
        let one = &good[..second];
        for k in 0..one.len() {
            for bit in [0x01, 0x80] {
                let mut b = one.to_vec();
                b[k] ^= bit;
                let _ = decode(&b);
            }
        }
    }
}
