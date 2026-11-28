# SPDX-License-Identifier: Apache-2.0
"""Build a GSAS-II project from a CLAVISXRD export bundle.

Run it in the unpacked bundle with the Python of a GSAS-II 5 installation:

    python make_gpx.py [project.gpx]

GSAS-II reads the CIF, pattern and instrument files; every value, refine flag, constraint and rigid
body is then set from project.json. The script stops, naming the parameter, when GSAS-II does not
have one that the project refines or constrains.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np
from GSASII import GSASIIElem as G2elem
from GSASII import GSASIIlattice as G2lat
from GSASII import GSASIImath as G2mth
from GSASII import GSASIIobj as G2obj
from GSASII import GSASIIscriptable as G2sc
from GSASII import GSASIIspc as G2spc
from GSASII import GSASIIstrIO as G2stIO

HERE = Path(__file__).resolve().parent
SAMPLE = {"Shift": "displacement", "Transparency": "displacement", "DisplaceX": "displacement", "DisplaceY": "displacement",
          "Absorption": "absorption", "SurfRoughA": "absorption", "SurfRoughB": "absorption"}


def stop(text):
    sys.exit(f"make_gpx.py: {text}")


def note(text):
    print(f"note: {text}")


def register_pseudo_atoms(table):
    """Pseudo atoms (Wa = H2O, ...) for this process; a plain GSAS-II does not know them."""
    from GSASII import ElementTable as ET
    from GSASII import atmdata
    names = [e[0][0] for e in ET.ElTable]
    for sym, t in table.items():
        atmdata.XrayFF[sym] = {"Z": t["Z"], "fa": t["fa"], "fb": t["fb"], "fc": t["fc"]}
        atmdata.AtmSize[sym] = atmdata.AtmSize["O"]
        atmdata.ElecFF[sym] = dict(atmdata.ElecFF["O"])
        atmdata.AtmBlens[sym + "_"] = {"Mass": t["mass"], "SL": [0.0, 0.0], "SA": 0.0}
        if sym not in names:
            ET.ElTable.append(([sym],) + tuple(ET.ElTable[names.index("O")][1:]))
    note("this project has pseudo atoms (" + ", ".join(f"{s} = {t['formula']}" for s, t in table.items())
         + "); GSAS-II knows them only in a process that registers them as this script does")


def set_phase(data, ph, flags):
    gen = data["General"]
    err, sg = G2spc.SpcGroup(ph["space_group"])
    if err:
        stop(f"phase {ph['name']}: space group {ph['space_group']}: {G2spc.SGErrors(err)}")
    gen["SGData"] = sg
    gen["Cell"][0] = flags["cell"]
    gen["Cell"][1:7] = ph["cell"]
    gen["Cell"][7] = G2lat.calc_V(G2lat.cell2A(ph["cell"]))
    cx, ct, cs, cia = gen["AtomPtrs"]
    rows = data["Atoms"]
    if len(rows) != len(ph["atoms"]):
        stop(f"phase {ph['name']}: GSAS-II read {len(rows)} of {len(ph['atoms'])} atoms")
    isotopes = {}
    for i, (row, a) in enumerate(zip(rows, ph["atoms"])):
        mass, kind = re.fullmatch(r"(\d*)(.+)", a["type"]).groups()
        if mass and kind == "H":
            mass, kind = "", {"1": "H", "2": "D", "3": "T"}[mass]
        if isotopes.setdefault(kind, mass) != mass:
            stop(f"phase {ph['name']}: GSAS-II takes one isotope of {kind} per phase")
        row[ct - 1:ct + 2] = [a["label"], kind, flags["atoms"].get(i, "")]
        row[cx:cx + 4] = [*a["xyz"], a["occ"]]
        # SytSym miscounts a site within 1e-9 of a cell edge.
        row[cs:cs + 2] = G2spc.SytSym(np.round(a["xyz"], 6), sg)[:2]
        if row[cs + 1] != a["mult"]:
            note(f"phase {ph['name']}: {a['label']} has site multiplicity {row[cs + 1]} in GSAS-II, {a['mult']} in the project")
        uij = a.get("uij") or [0.0] * 6
        row[cia:cia + 8] = [a["adp"], a.get("uiso", sum(uij[:3]) / 3.0), *uij]
    gen["Isotope"] = {kind: mass for kind, mass in isotopes.items() if mass}
    G2elem.SetupGeneral(data, None)


def kept_bodies(project):
    """Bodies GSAS-II can hold, by phase: it gives every atom of a body one occupancy of its own."""
    used = set(project.get("refine", [])) | {v for row in project.get("constraints", []) for v in row["vars"]}
    kept = []
    for p, ph in enumerate(project["phases"]):
        atoms = {a["label"]: (i, a["occ"]) for i, a in enumerate(ph["atoms"])}
        kept.append([])
        for b, body in enumerate(ph.get("bodies", [])):
            members = [atoms[label] for label in body["atoms"]]
            if len({occ for _, occ in members}) == 1 and not any(f"{p}::Afrac:{i}" in used for i, _ in members):
                kept[p].append(b)
                continue
            note(f"phase {ph['name']}: rigid body {body['name']} left out; GSAS-II cannot give its atoms their own occupancies. "
                 "The atoms keep their positions")
            lost = sorted(n for n in project.get("refine", []) if re.fullmatch(rf"{p}::RBR(P|rot)[xyz]:{b}", n))
            if lost:
                note("not refined in the GSAS-II project: " + ", ".join(lost))
    return kept


def set_bodies(proj, data, ph, flags, kept):
    """One residue body per definition."""
    if not kept:
        return
    gen = data["General"]
    cx, ct, cia = gen["AtomPtrs"][0], gen["AtomPtrs"][1], gen["AtomPtrs"][3]
    rows = {r[ct - 1]: r for r in data["Atoms"]}
    tree = proj.data["Rigid bodies"]["data"]
    tree.setdefault("Vector", {"AtInfo": {}})
    tree.setdefault("Residue", {"AtInfo": {}})
    ids = tree.setdefault("RBIds", {"Vector": [], "Residue": [], "Spin": []})
    models = []
    for b in kept:
        body = ph["bodies"][b]
        xyz, orient, axis = np.array(body["xyz"], float), np.array(body["orient"], float), body["sym_axis"]
        turn = np.array(body.get("rotation", [0.0] * 3), float)
        if turn.any() or np.linalg.norm(orient[1:]) < 1e-6:
            # The whole orientation goes into the body coordinates, short of a quarter turn about z.
            q = orient if np.linalg.norm(orient[1:]) < 1e-6 else G2mth.QsymAxis(orient, axis)
            if turn.any():
                q = G2mth.prodQQ(G2mth.AVdeg2Q(np.linalg.norm(turn), turn), q)
            axis = [0.0, 0.0, 1.0]
            orient = G2mth.AVdeg2Q(90.0, axis)
            q = G2mth.prodQQ(G2mth.invQ(orient), q)
            xyz = np.array([G2mth.prodQVQ(q, x) for x in xyz])
        members = [rows[label] for label in body["atoms"]]
        rid = 700000000 + len(ids["Residue"])
        tree["Residue"][rid] = {
            "RBname": body["name"].split(":")[0], "rbXYZ": xyz, "rbTypes": [r[ct] for r in members],
            "atNames": list(body["atoms"]), "rbRef": [0, 1, min(2, len(members) - 1), False], "rbSeq": [], "SelSeq": [0, 0],
            "useCount": 1, "molCent": False, "symAxis": axis}
        for r in members:
            tree["Residue"]["AtInfo"].setdefault(r[ct], [1.0, (144, 144, 144)])
        ids["Residue"].append(rid)
        models.append({
            "RBId": rid, "RBname": body["name"], "Ids": [r[cia + 8] for r in members],
            "Orig": [np.array(body["origin"], float), b in flags["origins"]],
            "Orient": [orient, "AV" if b in flags["turns"] else " "], "Torsions": [], "numChain": "",
            "AtomFrac": [members[0][cx + 3], False], "SytSym": "1", "ThermalMotion": ["None", [0.0] * 21, [False] * 21], "symAxis": axis})
    data["RBModels"] = {"Residue": models}


def read_flags(project):
    """GSAS-II refine flags from parameter names; they act on whole atoms, cells and backgrounds."""
    h = {"background": False, "sample": set(), "inst": set(), "peaks": set()}
    phases = [{"cell": False, "atoms": {}, "origins": set(), "turns": set(), "hap": set()} for _ in project["phases"]]
    letters = {"Ax": "X", "Ay": "X", "Az": "X", "Afrac": "F", "AUiso": "U", **{f"AU{k}": "U" for k in (11, 22, 33, 12, 13, 23)}}
    for name in project.get("refine", []):
        m = re.fullmatch(r"(\d*):(0?):([^:]+)(?::(\d+))?", name)
        if not m or (m[1] and int(m[1]) >= len(phases)):
            stop(f"refined parameter {name} is not in the project")
        p, hist, key, i = m.groups()
        ph = phases[int(p)] if p else None
        if ph is None and key.startswith("Back;"):
            h["background"] = True
        elif ph is None and re.fullmatch(r"BkPk(pos|int|sig|gam);\d+", key):
            h["peaks"].add(key)
        elif ph is None and (key == "Scale" or SAMPLE.get(key) == "displacement"):
            h["sample"].add(key)
        elif ph is None:
            h["inst"].add(key)
        elif hist and key in ("Scale", "Size;i", "Mustrain;i", "Size;mx", "Mustrain;mx"):
            ph["hap"].add(key)
        elif re.fullmatch("A[0-5]", key) and i is None:
            ph["cell"] = True
        elif key in letters and i is not None:
            have = ph["atoms"].get(int(i), "")
            ph["atoms"][int(i)] = "".join(c for c in "FXU" if c in have + letters[key])
        elif key.startswith("RBRP") and i is not None:
            ph["origins"].add(int(i))
        elif key.startswith("RBRrot") and i is not None:
            ph["turns"].add(int(i))
        else:
            stop(f"refined parameter {name} has no GSAS-II counterpart")
    return h, phases


def set_histogram(proj, project, flags):
    hist = project["histogram"]
    g2 = proj.add_powder_histogram(str(HERE / "data_1.xye"), str(HERE / "inst_1.instprm"), phases="all", fmthint="xye")
    # The importer drops points without intensity and moves time-of-flight points to bin centres.
    x, y, sigma = np.loadtxt(HERE / "data_1.xye", unpack=True, ndmin=2)
    zero = np.zeros_like(y)
    g2.data["data"][1] = np.ma.array(np.vstack((x, y, 1.0 / sigma**2, zero, zero, zero)), mask=False)
    g2.data["data"][0]["wtFactor"] = 1.0
    g2.data["Limits"] = [(float(x[0]), float(x[-1])), [float(v) for v in hist["limits"]]]
    coeffs = hist["background"]["coeffs"]
    g2.data["Background"][0] = [hist["background"]["type"], flags["background"], len(coeffs), *coeffs]
    peaks = hist["background"].get("peaks", [])
    g2.data["Background"][1]["nPeaks"] = len(peaks)
    g2.data["Background"][1]["peaksList"] = [
        [v for k in ("pos", "int", "sig", "gam") for v in (pk[k], f"BkPk{k};{n}" in flags["peaks"])] for n, pk in enumerate(peaks)]
    sample =g2.data["Sample Parameters"]
    sample["Type"] = hist["geometry"]
    sample["Gonio. radius"] = hist["gonio_radius"]
    sample["Scale"] = [hist["scale"], "Scale" in flags["sample"]]
    for key, part in SAMPLE.items():
        value = hist[part][key]
        used = ("Shift", "Transparency", "SurfRoughA", "SurfRoughB") if "Bragg" in hist["geometry"] else (
            "DisplaceX", "DisplaceY", "Absorption")
        sample.pop(key, None)
        if key in used:
            sample[key] = [value, key in flags["sample"]]
        elif key in flags["sample"] or value:
            stop(f"{key} does not belong to the {hist['geometry']} geometry")
    inst = g2.data["Instrument Parameters"][0]
    for key in inst:
        if len(inst[key]) > 2:
            inst[key][2] = key in flags["inst"]
    if flags["inst"] - set(inst):
        stop(f"refined parameter :0:{min(flags['inst'] - set(inst))} is not an instrument parameter")
    return g2


def set_hap(data, name, ph, flags):
    hap = data["Histograms"][name]
    hap["Use"], hap["LeBail"] = True, False
    hap["Scale"] = [ph["scale"], "Scale" in flags["hap"]]
    for key, part, flag in (("Size", "size", "Size;i"), ("Mustrain", "mustrain", "Mustrain;i")):
        hap[key][0] = ph[part]["model"]
        hap[key][1][0], hap[key][1][2] = ph[part]["value"], ph[part]["mix"]
        hap[key][2][0], hap[key][2][2] = flag in flags["hap"], f"{key};mx" in flags["hap"]


def parameters(path):
    """Names of every parameter GSAS-II has for the saved project."""
    histograms, phases = G2stIO.GetUsedHistogramsAndPhases(path)
    rigid = G2stIO.GetFullGPX(path)[0].get("Rigid bodies", {}).get("data", {})
    ids = rigid.get("RBIds") or {"Vector": [], "Residue": [], "Spin": []}
    names = set(G2stIO.GetPhaseData(phases, RestraintDict={}, rbIds=ids, Print=False)[3])
    names |= set(G2stIO.GetHistogramPhaseData(phases, histograms, Print=False, resetRefList=False)[1])
    names |= set(G2stIO.GetHistogramData(histograms, Print=False)[1])
    return names


def set_constraints(proj, project, kept):
    rows = project.get("constraints", [])
    if not rows:
        return
    # GSAS-II numbers residue bodies by phase and, in a last field, by definition.
    places = [(p, b, k) for p, bodies in enumerate(kept) for k, b in enumerate(bodies)]
    numbers = {(p, b): f"{k}:{n}" for n, (p, b, k) in enumerate(places)}
    proj.index_ids()
    known = parameters(proj.filename)
    tree = proj.data["Constraints"]["data"]
    for row in rows:
        terms = []
        for mult, name in zip(row["mults"], row["vars"]):
            full = re.sub(r"^(\d+)::(A[xyz]):", r"\1::d\2:", name)
            m = re.fullmatch(r"(\d+)::(RBRP[xyz]):(\d+)", name)
            if m:
                full = f"{m[1]}::{m[2]}:{numbers.get((int(m[1]), int(m[3])), '?')}"
            if full not in known:
                stop(f"constraint on {name}: GSAS-II has no such parameter in this project")
            terms.append([float(mult), G2obj.G2VarObj(full)])
        scope = G2sc._constr_type(terms[0][1])
        if row["kind"] == "equation":
            tree[scope].append([*terms, float(row["total"]), None, "c"])
        elif row["kind"] == "equiv":
            tree[scope].append([*terms, None, None, "e"])
        elif row["kind"] == "hold":
            for _, var in terms:
                tree[G2sc._constr_type(var)].append([[1.0, var], None, None, "h"])
        else:
            stop(f"constraint kind {row['kind']} is not known")


def main(argv):
    out = Path(argv[0] if argv else HERE / "project.gpx").resolve()
    if out.exists():
        stop(f"{out} exists")
    project = json.loads((HERE / "project.json").read_text(encoding="utf-8"))
    pseudo = HERE / "pseudo_atoms.json"
    if pseudo.is_file():
        register_pseudo_atoms(json.loads(pseudo.read_text(encoding="utf-8")))
    h_flags, p_flags = read_flags(project)
    proj = G2sc.G2Project(newgpx=str(out))
    for n, ph in enumerate(project["phases"], 1):
        g2 = proj.add_phase(str(HERE / f"phase_{n}.cif"), phasename=ph["name"], fmthint="CIF")
        set_phase(g2.data, ph, p_flags[n - 1])
    h = set_histogram(proj, project, h_flags)
    kept = kept_bodies(project)
    for g2, ph, flags, bodies in zip(proj.phases(), project["phases"], p_flags, kept):
        set_hap(g2.data, h.name, ph, flags)
        set_bodies(proj, g2.data, ph, flags, bodies)
    proj.save()
    set_constraints(proj, project, kept)
    proj.save()
    print(f"GPX_WRITTEN {out}")


if __name__ == "__main__":
    main(sys.argv[1:])
