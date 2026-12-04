// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The molecule builder for the page: read, build, edit and optimize bonded molecules, and turn
//! them into guests. Structures cross as `{elements, xyz, bonds: [{a, b, order}], charges?}`.

use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::molecule::edit::{apply, Edit};
use crate::molecule::io::{self, Format};
use crate::molecule::optimize::{optimize, Descent, Options};
use crate::molecule::smiles::{embed_smiles, from_smiles};
use crate::molecule::{angle, dihedral, energy, Structure};
use crate::refine::guests::Molecule;
use crate::wasm::to_js;
use crate::wasm_guests::{fail, molecule, read};

/// Most steps one `mol_optimize` call takes; the page asks for small slices anyway.
const MAX_STEPS: usize = 10_000;

/// A structure handed over by the page, checked before use.
fn structure(v: JsValue) -> Result<Structure, JsError> {
    let mut s: Structure = read("structure", v)?;
    s.validate().map_err(fail)?;
    Ok(s)
}

#[derive(Serialize)]
struct ReadOut {
    structure: Structure,
    title: String,
    /// Bonds were found from the coordinates (no CONECT records, or an XYZ file).
    perceived: bool,
    /// Bond orders that satisfy every valence were found.
    orders_ok: bool,
}

#[derive(Serialize)]
struct Edited {
    structure: Structure,
    /// Indices of the atoms the edit added.
    added: Vec<usize>,
}

/// A molecule from PDB, MOL/SDF or XYZ text; `format` is a file extension (`pdb`, `mol`, `sdf`, `xyz`).
#[wasm_bindgen]
pub fn mol_read(text: &str, format: &str) -> Result<JsValue, JsError> {
    let r = io::read(text, Format::parse(format).map_err(fail)?).map_err(fail)?;
    to_js(&ReadOut { structure: r.structure, title: r.title, perceived: r.perceived, orders_ok: r.orders_ok })
}

/// A molecule from SMILES with hydrogens and a UFF-minimized geometry, as `mol_optimize` returns it.
#[wasm_bindgen]
pub fn mol_from_smiles(smiles: &str) -> Result<JsValue, JsError> {
    to_js(&from_smiles(smiles).map_err(fail)?)
}

/// A molecule from SMILES with hydrogens and a built 3D geometry only (no minimization).
#[wasm_bindgen]
pub fn mol_embed_smiles(smiles: &str) -> Result<JsValue, JsError> {
    to_js(&embed_smiles(smiles).map_err(fail)?)
}

/// File text of a structure in `format` (`pdb`, `mol`, `sdf` or `xyz`).
#[wasm_bindgen]
pub fn mol_write(structure_js: JsValue, format: &str, title: &str) -> Result<String, JsError> {
    let s = structure(structure_js)?;
    Ok(io::write(&s, Format::parse(format).map_err(fail)?, title))
}

/// One edit (`{op: "add_atom" | "add_bonded" | "delete" | "set_element" | "set_charge" |
/// "set_bond" | "add_hydrogens" | "remove_hydrogens", ...}`): `{structure, added}`.
#[wasm_bindgen]
pub fn mol_edit(structure_js: JsValue, op: JsValue) -> Result<JsValue, JsError> {
    let mut s = structure(structure_js)?;
    let edit: Edit = read("edit", op)?;
    let added = apply(&mut s, &edit).map_err(fail)?;
    to_js(&Edited { structure: s, added })
}

/// Minimization in UFF (the default), MMFF94 or MMFF94s: `options` `{max_steps, grad_tol,
/// energy_tol, frozen, force_field}` (all optional; `force_field` is `uff`, `mmff94` or `mmff94s`);
/// returns `{structure, energy, steps, converged, reason, max_gradient, force_field, estimated}`.
/// Calling it again on the returned structure continues the descent.
#[wasm_bindgen]
pub fn mol_optimize(structure_js: JsValue, options: JsValue) -> Result<JsValue, JsError> {
    let s = structure(structure_js)?;
    let mut options: Options = if options.is_undefined() || options.is_null() { Options::default() } else { read("options", options)? };
    options.max_steps = options.max_steps.min(MAX_STEPS);
    to_js(&optimize(&s, &options).map_err(fail)?)
}

/// A minimization the page steps a slice at a time (`run`), so it can draw each slice and see
/// a stop in between. It keeps its L-BFGS memory between slices: the slices walk the path of one
/// `mol_optimize` call with the same options. Call `free()` when done with it.
#[wasm_bindgen]
pub struct MolDescent(Descent);

#[wasm_bindgen]
impl MolDescent {
    /// `options` as for `mol_optimize`; `max_steps` is the budget of the whole descent.
    #[wasm_bindgen(constructor)]
    pub fn new(structure_js: JsValue, options: JsValue) -> Result<MolDescent, JsError> {
        let s = structure(structure_js)?;
        let mut options: Options = if options.is_undefined() || options.is_null() { Options::default() } else { read("options", options)? };
        options.max_steps = options.max_steps.min(MAX_STEPS);
        Ok(MolDescent(Descent::new(&s, &options).map_err(fail)?))
    }

    /// Up to `steps` more steps: `{structure, energy, steps, converged, reason, max_gradient,
    /// force_field, estimated}`, with `steps` counted from the start of the descent.
    pub fn run(&mut self, steps: usize) -> Result<JsValue, JsError> {
        to_js(&self.0.run(steps))
    }

    /// Whether the descent has ended (converged, stalled or out of steps).
    pub fn done(&self) -> bool {
        self.0.done()
    }
}

/// Energy (kcal/mol) of a structure as it stands in `force_field` (`uff`, `mmff94` or `mmff94s`);
/// UFF when left out.
#[wasm_bindgen]
pub fn mol_energy(structure_js: JsValue, force_field: Option<String>) -> Result<f64, JsError> {
    let s = structure(structure_js)?;
    energy(&s, force_field.as_deref().unwrap_or("uff")).map_err(fail)
}

/// Distance (Å) of two atoms, angle (degrees) of three, dihedral (degrees) of four.
#[wasm_bindgen]
pub fn mol_measure(structure_js: JsValue, atoms: Vec<u32>) -> Result<f64, JsError> {
    let s = structure(structure_js)?;
    let a: Vec<usize> = atoms.iter().map(|&i| i as usize).collect();
    if let Some(&bad) = a.iter().find(|&&i| i >= s.len()) {
        return Err(fail(format!("atom {bad} of {}", s.len())));
    }
    match a[..] {
        [i, j] => Ok(s.distance(i, j)),
        [i, j, k] => Ok(angle(&s, i, j, k)),
        [i, j, k, l] => Ok(dihedral(&s, i, j, k, l)),
        _ => Err(fail(format!("measure takes 2, 3 or 4 atoms, not {}", a.len()))),
    }
}

/// A guest (`{name, title, elements, xyz}`) as a bonded structure, bonds found from coordinates.
#[wasm_bindgen]
pub fn mol_from_guest(guest: JsValue) -> Result<JsValue, JsError> {
    let m = molecule(read("molecule", guest)?).map_err(fail)?;
    to_js(&Structure::from_guest(&m))
}

/// The rigid guest of a structure, about its centre of mass: `{name, title, elements, xyz}`.
#[wasm_bindgen]
pub fn mol_to_guest(structure_js: JsValue, name: &str, title: &str) -> Result<JsValue, JsError> {
    let s = structure(structure_js)?;
    let m: Molecule = s.to_guest(name, title).map_err(fail)?;
    to_js(&m)
}
