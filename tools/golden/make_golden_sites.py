# SPDX-License-Identifier: Apache-2.0
"""Goldens for the site table and for a guest that leaves a special position (plan P3-C), from
upstream GSAS-II.

Writes ``fixtures/golden/sites/``:

- ``points.json``   for the space groups of the shipped frameworks, a list of points with the
  Wyckoff letter and multiplicity of the International Tables (typed here) and GSAS-II's own
  multiplicity and site-symmetry symbol (``GSASIIspc.SytSym``); the script stops when the two
  multiplicities differ. Every special point is also given 0.002 off its site and as general.
- ``offcentre_*``   sI with a rigid CO2 in the small cage. ``offcentre_start.json`` has it on the
  cage centre (C on 2a), ``offcentre_truth.json`` 0.44 A off it (all atoms general), both at the
  same cage occupancy; ``offcentre_data.csv`` is simulated from the truth with seeded noise;
  forward patterns of both; ``offcentre_refine.json`` holds GSAS-II's refinement of the body origin
  from 0.05 A off the centre, with the site counts GSAS-II keeps and the ones it computes.

Usage (repo root): node .litclaude/tmp/sh.mjs g2.sh make_golden_sites.py
"""
from __future__ import annotations

import copy
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import GSASIIpath  # noqa: E402
from GSASII import GSASIIlattice as G2lat  # noqa: E402
from GSASII import GSASIIspc as G2spc  # noqa: E402
import make_golden_guests as G  # noqa: E402
import make_golden_refine as R  # noqa: E402

ROOT = R.ROOT
OUT = ROOT / "fixtures/golden/sites"
SEED = 20261131
NEAR = 0.002
X, Y, Z = 0.1837, 0.3101, 0.1163

# Space group -> (framework, [(Wyckoff letter, multiplicity, representative point)]).
TABLE = {
    "P m -3 n": ("sI", [
        ("a", 2, [0, 0, 0]), ("b", 6, [0, 0.5, 0.5]), ("c", 6, [0.25, 0, 0.5]), ("d", 6, [0.25, 0.5, 0]),
        ("e", 8, [0.25, 0.25, 0.25]), ("f", 12, [X, 0, 0]), ("g", 12, [X, 0, 0.5]), ("h", 12, [X, 0.5, 0]),
        ("i", 16, [X, X, X]), ("j", 24, [0.25, Y, Y + 0.5]), ("k", 24, [0, Y, Z]), ("l", 48, [X, Y, Z])]),
    "F d -3 m": ("sII", [
        ("a", 8, [0.125, 0.125, 0.125]), ("b", 8, [0.375, 0.375, 0.375]), ("c", 16, [0, 0, 0]),
        ("d", 16, [0.5, 0.5, 0.5]), ("e", 32, [X, X, X]), ("f", 48, [X, 0.125, 0.125]), ("g", 96, [X, X, Z]),
        ("h", 96, [0, Y, -Y]), ("i", 192, [X, Y, Z])]),
    "P 6/m m m": ("sH", [
        ("a", 1, [0, 0, 0]), ("b", 1, [0, 0, 0.5]), ("c", 2, [1 / 3, 2 / 3, 0]), ("d", 2, [1 / 3, 2 / 3, 0.5]),
        ("e", 2, [0, 0, Z]), ("f", 3, [0.5, 0, 0]), ("g", 3, [0.5, 0, 0.5]), ("h", 4, [1 / 3, 2 / 3, Z]),
        ("i", 6, [0.5, 0, Z]), ("j", 6, [X, 0, 0]), ("k", 6, [X, 0, 0.5]), ("l", 6, [X, 2 * X, 0]),
        ("m", 6, [X, 2 * X, 0.5]), ("n", 12, [X, 0, Z]), ("o", 12, [X, 2 * X, Z]), ("p", 12, [X, Y, 0]),
        ("q", 12, [X, Y, 0.5]), ("r", 24, [X, Y, Z])]),
    "P -4": ("TBAB", [
        ("a", 1, [0, 0, 0]), ("b", 1, [0, 0, 0.5]), ("c", 1, [0.5, 0.5, 0]), ("d", 1, [0.5, 0.5, 0.5]),
        ("e", 2, [0, 0, Z]), ("f", 2, [0.5, 0.5, Z]), ("g", 2, [0, 0.5, Z]), ("h", 4, [X, Y, Z])]),
    "P m m a": ("TBPB", [
        ("a", 2, [0, 0, 0]), ("b", 2, [0, 0.5, 0]), ("c", 2, [0, 0, 0.5]), ("d", 2, [0, 0.5, 0.5]),
        ("e", 2, [0.25, 0, Z]), ("f", 2, [0.25, 0.5, Z]), ("g", 4, [0, Y, 0]), ("h", 4, [0, Y, 0.5]),
        ("i", 4, [X, 0, Z]), ("j", 4, [X, 0.5, Z]), ("k", 4, [0.25, Y, Z]), ("l", 8, [X, Y, Z])]),
}
NUDGE = np.array([0.7, -0.45, 1.3])

