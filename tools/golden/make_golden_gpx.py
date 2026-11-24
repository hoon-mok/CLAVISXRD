# SPDX-License-Identifier: Apache-2.0
"""Golden reads of GSAS-II projects (P2-3 task 5).

Loads each test ``.gpx`` in GSAS-II 5.10.3 and writes what it holds, in the field names of
``clavisxrd.project/v1``, to fixtures/golden/gpx/<case>.json. ``syn.gpx`` is made here (a simulated
two-phase pattern and a time-of-flight bank, with refine flags, constraints and a rigid body) and
committed. The other files are local; of their measured patterns only the number of points, sums and
a checksum are written.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_gpx.py [--keep-syn]
"""
from __future__ import annotations

import json
import os
import random
import re
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from GSASII import GSASIIlattice as G2lat  # noqa: E402
from GSASII import GSASIImapvars as G2mv  # noqa: E402
from GSASII import GSASIIobj as G2obj  # noqa: E402
from GSASII import GSASIIstrIO as G2stIO  # noqa: E402
from make_golden_refine import RA, ROOT, TBPB_ZIP, add_pseudo_atoms, plain, sha256, write_instprm  # noqa: E402

OUT = ROOT / "fixtures/golden/gpx"
STRUCT_DIR = ROOT / "fixtures/structures"
MD_ZIP = ROOT / "REF_Notion-extra/MD+XRD.zip"
TBPB2 = "TPBP_2_57 (38H2O)/v2_original_wavelength_image_virtual_atom/"
ETOH = "collaboration/1_Center_off_guest_refine/MD_XRD_EtOH60/reference/LC_EtOH_OffCenter.gpx"
LOCAL = {
    "ra01_initial": (RA / "01_CH4/structure/initial.gpx", None),
    "ra01_final": (RA / "01_CH4/1D/expected/final.gpx", None),
    "tbpb_v2_0": (TBPB_ZIP, TBPB2 + "0.gpx"),
    "tbpb_v2_2": (TBPB_ZIP, TBPB2 + "2.gpx"),
    "etoh60_offcenter": (MD_ZIP, ETOH),
}
CW = {"Type": "PXC", "Bank": 1, "Lam": 0.8, "Polariz.": 0.95, "Azimuth": 0.0, "Zero": 0.01, "U": 6.0, "V": -2.0, "W": 3.0,
      "X": 0.5, "Y": 2.0, "Z": 0.0, "SH/L": 0.002}
INST_KEYS = ["Zero", "U", "V", "W", "X", "Y", "Z", "SH/L"]
TOF_KEYS = ["fltPath", "2-theta", "difC", "difA", "difB", "Zero", "alpha", "beta-0", "beta-1", "beta-q", "sig-0", "sig-1",
            "sig-2", "sig-q", "X", "Y", "Z"]
# Parameters of the project model.
KNOWN = [r":\d+:Scale", r":\d+:Back;\d+", r":\d+:(Shift|DisplaceX|DisplaceY)", r"\d+:\d+:(Scale|Size;i|Mustrain;i)",
         r"\d+::A[0-5]", r"\d+::(Ax|Ay|Az|Afrac|AUiso):\d+", r"\d+::RBRP[xyz]:\d+"]
UIJ = r"\d+::AU(11|22|33|12|13|23):\d+"
INST_ALL = INST_KEYS + ["difC", "difA", "difB", "alpha", "beta-0", "beta-1", "beta-q", "sig-0", "sig-1", "sig-2", "sig-q"]


# ---------------------------------------------------------------- the synthetic project

