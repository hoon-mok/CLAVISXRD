// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// Ported from ClavisCage `frontend/src/lib/trajectory/decoder/gromacsDecoder.ts` (same authors, who
// license this copy under Apache-2.0; see NOTICE). All nine box values are kept here.

//! GROMACS `.trr` frames, single or double precision.

use super::{checked, Frame, Xdr, MAX_ATOMS};

const MAGIC: i32 = 1993;
/// Bytes that hold every header (the version tag is `GMX_trn_file`).
pub const HEADER_BYTES: u64 = 128;

/// Block sizes of one frame, in bytes.
#[derive(Debug, Clone)]
pub struct Header {
    pub atoms: usize,
    pub step: i64,
    pub time: f64,
    /// 4 or 8
    pub real: usize,
    pub cell: usize,
    pub vir: usize,
    pub pres: usize,
    pub x: usize,
    pub v: usize,
    pub f: usize,
    /// Header length, step and λ included.
    pub len: usize,
}

impl Header {
    pub fn frame_len(&self) -> u64 {
        (self.len + self.cell + self.vir + self.pres + self.x + self.v + self.f) as u64
    }
}

pub fn header(bytes: &[u8]) -> Result<Header, String> {
    let cut = || "TRR frame header is truncated".to_string();
    let mut r = Xdr::new(bytes);
    let magic = r.i32().ok_or_else(cut)?;
    if magic != MAGIC {
        return Err(format!("not a TRR frame (magic number {magic}, expected {MAGIC})"));
    }
    r.i32().ok_or_else(cut)?;
    let tag = r.i32().ok_or_else(cut)?;
    if !(1..=64).contains(&tag) {
        return Err(format!("TRR version tag of {tag} bytes"));
    }
    r.take((tag as usize).next_multiple_of(4)).ok_or_else(cut)?;
    let mut n = [0i32; 13];
    for v in &mut n {
        *v = r.i32().ok_or_else(cut)?;
    }
    let [ir, e, cell, vir, pres, top, sym, x, v, f, atoms, step, _nre] = n;
    if n[..10].iter().any(|s| *s < 0) {
        return Err("TRR frame declares a negative block size".into());
    }
    if [ir, e, top, sym].iter().any(|s| *s != 0) {
        return Err("TRR frame holds obsolete blocks that are not read".into());
    }
    if atoms < 1 || atoms as usize > MAX_ATOMS {
        return Err(format!("TRR frame with {atoms} atoms"));
    }
    let triples = 3 * atoms as usize;
    let real = if cell > 0 {
        cell as usize / 9
    } else {
        [x, v, f].iter().find(|s| **s > 0).map_or(4, |s| *s as usize / triples)
    };
    let sized = |bytes: i32, values: usize| bytes == 0 || bytes as usize == values * real;
    if !(real == 4 || real == 8) || ![cell, vir, pres].iter().all(|b| sized(*b, 9)) || ![x, v, f].iter().all(|b| sized(*b, triples)) {
        return Err(format!("TRR block sizes do not fit {atoms} atoms in single or double precision"));
    }
    let time = r.real(real).ok_or_else(cut)?;
    r.real(real).ok_or_else(cut)?;
    Ok(Header {
        atoms: atoms as usize,
        step: step.into(),
        time,
        real,
        cell: cell as usize,
        vir: vir as usize,
        pres: pres as usize,
        x: x as usize,
        v: v as usize,
        f: f as usize,
        len: r.pos,
    })
}

pub fn decode(bytes: &[u8]) -> Result<Frame, String> {
    let h = header(bytes)?;
    let cut = || format!("TRR frame at step {} is truncated", h.step);
    let mut r = Xdr { bytes, pos: h.len };
    if h.x == 0 {
        return Err(format!("TRR frame at step {} has no coordinates", h.step));
    }
    if h.cell == 0 {
        return Err(format!("TRR frame at step {} has no box", h.step));
    }
    let cell = r.cell(h.real).ok_or_else(cut)?;
    r.take(h.vir + h.pres).ok_or_else(cut)?;
    let raw = r.take(h.x).ok_or_else(cut)?;
    let x = if h.real == 4 {
        raw.chunks_exact(12).map(|c| [0, 4, 8].map(|k| f32::from_be_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]))).collect()
    } else {
        raw.chunks_exact(24)
            .map(|c| [0, 8, 16].map(|k| f64::from_be_bytes(c[k..k + 8].try_into().expect("eight bytes")) as f32))
            .collect()
    };
    checked(Frame { step: h.step, time: h.time, cell, x }, "TRR")
}