CO2 = (["C", "O", "O"], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.16], [0.0, 0.0, -1.16]])
THETA = 0.8
ORIENT = [0.83, 0.21, -0.37, 0.36]
TRUTH_OFFSET = [0.30, -0.20, 0.25]
REFINE_START = 0.05 / float(np.linalg.norm(TRUTH_OFFSET))
REFINE_CALLS = 6


def sytsym(sg: dict, xyz) -> dict:
    sym, mult = G2spc.SytSym(np.array(xyz, float), sg)[:2]
    return {"site_symmetry": sym.strip(), "mult": int(mult)}


def points() -> dict:
    out = {}
    for name, (framework, rows) in TABLE.items():
        err, sg = G2spc.SpcGroup(name)
        if err:
            raise SystemExit(f"{name}: {G2spc.SGErrors(err)}")
        general = max(m for _, m, _ in rows)
        listed = []
        for letter, mult, xyz in rows:
            got = sytsym(sg, xyz)
            if got["mult"] != mult:
                raise SystemExit(f"{name} {mult}{letter} at {xyz}: GSAS-II counts {got['mult']}")
            listed.append({"wyckoff": f"{mult}{letter}", "xyz": [float(v) for v in xyz], **got})
            if mult < general:
                near = (np.array(xyz, float) + NEAR * NUDGE).tolist()
                off = sytsym(sg, near)
                if off["mult"] != general:
                    raise SystemExit(f"{name} {mult}{letter}: the nudged point is not general")
                listed.append({"wyckoff": f"{general}{rows[-1][0]}", "near": f"{mult}{letter}", "xyz": near, **off})
        out[name] = {"framework": framework, "space_group": sg["SpGrp"], "general": general, "points": listed}
        print(f"GOLDEN sites {name}: {len(listed)} points")
    return out


def co2_case(tmp: Path, name: str, offset) -> G.Case:
    case = G.Case(tmp, name, "sI-CH4", "sI")
    case.place("CO2", "SC", THETA, (offset, ORIENT))
    case.simulate()
    return case


def site_rows(case: G.Case) -> list[dict]:
    sg = case.model.proj.phases()[0].data["General"]["SGData"]
    group = case.groups[0]
    return [{"label": a.label, "xyz": [float(v) for v in a.coordinates], "stored_mult": int(a.mult),
             "occ": float(a.occupancy), **sytsym(sg, a.coordinates)}
            for a in case.model.proj.phases()[0].atoms() if a.label in group["atoms"]]


def recount(case: G.Case):
    """Give every guest atom the site count of where it is, at the cage occupancy ``THETA``."""
    ph = case.model.proj.phases()[0]
    cx, _, cs, _ = ph.data["General"]["AtomPtrs"]
    group = case.groups[0]
    for row in ph.data["Atoms"]:
        if row[0] in group["atoms"]:
            sym, mult = G2spc.SytSym(np.array(row[cx:cx + 3], float), ph.data["General"]["SGData"])[:2]
            row[cs], row[cs + 1], row[cx + 3] = sym, mult, THETA * group["cages_per_cell"] / mult
    case.model.proj.save()
    case.model.reload()


