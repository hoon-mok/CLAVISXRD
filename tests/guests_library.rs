// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! The built-in guest list with its literature record (`docs/guest-library.md`), and a project
//! molecule under the name of a built-in one.

mod common;

use clavisxrd::io::export::to_json;
use clavisxrd::refine::builder::{build, BuildRequest, GuestRequest};
use clavisxrd::refine::guests::{find_molecule, hypothesis, library, library_info, LibraryEntry, Molecule};
use clavisxrd::refine::model::{check_molecules, shadowed_builtins, Project};
use serde_json::Value;

const RECORD: [&str; 12] = ["formula", "state", "structure", "cage", "help_gas", "tier", "evidence", "reference", "doi", "lattice", "note", "source"];

/// A built-in molecule that has a literature record and more than one atom, by what `library_info`
/// says and not by a name written here.
fn recorded() -> LibraryEntry {
    library_info().into_iter().find(|e| e.structure.is_some() && e.elements.len() > 2).expect("the list has molecules with a record")
}

/// Two atoms under `name`: unlike any built-in molecule of more than two atoms.
fn own(name: &str) -> Molecule {
    Molecule::new(name, vec!["C".into(), "O".into()], vec![[0.0, 0.0, -0.6], [0.0, 0.0, 0.6]]).unwrap()
}

#[test]
fn the_record_comes_with_the_library_and_only_with_it() {
    let (entries, molecules) = (library_info(), library());
    assert_eq!(entries.len(), molecules.len());
    for (e, m) in entries.iter().zip(&molecules) {
        assert_eq!(&e.molecule(), m, "{}: the entry is the molecule of `library()`", e.name);
    }
    // What the file has is what the entry has, key by key; a key the file lacks is absent again
    // when the entry is written.
    let file: Value = serde_json::from_str(&std::fs::read_to_string(common::root().join("fixtures/structures/guests.json")).unwrap()).unwrap();
    let (mut with_record, mut without) = (0, 0);
    for (e, raw) in entries.iter().zip(file["molecules"].as_array().unwrap()) {
        let written = serde_json::to_value(e).unwrap();
        for key in RECORD {
            assert_eq!(written.get(key), raw.get(key), "{}: {key}", e.name);
        }
        match &e.structure {
            Some(_) => with_record += 1,
            None => without += 1,
        }
        if let Some(text) = &e.structure {
            assert!(e.framework().is_some(), "{}: no framework in {text:?}", e.name);
        }
    }
    println!("{} molecules, {with_record} with a record, {without} without", entries.len());
    // Since the literature survey the first eight carry a record as well, so none need be without one.
    assert!(with_record > 0 && with_record + without == entries.len(), "no molecule carries a record");
    assert!(entries.iter().any(|e| e.doi.as_ref().is_some_and(|d| !d.is_empty())) && entries.iter().any(|e| e.help_gas == Some(true)));

    // A key the engine does not know is ignored, an absent one stays absent.
    let e: LibraryEntry = serde_json::from_str(r#"{"name": "X1", "elements": ["Xe"], "xyz": [[0, 0, 0]], "later": {"k": 1}, "structure": "sI and sII"}"#).unwrap();
    assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"name":"X1","elements":["Xe"],"xyz":[[0.0,0.0,0.0]],"structure":"sI and sII"}"#);
    assert_eq!(e.framework(), Some("sI"));
    let named = |text: &str| LibraryEntry { structure: Some(text.into()), ..e.clone() }.framework();
    assert_eq!((named("sII"), named("sI (sII after weeks)"), named("sH"), named("trigonal")), (Some("sII"), Some("sI"), Some("sH"), None));

    // A molecule has no place for the record: one made here or taken from the library is written
    // with its four keys, so a project's own molecules never gain one.
    let m = recorded().molecule();
    let mut keys: Vec<String> = serde_json::to_value(&m).unwrap().as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["elements", "name", "title", "xyz"]);
    assert_eq!(serde_json::to_string(&own("COb")).unwrap(), r#"{"name":"COb","elements":["C","O"],"xyz":[[0.0,0.0,-0.6],[0.0,0.0,0.6]]}"#);
    // An entry read as a molecule, as the page hands one to `place_guest`: the record is dropped.
    let as_molecule: Molecule = serde_json::from_value(serde_json::to_value(recorded()).unwrap()).unwrap();
    assert_eq!(as_molecule, m);
}

