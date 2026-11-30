// SPDX-License-Identifier: Apache-2.0
//! Counters and clocks of the refinement core for `examples/core_profile.rs`. Without the
//! `profile` feature every call here is empty, so the shipped engine carries none of it.

/// What is counted. A span of an outer part contains the spans of the parts it calls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// One least-squares call, everything in it.
    Refine,
    /// Building the Jacobian, the numerical columns included.
    Jacobian,
    /// The products of the normal equations after the Jacobian.
    Normal,
    /// One whole pattern calculation (`Forward::evaluate`).
    Evaluate,
    /// |F|² of one phase computed anew (a cache miss).
    FSquared,
    /// The profiles of one phase's reflections added to the pattern.
    Place,
    /// The background of one pattern calculation.
    Background,
    /// Numerical columns by kind of value: two pattern calculations each.
    NumPos,
    NumFrac,
    NumUiso,
    NumUij,
    NumCell,
    NumInst,
    NumSample,
    NumBkPk,
    NumBody,
}

pub const PARTS: [Part; 16] = [
    Part::Refine,
    Part::Jacobian,
    Part::Normal,
    Part::Evaluate,
    Part::FSquared,
    Part::Place,
    Part::Background,
    Part::NumPos,
    Part::NumFrac,
    Part::NumUiso,
    Part::NumUij,
    Part::NumCell,
    Part::NumInst,
    Part::NumSample,
    Part::NumBkPk,
    Part::NumBody,
];

#[cfg(feature = "profile")]
mod on {
    use super::{Part, PARTS};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Instant;

    static CALLS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
    static NANOS: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];

    pub struct Span(usize, Instant);

    impl Drop for Span {
        fn drop(&mut self) {
            CALLS[self.0].fetch_add(1, Relaxed);
            NANOS[self.0].fetch_add(self.1.elapsed().as_nanos() as u64, Relaxed);
        }
    }

    pub fn span(part: Part) -> Span {
        Span(PARTS.iter().position(|p| *p == part).expect("listed"), Instant::now())
    }

    /// Calls and seconds of every part since the last call, which it also clears.
    pub fn take() -> Vec<(Part, u64, f64)> {
        PARTS.iter().enumerate().map(|(i, p)| (*p, CALLS[i].swap(0, Relaxed), NANOS[i].swap(0, Relaxed) as f64 * 1e-9)).collect()
    }
}

#[cfg(feature = "profile")]
pub use on::{span, take, Span};

#[cfg(not(feature = "profile"))]
pub struct Span;

#[cfg(not(feature = "profile"))]
#[inline(always)]
pub fn span(_part: Part) -> Span {
    Span
}
