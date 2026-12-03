// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The tree layout, the rules that make refine flags and constraints into parameter names and the
// rigid-body placement follow GSAS-II 5.10.3 (`GSASIIstrIO.IndexGPX`, `GetUsedHistogramsAndPhases`,
// `GetPhaseData`, `GetHistogramPhaseData`, `GetHistogramData`; `GSASIIobj.G2VarObj`;
// `GSASIImapvars.ProcessConstraints`; `GSASIImath.UpdateRBXYZ`; UChicago Argonne, LLC, see NOTICE).

//! Reader for GSAS-II projects (`.gpx`): one powder histogram and the phases that use it.

use std::collections::HashMap;

use serde::Serialize;

use crate::cell::Cell;
use crate::io::pickle::{load, Node, Pickle};
use crate::refine::model::{
    laue_ties, Absorption, Atom, Background, BackgroundPeak, Broadening, Constraint, DataRef, Displacement, Histogram, InstrumentParams,
    LastFit, Phase, Points, Project, RefinedValue, SCHEMA,
};
use crate::refine::params::{site_basis, Inst, ParamId};
use crate::refine::rigid::RigidBody;
use crate::scatter::Species;
use crate::symmetry::{expand_site, space_group};
use crate::tof::TofInstrument;

/// What a `.gpx` file gives.
#[derive(Debug, Serialize)]
pub struct Gpx {
    /// Without a powder histogram in the file, its instrument, background and limits are empty.
    pub project: Project,
    /// Names of all powder histograms in the file.
    pub histograms: Vec<String>,
    /// What the project model does not hold.
    pub warnings: Vec<String>,
}

/// One entry of the GSAS-II tree: its own data and its children by name.
struct Entry<'a> {
    name: &'a str,
    data: Node<'a>,
    children: Vec<(&'a str, Node<'a>)>,
}

impl<'a> Entry<'a> {
    fn child(&self, name: &str) -> Option<Node<'a>> {
        self.children.iter().rev().find(|c| c.0 == name).map(|c| c.1)
    }
}

fn entry(p: &Pickle) -> Option<Entry<'_>> {
    let mut rows = p.root().items().into_iter().map(|row| Some((row.at(0)?.str()?, row.at(1)?)));
    let (name, data) = rows.next()??;
    Some(Entry { name, data, children: rows.collect::<Option<_>>()? })
}

/// A value along a path of keys and indices, with the path named when it is missing.
fn at<'a>(mut n: Node<'a>, what: &str, path: &[Key]) -> Result<Node<'a>, String> {
    for (k, key) in path.iter().enumerate() {
        let next = match key {
            Key::S(s) => n.get(s),
            Key::I(i) => n.at(*i),
        };
        n = next.ok_or_else(|| format!("gpx: {what}: {} missing", path[..=k].iter().map(|p| p.show()).collect::<Vec<_>>().join(" / ")))?;
    }
    Ok(n)
}

#[derive(Clone, Copy)]
enum Key {
    S(&'static str),
    I(usize),
}
use Key::{I, S};

impl Key {
    fn show(&self) -> String {
        match self {
            S(s) => s.to_string(),
            I(i) => i.to_string(),
        }
    }
}

fn num(n: Node, what: &str, path: &[Key]) -> Result<f64, String> {
    at(n, what, path)?.f64().ok_or_else(|| format!("gpx: {what}: {} is not a number", path.iter().map(Key::show).collect::<Vec<_>>().join(" / ")))
}

fn text<'a>(n: Node<'a>, what: &str, path: &[Key]) -> Result<&'a str, String> {
    at(n, what, path)?.str().ok_or_else(|| format!("gpx: {what}: {} is not text", path.iter().map(Key::show).collect::<Vec<_>>().join(" / ")))
}

fn index(n: Node, what: &str) -> Result<usize, String> {
    n.int().and_then(|v| usize::try_from(v).ok()).ok_or_else(|| format!("gpx: {what} is not an index"))
}

fn three(v: Option<Vec<f64>>, what: &str) -> Result<[f64; 3], String> {
    v.and_then(|v| v.try_into().ok()).ok_or_else(|| format!("gpx: {what}: three numbers expected"))
}

/// Random ids of the phases, atoms and residue bodies that the constraints refer to.
#[derive(Default)]
struct Ids {
    histogram: Option<i128>,
    phases: HashMap<i128, usize>,
    atoms: Vec<HashMap<i128, usize>>,
    /// Residue body of the file to body of the project, per phase.
    bodies: Vec<Vec<Option<usize>>>,
}

