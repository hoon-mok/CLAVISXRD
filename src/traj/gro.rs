// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Frames of a multi-frame `.gro` text.

use super::{checked, Frame, MAX_ATOMS};
use crate::gro::{box_vectors, coordinates};

/// `t=` and `step=` of a title line as `gmx trjconv` writes it; 0 when absent.
pub(super) fn title(line: &str) -> (i64, f64) {
    let after = |key: &str| line.rsplit_once(key).and_then(|(_, t)| t.split_whitespace().next());
    (
        after("step=").and_then(|t| t.parse().ok()).unwrap_or(0),
        after("t=").and_then(|t| t.parse().ok()).unwrap_or(0.0),
    )
}

pub fn decode(bytes: &[u8]) -> Result<Frame, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "GRO frame is not text")?;
    let mut lines = text.lines();
    let (step, time) = title(lines.next().ok_or("GRO frame is empty")?);
    let count = lines.next().ok_or("GRO frame is missing its atom count line")?.trim();
    let n: usize = count.parse().ok().filter(|n| (1..=MAX_ATOMS).contains(n)).ok_or_else(|| format!("invalid atom count {count:?}"))?;
    let mut x = Vec::with_capacity(n.min(bytes.len() / 20));
    for _ in 0..n {
        x.push(coordinates(lines.next().ok_or("GRO frame is truncated")?)?.map(|v| v as f32));
    }
    let cell = box_vectors(lines.next().ok_or("GRO frame is truncated")?)?;
    checked(Frame { step, time, cell, x }, "GRO")
}

#[cfg(test)]
mod tests {
    use crate::traj::{index::index_bytes, Indexer, Kind};

    const TEXT: &str = "a t=   1.50000 step= 750\n 2\n    1SOL     OW    1   0.100   0.200   0.300\n    1SOL    HW1    2   0.150   0.200   0.300\n   1.00000   1.10000   1.20000   0.00000   0.00000   0.10000   0.00000  -0.20000   0.30000\nb\n 2\n    1SOL     OW    1   0.400   0.200   0.300\n    1SOL    HW1    2   0.450   0.200   0.300\n   1.00000   1.00000   1.00000";

    #[test]
    fn gro_frames_keep_the_full_box() {
        let idx = index_bytes(Kind::Gro, TEXT.as_bytes()).unwrap();
        assert_eq!(idx.frames.len(), 2);
        assert_eq!((idx.frames[0].step, idx.frames[0].time), (750, 1.5));
        let cut = |k: usize| &TEXT.as_bytes()[idx.frames[k].start as usize..idx.frames[k].end as usize];
        let a = super::decode(cut(0)).unwrap();
        assert_eq!(a.cell, [[1.0, 0.0, 0.0], [0.1, 1.1, 0.0], [-0.2, 0.3, 1.2]]);
        assert_eq!(a.x[1], [0.15, 0.2, 0.3]);
        let b = super::decode(cut(1)).unwrap();
        assert_eq!(b.cell, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(b.x[0], [0.4, 0.2, 0.3]);
    }

    /// The same index whatever the chunk borders are.
    #[test]
    fn gro_index_crosses_chunk_borders() {
        let mut text = String::new();
        for k in 0..40 {
            text += &format!("f t= {k}.0\n20000\n");
            for i in 0..20000 {
                text += &format!("{:5}SOL     OW{:5}   0.100   0.200   0.300\n", 1 + i % 99999, (i + 1) % 100000);
            }
            text += "   1.0 1.0 1.0\n";
        }
        let mut ix = Indexer::new(Kind::Gro, text.len() as u64);
        let mut reads = 0;
        while let Some((a, b)) = ix.want() {
            ix.feed(&text.as_bytes()[a as usize..b as usize]).unwrap();
            reads += 1;
        }
        let idx = ix.into_index().unwrap();
        assert!(reads > 20);
        assert_eq!(idx.frames.len(), 40);
        for (k, f) in idx.frames.iter().enumerate() {
            assert!(text[f.start as usize..].starts_with(&format!("f t= {k}.0\n")));
            assert_eq!(f.time, k as f64);
        }
        assert_eq!(idx.frames[39].end, text.len() as u64);
    }

    #[test]
    fn gro_cut_and_bad_frames() {
        let half = &TEXT[..TEXT.len() - 70];
        let idx = index_bytes(Kind::Gro, half.as_bytes()).unwrap();
        assert_eq!(idx.frames.len(), 1);
        assert!(idx.cut.unwrap().contains("truncated"));
        assert!(index_bytes(Kind::Gro, b"t\n x\n").is_err());
        assert!(index_bytes(Kind::Gro, b"").is_err());
        assert!(super::decode(b"t\n 2\n    1SOL     OW    1   0.100   0.200   0.300\n").is_err());
    }
}