def offcentre(tmp: Path) -> dict:
    truth = co2_case(tmp, "offcentre_truth", TRUTH_OFFSET)
    data_ref = G.noisy(truth, "offcentre", SEED)
    record = G.truth_record(truth, "offcentre_truth", data_ref, [
        "synthetic: sI host of fixtures/structures/sI-CH4.cif, rigid CO2 in SC, 0.44 A off the cage centre"])
    G.dump(OUT / "offcentre_truth.json", record)
    truth_rwp = record["Rwp"]
    a = np.asarray(truth.model.h.data["data"][1], float)

    start = co2_case(tmp, "offcentre_start", [0.0, 0.0, 0.0])
    R.set_pattern(start.model, a[0], a[1], a[2])
    start.model.proj.save()
    start.model.reload()
    R.evaluate(start.model)
    p = start.project("offcentre_start", data_ref, ["the CO2 of the truth moved onto the cage centre, same cage occupancy"])
    p["Rwp"] = G.rwp_of(start.model)
    p["truth_offset"] = TRUTH_OFFSET
    G.dump(OUT / "offcentre_start.json", p)
    R.write_forward(start.model, OUT / "offcentre_start_forward.csv", False)
    sites = {"start": site_rows(start), "truth": site_rows(truth)}

    case, group, body = start, start.groups[0], start.bodies[0]
    bmat = G2lat.cell2AB(case.cell)[1]
    amat = G2lat.cell2AB(case.cell)[0]
    centre = np.array(G.CENTRES["sI"]["SC"], float)
    origin0 = (centre + bmat @ (REFINE_START * np.array(TRUTH_OFFSET))).tolist()
    want = centre + bmat @ np.array(TRUTH_OFFSET)
    elements, xyz = G.MOLECULES["CO2"]
    atoms = case.atoms()
    for label, x in zip(group["atoms"], G.positions(case.cell, xyz, origin0, body["orient"])):
        atoms[label].coordinates = [float(v) for v in x]
    case.model.proj.save()
    case.model.reload()
    recount(case)
    atoms = case.atoms()
    ph = case.model.proj.phases()[0]
    rb_id = 20261131
    tree = case.model.proj.data["Rigid bodies"]["data"]
    tree.setdefault("Residue", {"AtInfo": {}})
    tree.setdefault("RBIds", {"Vector": [], "Residue": [], "Spin": []})
    tree["Residue"].setdefault("AtInfo", {})
    for el in set(elements):
        tree["Residue"]["AtInfo"][el] = [1.0, (128, 128, 128)]
    tree["Residue"][rb_id] = {"RBname": "CO2", "rbXYZ": np.array(xyz, float), "rbTypes": list(elements),
                             "atNames": [f"{el}{i}" for i, el in enumerate(elements, 1)], "rbRef": [0, 1, 2, False],
                             "rbSeq": [], "SelSeq": [0, 0], "useCount": 1, "molCent": False, "symAxis": G.SYM_AXIS}
    tree["RBIds"]["Residue"] = list(tree["RBIds"].get("Residue", [])) + [rb_id]
    obj = {"RBId": rb_id, "RBname": "CO2", "Orig": [list(origin0), True], "Orient": [np.array(body["orient"]), " "],
           "Ids": [atoms[label].ranId for label in group["atoms"]], "Torsions": [],
           "ThermalMotion": ["None", [0.0] * 21, [False] * 21],
           "AtomFrac": [float(atoms[group["atoms"][0]].occupancy), False], "numChain": "", "showAxes": False,
           "symAxis": G.SYM_AXIS, "SytSym": "1"}
    ph.data["RBModels"] = {"Residue": [obj]}
    case.model.proj.save()
    case.model.reload()
    R.evaluate(case.model)
    case.bodies[0] = body | {"origin": origin0}
    nudged = case.project("offcentre_refine_start", data_ref, ["the CO2 0.05 A off the cage centre towards the truth"])
    nudged["Rwp"] = G.rwp_of(case.model)
    G.dump(OUT / "offcentre_refine_start.json", nudged)

    calls = []
    for k in range(REFINE_CALLS):
        R.clear_flags(case.model)
        case.model.proj.data["Controls"]["data"].update(copy.deepcopy(R.CONTROLS))
        case.model.proj.save()
        case.model.proj.refine()
        case.model.reload()
        rec = R.stage_record(case.model, f"call{k + 1}", ["rigid body origin"])
        rb = case.model.proj.phases()[0].data["RBModels"]["Residue"][0]
        origin = np.array(rb["Orig"][0], float)
        calls.append({"Rwp": rec["Rwp"], "GOF": rec["GOF"], "vary": rec["vary"], "origin": origin.tolist(),
                      "distance_to_truth": float(np.linalg.norm(amat @ (origin - want)))})
        print(f"  offcentre call {k + 1}: Rwp={rec['Rwp']:.4f} origin {calls[-1]['distance_to_truth']:.4f} A from the truth")
    sites["refined"] = site_rows(case)
    G.dump(OUT / "offcentre_refine.json", {
        "theta": THETA, "truth_Rwp": truth_rwp, "centre_Rwp": p["Rwp"], "start_Rwp": nudged["Rwp"],
        "start_origin": origin0, "truth_origin": want.tolist(), "calls": calls, "sites": sites,
        "note": "stored_mult is what the GSAS-II atom row holds, mult and site_symmetry what GSASIIspc.SytSym "
                "gives at the atom's position; occ is the atom fraction, theta = mult * occ / cages per cell"})
    print(f"GOLDEN offcentre Rwp centre {p['Rwp']:.3f}, 0.05 A off {nudged['Rwp']:.3f} -> {calls[-1]['Rwp']:.4f} "
          f"(truth {truth_rwp:.4f}); C sites {sites['start'][0]['mult']} -> {sites['truth'][0]['mult']}")
    return sites


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    G.OUT = OUT
    G.MOLECULES["CO2"] = CO2
    G.dump(OUT / "points.json", {"source": "Wyckoff letters, multiplicities and representative points: International "
                                           "Tables for Crystallography A (F d -3 m in origin choice 2); mult and "
                                           "site_symmetry: GSASIIspc.SytSym",
                                 "near_offset": (NEAR * NUDGE).tolist(), "groups": points()})
    with tempfile.TemporaryDirectory() as t:
        offcentre(Path(t))
    files = sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "manifest.json")
    G.dump(OUT / "manifest.json", {"generator": "tools/golden/make_golden_sites.py",
                                   "gsas2": {"version": GSASIIpath.GetVersionNumber()},
                                   "sha256": {str(p.relative_to(ROOT)): R.sha256(p) for p in files}})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