impl Ids {
    /// The parameter a `G2VarObj` stands for; `None` when it refers to something that is not here.
    fn name(&self, v: Node) -> Option<Result<ParamId, String>> {
        if let Some(s) = v.str() {
            return Some(ParamId::parse(s));
        }
        let part = |key: &str| v.get(key);
        let (phase, p) = match part("phase") {
            Some(n) if !n.is_none() => {
                let p = *self.phases.get(&n.int()?)?;
                (p.to_string(), Some(p))
            }
            _ => (String::new(), None),
        };
        let histogram = match part("histogram") {
            Some(n) if n.is_none() => "",
            None => "",
            Some(n) if n.int().is_some() && n.int() == self.histogram => "0",
            Some(_) => return None,
        };
        let name = part("name")?.str()?;
        let mut full = format!("{phase}:{histogram}:{name}");
        match part("atom") {
            Some(n) if n.int().is_some_and(|i| i != 0) => full += &format!(":{}", self.atoms.get(p?)?.get(&n.int()?)?),
            Some(n) if n.str().is_some() => {
                let body = n.str()?.split(':').next().and_then(|b| b.parse::<usize>().ok());
                match body {
                    Some(b) if name.starts_with("RBRP") => full += &format!(":{}", (*self.bodies.get(p?)?.get(b)?)?),
                    _ => full += &format!(":{}", n.str()?),
                }
            }
            _ => {}
        }
        Some(ParamId::parse(&full))
    }
}

struct Reader<'a> {
    entries: Vec<Entry<'a>>,
    ids: Ids,
    phases: Vec<Phase>,
    refine: Vec<ParamId>,
    warnings: Vec<String>,
}

