# SPDX-License-Identifier: Apache-2.0
"""Goldens for guest models and start positions (plan P3-B), from upstream GSAS-II.

Writes ``fixtures/golden/guests/``. The host frameworks are those of ``fixtures/structures``; the
guest molecules are idealised ones written here (an R22-like CHClF2 tetrahedron, N2) and the
neohexane of the sH reference. Every pattern is a GSAS-II simulation with seeded Poisson noise.

- ``molecules.json``     the molecules (elements, mass-centred Cartesian coordinates in Å);
- ``a_*``  sI, rigid R22 in the large cage off its centre and turned, N2 in the small cage:
           ``a_truth.json`` (project with the bodies and the poses), ``a_data.csv``, ``a_forward.csv``;
- ``b_*``  the same with N2 also in the large cage: truth, data, forward pattern, and
           ``b_refine.json``: GSAS-II refinements of the two large-cage occupancies from offset
           starts, with the equation sum(m f) = 6 and without it;
- ``c_*``  model (a) with the R22 as a GSAS-II residue rigid body, started 0.2 Å and 10° away:
           ``c_start.json``, forward patterns at the truth and at the start, and ``c_refine.json`` (Rwp and
           distance to the truth per GSAS-II call; GSAS-II alternates between two states, see its note);
- ``d_*``  sH, Xe in the small and medium cages, rigid neohexane in the large one: truth, data,
           forward pattern and a start with other Xe occupancies.

Usage (repo root): node .litclaude/tmp/sh.mjs g2.sh make_golden_guests.py
"""
from __future__ import annotations

import copy
import json
import random
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from GSASII import GSASIIElem as G2elem  # noqa: E402
from GSASII import GSASIIlattice as G2lat  # noqa: E402
from GSASII import GSASIImath as G2mth  # noqa: E402
from GSASII import GSASIIspc as G2spc  # noqa: E402
import make_golden_refine as R  # noqa: E402

ROOT = R.ROOT
OUT = ROOT / "fixtures/golden/guests"
SEED = 20261129
HIST_SCALE = 40.0
BACKGROUND = [300.0, -40.0, 15.0, 0.0]
ZERO = -0.01
MASS = {"C": 12.011, "F": 18.998403, "H": 1.00794, "Cl": 35.453, "N": 14.0067, "O": 15.999, "Xe": 131.293}
CENTRES = {"sI": {"SC": [0.5, 0.5, 0.5], "LC": [1.0, 0.25, 0.5]},
           "sH": {"SC": [0.5, 0.5, 0.0], "MC": [2 / 3, 1 / 3, 0.5], "LC": [0.0, 0.0, 0.5]}}
GUEST_U = {"H": 0.045}
GUEST_U_OTHER = 0.03
SYM_AXIS = [0.0, 0.0, 1.0]

# Pose of each molecule: Cartesian offset of its origin from the cage centre (Å) and the GSAS-II
# orientation quaternion (r, i, j, k), normalised on use.
R22_POSE = ([0.25, -0.15, 0.30], [0.62, 0.31, -0.55, 0.46])
N2_SC_POSE = ([0.0, 0.0, 0.0], [0.90, 0.10, 0.30, -0.20])
N2_LC_POSE = ([-0.20, 0.10, 0.15], [0.50, -0.60, 0.20, 0.55])
C_START_OFFSET = [0.12, -0.10, 0.125]
C_START_TURN_DEG = 10.0
C_START_DIRECTION = [0.3, -0.5, 0.4, 0.6]


def mass_centred(elements: list[str], xyz) -> list[list[float]]:
    a = np.asarray(xyz, float)
    return (a - np.average(a, axis=0, weights=[MASS[e] for e in elements])).tolist()


def r22() -> tuple[list[str], list[list[float]]]:
    """CHClF2 as a regular tetrahedron: C-F 1.35, C-Cl 1.75, C-H 1.09 Å."""
    s = 1 / np.sqrt(3)
    elements = ["C", "F", "F", "Cl", "H"]
    xyz = [[0.0, 0.0, 0.0], [1.35 * s] * 3, [1.35 * s, -1.35 * s, -1.35 * s], [-1.75 * s, 1.75 * s, -1.75 * s],
           [-1.09 * s, -1.09 * s, 1.09 * s]]
    return elements, mass_centred(elements, xyz)