/// A `.trr` frame with velocities of zero when `velocities`; tests only.
#[cfg(test)]
pub(crate) fn write(f: &Frame, real: usize, velocities: bool) -> Vec<u8> {
    let put = |out: &mut Vec<u8>, v: f64| match real {
        4 => out.extend((v as f32).to_be_bytes()),
        _ => out.extend(v.to_be_bytes()),
    };
    let mut out = Vec::new();
    let xs = (3 * f.x.len() * real) as i32;
    for v in [MAGIC, 13, 12] {
        out.extend(v.to_be_bytes());
    }
    out.extend(b"GMX_trn_file");
    let cell = (9 * real) as i32;
    let vs = if velocities { xs } else { 0 };
    for v in [0, 0, cell, 0, 0, 0, 0, xs, vs, 0, f.x.len() as i32, f.step as i32, 0] {
        out.extend(v.to_be_bytes());
    }
    put(&mut out, f.time);
    put(&mut out, 0.0);
    f.cell.iter().flatten().for_each(|v| put(&mut out, *v));
    f.x.iter().flatten().for_each(|v| put(&mut out, f64::from(*v)));
    (0..vs as usize / real).for_each(|_| put(&mut out, 0.0));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traj::{index::index_bytes, Kind};

    /// NPT frames: a triclinic box that changes every frame.
    pub(crate) fn frames(n: usize) -> Vec<Frame> {
        (0..n)
            .map(|k| {
                let s = 1.0 + 0.001953125 * k as f64;
                Frame {
                    step: 500 * k as i64,
                    time: k as f64,
                    cell: [[2.5 * s, 0.0, 0.0], [-1.25 * s, 2.25 * s, 0.0], [0.25, 0.5 * s, 3.0]],
                    x: (0..11).map(|i| [0.125 * i as f32 + k as f32, -0.5, 0.0625 * (i * k) as f32]).collect(),
                }
            })
            .collect()
    }

    #[test]
    fn trr_round_trips_in_both_precisions() {
        for real in [4, 8] {
            let want = frames(5);
            let mut file = Vec::new();
            let mut starts = Vec::new();
            for f in &want {
                starts.push(file.len() as u64);
                file.extend(write(f, real, true));
            }
            let idx = index_bytes(Kind::Trr, &file).unwrap();
            assert_eq!(idx.frames.iter().map(|f| f.start).collect::<Vec<_>>(), starts);
            assert_eq!(idx.frames.last().unwrap().end, file.len() as u64);
            assert!(idx.cut.is_none());
            for (r, w) in idx.frames.iter().zip(&want) {
                assert_eq!(&decode(&file[r.start as usize..r.end as usize]).unwrap(), w, "real {real}");
                assert_eq!((r.step, r.time, r.atoms), (w.step, w.time, w.x.len()));
            }
        }
    }

    #[test]
    fn trr_cut_file_keeps_the_complete_frames() {
        let mut file: Vec<u8> = frames(3).iter().flat_map(|f| write(f, 4, false)).collect();
        file.truncate(file.len() - 7);
        let idx = index_bytes(Kind::Trr, &file).unwrap();
        assert_eq!(idx.frames.len(), 2);
        assert!(idx.cut.as_ref().unwrap().contains("frame 2"), "{:?}", idx.cut);
        let last = idx.frames[1].end as usize;
        file.truncate(last + 30);
        assert_eq!(index_bytes(Kind::Trr, &file).unwrap().frames.len(), 2);
        assert!(index_bytes(Kind::Trr, &file[..40]).is_err());
        assert!(decode(&file[..last - 100]).is_ok(), "the first frame is whole");
        assert!(decode(&file[..300.min(idx.frames[0].end as usize - 1)]).unwrap_err().contains("truncated"));
    }

    #[test]
    fn trr_frames_without_coordinates_are_counted_apart() {
        let mut f = frames(3);
        let mut file = write(&f[0], 4, false);
        let n = f[1].x.len();
        let x = std::mem::take(&mut f[1].x);
        let mut bare = write(&f[1], 4, false);
        let sizes = 12 + 12;
        bare[sizes + 40..sizes + 44].copy_from_slice(&(n as i32).to_be_bytes());
        f[1].x = x;
        file.extend(bare);
        file.extend(write(&f[2], 4, false));
        let idx = index_bytes(Kind::Trr, &file).unwrap();
        assert_eq!((idx.frames.len(), idx.without_coordinates), (2, 1));
        assert_eq!(idx.frames[1].step, 1000);
    }

    #[test]
    fn trr_etoh60_frames_match_the_golden_reader() {
        use std::io::{Read, Seek, SeekFrom};
        let Some(path) = crate::traj::etoh60("prod.trr") else { return };
        let golden: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/golden/md_thermal/goldens.json")).unwrap())
                .unwrap();
        let golden = &golden["trajectory"];
        let mut file = std::fs::File::open(path).unwrap();
        let mut ix = crate::traj::Indexer::new(Kind::Trr, file.metadata().unwrap().len());
        let mut read = |a: u64, b: u64| {
            let mut buf = vec![0; (b - a) as usize];
            file.seek(SeekFrom::Start(a)).unwrap();
            file.read_exact(&mut buf).unwrap();
            buf
        };
        while let Some((a, b)) = ix.want() {
            ix.feed(&read(a, b)).unwrap();
        }
        let idx = ix.into_index().unwrap();
        assert_eq!(idx.frames.len() as u64, golden["frames"].as_u64().unwrap());
        assert!(idx.cut.is_none());
        for g in golden["read"].as_array().unwrap() {
            let r = &idx.frames[g["frame"].as_u64().unwrap() as usize];
            let f = decode(&read(r.start, r.end)).unwrap();
            assert_eq!((f.step, f.x.len() as u64), (g["step"].as_i64().unwrap(), g["atoms"].as_u64().unwrap()));
            for (v, w) in f.cell.iter().flatten().zip(g["box"].as_array().unwrap()) {
                assert!((v - w.as_f64().unwrap()).abs() < 1e-6);
            }
            for (i, w) in g["x"].as_object().unwrap() {
                for (v, w) in f.x[i.parse::<usize>().unwrap()].iter().zip(w.as_array().unwrap()) {
                    assert!((f64::from(*v) - w.as_f64().unwrap()).abs() < 1e-7);
                }
            }
            println!("EtOH60 frame {} ({} ps): box {:?}", g["frame"], f.time, f.cell);
        }
    }

    #[test]
    fn trr_bad_headers_are_errors() {
        let good = write(&frames(1)[0], 4, false);
        let patched = |at: usize, v: i32| {
            let mut b = good.clone();
            b[at..at + 4].copy_from_slice(&v.to_be_bytes());
            header(&b).unwrap_err()
        };
        assert!(patched(0, 1994).contains("magic"));
        assert!(patched(8, -1).contains("tag"));
        assert!(patched(24 + 40, 0).contains("atoms"));
        assert!(patched(24 + 40, i32::MAX).contains("atoms"));
        assert!(patched(24 + 28, 7).contains("block sizes"));
        assert!(patched(24 + 28, -12).contains("negative"));
        assert!(patched(24, 4).contains("obsolete"));
        let mut nan = good.clone();
        let x0 = header(&good).unwrap().len + 36;
        nan[x0..x0 + 4].copy_from_slice(&f32::NAN.to_be_bytes());
        assert!(decode(&nan).unwrap_err().contains("finite"));
    }
}