impl<'a> Reader<'a> {
    fn entry(&self, name: &str) -> Option<&Entry<'a>> {
        self.entries.iter().rev().find(|e| e.name == name)
    }

    fn warn(&mut self, text: String) {
        if !self.warnings.contains(&text) {
            self.warnings.push(text);
        }
    }

    fn flag_lost(&mut self, name: &str) {
        self.warn(format!("refine flag of {name} left out"));
    }

    fn instrument(&mut self, inst: Node) -> Result<InstrumentParams, String> {
        let what = "Instrument Parameters";
        let value = |key: &'static str| num(inst, what, &[S(key), I(1)]);
        let or_zero = |key: &'static str| if inst.get(key).is_some() { value(key) } else { Ok(0.0) };
        let kind = text(inst, what, &[S("Type"), I(0)])?.to_string();
        let mut out = InstrumentParams::empty(&kind);
        if kind.starts_with("PNT") {
            out.tof = Some(TofInstrument {
                flt_path: value("fltPath")?,
                two_theta: value("2-theta")?,
                dif_c: value("difC")?,
                dif_a: or_zero("difA")?,
                dif_b: or_zero("difB")?,
                zero: or_zero("Zero")?,
                alpha: value("alpha")?,
                beta_0: value("beta-0")?,
                beta_1: value("beta-1")?,
                beta_q: or_zero("beta-q")?,
                sig_0: or_zero("sig-0")?,
                sig_1: value("sig-1")?,
                sig_2: or_zero("sig-2")?,
                sig_q: or_zero("sig-q")?,
                x: or_zero("X")?,
                y: or_zero("Y")?,
                z: or_zero("Z")?,
            });
        } else if kind == "PXC" || kind == "PNC" {
            if inst.get("Lam1").is_some() {
                out.lam = value("Lam1")?;
                out.lam2 = Some(value("Lam2")?);
                out.i2_i1 = Some(value("I(L2)/I(L1)")?);
            } else {
                out.lam = value("Lam")?;
            }
            out.polariz = or_zero("Polariz.")?;
            out.zero = or_zero("Zero")?;
            out.u = value("U")?;
            out.v = value("V")?;
            out.w = value("W")?;
            out.x = value("X")?;
            out.y = value("Y")?;
            out.z = or_zero("Z")?;
            out.shl = value("SH/L")?;
        } else {
            return Err(format!("gpx: instrument type {kind} not supported (PXC, PNC or PNT)"));
        }
        out.azimuth = or_zero("Azimuth")?;
        for (key, v) in inst.entries() {
            let key = key.str().unwrap_or("?");
            if !v.at(2).is_some_and(|f| f.truthy()) {
                continue;
            }
            match Inst::from_key(key) {
                Some(k) => self.refine.push(ParamId::Inst(k)),
                None => self.flag_lost(key),
            }
        }
        Ok(out)
    }

    fn background(&mut self, node: Node) -> Result<Background, String> {
        let what = "Background";
        let kind = text(node, what, &[I(0), I(0)])?.to_string();
        let n = index(at(node, what, &[I(0), I(2)])?, "number of background terms")?;
        let row = at(node, what, &[I(0)])?.items();
        let coeffs = row.iter().skip(3).take(n).map(Node::f64).collect::<Option<Vec<_>>>().filter(|c| c.len() == n);
        let coeffs = coeffs.ok_or("gpx: Background: coefficients missing")?;
        if kind != "chebyschev-1" {
            self.warn(format!("background function {kind} is not fitted here (only chebyschev-1)"));
        }
        if row[1].truthy() {
            self.refine.extend((0..n).map(ParamId::Back));
        }
        let mut peaks = Vec::new();
        if let Some(extra) = node.at(1) {
            if extra.get("nDebye").is_some_and(|v| v.truthy()) {
                self.warn("background Debye terms left out".into());
            }
            // peaksList rows: pos, flag, int, flag, sig, flag, gam, flag.
            let rows = extra.get("peaksList").map(|l| l.items()).unwrap_or_default();
            let n = extra.get("nPeaks").and_then(|v| v.f64()).unwrap_or(0.0) as usize;
            for (i, row) in rows.iter().take(n).enumerate() {
                let term = |k: usize| row.at(2 * k).and_then(|v| v.f64()).ok_or(format!("gpx: Background: peak {i} is incomplete"));
                peaks.push(BackgroundPeak { pos: term(0)?, int: term(1)?, sig: term(2)?, gam: term(3)? });
                self.refine.extend((0..4).filter(|k| row.at(2 * k + 1).is_some_and(|f| f.truthy())).map(|k| ParamId::BkPk(i, k)));
            }
            if extra.get("background PWDR").and_then(|b| b.at(0)).is_some_and(|b| b.truthy()) {
                self.warn("fixed background histogram left out".into());
            }
        }
        Ok(Background { kind, coeffs, peaks })
    }

    fn histogram(&mut self, e: &Entry) -> Result<Histogram, String> {
        let what = e.name;
        let part = |name: &str| e.child(name).ok_or_else(|| format!("gpx: {what}: {name} missing"));
        let sample = part("Sample Parameters")?;
        let value = |key: &'static str| match sample.get(key) {
            Some(_) => num(sample, "Sample Parameters", &[S(key), I(0)]),
            None => Ok(0.0),
        };
        let geometry = text(sample, "Sample Parameters", &[S("Type")])?.to_string();
        let instrument = part("Instrument Parameters")?;
        let mut h = Histogram {
            data: DataRef::default(),
            limits: [0.0; 2],
            scale: value("Scale")?,
            instrument: self.instrument(at(instrument, "Instrument Parameters", &[I(0)])?)?,
            gonio_radius: num(sample, "Sample Parameters", &[S("Gonio. radius")])?,
            displacement: Displacement {
                shift: value("Shift")?,
                transparency: value("Transparency")?,
                displace_x: value("DisplaceX")?,
                displace_y: value("DisplaceY")?,
            },
            absorption: Absorption { mu_r: value("Absorption")?, surf_a: value("SurfRoughA")?, surf_b: value("SurfRoughB")? },
            background: self.background(part("Background")?)?,
            geometry,
            profile_source: Default::default(),
            calibration: None,
        };
        let bragg = h.bragg_brentano();
        let used: &[(&str, Option<ParamId>)] = if bragg {
            &[
                ("Scale", Some(ParamId::HistScale)), ("Shift", Some(ParamId::Shift)), ("Transparency", None),
                ("SurfRoughA", None), ("SurfRoughB", None),
            ]
        } else {
            &[
                ("Scale", Some(ParamId::HistScale)), ("DisplaceX", Some(ParamId::DisplaceX)),
                ("DisplaceY", Some(ParamId::DisplaceY)), ("Absorption", None),
            ]
        };
        for (key, id) in used {
            if sample.get(key).and_then(|v| v.at(1)).is_some_and(|f| f.truthy()) {
                match id {
                    Some(id) => self.refine.push(*id),
                    None => self.flag_lost(key),
                }
            }
        }
        let limits = part("Limits")?;
        h.limits = [num(limits, "Limits", &[I(1), I(0)])?, num(limits, "Limits", &[I(1), I(1)])?];
        let excluded = limits.items().iter().skip(2).map(|r| Some([r.at(0)?.f64()?, r.at(1)?.f64()?])).collect::<Option<Vec<_>>>();
        h.data.points = Some(self.points(e, &excluded.ok_or("gpx: Limits: excluded regions not understood")?)?);
        Ok(h)
    }

    /// x, y and σ = 1/√(weight); points of no weight or inside an excluded region are left out.
    fn points(&mut self, e: &Entry, excluded: &[[f64; 2]]) -> Result<Points, String> {
        let bad = || format!("gpx: {}: powder data not understood", e.name);
        let table = e.data.at(1).ok_or_else(bad)?;
        let cols = match table.rows() {
            Some(c) => c,
            None => table.items().iter().take(3).map(Node::floats).collect::<Option<Vec<_>>>().ok_or_else(bad)?,
        };
        let [x, y, w] = cols.get(..3).ok_or_else(bad)? else { return Err(bad()) };
        if y.len() != x.len() || w.len() != x.len() {
            return Err(bad());
        }
        let factor = e.data.at(0).and_then(|d| d.get("wtFactor")).and_then(|f| f.f64()).unwrap_or(1.0);
        let mut out = Points { two_theta: Vec::new(), intensity: Vec::new(), sigma: Some(Vec::new()) };
        let sigma = out.sigma.as_mut().expect("set above");
        for i in 0..x.len() {
            let weight = w[i] * factor;
            let keep = weight > 0.0 && weight.is_finite() && x[i].is_finite() && y[i].is_finite();
            if keep && !excluded.iter().any(|r| (r[0]..=r[1]).contains(&x[i])) {
                out.two_theta.push(x[i]);
                out.intensity.push(y[i]);
                sigma.push(1.0 / weight.sqrt());
            }
        }
        let lost = x.len() - out.two_theta.len();
        if lost > 0 {
            self.warn(format!("{lost} points without weight or in an excluded region left out"));
        }
        Ok(out)
    }

    /// One phase and, with a histogram, what it holds for it.
    fn phase(&mut self, name: &str, node: Node, histogram: Option<&str>) -> Result<(), String> {
        let p = self.ids.atoms.len();
        let general = at(node, name, &[S("General")])?;
        let sg = text(general, name, &[S("SGData"), S("SpGrp")])?;
        let cell = at(general, name, &[S("Cell")])?;
        let mut abc = [0.0; 6];
        for (k, v) in abc.iter_mut().enumerate() {
            *v = num(cell, name, &[I(k + 1)])?;
        }
        let kind = general.get("Type").and_then(|t| t.str()).unwrap_or("nuclear");
        if kind != "nuclear" {
            self.warn(format!("phase {name}: {kind} phase read as a nuclear one"));
        }
        for (key, what) in [("doPawley", "Pawley"), ("Modulated", "modulation")] {
            if general.get(key).is_some_and(|f| f.truthy()) {
                self.warn(format!("phase {name}: {what} settings left out"));
            }
        }
        let ptr = |k: usize| index(at(general, name, &[S("AtomPtrs"), I(k)])?, "atom pointer");
        let (cx, ct, cs, cia) = (ptr(0)?, ptr(1)?, ptr(2)?, ptr(3)?);
        let label_at = ct.checked_sub(1).ok_or("gpx: atom pointers not understood")?;
        let mut ph = Phase {
            name: name.to_string(),
            space_group: sg.to_string(),
            cell: abc,
            framework: None,
            scale: 1.0,
            size: Broadening { model: "isotropic".into(), value: 1.0, mix: 1.0 },
            mustrain: Broadening { model: "isotropic".into(), value: 1000.0, mix: 1.0 },
            atoms: Vec::new(),
            bodies: Vec::new(),
        };
        let mut atom_ids = HashMap::new();
        let mut flags = Vec::new();
        for (a, row) in at(node, name, &[S("Atoms")])?.items().into_iter().enumerate() {
            let what = format!("phase {name} atom {a}");
            let n = |k: usize| num(row, &what, &[I(k)]);
            let adp = text(row, &what, &[I(cia)])?.to_string();
            let iso = adp == "I";
            let mut uij = [0.0; 6];
            if !iso {
                for (k, u) in uij.iter_mut().enumerate() {
                    *u = n(cia + 2 + k)?;
                }
            }
            ph.atoms.push(Atom {
                label: text(row, &what, &[I(label_at)])?.to_string(),
                element: self.element(text(row, &what, &[I(ct)])?, general),
                xyz: [n(cx)?, n(cx + 1)?, n(cx + 2)?],
                occ: n(cx + 3)?,
                mult: index(at(row, &what, &[I(cs + 1)])?, "site multiplicity")? as u32,
                adp,
                uiso: if iso { Some(n(cia + 1)?) } else { None },
                uij: (!iso).then_some(uij),
            });
            flags.push(row.at(ct + 1).and_then(|f| f.str()).unwrap_or(""));
            if let Some(id) = row.at(cia + 8).and_then(|i| i.int()) {
                atom_ids.entry(id).or_insert(a);
            }
        }
        if let Some(g) = space_group(sg) {
            let ops = g.full_ops();
            for at in &ph.atoms {
                let n = expand_site(&ops, at.xyz, 1e-3).len();
                if n != at.mult as usize {
                    self.warn(format!(
                        "phase {name}: {} has site multiplicity {} in the file, {n} by symmetry; its occupancy counts {} atoms",
                        at.label, at.mult, at.mult
                    ));
                }
            }
        }
        if let Some(id) = node.get("ranId").and_then(|i| i.int()) {
            self.ids.phases.entry(id).or_insert(p);
        }
        self.bodies(node, p, &mut ph, &atom_ids)?;
        self.ids.atoms.push(atom_ids);
        self.atom_flags(&ph, p, &flags);
        if cell.at(0).is_some_and(|f| f.truthy()) {
            if let Some(g) = space_group(sg) {
                self.refine.extend(laue_ties(g.laue, &abc).free.into_iter().map(|i| ParamId::A(p, i)));
            }
        }
        if let Some(h) = histogram {
            let hap = at(node, name, &[S("Histograms")])?.get(h).ok_or_else(|| format!("gpx: phase {name}: {h} missing"))?;
            self.hap(&mut ph, p, hap)?;
        }
        self.phases.push(ph);
        Ok(())
    }

    /// An atom type with the isotope chosen for it in the phase.
    fn element(&mut self, kind: &str, general: Node) -> String {
        match general.get("Isotope").and_then(|i| i.get(kind)).and_then(|i| i.str()) {
            None | Some("Nat. Abund.") => kind.to_string(),
            Some(mass) => {
                let name = format!("{mass}{kind}");
                if Species::resolve(&name).is_ok_and(|s| s.1.is_none()) {
                    return name;
                }
                self.warn(format!("isotope {mass} of {kind} left out"));
                kind.to_string()
            }
        }
    }

    fn atom_flags(&mut self, ph: &Phase, p: usize, flags: &[&str]) {
        let ops = space_group(&ph.space_group).map(|g| g.full_ops());
        for (a, flag) in flags.iter().enumerate() {
            let label = format!("{}/{}", ph.name, ph.atoms[a].label);
            if flag.contains('F') {
                self.refine.push(ParamId::Frac(p, a));
            }
            if flag.contains('X') {
                match &ops {
                    Some(ops) if ph.body_of(a).is_none() => {
                        self.refine.extend(site_basis(ops, ph.atoms[a].xyz).into_iter().map(|(k, _)| ParamId::Pos(p, a, k)))
                    }
                    _ => self.flag_lost(&format!("{label} coordinates")),
                }
            }
            if flag.contains('U') {
                if ph.atoms[a].adp == "I" {
                    self.refine.push(ParamId::Uiso(p, a));
                } else {
                    self.flag_lost(&format!("{label} anisotropic U"));
                }
            }
        }
    }

    fn hap(&mut self, ph: &mut Phase, p: usize, hap: Node) -> Result<(), String> {
        let name = ph.name.clone();
        ph.scale = num(hap, &name, &[S("Scale"), I(0)])?;
        let on = |path: &[Key]| at(hap, &name, path).is_ok_and(|f| f.truthy());
        if on(&[S("Scale"), I(1)]) {
            self.refine.push(ParamId::PhaseScale(p));
        }
        for (key, id, mix, slot) in [
            ("Size", ParamId::Size(p), ParamId::SizeMix(p), &mut ph.size),
            ("Mustrain", ParamId::Mustrain(p), ParamId::MustrainMix(p), &mut ph.mustrain),
        ] {
            slot.model = text(hap, &name, &[S(key), I(0)])?.to_string();
            slot.value = num(hap, &name, &[S(key), I(1), I(0)])?;
            slot.mix = num(hap, &name, &[S(key), I(1), I(2)])?;
            if slot.model != "isotropic" {
                self.warn(format!("phase {name}: {} {key} read as isotropic", slot.model));
                slot.model = "isotropic".into();
            }
            if on(&[S(key), I(2), I(0)]) {
                self.refine.push(id);
            }
            if on(&[S(key), I(2), I(2)]) {
                self.refine.push(mix);
            }
        }
        let nonzero = |path: &[Key], off: f64| at(hap, &name, path).ok().and_then(|v| v.f64()).is_some_and(|v| v != off);
        let mut lost = Vec::new();
        if nonzero(&[S("Pref.Ori."), I(1)], 1.0) || at(hap, &name, &[S("Pref.Ori."), I(5)]).is_ok_and(|t| !t.is_empty()) {
            lost.push("preferred orientation");
        }
        if at(hap, &name, &[S("HStrain"), I(0)]).ok().and_then(|v| v.floats()).is_some_and(|v| v.iter().any(|x| *x != 0.0)) {
            lost.push("hydrostatic strain");
        }
        for (key, what) in [("Extinction", "extinction"), ("Layer Disp", "layer displacement")] {
            if nonzero(&[S(key), I(0)], 0.0) {
                lost.push(what);
            }
        }
        if nonzero(&[S("Babinet"), S("BabA"), I(0)], 0.0) {
            lost.push("Babinet term");
        }
        if on(&[S("LeBail")]) {
            lost.push("Le Bail setting");
        }
        for what in lost {
            self.warn(format!("phase {name}: {what} left out"));
        }
        for (path, what) in [
            (&[S("Pref.Ori."), I(2)][..], "preferred orientation"), (&[S("Extinction"), I(1)], "extinction"),
            (&[S("Layer Disp"), I(1)], "layer displacement"), (&[S("Babinet"), S("BabA"), I(1)], "Babinet A"),
            (&[S("Babinet"), S("BabU"), I(1)], "Babinet U"),
        ] {
            if on(path) {
                self.flag_lost(&format!("{name} {what}"));
            }
        }
        if at(hap, &name, &[S("HStrain"), I(1)]).is_ok_and(|v| v.items().iter().any(Node::truthy)) {
            self.flag_lost(&format!("{name} hydrostatic strain"));
        }
        Ok(())
    }

    /// Rigid bodies of a phase; a body this model cannot hold leaves its atoms free.
    fn bodies(&mut self, node: Node, p: usize, ph: &mut Phase, atom_ids: &HashMap<i128, usize>) -> Result<(), String> {
        let mut kept = Vec::new();
        for kind in ["Residue", "Vector"] {
            let list = node.get("RBModels").and_then(|m| m.get(kind)).map(|l| l.items()).unwrap_or_default();
            for (b, obj) in list.into_iter().enumerate() {
                let what = format!("phase {} rigid body {b}", ph.name);
                let made = self.body(kind, obj, &what, ph, atom_ids);
                let slot = match made {
                    Ok(body) => {
                        ph.bodies.push(body);
                        Some(ph.bodies.len() - 1)
                    }
                    Err(e) => {
                        self.warn(format!("{what} left out: {e}"));
                        None
                    }
                };
                if kind == "Residue" {
                    kept.push(slot);
                }
                if let Some(new) = slot {
                    self.body_flags(ph, p, new, obj);
                }
            }
        }
        if node.get("RBModels").and_then(|m| m.get("Spin")).is_some_and(|l| !l.is_empty()) {
            self.warn(format!("phase {}: spinning bodies left out", ph.name));
        }
        self.ids.bodies.push(kept);
        Ok(())
    }

    fn body(&self, kind: &str, obj: Node, what: &str, ph: &Phase, atom_ids: &HashMap<i128, usize>) -> Result<RigidBody, String> {
        let id = obj.get("RBId").and_then(|i| i.int()).ok_or("no body id")?;
        let def = self.entry("Rigid bodies").and_then(|e| e.data.get(kind)).and_then(|k| k.get_int(id)).ok_or("no body definition")?;
        let rows = |n: Option<Node>| -> Result<Vec<[f64; 3]>, String> {
            let rows = n.and_then(|n| n.rows()).ok_or("body coordinates not understood")?;
            rows.into_iter().map(|r| three(Some(r), what)).collect()
        };
        let mut xyz = if kind == "Residue" {
            if obj.get("Torsions").is_some_and(|t| !t.is_empty()) {
                return Err("it has torsions".into());
            }
            rows(def.get("rbXYZ"))?
        } else {
            let scale = def.get("VectMag").and_then(|m| m.floats()).ok_or("vector lengths not understood")?;
            let vectors = def.get("rbVect").ok_or("vectors missing")?.items();
            let mut sum: Vec<[f64; 3]> = Vec::new();
            for (v, m) in vectors.into_iter().zip(scale) {
                let v = rows(Some(v))?;
                sum.resize(v.len().max(sum.len()), [0.0; 3]);
                for (s, x) in sum.iter_mut().zip(v) {
                    (0..3).for_each(|k| s[k] += m * x[k]);
                }
            }
            sum
        };
        if obj.get("Invert").is_some_and(|f| f.truthy()) {
            xyz.iter_mut().for_each(|x| *x = x.map(|v| -v));
        }
        let mut atoms = Vec::new();
        for id in obj.get("Ids").map(|l| l.items()).unwrap_or_default() {
            let a = id.int().and_then(|i| atom_ids.get(&i)).ok_or("an atom is not in the phase")?;
            let label = &ph.atoms[*a].label;
            if ph.atoms.iter().filter(|x| x.label == *label).count() != 1 {
                return Err(format!("atom label {label} is not unique"));
            }
            if ph.bodies.iter().any(|b| b.atoms.contains(label)) || atoms.contains(label) {
                return Err(format!("atom {label} is in another body"));
            }
            atoms.push(label.clone());
        }
        let orient = obj.get("Orient").and_then(|o| o.at(0)).and_then(|o| o.floats()).and_then(|o| o.try_into().ok());
        let mut body = RigidBody {
            name: obj.get("RBname").and_then(|n| n.str()).unwrap_or("body").to_string(),
            xyz,
            atoms,
            sym_axis: match def.get("symAxis") {
                Some(a) if !a.is_none() => three(a.floats(), what)?,
                _ => [0.0, 0.0, 1.0],
            },
            origin: three(obj.get("Orig").and_then(|o| o.at(0)).and_then(|o| o.floats()), what)?,
            orient: orient.ok_or("orientation not understood")?,
            rotation: [0.0; 3],
        };
        let stored = body.orient;
        body.prepare()?;
        body.orient = stored;
        Ok(body)
    }

    fn body_flags(&mut self, ph: &Phase, p: usize, b: usize, obj: Node) {
        let body = &ph.bodies[b];
        let label = format!("{} rigid body {}", ph.name, body.name);
        if obj.get("Orig").and_then(|o| o.at(1)).is_some_and(|f| f.truthy()) {
            let basis = space_group(&ph.space_group).map(|g| site_basis(&g.full_ops(), body.origin)).unwrap_or_default();
            if basis.iter().all(|(_, d)| d.iter().filter(|v| v.abs() > 1e-8).count() == 1) {
                self.refine.extend(basis.into_iter().map(|(k, _)| ParamId::RbOrigin(p, b, k)));
            } else {
                self.flag_lost(&format!("{label} origin"));
            }
        }
        if obj.get("Orient").and_then(|o| o.at(1)).and_then(|f| f.str()).is_some_and(|f| !f.trim().is_empty()) {
            self.flag_lost(&format!("{label} orientation"));
        }
        if obj.get("AtomFrac").and_then(|o| o.at(1)).is_some_and(|f| f.truthy()) {
            self.flag_lost(&format!("{label} fraction"));
        }
        if obj.get("ThermalMotion").and_then(|o| o.at(2)).is_some_and(|f| f.items().iter().any(Node::truthy)) {
            self.flag_lost(&format!("{label} thermal motion"));
        }
        let [a, bb, c, al, be, ga] = ph.cell;
        if let Ok(cell) = Cell::from_parameters(a, bb, c, al, be, ga) {
            let m = cell.vectors();
            let far = body.atoms.iter().zip(body.positions(&cell)).any(|(l, x)| {
                let at = ph.atoms.iter().find(|at| at.label == *l).expect("checked in body");
                let d: [f64; 3] = std::array::from_fn(|i| x[i] - at.xyz[i]);
                (0..3).map(|k| (0..3).map(|i| d[i] * m[i][k]).sum::<f64>().powi(2)).sum::<f64>() > 1e-4
            });
            if far {
                self.warn(format!("{label}: its atoms are stored more than 0.01 Å away from it; they move onto it"));
            }
        }
    }

    /// Constraint rows `[[mult, variable], ..., value, flag, type]`.
    fn constraints(&mut self) -> Vec<Constraint> {
        let lists: Vec<Node> = match self.entry("Constraints") {
            Some(e) => e.data.entries().into_iter().filter(|(k, _)| k.str().is_some_and(|k| !k.starts_with('_'))).map(|(_, v)| v).collect(),
            None => Vec::new(),
        };
        let mut out = Vec::new();
        for (k, row) in lists.into_iter().flat_map(|l| l.items()).enumerate() {
            match self.constraint(row) {
                Ok(Some(c)) => out.push(c),
                Ok(None) => self.warn(format!("constraint {} refers to parts that are not in the project; left out", k + 1)),
                Err(e) => self.warn(format!("constraint {} left out: {e}", k + 1)),
            }
        }
        out
    }

    fn constraint(&self, row: Node) -> Result<Option<Constraint>, String> {
        let items = row.items();
        let n = items.len().checked_sub(3).ok_or("row not understood")?;
        let (kind, only) = match items[n + 2].str() {
            Some("c") => ("equation", n),
            Some("e") => ("equiv", n),
            Some("h") => ("hold", n.min(1)),
            Some("f") => return Err("new variables are not supported".into()),
            _ => return Err("row not understood".into()),
        };
        let (mut vars, mut mults): (Vec<String>, Vec<f64>) = (Vec::new(), Vec::new());
        for term in &items[..only] {
            let mult = term.at(0).and_then(|m| m.f64()).ok_or("a multiplier is not a number")?;
            let Some(id) = term.at(1).and_then(|v| self.ids.name(v)) else { continue };
            let name = id?.name();
            match vars.iter().position(|v| *v == name) {
                Some(i) if kind == "equation" => mults[i] = mult,
                _ => {
                    vars.push(name);
                    mults.push(if kind == "equiv" && mult == 0.0 { 1.0 } else { mult });
                }
            }
        }
        if vars.len() < if kind == "equiv" { 2 } else { 1 } {
            return Ok(None);
        }
        let total = match kind {
            // The GSAS-II window may store the value as text.
            "equation" => {
                let v = items[n].f64().or_else(|| items[n].str()?.trim().parse().ok());
                Some(v.ok_or("its value is not a number")?)
            }
            _ => None,
        };
        Ok(Some(Constraint { kind: kind.into(), vars, mults, total }))
    }

    /// Values, σ and agreement of the last refinement in the file, for the phases (file index to
    /// project index) and the histogram (file index) of the project.
    fn last_fit(&self, phases: &[Option<usize>], histogram: Option<usize>) -> Option<LastFit> {
        let renumbered = |name: &str| -> Option<String> {
            let mut part: Vec<&str> = name.split(':').collect();
            if part.len() < 3 {
                return None;
            }
            let p = match part[0] {
                "" => String::new(),
                p => phases.get(p.parse::<usize>().ok()?).copied().flatten()?.to_string(),
            };
            part[0] = &p;
            if !part[1].is_empty() {
                if part[1].parse().ok() != histogram {
                    return None;
                }
                part[1] = "0";
            }
            Some(part.join(":"))
        };
        let cov = self.entry("Covariance")?.data;
        let r = cov.get("Rvals")?;
        let value = |key: &str| r.get(key).and_then(|v| v.f64());
        let names = cov.get("varyList").map(|l| l.items()).unwrap_or_default();
        let col = |key: &str| cov.get(key).and_then(|v| v.floats()).unwrap_or_default();
        let mut parameters: Vec<RefinedValue> = names
            .iter()
            .zip(col("variables"))
            .zip(col("sig"))
            .filter_map(|((n, value), sigma)| Some(RefinedValue { name: renumbered(n.str()?)?, value, sigma }))
            .collect();
        for (name, pair) in cov.get("depSigDict").map(|d| d.entries()).unwrap_or_default() {
            let name = name.str().and_then(renumbered);
            if let (Some(n), Some(value), Some(sigma)) = (name, pair.at(0).and_then(|v| v.f64()), pair.at(1).and_then(|v| v.f64())) {
                if !parameters.iter().any(|p| p.name == n) {
                    parameters.push(RefinedValue { name: n, value, sigma });
                }
            }
        }
        Some(LastFit {
            rwp: value("Rwp")?,
            gof: value("GOF"),
            chisq: value("chisq"),
            nobs: value("Nobs").map(|n| n as usize),
            converged: r.get("converged").is_some_and(|c| c.truthy()),
            parameters,
        })
    }
}