def neohexane() -> tuple[list[str], list[list[float]], list[float]]:
    """The neohexane of the sH reference structure: elements, body coordinates, and where its mass
    centre lies as a Cartesian offset from the large-cage centre."""
    rows = []
    cell = None
    for line in (R.STRUCT / "sH-Xe-NH.cif").read_text(encoding="utf-8").splitlines():
        t = line.split()
        if t and t[0] in ("_cell_length_a", "_cell_length_c"):
            cell = (cell or []) + [float(t[1])]
        if t and t[0].startswith("NH_LC_"):
            rows.append((t[1], [float(v) for v in t[2:5]]))
    a, c = cell
    amat = G2lat.cell2AB([a, a, c, 90.0, 90.0, 120.0])[0]
    elements = [r[0] for r in rows]
    cart = np.array([amat @ (np.array(r[1]) - np.array(CENTRES["sH"]["LC"])) for r in rows])
    centre = np.average(cart, axis=0, weights=[MASS[e] for e in elements])
    return elements, (cart - centre).tolist(), centre.tolist()


MOLECULES = {"R22": r22(), "N2": (["N", "N"], [[0.0, 0.0, 0.55], [0.0, 0.0, -0.55]]),
             "Xe": (["Xe"], [[0.0, 0.0, 0.0]])}
NH_ELEMENTS, NH_XYZ, NH_OFFSET = neohexane()
MOLECULES["NH"] = (NH_ELEMENTS, NH_XYZ)


def unit(q) -> list[float]:
    q = np.asarray(q, float)
    return (q / np.linalg.norm(q)).tolist()


def positions(cell, xyz, origin, orient) -> np.ndarray:
    """Fractional coordinates of a residue body, by GSAS-II's own ``UpdateRBXYZ``."""
    obj = {"RBId": 0, "Orig": [list(origin), False], "Orient": [np.array(orient, float), " "], "Torsions": []}
    data = {"Residue": {0: {"rbXYZ": np.array(xyz, float), "rbSeq": [], "symAxis": SYM_AXIS}}}
    return np.asarray(G2mth.UpdateRBXYZ(G2lat.cell2AB(cell)[1], obj, data, "Residue")[0])


