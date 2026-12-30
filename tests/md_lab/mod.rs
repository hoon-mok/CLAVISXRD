// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The lab's EtOH60 package, when `CLAVISXRD_ETOH60` names its `collaboration` folder.
#![allow(dead_code)]

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use clavisxrd::io::gpx::read_gpx;
use clavisxrd::md_thermal::Reference;
use clavisxrd::refine::model::{CageGroup, Project};
use clavisxrd::traj::{decode, Frame, Indexer, Kind};

pub struct Lab(PathBuf);

pub fn etoh60() -> Option<Lab> {
    match std::env::var("CLAVISXRD_ETOH60") {
        Ok(dir) => Some(Lab(dir.into())),
        Err(_) => {
            println!("skipped: CLAVISXRD_ETOH60 not set");
            None
        }
    }
}

pub fn goldens() -> serde_json::Value {
    let path = format!("{}/fixtures/golden/md_thermal/goldens.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

impl Lab {
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn run(&self, replicate: usize, file: &str) -> PathBuf {
        let folder = ["Ethanol_SC_0.7", "Ethanol_SC_0.7_2", "Ethanol_SC_0.7_3"][replicate];
        self.0
            .join("1_Center_off_guest_refine/MD_XRD_EtOH60_raw_trajectories/MD")
            .join(folder)
            .join("CO2_0.4_Et_0.6_SC0.7_TIP4P_ice")
            .join(file)
    }

    pub fn gpx(&self, name: &str) -> Project {
        read_gpx(&std::fs::read(self.0.join(name)).unwrap(), None).unwrap().project
    }

    /// A model of `1_Center_off_guest_refine/MD_XRD_EtOH60`.
    pub fn project(&self, name: &str) -> Project {
        self.gpx(&format!("1_Center_off_guest_refine/MD_XRD_EtOH60/{name}"))
    }

    /// The guest molecules of the lab's model, by atom label.
    pub fn groups(&self, project: &Project) -> Vec<CageGroup> {
        let phase = project.phases.iter().find(|p| p.name.starts_with("sI")).unwrap();
        [("SC", "11 12 13"), ("LC", "14 15 16"), ("LC EtOH", "17 18 19 20 21 22 23 24 25")]
            .into_iter()
            .map(|(cage, numbers)| CageGroup {
                phase: phase.name.clone(),
                cage: cage.into(),
                guest: None,
                atoms: numbers
                    .split(' ')
                    .map(|n| phase.atoms.iter().find(|a| a.label.starts_with("Rb") && a.label.ends_with(n)).unwrap().label.clone())
                    .collect(),
                cages_per_cell: if cage == "SC" { 2.0 } else { 6.0 },
                full: false,
                max_molecules: 1,
            })
            .collect()
    }

    pub fn reference(&self, project: &Project) -> Reference {
        let phase = project.phases.iter().find(|p| p.name.starts_with("sI")).unwrap();
        Reference::new(phase, &self.groups(project), None).unwrap()
    }

    /// Frames of `prod.trr` whose time `wants`, one at a time.
    pub fn frames(&self, replicate: usize, mut wants: impl FnMut(f64) -> bool, mut each: impl FnMut(Frame)) {
        let mut file = std::fs::File::open(self.run(replicate, "prod.trr")).unwrap();
        let mut read = |a: u64, b: u64| {
            let mut bytes = vec![0; (b - a) as usize];
            file.seek(SeekFrom::Start(a)).unwrap();
            file.read_exact(&mut bytes).unwrap();
            bytes
        };
        let total = std::fs::metadata(self.run(replicate, "prod.trr")).unwrap().len();
        let mut ix = Indexer::new(Kind::Trr, total);
        while let Some((a, b)) = ix.want() {
            ix.feed(&read(a, b)).unwrap();
        }
        for f in ix.into_index().unwrap().frames {
            if wants(f.time) {
                each(decode(Kind::Trr, &read(f.start, f.end)).unwrap());
            }
        }
    }
}
