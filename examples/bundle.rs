// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! Files for `tools/golden/check_bundle.py`.
//!
//! `bundle export <project.json> <out dir>` writes `bundle.zip` and `fit.csv`;
//! `bundle read <file.gpx> <out.json>` writes the project read from a `.gpx` file.

use std::fs;
use std::path::Path;

use clavisxrd::io::{export, gpx};
use clavisxrd::refine::model::Project;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let io = |e: std::io::Error| e.to_string();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["export", project, out] => {
            let project = Project::from_json(&fs::read_to_string(project).map_err(io)?)?;
            let out = Path::new(out);
            fs::write(out.join("bundle.zip"), export::bundle(&project)?).map_err(io)?;
            fs::write(out.join("fit.csv"), export::csv(&project)?).map_err(io)
        }
        ["read", file, out] => {
            let project = gpx::read_gpx(&fs::read(file).map_err(io)?, None)?.project;
            fs::write(out, export::to_json(&project)?).map_err(io)
        }
        _ => Err("usage: bundle export <project.json> <out dir> | bundle read <file.gpx> <out.json>".into()),
    }
}