class Case:
    """One GSAS-II project: a host framework from a reference CIF plus placed guests."""

    def __init__(self, tmp: Path, name: str, cif: str, phase: str):
        self.name, self.framework = name, phase
        self.ids = random.Random(SEED)
        self.instprm = R.write_instprm(tmp / f"{name}.instprm", R.SYN_INST)
        self.proj = G2sc.G2Project(newgpx=str(tmp / f"{name}.gpx"))
        self.ph = self.proj.add_phase(str(R.STRUCT / f"{cif}.cif"), phasename=phase, fmthint="CIF")
        atoms = self.ph.data["Atoms"]
        self.template = copy.deepcopy(atoms[0])
        self.ph.data["Atoms"] = [a for a in atoms if a[1] in ("O", "H") and a[0][0] in "OH" and a[0][1:2].isdigit()]
        self.cell = list(self.ph.data["General"]["Cell"][1:7])
        self.groups: list[dict] = []
        self.bodies: list[dict] = []
        self.model: R.Model | None = None

    def place(self, guest: str, cage: str, theta: float, pose, body: bool = True) -> dict:
        """Add a molecule to a cage, as the lab script's ``place`` does: one atom row per body atom with
        occupancy theta * cages / m."""
        offset, orient = pose
        elements, xyz = MOLECULES[guest]
        orient = unit(orient)
        bmat = G2lat.cell2AB(self.cell)[1]
        origin = (np.array(CENTRES[self.framework][cage], float) + bmat @ np.array(offset, float)).tolist()
        frac = positions(self.cell, xyz, origin, orient)
        cages = R.CAGES[self.framework][cage]
        cx, ct, cs, cia = self.ph.data["General"]["AtomPtrs"]
        labels = []
        for i, (el, x) in enumerate(zip(elements, frac), 1):
            label = f"{guest}_{cage}" if len(elements) == 1 else f"{guest}_{cage}_{el}{i}"
            sytsym, mult = G2spc.SytSym(x, self.ph.data["General"]["SGData"])[:2]
            occ = theta * cages / mult
            if not 0.0 <= occ <= 1.0:
                raise SystemExit(f"{label}: occupancy {occ} cannot represent theta={theta} (m={mult})")
            row = copy.deepcopy(self.template)
            row[0], row[ct], row[ct + 1] = label, el, ""
            row[cx:cx + 3] = [float(v) for v in x]
            row[cx + 3], row[cs], row[cs + 1] = occ, sytsym, mult
            row[cia], row[cia + 1] = "I", GUEST_U.get(el, GUEST_U_OTHER)
            row[cia + 2:cia + 8] = [0.0] * 6
            row[cia + 8] = self.ids.randint(0, sys.maxsize)
            self.ph.data["Atoms"].append(row)
            labels.append(label)
        group = {"phase": self.framework, "cage": cage, "guest": guest, "atoms": labels, "cages_per_cell": cages,
                 "theta": theta, "offset": list(offset), "origin": origin, "orient": orient}
        self.groups.append(group)
        if body and len(elements) > 1:
            self.bodies.append({"name": f"{guest}_{cage}", "atoms": labels, "xyz": xyz, "sym_axis": SYM_AXIS,
                                "origin": origin, "orient": orient})
        return group

    def simulate(self) -> R.Model:
        G2elem.SetupGeneral(self.ph.data, None)
        self.proj.save()
        lo, hi, step = R.SYN_RANGE
        h = self.proj.add_simulated_powder_histogram(self.name, str(self.instprm), lo, hi, Tstep=step, phases=[self.ph])
        model = R.Model(self.proj, h.name, {}, {self.framework: self.framework})
        model.h.data["Sample Parameters"]["Scale"] = [HIST_SCALE, False]
        bk = BACKGROUND + [0.0] * (R.N_BACK - len(BACKGROUND))
        model.h.data["Background"][0] = ["chebyschev-1", False, R.N_BACK] + bk
        model.h.data["Instrument Parameters"][0]["Zero"][1] = ZERO
        for ph in model.proj.phases():
            ph.data["Histograms"][model.h.name]["Scale"] = [1.0, False]
        model.proj.save()
        model.reload()
        self.model = model
        return model

    def atoms(self) -> dict:
        return {a.label: a for a in self.model.proj.phases()[0].atoms()}

    def index(self, label: str) -> int:
        return [a.label for a in self.model.proj.phases()[0].atoms()].index(label)

    def set_theta(self, guest: str, cage: str, theta: float):
        group = next(g for g in self.groups if (g["guest"], g["cage"]) == (guest, cage))
        atoms = self.atoms()
        for label in group["atoms"]:
            atoms[label].occupancy = theta * group["cages_per_cell"] / atoms[label].mult
        self.model.proj.save()
        self.model.reload()

    def project(self, name: str, data_ref: dict, notes: list[str], constraints: list[dict] | None = None) -> dict:
        p = R.plain({"schema": R.SCHEMA, "name": name, "histogram": R.histogram_block(self.model, data_ref),
                     "phases": R.phase_blocks(self.model),
                     "cages": [{k: g[k] for k in ("phase", "cage", "guest", "atoms", "cages_per_cell")} for g in self.groups],
                     "constraints": constraints or [],
                     "rules": {"guest_h_uiso": R.H_GUEST_U, "host_h_uiso": R.H_HOST_U, "sigma2_floor": 1.0},
                     "notes": notes})
        p["phases"][0]["bodies"] = copy.deepcopy(self.bodies)
        return p


def dump(path: Path, value):
    path.write_text(json.dumps(R.plain(value), indent=1) + "\n", encoding="utf-8")


def rwp_of(model: R.Model) -> float:
    _, y, w, yc = np.asarray(model.h.data["data"][1], float)[:4]
    return float(np.sqrt(np.sum(w * (y - yc) ** 2) / np.sum(w * y * y)) * 100.0)