/// A project written while a name was free keeps opening when the name becomes a built-in one, is
/// written back byte for byte, and its own molecule is the one that is used.
#[test]
fn a_project_molecule_under_a_built_in_name_opens_and_comes_first() {
    let builtin = recorded();
    let name = builtin.name.as_str();
    let mut p = common::guest_shell();
    p.molecules = vec![own(name), own("COb")];
    let saved = to_json(&p).unwrap();
    let back = Project::from_json(&saved).unwrap();
    println!("{:?}", back.warnings);
    assert_eq!(back.warnings.len(), 1, "one note, for the one shadowed name");
    assert!(back.warnings[0].contains(name) && back.warnings[0].contains("built-in") && back.warnings[0].contains("project's own"), "{:?}", back.warnings);
    assert_eq!(shadowed_builtins(&back.molecules), [name]);
    assert_eq!(back.molecules, p.molecules);
    assert_eq!(to_json(&back).unwrap(), saved, "the project is written back as it was read");
    assert!(!saved.contains("\"structure\"") && !saved.contains("\"doi\""), "no key of the record in a project");

    // By name: the project's own, then a given one, then the built-in one.
    assert_eq!(find_molecule(&back, &[], name).unwrap(), own(name));
    assert_eq!(find_molecule(&back, &[builtin.molecule()], name).unwrap(), own(name));
    assert_eq!(find_molecule(&common::guest_shell(), &[], name).unwrap(), builtin.molecule());
    let mut given = own("COc");
    given.title = "given".into();
    assert_eq!(find_molecule(&back, &[given.clone()], "COc").unwrap(), given);
    assert!(find_molecule(&back, &[], "NoSuchMolecule").is_none());

    // The builder places the project's two atoms, not the built-in molecule, also when the
    // built-in one is handed over beside the request.
    let request = BuildRequest {
        framework: "sH".into(),
        guests: vec![GuestRequest { molecule: name.into(), cage: "LC".into(), theta: 0.9, pose: None, full: false, max_molecules: 1 }],
        ..BuildRequest::default()
    };
    for given in [vec![], vec![builtin.molecule()]] {
        let mut built = back.clone();
        build(&mut built, &request, &given).unwrap();
        let group = &built.cages[0];
        assert_eq!((group.guest.as_deref(), group.atoms.len()), (Some(name), 2), "the project's own {name}");
        // Without the project's molecule the same request gives the built-in one.
        let mut plain = common::guest_shell();
        build(&mut plain, &request, &given).unwrap();
        assert_eq!(plain.cages[0].atoms.len(), builtin.elements.len());
    }

    // Duplicates inside the project stay refused.
    let twice = check_molecules(&[own(name), own(name)]).unwrap_err();
    assert!(twice.contains("molecules[1]") && twice.contains("already"), "{twice}");
}

/// The guest templates look their molecules up by name: a project's own R22 stands for the
/// built-in one there too.
#[test]
fn a_template_takes_the_project_molecule_of_its_name() {
    let mut p = common::guest_shell();
    build(&mut p, &BuildRequest { framework: "sI".into(), ..BuildRequest::default() }, &[]).unwrap();
    let builtin = library().into_iter().find(|m| m.name == "R22").unwrap();
    let mut plain = p.clone();
    hypothesis(&mut plain, "sI", "pure", &library()).unwrap();
    assert_eq!(plain.cages[0].atoms.len(), builtin.elements.len());
    p.molecules.push(own("R22"));
    hypothesis(&mut p, "sI", "pure", &library()).unwrap();
    assert_eq!((p.cages[0].guest.as_deref(), p.cages[0].atoms.len()), (Some("R22"), 2));
}
