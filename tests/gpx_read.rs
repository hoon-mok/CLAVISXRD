// SPDX-License-Identifier: Apache-2.0
//! GSAS-II projects against what GSAS-II 5.10.3 reads from them (fixtures from
//! tools/golden/make_golden_gpx.py). Local files are skipped when absent.

mod common;

use clavisxrd::io::gpx::read_gpx;
use clavisxrd::io::pickle;
use clavisxrd::refine::model::Project;
use common::root;
use serde_json::{json, Value};

fn golden(name: &str) -> Value {
    let path = root().join("fixtures/golden/gpx").join(name);
    serde_json::from_str(&std::fs::read_to_string(&path).expect(name)).unwrap()
}

/// The bytes of a case; members of a zip come through `unzip -p`.
fn bytes(case: &Value) -> Option<Vec<u8>> {
    let gpx = case["gpx"].as_str().unwrap();
    let path = if case["local_only"] == true { root().join(gpx) } else { root().join("fixtures/golden/gpx").join(gpx) };
    if !path.is_file() {
        println!("skipped: {} not present", path.display());
        return None;
    }
    let Some(member) = case["member"].as_str() else { return Some(std::fs::read(path).unwrap()) };
    let out = std::process::Command::new("unzip").arg("-p").arg(&path).arg(member.replace('[', "\\[")).output();
    match out {
        Ok(o) if o.status.success() => Some(o.stdout),
        _ => {
            println!("skipped: unzip cannot read {member}");
            None
        }
    }
}

/// Every field of `want` is in `got`, numbers within 1e-12.
fn same(got: &Value, want: &Value, at: &str, n: &mut usize) {
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => {
            for (k, v) in w {
                same(g.get(k).unwrap_or(&Value::Null), v, &format!("{at}/{k}"), n);
            }
        }
        (Value::Array(g), Value::Array(w)) => {
            assert_eq!(g.len(), w.len(), "{at}: length");
            for (i, (g, w)) in g.iter().zip(w).enumerate() {
                same(g, w, &format!("{at}/{i}"), n);
            }
        }
        (Value::Number(g), Value::Number(w)) => {
            let (g, w) = (g.as_f64().unwrap(), w.as_f64().unwrap());
            assert!((g - w).abs() <= 1e-12 * w.abs().max(1.0), "{at}: {g} instead of {w}");
            *n += 1;
        }
        _ => {
            assert_eq!(got, want, "{at}");
            *n += 1;
        }
    }
}