def noisy(case: Case, prefix: str, seed: int) -> dict:
    """Simulate at the current values, add Poisson noise, store it as the observed pattern, write
    ``<prefix>_data.csv`` and ``<prefix>_forward.csv``; returns the data reference."""
    model = case.model
    R.evaluate(model)
    a = np.asarray(model.h.data["data"][1], float)
    rng = np.random.default_rng(seed)
    yobs = rng.poisson(np.maximum(a[3], 0.0)).astype(float)
    sig = np.sqrt(np.maximum(yobs, 1.0))
    path = OUT / f"{prefix}_data.csv"
    with open(path, "w", encoding="utf-8") as f:
        f.write("two_theta,intensity,sigma\n")
        for x, yv, s in zip(a[0], yobs, sig):
            f.write(f"{R.fmt(x)},{R.fmt(yv)},{R.fmt(s)}\n")
    R.set_pattern(model, a[0], yobs, 1.0 / sig ** 2)
    model.proj.save()
    model.reload()
    R.evaluate(model)
    R.write_forward(model, OUT / f"{prefix}_forward.csv", False)
    lo, hi, _ = R.SYN_RANGE
    return {"path": str(path.relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma", "two_theta": [lo, hi],
            "local_only": False}


def truth_record(case: Case, name: str, data_ref: dict, notes: list[str]) -> dict:
    p = case.project(name, data_ref, notes)
    p["Rwp"] = rwp_of(case.model)
    p["guests"] = [{k: g[k] for k in ("guest", "cage", "theta", "offset", "origin", "orient")}
                   | {"centre": CENTRES[case.framework][g["cage"]]} for g in case.groups]
    return p


def refine(case: Case, flagged: dict[str, str], hist_scale: bool, calls: int = 1) -> list[dict]:
    """Refine the atoms flagged by label (and the histogram scale) ``calls`` times."""
    records = []
    for k in range(calls):
        R.clear_flags(case.model)
        case.model.h.data["Sample Parameters"]["Scale"][1] = hist_scale
        atoms = case.atoms()
        for label, flag in flagged.items():
            atoms[label].refinement_flags = flag
        case.model.proj.data["Controls"]["data"].update(copy.deepcopy(R.CONTROLS))
        case.model.proj.save()
        case.model.proj.refine()
        case.model.reload()
        records.append(R.stage_record(case.model, f"call{k + 1}", sorted(flagged)))
    return records


def sI(tmp: Path, name: str, lc_n2: float | None, theta_r22: float, theta_sc: float) -> Case:
    case = Case(tmp, name, "sI-CH4", "sI")
    case.place("R22", "LC", theta_r22, R22_POSE)
    case.place("N2", "SC", theta_sc, N2_SC_POSE)
    if lc_n2 is not None:
        case.place("N2", "LC", lc_n2, N2_LC_POSE)
    case.simulate()
    return case


def golden_a(tmp: Path):
    case = sI(tmp, "guests_a", None, 0.9, 0.6)
    data_ref = noisy(case, "a", SEED)
    dump(OUT / "a_truth.json", truth_record(case, "guests_a", data_ref, [
        "synthetic: sI host of fixtures/structures/sI-CH4.cif, rigid R22 in LC, N2 in SC; GSAS-II simulation plus seeded Poisson noise"]))
    print(f"GOLDEN a Rwp(truth)={rwp_of(case.model):.3f} atoms={len(case.atoms())}")


def tie_rows(case: Case) -> list[tuple[list[str], list[float], float]]:
    """Equal population within each group: m_ref f_ref - m_j f_j = 0."""
    ph = case.model.proj.phases()[0]
    atoms = case.atoms()
    rows = []
    for g in case.groups:
        ref = g["atoms"][0]
        for other in g["atoms"][1:]:
            rows.append(([f"{ph.id}::Afrac:{case.index(ref)}", f"{ph.id}::Afrac:{case.index(other)}"],
                         [float(atoms[ref].mult), -float(atoms[other].mult)], 0.0))
    return rows


def set_constraints(case: Case, rows) -> list[dict]:
    case.model.proj.data["Constraints"]["data"]["Phase"] = []
    case.model.proj.index_ids()
    for names, mults, total in rows:
        case.model.proj.add_EqnConstr(total, names, mults, reloadIdx=False)
    case.model.proj.save()
    case.model.reload()
    return R.constraints_block(case.model)


def theta_table(case: Case, rec: dict) -> list[dict]:
    ph = case.model.proj.phases()[0]
    atoms = case.atoms()
    rows = []
    for g in case.groups:
        ref = atoms[g["atoms"][0]]
        s = rec["sigma"].get(f"{ph.id}::Afrac:{case.index(ref.label)}")
        rows.append({"guest": g["guest"], "cage": g["cage"], "theta": ref.mult * ref.occupancy / g["cages_per_cell"],
                     "sigma": None if s is None else ref.mult * s / g["cages_per_cell"]})
    return rows


def golden_b(tmp: Path):
    truth = {"R22/LC": 0.75, "N2/LC": 0.25, "N2/SC": 0.6}
    case = sI(tmp, "guests_b", truth["N2/LC"], truth["R22/LC"], truth["N2/SC"])
    data_ref = noisy(case, "b", SEED + 1)
    dump(OUT / "b_truth.json", truth_record(case, "guests_b", data_ref, [
        "synthetic: model (a) with N2 also in LC; theta R22/LC 0.75, N2/LC 0.25, N2/SC 0.6"]))
    truth_rwp = rwp_of(case.model)
    ph = case.model.proj.phases()[0]
    atoms = case.atoms()
    lc = [g for g in case.groups if g["cage"] == "LC"]
    flagged = {label: "F" for g in lc for label in g["atoms"]}
    refs = [g["atoms"][0] for g in lc]
    total = float(R.CAGES["sI"]["LC"])
    cage_sum = ([f"{ph.id}::Afrac:{case.index(r)}" for r in refs], [float(atoms[r].mult) for r in refs], total)
    out = {"truth": truth, "truth_Rwp": truth_rwp, "varied": "histogram scale and the fractions of the LC guest atoms",
           "runs": {}}
    for run, start, rows in (("with_sum", {"R22": 0.6, "N2": 0.4}, tie_rows(case) + [cage_sum]),
                             ("free_sum", {"R22": 0.6, "N2": 0.3}, tie_rows(case))):
        case.model.h.data["Sample Parameters"]["Scale"][0] = HIST_SCALE
        for guest, theta in start.items():
            case.set_theta(guest, "LC", theta)
        constraints = set_constraints(case, rows)
        R.evaluate(case.model)
        start_project = case.project(f"guests_b_{run}", data_ref, [f"LC start theta {start}"], constraints)
        start_project["Rwp"] = rwp_of(case.model)
        dump(OUT / f"b_start_{run}.json", start_project)
        records = refine(case, flagged, True, calls=3)
        rec = records[-1]
        cov = R.cov_data(case.model.proj)
        names = [str(v) for v in cov["varyList"]]
        matrix = np.asarray(cov["covMatrix"], float)
        d = np.sqrt(np.diag(matrix))
        out["runs"][run] = {"start": start, "start_Rwp": start_project["Rwp"], "Rwp": [r["Rwp"] for r in records],
                            "GOF": rec["GOF"], "vary": names, "values": rec["values"], "sigma": rec["sigma"],
                            "correlation": (matrix / np.outer(d, d)).tolist(),
                            "hist_scale": float(case.model.h.data["Sample Parameters"]["Scale"][0]),
                            "theta": theta_table(case, rec)}
        lc_rows = [r for r in out["runs"][run]["theta"] if r["cage"] == "LC"]
        print(f"GOLDEN b {run}: Rwp {records[0]['Rwp']:.3f} -> {rec['Rwp']:.3f} (truth {truth_rwp:.3f}) "
              + " ".join(f"{r['guest']}/LC={r['theta']:.4f}±{r['sigma'] or 0:.4f}" for r in lc_rows)
              + f" sum={sum(r['theta'] for r in lc_rows):.4f}")
    dump(OUT / "b_refine.json", out)


def misorientation(a, b) -> float:
    qa, qb = G2mth.QsymAxis(np.array(a, float), SYM_AXIS), G2mth.QsymAxis(np.array(b, float), SYM_AXIS)
    return float(np.degrees(2 * np.arccos(min(1.0, abs(float(np.dot(qa, qb)))))))


def turned(orient, degrees: float) -> list[float]:
    """An orientation quaternion ``degrees`` away from ``orient`` (bisection along a fixed direction)."""
    lo, hi = 0.0, 1.0
    for _ in range(60):
        mid = (lo + hi) / 2
        if misorientation(orient, unit(np.array(orient) + mid * np.array(C_START_DIRECTION))) < degrees:
            lo = mid
        else:
            hi = mid
    return unit(np.array(orient) + lo * np.array(C_START_DIRECTION))


def golden_c(tmp: Path):
    case = sI(tmp, "guests_c", None, 0.9, 0.6)
    data_ref = noisy(case, "c", SEED + 2)
    truth_rwp = rwp_of(case.model)
    truth = truth_record(case, "guests_c", data_ref, ["synthetic: model (a) with its own noise"])
    ph = case.model.proj.phases()[0]
    group = case.groups[0]
    body = case.bodies[0]
    bmat = G2lat.cell2AB(case.cell)[1]
    start_origin = (np.array(body["origin"]) + bmat @ np.array(C_START_OFFSET)).tolist()
    start_orient = turned(body["orient"], C_START_TURN_DEG)
    elements, xyz = MOLECULES["R22"]
    atoms = case.atoms()
    rb_id = 20261129
    tree = case.model.proj.data["Rigid bodies"]["data"]
    tree.setdefault("Residue", {"AtInfo": {}})
    tree.setdefault("RBIds", {"Vector": [], "Residue": [], "Spin": []})
    tree["Residue"].setdefault("AtInfo", {})
    for el in set(elements):
        tree["Residue"]["AtInfo"][el] = [1.0, (128, 128, 128)]
    tree["Residue"][rb_id] = {"RBname": "R22", "rbXYZ": np.array(xyz, float), "rbTypes": list(elements),
                             "atNames": [f"{el}{i}" for i, el in enumerate(elements, 1)], "rbRef": [0, 1, 2, False],
                             "rbSeq": [], "SelSeq": [0, 0], "useCount": 1, "molCent": False, "symAxis": SYM_AXIS}
    tree["RBIds"]["Residue"] = list(tree["RBIds"].get("Residue", [])) + [rb_id]
    occ = float(atoms[group["atoms"][0]].occupancy)
    obj = {"RBId": rb_id, "RBname": "R22", "Orig": [list(start_origin), True], "Orient": [np.array(start_orient), "V"],
           "Ids": [atoms[label].ranId for label in group["atoms"]], "Torsions": [],
           "ThermalMotion": ["None", [0.0] * 21, [False] * 21], "AtomFrac": [occ, False], "numChain": "",
           "showAxes": False, "symAxis": SYM_AXIS, "SytSym": "1"}
    ph.data["RBModels"] = {"Residue": [obj]}
    for label, x in zip(group["atoms"], positions(case.cell, xyz, start_origin, start_orient)):
        atoms[label].coordinates = [float(v) for v in x]
    case.model.proj.save()
    case.model.reload()
    R.evaluate(case.model)
    case.bodies[0] = body | {"origin": start_origin, "orient": start_orient}
    start = case.project("guests_c_start", data_ref, [
        f"R22 body started {np.linalg.norm(C_START_OFFSET):.3f} A and {misorientation(body['orient'], start_orient):.2f} deg from the truth"])
    start["Rwp"] = rwp_of(case.model)
    dump(OUT / "c_start.json", start)
    R.write_forward(case.model, OUT / "c_start_forward.csv", False)

    def shift() -> float:
        now = {a.label: np.array(a.coordinates) for a in case.model.proj.phases()[0].atoms()}
        amat = G2lat.cell2AB(case.cell)[0]
        want = positions(case.cell, xyz, body["origin"], body["orient"])
        return float(max(np.linalg.norm(amat @ (now[label] - w)) for label, w in zip(group["atoms"], want)))

    def state() -> dict:
        rb = case.model.proj.phases()[0].data["RBModels"]["Residue"][0]
        now = case.atoms()
        return {"origin": [float(v) for v in rb["Orig"][0]], "orient": [float(v) for v in rb["Orient"][0]],
                "turn_from_truth_deg": misorientation(body["orient"], rb["Orient"][0]),
                "atoms": {label: [float(v) for v in now[label].coordinates] for label in group["atoms"]}}

    start_shift = shift()
    calls = []
    best = None
    for k in range(12):
        R.clear_flags(case.model)
        case.model.proj.data["Controls"]["data"].update(copy.deepcopy(R.CONTROLS))
        case.model.proj.save()
        case.model.proj.refine()
        case.model.reload()
        rec = R.stage_record(case.model, f"call{k + 1}", ["rigid body origin and orientation"])
        calls.append({"Rwp": rec["Rwp"], "GOF": rec["GOF"], "vary": rec["vary"], "largest_distance_to_truth": shift()})
        print(f"  c call {k + 1}: Rwp={rec['Rwp']:.4f} off truth by {calls[-1]['largest_distance_to_truth']:.4f} A {rec['msg']}")
        if best is None or rec["Rwp"] < best["Rwp"]:
            best = {"call": k + 1, "Rwp": rec["Rwp"], **state()}
        if len(calls) > 2 and abs(calls[-1]["Rwp"] - calls[-2]["Rwp"]) < 1e-5 and abs(calls[-2]["Rwp"] - calls[-3]["Rwp"]) < 1e-5:
            break
    rwps = [c["Rwp"] for c in calls]
    settled = len(calls) < 12
    record = {"truth_Rwp": truth_rwp, "start_Rwp": start["Rwp"], "start_distance_to_truth": start_shift,
              "start_turn_deg": misorientation(body["orient"], start_orient), "calls": calls, "settled": settled,
              "note": None if settled else (
                  "GSAS-II 5.10.3 does not settle here: successive calls alternate between two states. Its residue "
                  "orientation derivative is divided by 4 dx for a step of 2 dx (GSASIIstrMath.ApplyRBModelDervs), "
                  "so every step is taken with half the true slope. Use the truth and the lowest Rwp as bounds, "
                  "not `best` as a target position."),
              "truth": {"origin": body["origin"], "orient": body["orient"],
                        "atoms": {label: [float(v) for v in w] for label, w in
                                  zip(group["atoms"], positions(case.cell, xyz, body["origin"], body["orient"]))}},
              "best": best, "last": state(), "Rwp_range_after_first_call": [min(rwps), max(rwps)],
              "truth_project_guests": truth["guests"],
              "refined": "RBRPx, RBRPy, RBRPz and the vector part of the orientation quaternion (flag V)"}
    dump(OUT / "c_refine.json", record)
    print(f"GOLDEN c Rwp start {start['Rwp']:.3f} -> best {best['Rwp']:.4f} at call {best['call']} (truth {truth_rwp:.4f}); "
          f"atoms {start_shift:.3f} A from the truth at the start; settled={settled}")


def golden_d(tmp: Path):
    truth = {"SC": 0.85, "MC": 0.92, "LC": 1.0}
    case = Case(tmp, "guests_d", "sH-Xe-NH", "sH")
    case.place("Xe", "SC", truth["SC"], ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]))
    case.place("Xe", "MC", truth["MC"], ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]))
    case.place("NH", "LC", truth["LC"], (NH_OFFSET, [1.0, 0.0, 0.0, 0.0]))
    case.simulate()
    data_ref = noisy(case, "d", SEED + 3)
    dump(OUT / "d_truth.json", truth_record(case, "guests_d", data_ref, [
        "synthetic: sH host and neohexane of fixtures/structures/sH-Xe-NH.cif, Xe in SC and MC; GSAS-II simulation plus seeded Poisson noise"]))
    truth_rwp = rwp_of(case.model)
    for cage, theta in (("SC", 1.0), ("MC", 0.7)):
        case.set_theta("Xe", cage, theta)
    R.evaluate(case.model)
    start = case.project("guests_d_start", data_ref, ["truth with Xe theta SC 1.0 and MC 0.7"])
    start["Rwp"] = rwp_of(case.model)
    start["truth_theta"] = truth
    dump(OUT / "d_start.json", start)
    print(f"GOLDEN d Rwp truth {truth_rwp:.3f}, start {start['Rwp']:.3f}, atoms={len(case.atoms())}")


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    dump(OUT / "molecules.json", {
        "source": "idealised molecules of tools/golden/make_golden_guests.py; NH from fixtures/structures/sH-Xe-NH.cif",
        "mass": MASS, "centres": CENTRES, "guest_uiso": {"H": GUEST_U["H"], "other": GUEST_U_OTHER},
        "molecules": {k: {"elements": v[0], "xyz": v[1]} for k, v in MOLECULES.items()}})
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        golden_a(tmp)
        golden_b(tmp)
        golden_c(tmp)
        golden_d(tmp)
    files = sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "manifest.json")
    dump(OUT / "manifest.json", {"generator": "tools/golden/make_golden_guests.py",
                                 "gsas2": {"version": GSASIIpath.GetVersionNumber()},
                                 "sha256": {str(p.relative_to(ROOT)): R.sha256(p) for p in files}})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
