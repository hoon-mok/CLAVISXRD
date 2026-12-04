// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The MMFF94 force field (Halgren, J. Comput. Chem. 17, 490-641, 1996), in the MMFF94 and
//! MMFF94s variants. The rules follow MMFF94 as implemented in RDKit (BSD-3, commit 7b7a8a4e),
//! whose parameter tables are the `data/*.par` files; the Rust is written anew.
//!
//! This part holds the parameter tables, atom typing (aromaticity, rings, numeric types) and
//! formal and partial charges. Hydrogens must be atoms of the structure.

pub mod params;
pub mod typing;

mod arom_types;
mod aromatic;
mod charges;
mod graph;
mod heavy;
mod nitrogen;
mod rings;

pub use graph::Kind;
pub use typing::{type_atoms, MmffTyped};