fn in_use(phase: Node, histogram: &str) -> bool {
    phase
        .get("Histograms")
        .and_then(|h| h.get(histogram))
        .is_some_and(|hap| hap.get("Use").is_none_or(|u| u.truthy()))
}

/// Read a `.gpx` file with the named powder histogram, or the first one that a phase uses.
pub fn read_gpx(data: &[u8], histogram: Option<&str>) -> Result<Gpx, String> {
    let mut blocks = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        blocks.push(load(data, &mut pos).map_err(|e| if e.starts_with("pickle global") { e } else { format!("gpx: {e}") })?);
    }
    let entries = blocks.iter().map(entry).collect::<Option<Vec<_>>>().filter(|e| !e.is_empty());
    let mut r = Reader {
        entries: entries.ok_or("gpx: the file is not a GSAS-II project")?,
        ids: Ids::default(),
        phases: Vec::new(),
        refine: Vec::new(),
        warnings: Vec::new(),
    };
    let histograms: Vec<String> = r.entries.iter().filter(|e| e.name.starts_with("PWDR")).map(|e| e.name.to_string()).collect();
    let all: Vec<(&str, Node)> = r.entry("Phases").map(|e| e.children.clone()).unwrap_or_default();
    let chosen = match histogram {
        Some(h) if histograms.iter().any(|x| x == h) => Some(h.to_string()),
        Some(h) => return Err(format!("gpx: no powder histogram {h:?}")),
        None => histograms.iter().find(|h| all.iter().any(|(_, p)| in_use(*p, h))).or(histograms.first()).cloned(),
    };
    if histograms.len() > 1 {
        r.warn(format!("only {} of {} histograms is read", chosen.as_deref().unwrap_or("none"), histograms.len()));
    }
    if r.entries.iter().any(|e| e.name.starts_with("HKLF")) {
        r.warn("single-crystal histograms left out".into());
    }
    let found = chosen.as_ref().and_then(|h| r.entries.iter().rposition(|e| e.name == *h));
    let h = match found {
        Some(k) => {
            let e = r.entries.remove(k);
            r.ids.histogram = e.data.at(0).and_then(|d| d.get("ranId")).and_then(|i| i.int());
            let made = r.histogram(&e)?;
            r.entries.insert(k, e);
            made
        }
        None => {
            r.warn("no powder histogram: data, instrument, background and limits are empty".into());
            Histogram::empty()
        }
    };
    // A histogram no phase uses still comes with the phases of the file.
    let linked = chosen.as_deref().filter(|h| all.iter().any(|(_, p)| in_use(*p, h)));
    if chosen.is_some() && linked.is_none() && !all.is_empty() {
        r.warn("no phase uses the histogram: phase scales, sizes and strains are defaults".into());
    }
    // GSAS-II numbers phases and histograms by their place in the file.
    let numbered = r.entries.iter().filter(|e| e.name.starts_with("PWDR") || e.name.starts_with("HKLF"));
    let place = chosen.as_deref().and_then(|h| numbered.map(|e| e.name).position(|n| n == h));
    let mut kept = Vec::new();
    for (name, node) in all {
        match linked {
            Some(h) if !in_use(node, h) => {
                r.warn(format!("phase {name} does not use the histogram; left out"));
                kept.push(None);
            }
            _ => {
                kept.push(Some(r.phases.len()));
                r.phase(name, node, linked)?;
            }
        }
    }
    for name in r.phases.iter().filter(|p| space_group(&p.space_group).is_none()).map(|p| p.name.clone()).collect::<Vec<_>>() {
        r.warn(format!("phase {name}: space group not known"));
    }
    let constraints = r.constraints();
    let last_fit = r.last_fit(&kept, place);
    Ok(Gpx {
        project: Project {
            schema: SCHEMA.into(),
            name: chosen.as_deref().and_then(|h| h.strip_prefix("PWDR")).unwrap_or("GSAS-II project").trim().to_string(),
            histogram: h,
            phases: r.phases,
            cages: Vec::new(),
            constraints,
            limits: Default::default(),
            refine: r.refine.iter().map(ParamId::name).collect(),
            last_fit,
            molecules: Vec::new(),
            warnings: Vec::new(),
        },
        histograms,
        warnings: r.warnings,
    })
}
