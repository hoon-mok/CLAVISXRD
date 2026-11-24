// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! GROMACS trajectories: frame index by byte range, then one frame at a time, so a file never has
//! to be in memory whole.

pub mod gro;
pub mod index;
pub mod topo;
pub mod tpr;
pub mod trr;
pub mod xtc;

pub use index::{FrameRef, Index, Indexer};

/// Most atoms accepted in one frame.
pub const MAX_ATOMS: usize = 5_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Trr,
    Xtc,
    Gro,
}

impl Kind {
    /// By file extension.
    pub fn from_name(name: &str) -> Result<Self, String> {
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "trr" => Ok(Kind::Trr),
            "xtc" => Ok(Kind::Xtc),
            "gro" => Ok(Kind::Gro),
            _ => Err(format!("{name}: a .trr, .xtc or .gro trajectory is expected")),
        }
    }
}

/// One frame, in nm as GROMACS writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub step: i64,
    /// ps
    pub time: f64,
    /// Box vectors as rows.
    pub cell: [[f64; 3]; 3],
    pub x: Vec<[f32; 3]>,
}

/// Decode the bytes of one frame (`Index` gives their range).
pub fn decode(kind: Kind, bytes: &[u8]) -> Result<Frame, String> {
    match kind {
        Kind::Trr => trr::decode(bytes),
        Kind::Xtc => xtc::decode(bytes),
        Kind::Gro => gro::decode(bytes),
    }
}

/// Big-endian (XDR) reads with a bounds check.
pub(crate) struct Xdr<'a> {
    pub bytes: &'a [u8],
    pub pos: usize,
}

impl<'a> Xdr<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.bytes.get(self.pos..self.pos.checked_add(n)?)?;
        self.pos += n;
        Some(s)
    }

    pub fn i32(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    pub fn f32(&mut self) -> Option<f32> {
        Some(f32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A 4- or 8-byte real.
    pub fn real(&mut self, size: usize) -> Option<f64> {
        match size {
            4 => self.f32().map(f64::from),
            _ => Some(f64::from_be_bytes(self.take(8)?.try_into().ok()?)),
        }
    }

    /// Nine reals, box vectors as rows.
    pub fn cell(&mut self, size: usize) -> Option<[[f64; 3]; 3]> {
        let mut m = [[0.0; 3]; 3];
        for v in m.iter_mut().flatten() {
            *v = self.real(size)?;
        }
        Some(m)
    }
}

/// Path of a file of EtOH60 replicate 1, when `CLAVISXRD_ETOH60` names the lab package.
#[cfg(test)]
pub(crate) fn etoh60(name: &str) -> Option<std::path::PathBuf> {
    let Ok(dir) = std::env::var("CLAVISXRD_ETOH60") else {
        println!("skipped: CLAVISXRD_ETOH60 not set");
        return None;
    };
    let run = "1_Center_off_guest_refine/MD_XRD_EtOH60_raw_trajectories/MD/Ethanol_SC_0.7/CO2_0.4_Et_0.6_SC0.7_TIP4P_ice";
    Some(std::path::Path::new(&dir).join(run).join(name))
}

/// The finite-value check every decoder ends with.
pub(crate) fn checked(f: Frame, what: &str) -> Result<Frame, String> {
    if !f.x.iter().flatten().all(|v| v.is_finite()) || !f.cell.iter().flatten().all(|v| v.is_finite()) {
        return Err(format!("{what}: coordinates or box are not finite (step {})", f.step));
    }
    Ok(f)
}