fn fnv(columns: [&[f64]; 2]) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in columns.iter().flat_map(|c| c.iter()).flat_map(|v| v.to_le_bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn sorted(v: &Value) -> Vec<String> {
    let mut s: Vec<String> = v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    s.sort();
    s
}

#[test]
fn every_field_matches_gsas() {
    for case in golden("manifest.json")["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        let Some(data) = bytes(case) else { continue };
        let want = golden(&format!("{name}.json"));
        let out = read_gpx(&data, case["histogram"].as_str()).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = serde_json::to_value(&out.project).unwrap();
        let mut n = 0;
        assert_eq!(json!(out.histograms), want["histograms"], "{name}: histograms");
        assert_eq!(sorted(&json!(out.project.refine)), sorted(&want["refine"]), "{name}: refine flags");
        n += out.project.refine.len();
        same(&json!(got["phases"].as_array().unwrap().len()), &json!(want["phases"].as_array().unwrap().len()), name, &mut n);
        for (g, w) in got["phases"].as_array().unwrap().iter().zip(want["phases"].as_array().unwrap()) {
            let mut g = g.clone();
            if g.get("bodies").is_none() {
                g["bodies"] = json!([]);
            }
            same(&g, w, &format!("{name}/{}", w["name"]), &mut n);
        }
        same(&got["constraints"], &want["constraints"], &format!("{name}/constraints"), &mut n);
        same(got.get("last_fit").unwrap_or(&Value::Null), &want["last_fit"], &format!("{name}/last_fit"), &mut n);
        if want["histogram"].is_null() {
            assert!(got["histogram"]["data"].get("points").is_none());
        } else {
            let mut h = want["histogram"].clone();
            let points = h.as_object_mut().unwrap().remove("points").unwrap();
            same(&got["histogram"], &h, &format!("{name}/histogram"), &mut n);
            let p = out.project.histogram.data.points.as_ref().unwrap();
            let w: Vec<f64> = p.sigma.as_ref().unwrap().iter().map(|s| 1.0 / (s * s)).collect();
            assert_eq!(p.two_theta.len() as u64, points["n"].as_u64().unwrap(), "{name}: points");
            assert_eq!(fnv([&p.two_theta, &p.intensity]), points["fnv_xy"].as_str().unwrap(), "{name}: x and y");
            let wyy: f64 = w.iter().zip(&p.intensity).map(|(w, y)| w * y * y).sum();
            for (got, want) in [w.iter().sum::<f64>(), wyy].iter().zip([2, 3].map(|k| points["sum"][k].as_f64().unwrap())) {
                assert!(((got - want) / want).abs() < 1e-12, "{name}: weights {got} instead of {want}");
            }
            if let Some(all) = points["w"].as_array() {
                for (got, want) in w.iter().zip(all) {
                    assert!((got / want.as_f64().unwrap() - 1.0).abs() < 1e-12, "{name}: weight");
                }
            }
            n += 2 * p.two_theta.len() + 2;
        }
        println!("{name}: {n} values match; {} warnings {:?}", out.warnings.len(), out.warnings);
    }
}

#[test]
fn the_synthetic_project_can_be_fitted() {
    let data = std::fs::read(root().join("fixtures/golden/gpx/syn.gpx")).unwrap();
    let out = read_gpx(&data, None).unwrap();
    let text = serde_json::to_string(&out.project).unwrap();
    // Reading places the rigid-body atoms on their body; from then on nothing moves.
    let once = serde_json::to_string(&Project::from_json(&text).unwrap()).unwrap();
    let twice = serde_json::to_string(&Project::from_json(&once).unwrap()).unwrap();
    assert!(once == twice);
    let handle = clavisxrd::refine::session::create(&text).unwrap();
    assert!(handle > 0);
    assert!(read_gpx(&data, Some("PWDR nope")).unwrap_err().contains("PWDR nope"));
}

#[test]
fn malicious_projects_are_refused() {
    for (text, named) in [
        (&b"\x80\x02cos\nsystem\nq\x00X\x04\x00\x00\x00trueq\x01\x85q\x02Rq\x03."[..], "os.system"),
        (b"cbuiltins\neval\n(S'1+1'\ntR.", "builtins.eval"),
        (b"\x80\x02c__builtin__\nexec\nX\x01\x00\x00\x00x\x85R.", "__builtin__.exec"),
        (b"csubprocess\nPopen\n(S'id'\ntR.", "subprocess.Popen"),
        (b"cnumpy\nfromfile\n(S'x'\ntR.", "numpy.fromfile"),
    ] {
        let want = format!("pickle global not allowed: {named}");
        assert_eq!(read_gpx(text, None).unwrap_err(), want);
        // Behind good blocks, as in a tampered file.
        let mut file = std::fs::read(root().join("fixtures/golden/gpx/syn.gpx")).unwrap();
        file.extend_from_slice(text);
        assert_eq!(read_gpx(&file, None).unwrap_err(), want);
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let ops = b"().02N\x88\x89IJKLM\x8a\x8bFGSTUVX])}ltd\x85\x86\x87aesupqrghjciR\x81b\x80\x82PQo";
    let file = std::fs::read(root().join("fixtures/golden/gpx/syn.gpx")).unwrap();
    let mut errors = 0;
    for k in 0..1000 {
        let n = (next() % 400) as usize;
        let random: Vec<u8> =
            (0..n).map(|_| if k % 2 == 0 { next() as u8 } else { ops[(next() % ops.len() as u64) as usize] }).collect();
        errors += read_gpx(&random, None).is_err() as usize;
        let _ = pickle::load(&random, &mut 0);
        // A real file with some bytes changed, cut short every third time.
        let mut bad = file.clone();
        for _ in 0..1 + next() % 8 {
            let at = (next() % bad.len() as u64) as usize;
            bad[at] = next() as u8;
        }
        if k % 3 == 0 {
            bad.truncate((next() % file.len() as u64) as usize);
        }
        let _ = read_gpx(&bad, None);
    }
    assert!(errors > 990, "{errors}");
}
