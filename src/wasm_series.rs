// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Series, the phase builder, the site table and the width curve of an instrument profile for the
//! page. Projects go in and come back as JSON text.

use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::io::export;
use crate::refine::builder::{self, BuildRequest};
use crate::refine::guests::Molecule;
use crate::refine::irf;
use crate::refine::model::Project;
use crate::refine::series::{Frame, SeriesOptions};
use crate::refine::series_session;
use crate::refine::session::Event;
use crate::refine::sites::{self, SiteChange, SiteRow};
use crate::wasm::to_js;
use crate::wasm_guests::{fail, molecule, read};

fn frames(v: JsValue) -> Result<Vec<Frame>, JsError> {
    read("patterns", v)
}

/// Keep a series of `patterns` (`[{name, time?, x, y, sigma?}]`) on the project of `template_json`.
/// `options`: `{routine: "quantify" | "structure", carry: "template" | "previous", options, keep_projects}`.
#[wasm_bindgen]
pub fn series_create(template_json: &str, patterns: JsValue, options: JsValue) -> Result<u32, JsError> {
    let options: SeriesOptions = if options.is_undefined() || options.is_null() { SeriesOptions::default() } else { read("options", options)? };
    series_session::create(template_json, frames(patterns)?, options).map_err(fail)
}

/// Keep a series that goes on from `state_json` (`series_state`), with the template and patterns it was started with.
#[wasm_bindgen]
pub fn series_resume(state_json: &str, template_json: &str, patterns: JsValue) -> Result<u32, JsError> {
    series_session::resume(state_json, template_json, frames(patterns)?).map_err(fail)
}

/// Refine the next pattern; returns `{row?, result?, done, of, finished}`. `progress` gets the fit
/// events of the routine and may call `series_cancel`, which stops inside the pattern without a row.
#[wasm_bindgen]
pub fn series_run(handle: u32, progress: Option<js_sys::Function>) -> Result<JsValue, JsError> {
    let mut on_event = |e: Event| -> Result<(), String> {
        let Some(f) = &progress else { return Ok(()) };
        let event = serde_wasm_bindgen::to_value(&e).map_err(|e| e.to_string())?;
        f.call1(&JsValue::NULL, &event).map(drop).map_err(|e| format!("progress callback: {e:?}"))
    };
    to_js(&series_session::advance(handle, &mut on_event).map_err(fail)?)
}

#[wasm_bindgen]
pub fn series_cancel(handle: u32) -> Result<(), JsError> {
    series_session::cancel(handle).map_err(fail)
}

/// Write the seconds pattern `index` (from 0) took into its row.
#[wasm_bindgen]
pub fn series_stamp(handle: u32, index: u32, seconds: f64) -> Result<(), JsError> {
    series_session::stamp(handle, index as usize, seconds).map_err(fail)
}

/// The state of a series as JSON text, for `series_resume`.
#[wasm_bindgen]
pub fn series_state(handle: u32) -> Result<String, JsError> {
    series_session::state(handle).map_err(fail)
}

/// The summary of a series as CSV, one row per finished pattern.
#[wasm_bindgen]
pub fn series_csv(handle: u32) -> Result<String, JsError> {
    series_session::csv(handle).map_err(fail)
}

/// Forget a series: its patterns leave the module's memory. A running series is refused.
#[wasm_bindgen]
pub fn series_free(handle: u32) -> Result<(), JsError> {
    series_session::free(handle).map_err(fail)
}

/// Project JSON with a new hydrate phase. `request`: `{framework, name?, cell?, guests: [{molecule,
/// cage, theta, pose?, full?, max_molecules?}], hypothesis?}`; by name the project's own molecules
/// come first, then `molecules`, then the built-in ones.
#[wasm_bindgen]
pub fn build_structure(project_json: &str, request: JsValue, molecules: JsValue) -> Result<String, JsError> {
    let request: BuildRequest = read("request", request)?;
    let given: Vec<Molecule> = if molecules.is_undefined() || molecules.is_null() { Vec::new() } else { read("molecules", molecules)? };
    let given = given.into_iter().map(molecule).collect::<Result<Vec<_>, _>>().map_err(fail)?;
    let mut project = Project::from_json(project_json).map_err(fail)?;
    builder::build(&mut project, &request, &given).map_err(fail)?;
    export::to_json(&project).map_err(fail)
}

#[derive(Serialize)]
struct SiteReport {
    rows: Vec<SiteRow>,
    /// Atoms whose site differs from the one in `before_json`.
    changes: Vec<SiteChange>,
}

/// `{rows, changes}`: the site table of `phase`, and what differs from `before_json` when given.
#[wasm_bindgen]
pub fn site_report(project_json: &str, phase: &str, before_json: Option<String>) -> Result<JsValue, JsError> {
    let project = Project::from_json(project_json).map_err(fail)?;
    let changes = match before_json {
        Some(before) => sites::site_changes(&Project::from_json(&before).map_err(fail)?, &project, phase).map_err(fail)?,
        None => Vec::new(),
    };
    to_js(&SiteReport { rows: sites::site_table(&project, phase).map_err(fail)?, changes })
}

/// `[[2θ, FWHM]]` (degrees) of the instrument profile at `points` positions over the limits.
#[wasm_bindgen]
pub fn profile_widths(project_json: &str, points: u32) -> Result<JsValue, JsError> {
    let project = Project::from_json(project_json).map_err(fail)?;
    if project.phases.is_empty() || !(2..=2000).contains(&points) {
        return Err(fail("the width curve needs a phase and 2 to 2000 points".into()));
    }
    to_js(&irf::fwhm_curve(&project, points as usize))
}
