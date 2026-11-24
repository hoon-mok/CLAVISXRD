// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// After `indexTrrFrames` and `indexXtcFrames` of ClavisCage `gromacsDecoder.ts` (same authors; see
// NOTICE), as a step machine so the caller can read the bytes any way it likes (`File.slice`).

//! Byte ranges of the frames of a trajectory, found from headers alone.

use serde::{Deserialize, Serialize};

use super::{trr, xtc, Kind, MAX_ATOMS};

/// Bytes read at a time from a `.gro` text.
const GRO_CHUNK: u64 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameRef {
    pub start: u64,
    pub end: u64,
    pub atoms: usize,
    pub step: i64,
    pub time: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    pub frames: Vec<FrameRef>,
    /// Frames that hold velocities or forces only.
    pub without_coordinates: usize,
    /// Where and why reading stopped before the end of the file.
    pub cut: Option<String>,
}

/// Ask [`Indexer::want`] for a byte range, read it, hand it to [`Indexer::feed`]; repeat until
/// `want` gives `None`.
pub struct Indexer {
    kind: Kind,
    total: u64,
    offset: u64,
    index: Index,
    done: bool,
    gro: GroScan,
}

impl Indexer {
    pub fn new(kind: Kind, total: u64) -> Self {
        Self { kind, total, offset: 0, index: Index::default(), done: total == 0, gro: GroScan::default() }
    }

    /// The next range to read: (start, end).
    pub fn want(&self) -> Option<(u64, u64)> {
        let len = match self.kind {
            Kind::Trr => trr::HEADER_BYTES,
            Kind::Xtc => xtc::HEADER_BYTES,
            Kind::Gro => GRO_CHUNK,
        };
        (!self.done).then(|| (self.offset, self.total.min(self.offset + len)))
    }

    /// Bytes looked at so far, of the file length.
    pub fn progress(&self) -> (u64, u64) {
        (self.offset.min(self.total), self.total)
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<(), String> {
        let Some((start, end)) = self.want() else { return Ok(()) };
        if bytes.len() as u64 != end - start {
            return Err(format!("{} bytes given for a range of {}", bytes.len(), end - start));
        }
        if self.kind == Kind::Gro {
            self.offset = end;
            let done = end == self.total;
            if let Err(e) = self.gro.feed(bytes, start, done, &mut self.index.frames) {
                return self.stop(e);
            }
            return if done { self.finish() } else { Ok(()) };
        }
        let head = match self.kind {
            Kind::Trr => trr::header(bytes).map(|h| (h.frame_len(), h.atoms, h.step, h.time, h.x > 0)),
            _ => xtc::header(bytes).map(|h| (h.frame_len(), h.atoms, h.step, h.time, true)),
        };
        let (len, atoms, step, time, has_x) = match head {
            Ok(h) => h,
            Err(e) => return self.stop(e),
        };
        let stop = start + len;
        if stop > self.total {
            return self.stop(format!("{} bytes missing", stop - self.total));
        }
        if let Some(first) = self.index.frames.first().filter(|f| f.atoms != atoms) {
            return self.stop(format!("{atoms} atoms, the first frame has {}", first.atoms));
        }
        if has_x {
            self.index.frames.push(FrameRef { start, end: stop, atoms, step, time });
        } else {
            self.index.without_coordinates += 1;
        }
        self.offset = stop;
        if self.offset == self.total {
            return self.finish();
        }
        Ok(())
    }

    /// Keep the frames found; an error when there are none.
    fn stop(&mut self, why: String) -> Result<(), String> {
        self.done = true;
        if self.index.frames.is_empty() {
            return Err(why);
        }
        let n = self.index.frames.len() + self.index.without_coordinates;
        self.index.cut = Some(format!("frame {n} at byte {}: {why}", self.index.frames.last().map_or(0, |f| f.end.max(self.offset))));
        Ok(())
    }

    fn finish(&mut self) -> Result<(), String> {
        self.done = true;
        match self.index.frames.is_empty() {
            true => Err("the trajectory holds no frame with coordinates".into()),
            false => Ok(()),
        }
    }

    pub fn into_index(self) -> Result<Index, String> {
        match (self.done, self.index.frames.is_empty()) {
            (true, false) => Ok(self.index),
            (true, true) => Err("the trajectory is empty".into()),
            _ => Err("the file has not been indexed to its end".into()),
        }
    }
}

/// Index a file held in memory.
pub fn index_bytes(kind: Kind, bytes: &[u8]) -> Result<Index, String> {
    let mut ix = Indexer::new(kind, bytes.len() as u64);
    while let Some((a, b)) = ix.want() {
        ix.feed(&bytes[a as usize..b as usize])?;
    }
    ix.into_index()
}

/// Line-by-line scan of a `.gro` text across chunk borders.
#[derive(Default)]
struct GroScan {
    carry: Vec<u8>,
    /// Line number inside the current frame.
    line: usize,
    start: u64,
    atoms: usize,
    step: i64,
    time: f64,
}

impl GroScan {
    fn feed(&mut self, bytes: &[u8], at: u64, last: bool, out: &mut Vec<FrameRef>) -> Result<(), String> {
        let mut from = 0;
        while let Some(n) = bytes[from..].iter().position(|b| *b == b'\n') {
            let end = at + (from + n + 1) as u64;
            self.carry.extend_from_slice(&bytes[from..from + n]);
            from += n + 1;
            self.end_of_line(end, out)?;
        }
        self.carry.extend_from_slice(&bytes[from..]);
        if self.carry.len() > 1 << 16 {
            return Err("GRO line of more than 64 kB".into());
        }
        if last {
            if !self.carry.is_empty() {
                self.end_of_line(at + bytes.len() as u64, out)?;
            }
            if self.line > 0 {
                return Err("GRO frame is truncated".into());
            }
        }
        Ok(())
    }

    fn end_of_line(&mut self, end: u64, out: &mut Vec<FrameRef>) -> Result<(), String> {
        let line = std::mem::take(&mut self.carry);
        match self.line {
            0 if line.iter().all(u8::is_ascii_whitespace) => {
                self.start = end;
                return Ok(());
            }
            0 => (self.step, self.time) = super::gro::title(&String::from_utf8_lossy(&line)),
            1 => {
                let text = String::from_utf8_lossy(&line);
                self.atoms = text.trim().parse().ok().filter(|n| (1..=MAX_ATOMS).contains(n)).ok_or_else(|| format!("invalid atom count {:?}", text.trim()))?;
                if let Some(first) = out.first().filter(|f| f.atoms != self.atoms) {
                    return Err(format!("{} atoms, the first frame has {}", self.atoms, first.atoms));
                }
            }
            n if n == self.atoms + 2 => {
                out.push(FrameRef { start: self.start, end, atoms: self.atoms, step: self.step, time: self.time });
                self.start = end;
                self.line = 0;
                return Ok(());
            }
            _ => {}
        }
        self.line += 1;
        Ok(())
    }
}