def make_syn(path: Path, tmp: Path):
    random.seed(20261125)
    rng = np.random.default_rng(20261125)
    proj = G2sc.G2Project(newgpx=str(tmp / "syn.gpx"))
    phases = [proj.add_phase(str(STRUCT_DIR / f"{n}.cif"), phasename=n, fmthint="CIF") for n in ("sI-CH4", "Ih")]
    inst = write_instprm(tmp / "cw.instprm", CW)
    bank = tmp / "tof.instprm"
    bank.write_text((ROOT / "fixtures/golden/tof/instrument_pnt.instprm").read_text(encoding="utf-8"), encoding="utf-8")
    cw = proj.add_simulated_powder_histogram("syn cw", str(inst), 4.0, 24.0, Tstep=0.02, phases=phases)
    tof = proj.add_simulated_powder_histogram("syn tof", str(bank), 6.0, 20.0, Tstep=0.004, phases=phases[:1])
    for h, scale, back in ((cw, 250.0, [400.0, -30.0, 12.0, -4.0]), (tof, 4000.0, [300.0, -60.0, 20.0])):
        h.data["Sample Parameters"]["Scale"] = [scale, False]
        h.data["Background"][0] = ["chebyschev-1", False, len(back), *back]
    phases[0].data["Histograms"][cw.name]["Scale"] = [0.7, False]
    phases[1].data["Histograms"][cw.name]["Scale"] = [0.3, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    proj.do_refinements([{}])
    for h in (cw, tof):
        _, y, w, yc = (np.asarray(a) for a in h.data["data"][1][:4])
        y[:] = rng.poisson(np.maximum(yc, 1.0)).astype(float)
        w[:] = 1.0 / np.maximum(y, 1.0)
    # Two masked points, an excluded region and a weight factor.
    cw.data["data"][1][2][10:12] = 0.0
    cw.data["data"][0]["wtFactor"] = 1.25
    cw.data["Limits"][1] = [4.5, 23.5]
    cw.data["Limits"].append([11.0, 11.3])

    cw.data["Background"][0][1] = True
    cw.data["Sample Parameters"]["Scale"][1] = True
    clath, ice = phases
    clath.data["General"]["Cell"][0] = True
    ice.data["General"]["Cell"][0] = True
    for ph in phases:
        ph.data["Histograms"][cw.name]["Scale"][1] = True
    proj.save()
    proj.index_ids()
    proj.add_EqnConstr(1.0, [f"0:{cw.id}:Scale", f"1:{cw.id}:Scale"], [1.0, 1.0])
    proj.data["Controls"]["data"]["max cyc"] = 3
    proj.do_refinements([{}])
    proj.reload()
    phases = clath, ice = proj.phases()
    cw, tof = proj.histograms()
    proj.index_ids()

    cw.data["Sample Parameters"]["DisplaceX"] = [12.5, True]
    for key in ("Zero", "W"):
        cw.data["Instrument Parameters"][0][key][2] = True
    for key in ("difC", "alpha"):
        tof.data["Instrument Parameters"][0][key][2] = True
    clath.data["Histograms"][cw.name]["Size"][1][0] = 0.6
    clath.data["Histograms"][cw.name]["Size"][2][0] = True
    ice.data["Histograms"][cw.name]["Mustrain"][1][2] = 0.4
    atoms = clath.atoms()
    guests = [i for i, a in enumerate(atoms) if a.label.startswith(("C", "H")) and a.type in ("C", "H")]
    for i, a in enumerate(atoms):
        a.refinement_flags = "FU" if i in guests else "XU" if a.type == "O" else ""
    first = ice.atoms()[0]
    first.refinement_flags = "X"
    row = ice.data["Atoms"][0]
    cia = ice.data["General"]["AtomPtrs"][3]
    row[cia:cia + 8] = ["A", 0.0, 0.021, 0.021, 0.024, 0.0105, 0.0, 0.0]
    add_body(proj, clath)

    proj.add_EquivConstr([f"0::AUiso:{i}" for i in guests[:3]], [1.0, 1.2, 1.2])
    proj.add_HoldConstr([f":{cw.id}:Zero"])
    proj.add_NewVarConstr([f"0::Afrac:{guests[0]}", f"0::Afrac:{guests[1]}"], [1.0, 2.0], name="sum")
    rows = proj.data["Constraints"]["data"]
    # A repeated term, a term on a histogram that is gone, and one on the other histogram.
    frac = [G2obj.G2VarObj(f"0::Afrac:{i}") for i in guests[:2]]
    rows["Phase"].append([[2.0, frac[0]], [1.0, frac[1]], [3.0, frac[0]], 0.0, None, "c"])
    lost = G2obj.G2VarObj((None, 12345, "Scale", None))
    rows["Hist"].append([[1.0, lost], [1.0, G2obj.G2VarObj(f":{cw.id}:Scale")], 250.0, None, "c"])
    rows["Hist"].append([[1.0, G2obj.G2VarObj(f":{tof.id}:Scale")], [1.0, lost], None, None, "e"])
    proj.save()

    scrub(proj)
    proj.save()
    path.write_bytes((tmp / "syn.gpx").read_bytes())


def find_path(v, where: str) -> bool:
    if isinstance(v, dict):
        return any([find_path(x, f"{where}/{k}") for k, x in v.items()])
    if isinstance(v, (list, tuple)):
        return any([find_path(x, f"{where}/{i}") for i, x in enumerate(v)])
    if isinstance(v, str) and ("/Users" in v or "/var/" in v or "/private" in v):
        print(f"path in {where}: {v}")
        return True
    return False


def add_body(proj, ph):
    """A methane body on the first C and its H atoms, at the position the atoms already have."""
    gen = ph.data["General"]
    cx, ct, _, cia = gen["AtomPtrs"]
    rows = ph.data["Atoms"]
    first = next(i for i, r in enumerate(rows) if r[ct] == "C")
    picked = [first] + [i for i, r in enumerate(rows) if r[ct] == "H" and i > first][:1]
    Amat = G2lat.cell2AB(gen["Cell"][1:7])[0]
    origin = np.array(rows[first][cx:cx + 3], float)
    cart = [np.inner(Amat, np.array(rows[i][cx:cx + 3], float) - origin) for i in picked]
    # A quarter turn about z; the body holds the positions before it.
    cart = [np.array([c[1], -c[0], c[2]]) for c in cart]
    body = {"RBname": "CH", "rbXYZ": np.array(cart), "rbTypes": [rows[i][ct] for i in picked],
            "atNames": [rows[i][ct - 1] for i in picked], "rbRef": [0, 1, 1, False], "rbSeq": [], "SelSeq": [0, 0],
            "useCount": 1, "molCent": False, "symAxis": [0, 0, 1.0]}
    tree = proj.data["Rigid bodies"]["data"]
    rid = 777000111
    tree.setdefault("Residue", {"AtInfo": {}})[rid] = body
    for el, radius in (("C", 1.12), ("H", 0.98)):
        tree["Residue"]["AtInfo"][el] = [radius, (144, 144, 144)]
    tree.setdefault("Vector", {"AtInfo": {}})
    tree["RBIds"] = {"Vector": [], "Residue": [rid], "Spin": []}
    ph.data["RBModels"] = {"Residue": [{
        "RBId": rid, "RBname": "CH:0", "Ids": [rows[i][cia + 8] for i in picked], "Orig": [origin, False],
        "Orient": [np.array([np.sqrt(0.5), 0.0, 0.0, np.sqrt(0.5)]), " "], "Torsions": [], "numChain": "", "AtomFrac": [1.0, False],
        "SytSym": "1", "ThermalMotion": ["Uiso", [0.03] + [0.0] * 20, [False] * 21], "symAxis": [0, 0, 1.0]}]}


def scrub(proj):
    """Local paths and user settings do not go into the committed file."""
    proj.data["Controls"]["data"]["LastSavedUsing"] = "GSAS-II 5.10.3"
    proj.data["Controls"]["data"]["Author"] = ""
    proj.data["Covariance"]["data"]["title"] = "syn.gpx"
    proj.data["Notebook"]["data"] = []
    for h in proj.histograms():
        h.data["Comments"] = []
        h.data["data"][0].pop("sampleFile", None)
    for ph in proj.phases():
        ph.data["Drawing"] = {}
        ph.data["General"]["Mydir"] = ""


# ---------------------------------------------------------------- dump

def fnv(values: list[np.ndarray]) -> str:
    h = 0xCBF29CE484222325
    for a in values:
        for b in np.asarray(a, "<f8").tobytes():
            h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def phase_dump(name: str, ph: dict, hist: str | None, rigid: dict) -> tuple[dict, list]:
    gen = ph["General"]
    cx, ct, cs, cia = gen["AtomPtrs"]
    atoms = []
    for r in ph["Atoms"]:
        iso = gen.get("Isotope", {}).get(r[ct], "Nat. Abund.")
        a = {"label": r[ct - 1], "type": r[ct] if iso == "Nat. Abund." else iso + r[ct], "xyz": r[cx:cx + 3], "occ": r[cx + 3], "mult": r[cs + 1], "adp": r[cia]}
        a.update({"uiso": r[cia + 1]} if r[cia] == "I" else {"uij": r[cia + 2:cia + 8]})
        atoms.append(a)
    labels = [a["label"] for a in atoms]
    ids = {r[cia + 8]: r[ct - 1] for r in ph["Atoms"]}
    bodies = []
    for obj in ph.get("RBModels", {}).get("Residue", []):
        body = rigid["Residue"].get(obj["RBId"])
        names = [ids.get(i) for i in obj["Ids"]]
        if body is None or obj["Torsions"] or None in names or any(labels.count(n) != 1 for n in names):
            print(f"  body {obj.get('RBname')} of {name} is not in the project model")
            bodies.append(None)
            continue
        xyz = np.array(body["rbXYZ"]) * (-1.0 if obj.get("Invert") else 1.0)
        bodies.append({"name": obj["RBname"], "xyz": xyz, "atoms": names, "sym_axis": body.get("symAxis") or [0.0, 0.0, 1.0],
                       "origin": obj["Orig"][0], "orient": obj["Orient"][0]})
    out = {"name": name, "space_group": gen["SGData"]["SpGrp"], "cell": gen["Cell"][1:7], "atoms": atoms,
           "bodies": [b for b in bodies if b]}
    if hist:
        hap = ph["Histograms"][hist]
        out["scale"] = hap["Scale"][0]
        for key, short in (("Size", "size"), ("Mustrain", "mustrain")):
            out[short] = {"model": "isotropic", "value": hap[key][1][0], "mix": hap[key][1][2]}
    return out, bodies


def histogram_dump(name: str, item: dict, local: bool) -> dict:
    inst = item["Instrument Parameters"][0]
    sample = item["Sample Parameters"]
    bk = item["Background"][0]
    kind = inst["Type"][0]
    if "T" in kind:
        i = {"type": kind, "tof": {k: inst[k][1] if k in inst else 0.0 for k in TOF_KEYS}}
    else:
        lam = {"lam": inst["Lam"][1]} if "Lam" in inst else {
            "lam": inst["Lam1"][1], "lam2": inst["Lam2"][1], "i2_i1": inst["I(L2)/I(L1)"][1]}
        i = {"type": kind, **lam, "polariz": inst["Polariz."][1], **{k: inst[k][1] if k in inst else 0.0 for k in INST_KEYS}}
    i["azimuth"] = inst["Azimuth"][1] if "Azimuth" in inst else 0.0
    x, y, w = (np.ma.getdata(a) for a in item["data"][1][:3])
    w = w * item["data"][0].get("wtFactor", 1.0)
    keep = w > 0
    for lo, hi in item["Limits"][2:]:
        keep &= ~((x >= lo) & (x <= hi))
    x, y, w = x[keep], y[keep], w[keep]
    points = {"n": len(x), "sum": [x.sum(), y.sum(), w.sum(), (w * y * y).sum()], "fnv_xy": fnv([x, y])}
    if not local:
        points.update({"x": x, "y": y, "w": w})
    return {"limits": item["Limits"][1], "scale": sample["Scale"][0], "instrument": i, "geometry": sample["Type"],
            "gonio_radius": sample["Gonio. radius"],
            "displacement": {k: sample[k][0] if k in sample else 0.0 for k in ("Shift", "Transparency", "DisplaceX", "DisplaceY")},
            "absorption": {k: sample[k][0] if k in sample else 0.0 for k in ("Absorption", "SurfRoughA", "SurfRoughB")},
            "background": {"type": bk[0], "coeffs": bk[3:3 + bk[2]]}, "points": points}


def known(name: str, instrument: set[str]) -> bool:
    if any(re.fullmatch(k, name) for k in KNOWN):
        return True
    m = re.fullmatch(r":\d+:(.+)", name)
    return bool(m) and m.group(1) in INST_ALL and m.group(1) in instrument


def refined(phases: dict, histograms: dict, hist: str | None, rigid: dict, bodies: dict[str, list]) -> list[str]:
    """Names GSAS-II would vary, without those its symmetry ties or holds, in the project's numbering."""
    dependent, held = set(), set()
    store, hold = G2mv.StoreEquivalence, G2mv.StoreHold
    G2mv.InitVars()
    G2mv.StoreEquivalence = lambda ind, deps, *a, **k: dependent.update(d[0] if isinstance(d, (list, tuple)) else d for d in deps)
    G2mv.StoreHold = lambda name, *a, **k: held.add(name)
    try:
        ids = rigid.get("RBIds", {"Vector": [], "Residue": [], "Spin": []})
        vary = list(G2stIO.GetPhaseData(phases, RestraintDict={}, rbIds=ids, Print=False)[2])
        if hist:
            vary += G2stIO.GetHistogramPhaseData(phases, histograms, Print=False, resetRefList=False)[0]
            vary += G2stIO.GetHistogramData(histograms, Print=False)[0]
    finally:
        G2mv.StoreEquivalence, G2mv.StoreHold = store, hold
    inst = set(histograms[hist]["Instrument Parameters"][0]) if hist else set()
    hid = str(histograms[hist]["hId"]) if hist else None
    tied_bodies = {re.sub(r"RBRP[xyz]", "RBRP", d) for d in dependent}
    out = []
    for n in dict.fromkeys(vary):
        if n in dependent or n in held:
            continue
        part = n.split(":")
        if part[1] not in ("", hid) or (part[0] == "" and part[1] == ""):
            continue
        if part[1]:
            part[1] = "0"
        if part[0] == "" and part[1] == "":
            continue
        if len(part) == 5:
            if re.sub(r"RBRP[xyz]", "RBRP", n) in tied_bodies:
                continue
            part = part[:4]
        part[2] = re.sub(r"^d(A[xyz])$", r"\1", part[2])
        name = ":".join(part)
        if re.fullmatch(UIJ, name) or not known(name, inst):
            print(f"  refine flag of {n} is not in the project model")
            continue
        m = re.fullmatch(r"(\d+)::A[xyz]:(\d+)", name)
        if m:
            ph = list(phases)[int(m.group(1))]
            cx, ct, cs, cia = phases[ph]["General"]["AtomPtrs"]
            if any(b and phases[ph]["Atoms"][int(m.group(2))][ct - 1] in b["atoms"] for b in bodies[ph]):
                continue
        out.append(name)
    return out


def constraints(tree: dict, hid: str | None, instrument: set[str]) -> list[dict]:
    rows = []
    for key, lst in tree.items():
        if key.startswith("_"):
            continue
        for row in lst:
            terms, total, kind = row[:-3], row[-3], row[-1]
            if kind == "f":
                continue
            if kind == "h":
                terms = terms[:1]
            names = []
            for m, v in terms:
                s = str(v)
                part = s.split(":")
                if "?" in s or (part[1] and part[1] != hid):
                    continue
                if part[1]:
                    part[1] = "0"
                part[2] = re.sub(r"^d(A[xyz])$", r"\1", part[2])
                names.append((":".join(part[:4]), float(m)))
            if kind == "c":
                names = list(dict(names).items())
            if len(names) < (2 if kind == "e" else 1) or not all(known(n, instrument) or re.fullmatch(UIJ, n) for n, _ in names):
                print(f"  constraint {[str(t[1]) for t in terms]} ({kind}) is not in the project model")
                continue
            rows.append({"kind": {"c": "equation", "e": "equiv", "h": "hold"}[kind], "vars": [n for n, _ in names],
                         "mults": [m or 1.0 if kind == "e" else m for _, m in names],
                         "total": float(total) if kind == "c" else None})
    return rows


def last_fit(cov: dict, phases: list[int | None], hid: str | None) -> dict | None:
    """``phases``: file index to project index."""
    rv = cov.get("Rvals", {})
    if "Rwp" not in rv:
        return None
    rows = [{"name": n, "value": v, "sigma": s} for n, v, s in zip(cov.get("varyList", []), cov.get("variables", []), cov.get("sig", []))]
    seen = {r["name"] for r in rows}
    rows += [{"name": n, "value": v[0], "sigma": v[1]} for n, v in cov.get("depSigDict", {}).items() if n not in seen]
    kept = []
    for r in rows:
        part = r["name"].split(":")
        if part[0]:
            new = phases[int(part[0])]
            if new is None:
                continue
            part[0] = str(new)
        if part[1]:
            if part[1] != hid:
                continue
            part[1] = "0"
        kept.append({**r, "name": ":".join(part)})
    rows = kept
    return {"rwp": rv["Rwp"], "gof": rv.get("GOF"), "chisq": rv.get("chisq"), "nobs": rv.get("Nobs"),
            "converged": bool(rv.get("converged")), "parameters": rows}


def dump(path: Path, hist: str | None, local: bool) -> dict:
    tree, names = G2stIO.GetFullGPX(str(path))
    all_hists = [n[0] for n in names if n[0].startswith("PWDR")]
    histograms, used = G2stIO.GetUsedHistogramsAndPhases(str(path))
    rigid = tree.get("Rigid bodies", {}).get("data", {})
    every = {k: v for k, v in tree.get("Phases", {}).items() if k != "data"}
    if hist is None and all_hists:
        hist = next((h for h in all_hists if h in histograms), all_hists[0])
    linked = hist in histograms
    if linked:
        phases = {k: v for k, v in used.items() if hist in v["Histograms"] and v["Histograms"][hist].get("Use", True)}
        one = {hist: histograms[hist]}
    else:
        # A histogram no phase uses still comes with the phases of the file.
        phases, one = every, {}
        for h, item in G2stIO.GetHistograms(str(path), [hist] if hist else []).items():
            one[h] = {**item, "hId": all_hists.index(h)}
    for p, ph in enumerate(phases.values()):
        ph["pId"] = p
    G2obj.IndexAllIds(one, phases)
    out_phases, bodies = [], {}
    for k, ph in phases.items():
        d, bodies[k] = phase_dump(k, ph, hist if linked else None, rigid)
        out_phases.append(d)
    inst = set(one[hist]["Instrument Parameters"][0]) if hist else set()
    hid = str(one[hist]["hId"]) if hist else None
    return plain({
        "histograms": all_hists,
        "histogram": histogram_dump(hist, tree[hist], local) if hist else None,
        "phases": out_phases,
        "refine": refined(phases, one, hist, rigid, bodies),
        "constraints": constraints(tree["Constraints"]["data"], hid, inst),
        "last_fit": last_fit(tree.get("Covariance", {}).get("data", {}), [list(phases).index(n) if n in phases else None for n in G2stIO.GetPhaseNames(str(path))],
                             str(G2stIO.GetHistogramNames(str(path), ["PWDR", "HKLF"]).index(hist)) if hist else None)})


def main(argv: list[str]) -> int:
    print("GSASIIpath", GSASIIpath.GetVersionNumber())
    OUT.mkdir(parents=True, exist_ok=True)
    cases = []
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        syn = OUT / "syn.gpx"
        if "--keep-syn" not in argv:
            make_syn(syn, tmp)
        raw = syn.read_bytes()
        if any(find_path(v, k) for k, v in G2stIO.GetFullGPX(str(syn))[0].items()):
            return 1
        for word in (b"/Users", b"/private", b"/var/folders", os.environ.get("USER", "\0").encode()):
            if word in raw:
                raise SystemExit(f"syn.gpx holds {word!r}")
        for case, hist in (("syn", None), ("syn_tof", "PWDR syn tof")):
            print(case)
            (OUT / f"{case}.json").write_text(json.dumps(dump(syn, hist, False), indent=1) + "\n", encoding="utf-8")
            cases.append({"case": case, "gpx": "syn.gpx", "histogram": hist, "local_only": False, "sha256": sha256(syn)})
        for case, (src, member) in LOCAL.items():
            if not src.is_file():
                print(f"skipped: {src} not present")
                continue
            print(case)
            add_pseudo_atoms()
            path = src
            if member:
                path = tmp / f"{case}.gpx"
                path.write_bytes(zipfile.ZipFile(src).read(member))
            (OUT / f"{case}.json").write_text(json.dumps(dump(path, None, True), indent=1) + "\n", encoding="utf-8")
            cases.append({"case": case, "gpx": str(src.relative_to(ROOT)), "member": member, "histogram": None,
                          "local_only": True, "sha256": sha256(path)})
    files = [syn, *(OUT / f"{c['case']}.json" for c in cases)]
    digests = {str(p.relative_to(ROOT)): sha256(p) for p in files}
    (OUT / "manifest.json").write_text(json.dumps({"gsasii": "5.10.3", "cases": cases, "sha256": digests}, indent=1) + "\n", encoding="utf-8")
    print(f"GPX_GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
