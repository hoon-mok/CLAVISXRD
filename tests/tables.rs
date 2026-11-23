// SPDX-License-Identifier: Apache-2.0
//! Generated data tables against the spot values gen_tables.py took from GSAS-II and ACELAB.

mod common;

use clavisxrd::data::{neutron_data::NEUTRON, pseudo_data::PSEUDO, scatter_data::ELEMENTS, spacegroups::SPACE_GROUPS};
use clavisxrd::symmetry::space_group;
use serde_json::Value;

fn tables() -> Value {
    let text = std::fs::read_to_string(common::root().join("fixtures/golden/tables_manifest.json")).expect("tables_manifest.json");
    serde_json::from_str(&text).expect("manifest JSON")
}

fn f0(fa: &[f64; 4], fb: &[f64; 4], fc: f64, sq: f64) -> f64 {
    fa.iter().zip(fb).map(|(a, b)| a * (-b * sq).exp()).sum::<f64>() + fc
}

#[test]
fn tables_counts_match_gsas2() {
    let m = tables();
    let c = &m["counts"];
    assert_eq!(ELEMENTS.len() as u64, c["xray"].as_u64().unwrap());
    assert_eq!(NEUTRON.len() as u64, c["neutron"].as_u64().unwrap());
    assert_eq!(SPACE_GROUPS.len() as u64, c["space_groups"].as_u64().unwrap());
    let mut numbers: Vec<u16> = SPACE_GROUPS.iter().map(|g| g.number).filter(|&n| n > 0).collect();
    numbers.sort();
    numbers.dedup();
    assert_eq!(numbers.len(), 230, "every International Tables number has a setting");
    println!("tables: {} X-ray, {} neutron, {} space-group settings", ELEMENTS.len(), NEUTRON.len(), SPACE_GROUPS.len());
}

#[test]
fn tables_xray_spot_values() {
    for s in tables()["spots"]["f0"].as_array().unwrap() {
        let sym = s["symbol"].as_str().unwrap();
        let e = ELEMENTS.iter().find(|e| e.symbol == sym).unwrap_or_else(|| panic!("{sym} missing"));
        let got = f0(&e.fa, &e.fb, e.fc, s["sq"].as_f64().unwrap());
        assert!((got - s["f0"].as_f64().unwrap()).abs() < 1e-6, "{sym}: f0 {got}");
    }
    for s in tables()["spots"]["fprime"].as_array().unwrap() {
        let sym = s["symbol"].as_str().unwrap();
        let e = clavisxrd::scatter::element(sym).unwrap();
        let (fp, fpp) = e.fprime(s["lambda"].as_f64().unwrap());
        assert!((fp - s["fp"].as_f64().unwrap()).abs() < 1e-6, "{sym}: f' {fp}");
        assert!((fpp - s["fpp"].as_f64().unwrap()).abs() < 1e-6, "{sym}: f'' {fpp}");
    }
}

#[test]
fn tables_neutron_spot_values() {
    for s in tables()["spots"]["neutron"].as_array().unwrap() {
        let key = s["key"].as_str().unwrap();
        let n = NEUTRON.iter().find(|n| n.key == key).unwrap_or_else(|| panic!("{key} missing"));
        assert_eq!(n.resonant, s["resonant"].as_bool().unwrap(), "{key}");
        assert!((n.b_re - s["b_re"].as_f64().unwrap()).abs() < 1e-9, "{key}: b {}", n.b_re);
    }
}

#[test]
fn tables_pseudo_atoms() {
    assert_eq!(PSEUDO.iter().map(|p| p.symbol).collect::<Vec<_>>(), ["Wa", "Gb", "Xa", "Xb", "Xc", "Me"]);
    for s in tables()["spots"]["pseudo_f0"].as_array().unwrap() {
        let sym = s["symbol"].as_str().unwrap();
        let p = PSEUDO.iter().find(|p| p.symbol == sym).unwrap();
        let got = f0(&p.fa, &p.fb, p.fc, s["sq"].as_f64().unwrap());
        assert!((got - s["f0"].as_f64().unwrap()).abs() < 1e-6, "{sym}: f0 {got}");
    }
    let wa = PSEUDO.iter().find(|p| p.symbol == "Wa").unwrap();
    assert!((f0(&wa.fa, &wa.fb, wa.fc, 0.0) - 9.9992).abs() < 1e-3);
    assert!((f0(&wa.fa, &wa.fb, wa.fc, 0.04) - 6.58404).abs() < 1e-4);
    assert_eq!(wa.constituents, &[("H", 2), ("O", 1)]);
}

#[test]
fn tables_space_group_operator_counts() {
    for (sym, count) in tables()["spots"]["ops"].as_object().unwrap() {
        let g = space_group(sym).unwrap_or_else(|| panic!("{sym} not found"));
        assert_eq!(g.symbol, sym);
        assert_eq!(g.full_ops().len() as u64, count.as_u64().unwrap(), "{sym}");
    }
    for (alias, canonical) in [("Pmma", "P m m a"), ("P6_3/mmc", "P 63/m m c"), ("pm-3n", "P m -3 n"), ("Fd-3m", "F d -3 m")] {
        assert_eq!(space_group(alias).map(|g| g.symbol), Some(canonical), "{alias}");
    }
    assert!(space_group("Q 9 9").is_none());
}

#[test]
fn tables_full_ops_reproduce_reference_cifs() {
    // The GSAS-II-exported reference CIFs list their operators; the table must give the same set.
    for (reference, symbol) in [("sI-CH4", "P m -3 n"), ("sII-THF", "F d -3 m"), ("Ih", "P 63/m m c")] {
        let s = common::structure(reference);
        let mut table: Vec<_> = space_group(symbol).unwrap().full_ops();
        assert_eq!(table.len(), s.ops.len(), "{reference}");
        for op in &s.ops {
            let pos = table.iter().position(|t| t.rot == op.rot && t.trans.iter().zip(op.trans).all(|(a, b)| ((a - b) - (a - b).round()).abs() < 1e-6));
            table.swap_remove(pos.unwrap_or_else(|| panic!("{reference}: {op:?} not in table")));
        }
    }
}
