// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo

//! GSAS-II image-control files (`.imctrl`). Reads the keys of `LoadControls`
//! (`GSASIIfiles.py:1015`) and ignores the others, as GSAS-II does. Where GSAS-II calls `eval`,
//! this reads a Python literal (number, string, bool, None, list, tuple or dict) and nothing else.

use serde_json::{Map, Number, Value};

const TEXT: [&str; 5] = ["type", "calibrant", "binType", "SampleShape", "color"];
const LITERAL: [&str; 26] = [
    "wavelength", "distance", "tilt", "invert_x", "invert_y", "Oblique", "fullIntegrate", "outChannels", "outAzimuths",
    "LRazimuth", "IOtth", "azmthOff", "DetDepth", "calibskip", "pixLimit", "cutoff", "calibdmin", "Flat Bkg", "varyList",
    "setdist", "PolaVal", "SampleAbs", "dark image", "background image", "twoth", "center",
];

pub fn parse_imctrl(text: &str) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (key, val) =
            line.trim().split_once(':').ok_or_else(|| format!("imctrl line {}: no ':' in {:?}", n + 1, line.trim()))?;
        let fail = |e: String| format!("imctrl line {}: {key}: {e}", n + 1);
        let value = if TEXT.contains(&key) {
            Value::String(val.into())
        } else if key == "rotation" {
            float(val).map_err(fail)?
        } else if key == "center" && !val.contains(',') {
            let v: Vec<&str> = val.trim_matches(['[', ']', ' ']).split_whitespace().collect();
            if v.len() < 2 {
                return Err(fail(format!("two numbers expected, got {val:?}")));
            }
            Value::Array(vec![float(v[0]).map_err(fail)?, float(v[1]).map_err(fail)?])
        } else if LITERAL.contains(&key) {
            literal(val).map_err(fail)?
        } else {
            continue;
        };
        out.insert(key.into(), value);
    }
    Ok(out)
}

fn float(s: &str) -> Result<Value, String> {
    let v: f64 = s.trim().parse().map_err(|_| format!("not a number: {s:?}"))?;
    Number::from_f64(v).map(Value::Number).ok_or_else(|| format!("not a finite number: {s:?}"))
}

/// One Python literal; a tuple becomes a JSON array.
fn literal(s: &str) -> Result<Value, String> {
    let mut p = Literal { s: s.as_bytes(), at: 0 };
    let v = p.value(0)?;
    p.space();
    if p.at != p.s.len() {
        return Err(format!("unexpected text at column {} of {s:?}", p.at));
    }
    Ok(v)
}

struct Literal<'a> {
    s: &'a [u8],
    at: usize,
}

impl Literal<'_> {
    fn space(&mut self) {
        while self.s.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.space();
        let hit = self.s.get(self.at) == Some(&c);
        self.at += hit as usize;
        hit
    }

    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > 16 {
            return Err("nested too deeply".into());
        }
        self.space();
        match self.s.get(self.at) {
            Some(b'[') => self.sequence(b']', depth),
            Some(b'(') => self.sequence(b')', depth),
            Some(b'{') => self.dict(depth),
            Some(b'\'' | b'"') => self.string().map(Value::String),
            Some(_) => self.word(),
            None => Err("value missing".into()),
        }
    }

    fn sequence(&mut self, close: u8, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut out = Vec::new();
        while !self.eat(close) {
            out.push(self.value(depth + 1)?);
            if !self.eat(b',') && self.s.get(self.at) != Some(&close) {
                return Err("',' expected in a list".into());
            }
        }
        Ok(Value::Array(out))
    }

    fn dict(&mut self, depth: usize) -> Result<Value, String> {
        self.at += 1;
        let mut out = Map::new();
        while !self.eat(b'}') {
            self.space();
            if !matches!(self.s.get(self.at), Some(b'\'' | b'"')) {
                return Err("dictionary keys must be strings".into());
            }
            let key = self.string()?;
            if !self.eat(b':') {
                return Err(format!("':' expected after {key:?}"));
            }
            let value = self.value(depth + 1)?;
            out.insert(key, value);
            if !self.eat(b',') && self.s.get(self.at) != Some(&b'}') {
                return Err("',' expected in a dictionary".into());
            }
        }
        Ok(Value::Object(out))
    }

    fn string(&mut self) -> Result<String, String> {
        let quote = self.s[self.at];
        self.at += 1;
        let mut out = Vec::new();
        loop {
            match self.s.get(self.at) {
                None => return Err("string not closed".into()),
                Some(&c) if c == quote => break,
                Some(b'\\') => {
                    self.at += 1;
                    match self.s.get(self.at) {
                        Some(&c @ (b'\\' | b'\'' | b'"')) => out.push(c),
                        _ => return Err("unsupported escape in a string".into()),
                    }
                }
                Some(&c) => out.push(c),
            }
            self.at += 1;
        }
        self.at += 1;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn word(&mut self) -> Result<Value, String> {
        let from = self.at;
        while self.s.get(self.at).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-._".contains(c)) {
            self.at += 1;
        }
        let w = String::from_utf8_lossy(&self.s[from..self.at]);
        match w.as_ref() {
            "True" => Ok(Value::Bool(true)),
            "False" => Ok(Value::Bool(false)),
            "None" => Ok(Value::Null),
            _ => match w.parse::<i64>() {
                Ok(i) => Ok(Value::from(i)),
                Err(_) if w.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c)) => float(&w),
                Err(_) => Err(format!("not a plain value: {:?}", String::from_utf8_lossy(&self.s[from..]))),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::testdata::local;
    use serde_json::json;

    #[test]
    fn reads_plain_values() {
        let m = parse_imctrl(
            "#comment\ntype:PWDR\nwavelength:0.65303\ncenter:[ 112.5 172.25 ]\ntilt:-1e-2\nrotation:-64.89\n\
             PolaVal:(0.981, False)\nvaryList:{'dist': True, \"det-X\": None}\ndark image:['', -1.0]\npixelSize:[78, 78]\n",
        )
        .unwrap();
        assert_eq!(
            Value::Object(m),
            json!({"type": "PWDR", "wavelength": 0.65303, "center": [112.5, 172.25], "tilt": -0.01, "rotation": -64.89,
                   "PolaVal": [0.981, false], "varyList": {"dist": true, "det-X": null}, "dark image": ["", -1.0]})
        );
    }

    #[test]
    fn expressions_are_refused() {
        for bad in ["distance:__import__('os')", "tilt:2*3", "IOtth:[1.0, abs(2)]", "distance:", "tilt:nan", "IOtth:[1 2]", "distance"] {
            let e = parse_imctrl(bad).unwrap_err();
            assert!(e.starts_with("imctrl line 1"), "{bad}: {e}");
        }
        assert!(parse_imctrl(&format!("IOtth:{}", "[".repeat(100_000))).is_err());
    }

    #[test]
    fn lab_controls_match_gsas() {
        for (rel, data, want) in local("imctrl") {
            let got = parse_imctrl(std::str::from_utf8(&data).unwrap()).unwrap();
            assert_eq!(Value::Object(got), want, "{rel}");
        }
    }
}
