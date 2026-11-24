# SPDX-License-Identifier: Apache-2.0
"""Refinement goldens from upstream GSAS-II (P2-2 Todo 1).

Each case starts from a fixed model and runs the same stage list (``HYDRATE_DEFAULT``) that the
Rust recipe ``recipes::hydrate_default()`` runs. Per case it writes ``fixtures/golden/refine/<case>/``:

- ``start.json``   start model in ``clavisxrd.project/v1`` form (no observed intensities);
- ``forward.csv``  GSAS-II y_calc and y_bkg at the start values (``max cyc = 0``);
- ``refl_<phase>.csv`` per-phase reflection lists at the start values;
- ``stages.json``  per stage: vary list, values, sigma, Rwp, GOF;
- ``final.json``   refined model, sigma, cage occupancy table, Rwp, GOF;
- ``forward_final.csv`` y_calc and y_bkg after the last stage;
- synthetic cases only: ``data.csv`` (simulated 2theta, counts, sigma).

Cases:

- ``ra01_ch4`` ... ``ra06_ch4_mcp``: the Rietveld_Automation examples. The start model is each
  example's ``structure/initial.gpx`` with a histogram built from its ``1D/analysis.json`` (data
  file, columns, weights, 2theta range) and ``1D/irf/reference.instprm``. The measured data stay
  local; tests skip when they are absent.
- ``tbpb_v1``: the TBPB 2.57 (38 H2O) Pmma project ``v1_CuKa_all_atom/0.gpx`` from the Notion zip.
  Its data are written to ``.litclaude/local-data/tbpb_v1/`` (git-ignored), never to fixtures.
- ``tbpb_v2``: the same sample from its detector image (``v2_original_wavelength_image_virtual_atom/``):
  GSAS-II integrates the image, the start model is that folder's ``0.gpx`` (TBPB hydrate + ice Ih) with
  water, CH2 and CH3 as ACELAB pseudo atoms (see ``add_pseudo_atoms``). Image, mask, controls and
  pattern are written to ``.litclaude/local-data/tbpb_v2/`` only.
- ``syn_si_ch4`` and ``syn_two_phase``: patterns simulated by GSAS-II from known parameters with
  seeded Poisson noise, refined from perturbed start values.

Model conventions shared with the Rust side (``src/refine``):

- weights are 1/sigma^2; without a sigma column sigma^2 = max(I, 1);
- background: Chebyshev-1 with ``N_BACK`` terms, start term 0 = 10th percentile of I;
- guest atoms of one cage share one population n (atoms per cell = mult * frac = n), held by
  GSAS-II linear equations mult_ref * frac_ref - mult_j * frac_j = 0; theta = n / cages_per_cell;
- guest H Uiso = 1.5 x the guest heavy-atom Uiso; host water O Uiso are equal per phase and host
  H Uiso = 1.2 x host O Uiso (linear equations, see ``normalise_groups``);
- an RA case is BLOCKED and dropped when its Rwp exceeds twice the RA reference Rwp;
- rigid bodies are removed from the start model: guest atoms keep their positions as free atoms
  (rigid bodies are checked separately);
- no parameter limits (``parmMinDict``/``parmMaxDict`` cleared), no frozen parameters.

Usage (repo root): node .litclaude/tmp/sh.mjs g2.sh make_golden_refine.py [case ...]
"""
from __future__ import annotations

import copy
import hashlib
import json
import re
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
RA = ROOT / "2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples"
TBPB_ZIP = ROOT / "REF_Notion-extra/Semi-clathrate_Pmma_data.zip"
TBPB_DIR = "TPBP_2_57 (38H2O)/v1_CuKa_all_atom/"
TBPB2_DIR = "TPBP_2_57 (38H2O)/v2_original_wavelength_image_virtual_atom/"
LOCAL = ROOT / ".litclaude/local-data"
STRUCT = ROOT / "fixtures/structures"
OUT = ROOT / "fixtures/golden/refine"

SCHEMA = "clavisxrd.project/v1"
N_BACK = 12
MAX_CYC = 20
CONTROLS = {"max cyc": MAX_CYC, "deriv type": "analytic Hessian", "min dM/M": 0.001, "SVDtol": 1e-6,
            "Marquardt": -3, "F**2": False, "parmMinDict": {}, "parmMaxDict": {}, "parmFrozen": {}}
INST_KEYS = ("Zero", "U", "V", "W", "X", "Y", "Z", "SH/L")
CAGES = {"sI": {"SC": 2, "LC": 6}, "sII": {"SC": 16, "LC": 8}, "sH": {"SC": 3, "MC": 2, "LC": 1},
         "TBPB": {"cation": 2}}
H_GUEST_U = 1.5
H_HOST_U = 1.2

# One stage = one GSAS-II refinement run with these blocks varied. Same list in Rust.
# The lattice is refined before Zero and the profile terms: with the cell still off, Zero and the
# widths absorb the peak-position error and run away (seen on syn_si_ch4).
HYDRATE_DEFAULT = [
    ("background", ["background", "hist_scale"]),
    ("hist_scale", ["hist_scale"]),
    ("phase_scales", ["phase_scales"]),
    ("lattice_scan", ["lattice_scan"]),
    ("cells_start", ["cells"]),
    ("zero", ["Zero"]),
    ("W", ["W"]),
    ("X", ["X"]),
    ("U", ["U"]),
    ("Y", ["Y"]),
    ("V", ["V"]),
    ("cells", ["cells"]),
    ("guest_occ", ["guest_occ"]),
    ("guest_uiso", ["guest_uiso"]),
    ("host_o", ["host_o"]),
    # Background joins the final stage (plan Must have 8 says fixed after its fit): the first fit
    # runs against a wrong structure and absorbs misfit; frozen, it biased syn_si_ch4 theta_LC by
    # 3 sigma (0.917 vs 0.95), refined jointly it recovers 0.933 +- 0.011.
    ("final", ["background", "phase_scales", "Zero", "U", "V", "W", "X", "Y", "cells", "guest_occ", "guest_uiso",
               "host_o"]),
]
# The last stage repeats until Rwp moves by less than STOP_DRWP (percentage points) twice in a
# row, at most MAX_LOOPS times.
REPEAT_LAST = True
STOP_DRWP = 0.002
MAX_LOOPS = 12
# lattice_scan: one phase at a time, in phase order, scale a, b and c of the start cell by s on
# this grid, refine the phase scales from their pre-scan values, keep the s with the lowest Rwp.
# A start cell 0.5-1 % off leaves no peak overlap, so least squares alone drives that phase's
# scale to zero (ra03 sI 11.88 vs 11.97 A, ra06 sH 12.20 vs 12.14 A).
SCAN = [round(1.0 + 0.001 * k, 3) for k in range(-20, 21)]


def startswith(*prefixes):
    return lambda label: label.startswith(prefixes)


def named(*labels):
    return lambda label: label in labels


RA_CASES = {
    "ra01_ch4": {"ex": "01_CH4", "groups": {"sI": {"SC": startswith("SM"), "LC": startswith("LM")}}},
    "ra02_thf": {"ex": "02_THF", "groups": {"sII": {"LC": startswith("Rb")}}},
    "ra03_r22n2_si": {"ex": "03_R22_N2_sI", "proxy": "Xe", "groups": {"sI": {"SC": named("SC"), "LC": named("LC")}}},
    "ra04_r22n2_sii": {"ex": "04_R22_N2_sII", "proxy": "Kr", "groups": {"sII": {"SC": named("SC"), "LC": named("LC")}}},
    "ra05_xe_nh_sh": {"ex": "05_Xe_NH_sH", "groups": {"sH": {"SC": named("SC"), "MC": named("MC"), "LC": startswith("NH_LC")}}},
    "ra06_ch4_mcp": {"ex": "06_CH4_MCP_noIRF", "proxy": "Xe", "no_irf": True,
                     "groups": {"sH": {"SC": named("SC"), "MC": named("MC"), "LC": named("LC")}}},
}
# Start profile for the example without a matched instrument file (refined directly).
GENERIC_INST = {"Type": "PXC", "Bank": 1.0, "Lam": 1.540598, "Polariz.": 0.99, "Azimuth": 0.0, "Zero": 0.0,
                "U": 2.0, "V": -2.0, "W": 5.0, "X": 0.5, "Y": 5.0, "Z": 0.0, "SH/L": 0.002}

SYN_INST = {"Type": "PXC", "Bank": 1.0, "Lam": 1.540598, "Polariz.": 0.99, "Azimuth": 0.0, "Zero": 0.0,
            "U": 3.0, "V": -3.0, "W": 5.0, "X": 0.5, "Y": 4.0, "Z": 0.0, "SH/L": 0.002}
SYN_RANGE = (5.0, 70.0, 0.02)
SYN_CASES = {
    "syn_si_ch4": {"seed": 20261124, "phases": {"sI-CH4": 1.0}, "hist_scale": 40.0,
                   "background": [400.0, -60.0, 25.0, -10.0, 4.0, 0.0],
                   "truth": {"zero": 0.015, "theta": {"SC": 0.80, "LC": 0.95}, "guest_u": 0.05, "host_u": 0.02,
                             "a": {"sI-CH4": 11.90}},
                   "start": {"zero": 0.0, "theta": {"SC": 0.6, "LC": 0.7}, "guest_u": 0.03, "host_u": 0.015,
                             "a": {"sI-CH4": 11.89}, "hist_scale": 1.0,
                             "profile": {"U": 2.0, "V": -2.0, "W": 4.0, "X": 0.3, "Y": 3.0}}},
    "syn_two_phase": {"seed": 20261125, "phases": {"sI-CH4": 1.0, "Ih": 0.3}, "hist_scale": 40.0,
                      "background": [300.0, -40.0, 15.0, 0.0],
                      "truth": {"zero": -0.01, "theta": {"SC": 0.85, "LC": 0.97}, "guest_u": 0.05, "host_u": 0.02,
                                "a": {"sI-CH4": 11.88, "Ih": 4.50}},
                      "start": {"zero": 0.0, "theta": {"SC": 0.7, "LC": 0.8}, "guest_u": 0.04, "host_u": 0.016,
                                "a": {"sI-CH4": 11.87, "Ih": 4.495}, "hist_scale": 1.0, "phase_scales": {"Ih": 0.6},
                                "profile": {"U": 2.0, "V": -2.0, "W": 4.0, "X": 0.3, "Y": 3.0}}},
}
SYN_GROUPS = {"sI-CH4": {"SC": startswith("SM"), "LC": startswith("LM")}}
SYN_FRAMEWORK = {"sI-CH4": "sI", "Ih": None}


def fmt(v: float) -> str:
    return f"{float(v):.10g}"


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def plain(v):
    if isinstance(v, dict):
        return {str(k): plain(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)):
        return [plain(x) for x in v]
    if isinstance(v, np.ndarray):
        return plain(v.tolist())
    if isinstance(v, np.generic):
        return v.item()
    return v


def write_instprm(path: Path, inst: dict) -> Path:
    path.write_text("#GSAS-II instrument parameter file\n" + "\n".join(f"{k}:{v}" for k, v in inst.items()) + "\n",
                    encoding="utf-8")
    return path


def framework_of(phase_name: str, case: dict) -> str | None:
    if phase_name in case.get("groups", {}):
        return case.get("framework", {}).get(phase_name, phase_name)
    return None


# ---------------------------------------------------------------- model setup

class Model:
    """A GSAS-II project plus the cage groups and host/guest roles used by the stage list."""

    def __init__(self, proj, hist_name: str, groups: dict, frameworks: dict):
        self.proj, self.hist_name, self.frameworks = proj, hist_name, frameworks
        self.group_spec = groups
        self.reload()

    def reload(self):
        self.h = self.proj.histogram(self.hist_name)
        self.groups = {}  # phase -> cage -> [atom indices], heavy atom first
        for ph in self.proj.phases():
            spec = self.group_spec.get(ph.name, {})
            atoms = ph.atoms()
            for cage, pick in spec.items():
                idx = [i for i, a in enumerate(atoms) if pick(a.label)]
                if not idx:
                    raise SystemExit(f"{ph.name}/{cage}: no guest atoms matched")
                idx.sort(key=lambda i: atoms[i].type == "H")
                self.groups.setdefault(ph.name, {})[cage] = idx

    def guest_indices(self, ph) -> set[int]:
        return {i for idx in self.groups.get(ph.name, {}).values() for i in idx}

    def host(self, ph, el: str) -> list[int]:
        guests = self.guest_indices(ph)
        types = ("O", "Wa") if el == "O" else (el,)
        return [i for i, a in enumerate(ph.atoms()) if a.type in types and i not in guests]


def normalise_groups(model: Model, theta: dict | None = None, guest_u: float | None = None,
                     host_u: float | None = None, add_constraints: bool = True) -> list[str]:
    """Make the start model satisfy the constraints exactly; add the GSAS-II equivalences."""
    notes = []
    for ph in model.proj.phases():
        atoms = ph.atoms()
        fw = model.frameworks.get(ph.name)
        for cage, idx in model.groups.get(ph.name, {}).items():
            ref = atoms[idx[0]]
            cages = CAGES[fw][cage]
            th = theta[cage] if theta else min(max(ref.mult * ref.occupancy / cages, 0.0), 1.0)
            n = th * cages
            for i in idx:
                f = n / atoms[i].mult
                if not 0.0 <= f <= 1.0:
                    raise SystemExit(f"{ph.name}/{cage}/{atoms[i].label}: fraction {f} outside [0, 1]")
                atoms[i].occupancy = f
            iso = [i for i in idx if atoms[i].adp_flag == "I"]
            heavy = [i for i in iso if atoms[i].type != "H"]
            if iso and heavy:
                u = guest_u if guest_u is not None else atoms[heavy[0]].uiso
                for i in iso:
                    atoms[i].uiso = u * (H_GUEST_U if atoms[i].type == "H" else 1.0)
            notes.append(f"{ph.name}/{cage}: theta={th:.6g} n={n:.6g} atoms={len(idx)}")
        host_o = [i for i in model.host(ph, "O") if atoms[i].adp_flag == "I"]
        host_h = [i for i in model.host(ph, "H") if atoms[i].adp_flag == "I"]
        if host_o:
            u = host_u if host_u is not None else atoms[host_o[0]].uiso
            for i in host_o:
                atoms[i].uiso = u
            for i in host_h:
                atoms[i].uiso = u * H_HOST_U
    model.proj.save()
    model.proj.index_ids()

    # Ratios are written as linear equations a*x_ref - b*x_j = 0, never as equivalences with
    # multipliers: GSAS-II 5.10.3 sets dependent = m * independent in Map2Dict but adds
    # dM/d(dependent) / m in Dict2Deriv (GSASIImapvars.py:2011), so any equivalence with m != 1
    # gets a wrong Jacobian column.
    def tie(ref: str, other: str, a: float, b: float):
        model.proj.add_EqnConstr(0.0, [ref, other], [a, -b], reloadIdx=False)

    for ph in model.proj.phases() if add_constraints else []:
        atoms = ph.atoms()
        for cage, idx in model.groups.get(ph.name, {}).items():
            for j in idx[1:]:
                tie(f"{ph.id}::Afrac:{idx[0]}", f"{ph.id}::Afrac:{j}", atoms[idx[0]].mult, atoms[j].mult)
            iso = [i for i in idx if atoms[i].adp_flag == "I"]
            heavy = [i for i in iso if atoms[i].type != "H"]
            for j in iso:
                if heavy and j != heavy[0]:
                    tie(f"{ph.id}::AUiso:{heavy[0]}", f"{ph.id}::AUiso:{j}",
                        H_GUEST_U if atoms[j].type == "H" else 1.0, 1.0)
        host_o = [i for i in model.host(ph, "O") if atoms[i].adp_flag == "I"]
        host_h = [i for i in model.host(ph, "H") if atoms[i].adp_flag == "I"]
        for j in host_o[1:] + host_h if host_o else []:
            tie(f"{ph.id}::AUiso:{host_o[0]}", f"{ph.id}::AUiso:{j}", H_HOST_U if j in host_h else 1.0, 1.0)
    model.proj.save()
    model.reload()
    return notes


def clear_flags(model: Model):
    h = model.h
    h.data["Background"][0][1] = False
    for v in h.data["Instrument Parameters"][0].values():
        if isinstance(v, list) and len(v) > 2:
            v[2] = False
    for v in h.data["Sample Parameters"].values():
        if isinstance(v, list) and len(v) > 1 and isinstance(v[1], bool):
            v[1] = False
    for ph in model.proj.phases():
        ph.data["General"]["Cell"][0] = False
        hap = ph.data["Histograms"][h.name]
        hap["Scale"][1] = False
        for key in ("Mustrain", "Size"):
            hap[key][2] = [False] * len(hap[key][2])
        if "HStrain" in hap:
            hap["HStrain"][1] = [False] * len(hap["HStrain"][1])
        if "Pref.Ori." in hap:
            hap["Pref.Ori."][2] = False
        if "Extinction" in hap:
            hap["Extinction"][1] = False
        for a in ph.atoms():
            a.refinement_flags = ""


def set_blocks(model: Model, blocks: list[str]):
    clear_flags(model)
    h = model.h
    flags: dict[tuple[str, int], set[str]] = {}

    def add(ph, i, f):
        flags.setdefault((ph.name, i), set()).update(f)

    for block in blocks:
        if block == "background":
            h.data["Background"][0][1] = True
        elif block == "hist_scale":
            h.data["Sample Parameters"]["Scale"][1] = True
        elif block == "phase_scales":
            for ph in model.proj.phases():
                ph.data["Histograms"][h.name]["Scale"][1] = True
        elif block in INST_KEYS:
            h.data["Instrument Parameters"][0][block][2] = True
        elif block == "cells":
            for ph in model.proj.phases():
                ph.data["General"]["Cell"][0] = True
        elif block == "lattice_scan":
            for ph in model.proj.phases():
                ph.data["Histograms"][h.name]["Scale"][1] = True
        elif block in ("guest_occ", "guest_uiso"):
            for ph in model.proj.phases():
                atoms = ph.atoms()
                if block == "guest_occ":
                    for i in model.guest_indices(ph):
                        add(ph, i, "F")
                    continue
                # H of a molecule without isotropic heavy atoms have nothing to ride on: kept fixed.
                for idx in model.groups.get(ph.name, {}).values():
                    iso = [i for i in idx if atoms[i].adp_flag == "I"]
                    if any(atoms[i].type != "H" for i in iso):
                        for i in iso:
                            add(ph, i, "U")
        elif block == "host_o":
            for ph in model.proj.phases():
                atoms = ph.atoms()
                for i in model.host(ph, "O"):
                    add(ph, i, "XU" if atoms[i].adp_flag == "I" else "X")
                if any(atoms[i].adp_flag == "I" for i in model.host(ph, "O")):
                    for i in model.host(ph, "H"):
                        if atoms[i].adp_flag == "I":
                            add(ph, i, "U")
        else:
            raise SystemExit(f"unknown block {block}")
    for ph in model.proj.phases():
        atoms = ph.atoms()
        for (name, i), f in flags.items():
            if name == ph.name:
                atoms[i].refinement_flags = "".join(c for c in "FXU" if c in f)
    model.proj.data["Controls"]["data"].update(copy.deepcopy(CONTROLS))
    model.proj.save()


# ---------------------------------------------------------------- snapshots

def cov_data(proj) -> dict:
    return proj.data.get("Covariance", {}).get("data", {})


def stage_record(model: Model, name: str, blocks: list[str]) -> dict:
    cov = cov_data(model.proj)
    rv = cov.get("Rvals", {})
    vary = [str(v) for v in cov.get("varyList", [])]
    dep = {str(k): v for k, v in cov.get("depSigDict", {}).items()}
    after = rv.get("parmDictAfterFit", {})
    values = {k: float(dep[k][0]) if k in dep else float(after.get(k, np.nan)) for k in vary}
    sigma = {k: float(dep[k][1]) for k in dep}
    return plain({"stage": name, "blocks": blocks, "vary": vary, "values": values, "sigma": sigma,
                  "Rwp": rv.get("Rwp"), "GOF": rv.get("GOF"), "chisq": rv.get("chisq"), "Nobs": rv.get("Nobs"),
                  "converged": rv.get("converged"), "DelChi2": rv.get("DelChi2"), "lamMax": rv.get("lamMax"),
                  "SVD0": rv.get("SVD0", 0), "Aborted": bool(rv.get("Aborted", False)),
                  "msg": rv.get("msg", "")})


def atom_rows(ph) -> list[dict]:
    rows = []
    for a in ph.atoms():
        row = {"label": a.label, "type": a.type, "xyz": [float(c) for c in a.coordinates],
               "occ": float(a.occupancy), "mult": int(a.mult), "adp": a.adp_flag}
        if a.adp_flag == "I":
            row["uiso"] = float(a.uiso)
        else:
            row["uij"] = [float(u) for u in a.ADP]
        rows.append(row)
    return rows


def histogram_block(model: Model, data_ref: dict) -> dict:
    h = model.h
    inst = h.data["Instrument Parameters"][0]
    sample = h.data["Sample Parameters"]
    bk = h.data["Background"][0]
    lam = {"lam": float(inst["Lam"][1])} if "Lam" in inst else {
        "lam": float(inst["Lam1"][1]), "lam2": float(inst["Lam2"][1]), "i2_i1": float(inst["I(L2)/I(L1)"][1])}
    return plain({
        "data": data_ref,
        "limits": [float(v) for v in h.data["Limits"][1]],
        "scale": float(sample["Scale"][0]),
        "instrument": {"type": inst["Type"][0], **lam, "polariz": float(inst["Polariz."][1]),
                       "azimuth": float(inst["Azimuth"][1]), **{k: float(inst[k][1]) for k in INST_KEYS}},
        "geometry": sample["Type"],
        "gonio_radius": float(sample["Gonio. radius"]),
        "displacement": {k: float(sample[k][0]) for k in ("Shift", "DisplaceX", "DisplaceY", "Transparency")
                         if k in sample},
        # GetAbsorb: Debye-Scherrer uses Absorption (muR, cylinder); Bragg-Brentano SurfRoughA/B.
        "absorption": {k: float(sample[k][0]) for k in ("Absorption", "SurfRoughA", "SurfRoughB") if k in sample},
        "background": {"type": bk[0], "coeffs": [float(v) for v in bk[3:3 + bk[2]]]},
    })


def phase_blocks(model: Model) -> list[dict]:
    out = []
    for ph in model.proj.phases():
        gen = ph.data["General"]
        hap = ph.data["Histograms"][model.h.name]
        out.append(plain({
            "name": ph.name, "space_group": gen["SGData"]["SpGrp"], "cell": [float(v) for v in gen["Cell"][1:7]],
            "framework": model.frameworks.get(ph.name),
            "scale": float(hap["Scale"][0]),
            "size": {"model": hap["Size"][0], "value": float(hap["Size"][1][0]), "mix": float(hap["Size"][1][2])},
            "mustrain": {"model": hap["Mustrain"][0], "value": float(hap["Mustrain"][1][0]),
                         "mix": float(hap["Mustrain"][1][2])},
            "atoms": atom_rows(ph),
        }))
    return out


def cages_block(model: Model) -> list[dict]:
    rows = []
    for ph in model.proj.phases():
        atoms = ph.atoms()
        for cage, idx in model.groups.get(ph.name, {}).items():
            rows.append({"phase": ph.name, "cage": cage, "atoms": [atoms[i].label for i in idx],
                         "cages_per_cell": CAGES[model.frameworks[ph.name]][cage]})
    return rows


def constraints_block(model: Model) -> list[dict]:
    """GSAS-II constraint rows: ``[[mult, var], ..., total, free, type]``; type ``c`` = equation."""
    rows = []
    for row in model.proj.data["Constraints"]["data"].get("Phase", []):
        terms = row[:-3]
        kind = {"c": "equation", "e": "equiv", "h": "hold", "f": "newvar"}.get(row[-1], row[-1])
        rows.append({"kind": kind, "vars": [str(t[1]) for t in terms], "mults": [float(t[0]) for t in terms],
                     "total": None if row[-3] is None else float(row[-3])})
    return rows


def occupancy_table(model: Model, sigma: dict) -> list[dict]:
    rows = []
    for ph in model.proj.phases():
        atoms = ph.atoms()
        fw = model.frameworks.get(ph.name)
        waters = sum(atoms[i].mult * atoms[i].occupancy for i in model.host(ph, "O"))
        total = 0.0
        for cage, idx in model.groups.get(ph.name, {}).items():
            ref = atoms[idx[0]]
            cages = CAGES[fw][cage]
            n = ref.mult * ref.occupancy
            s = sigma.get(f"{ph.id}::Afrac:{idx[0]}")
            total += n
            rows.append({"phase": ph.name, "cage": cage, "theta": n / cages,
                         "sigma": None if s is None else ref.mult * s / cages, "population": n,
                         "cages_per_cell": cages})
        if model.groups.get(ph.name):
            rows.append({"phase": ph.name, "cage": "hydration_number", "theta": waters / total if total > 0 else None,
                         "waters_per_cell": waters, "guests_per_cell": total})
    return plain(rows)


def weight_fractions(model: Model) -> dict:
    """GSAS-II ``calcMassFracs``: cell mass x phase scale, normalised (no volume term)."""
    out = {}
    for ph in model.proj.phases():
        gen = ph.data["General"]
        mass = dict(zip(gen.get("AtomTypes", []), gen.get("AtomMass", [])))
        cell_mass = sum(mass.get(a.type, 0.0) * a.mult * a.occupancy for a in ph.atoms())
        out[ph.name] = ph.data["Histograms"][model.h.name]["Scale"][0] * cell_mass
    total = sum(out.values())
    return {k: float(v / total) for k, v in out.items()} if total > 0 else {}


def write_forward(model: Model, path: Path, local: bool):
    """y_calc (background included) and, for committed-data cases, y_bkg. Local-data cases keep x
    and y_calc only (plan Todo 1); their background follows from the terms in the JSON."""
    a = np.asarray(model.h.data["data"][1], float)
    with open(path, "w", encoding="utf-8") as f:
        f.write("two_theta,ycalc\n" if local else "two_theta,ycalc,ybkg\n")
        for x, yc, yb in zip(a[0], a[3], a[4]):
            f.write(f"{fmt(x)},{fmt(yc)}\n" if local else f"{fmt(x)},{fmt(yc)},{fmt(yb)}\n")


def write_reflections(model: Model, folder: Path):
    for name, refl in model.h.reflections().items():
        rows = np.asarray(refl["RefList"])
        with open(folder / f"refl_{name}.csv", "w", encoding="utf-8") as f:
            f.write("h,k,l,mult,d,two_theta,fcalc_sq,icorr\n")
            for r in rows:
                f.write(",".join([str(int(round(r[0]))), str(int(round(r[1]))), str(int(round(r[2]))),
                                  str(int(round(r[3]))), fmt(r[4]), fmt(r[5]), fmt(r[9]), fmt(r[11])]) + "\n")


def evaluate(model: Model):
    """Recompute y_calc at the current values without refining anything."""
    clear_flags(model)
    model.proj.data["Controls"]["data"].update({**copy.deepcopy(CONTROLS), "max cyc": 0})
    model.proj.save()
    model.proj.refine()
    model.reload()


# ---------------------------------------------------------------- histogram construction

def set_pattern(model: Model, x, y, w):
    z = np.zeros_like(y)
    model.h.data["data"][1] = np.ma.array(np.vstack((x, y, w, z, z.copy(), z.copy())), mask=False)
    model.h.data["Limits"] = [(float(x[0]), float(x[-1])), [float(x[0]), float(x[-1])]]
    model.h.data["data"][0]["wtFactor"] = 1.0


def start_background(model: Model, y):
    bk = [0.0] * N_BACK
    bk[0] = float(np.percentile(y, 10))
    model.h.data["Background"][0] = ["chebyschev-1", False, N_BACK] + bk
    extra = model.h.data["Background"][1]
    extra.update(nDebye=0, debyeTerms=[], nPeaks=0, peaksList=[], FixedPoints=[], autoPrms={})
    extra["background PWDR"] = ["", 1.0, False]


def strip_project(proj):
    for old in proj.histograms():
        del proj.data[old.name]
        proj.names[:] = [r for r in proj.names if r[0] != old.name]
    for ph in proj.phases():
        ph.data["Histograms"] = {}
        ph.data["RBModels"] = {}
    proj.data["Covariance"] = {"data": {}}
    proj.data["Constraints"]["data"] = {"Hist": [], "HAP": [], "Phase": [], "Global": [],
                                        "_seqmode": "auto-wildcard", "_seqhist": 0}
    proj.save()


def read_columns(path: Path, columns: list[int], mode: str):
    a = np.loadtxt(path)
    x, y = a[:, columns[0] - 1], a[:, columns[1] - 1]
    if mode == "sigma":
        w = 1.0 / a[:, columns[2] - 1] ** 2
    elif mode == "poisson":
        w = 1.0 / np.maximum(y, 1.0)
    else:
        raise SystemExit(f"unsupported weight mode {mode}")
    return x, y, w


# ---------------------------------------------------------------- stage runner

def run_stages(model: Model, folder: Path) -> list[dict]:
    records = []

    def one(name: str, blocks: list[str]) -> dict:
        set_blocks(model, blocks)
        model.proj.refine()
        model.reload()
        rec = stage_record(model, name, blocks)
        if not rec["vary"]:
            print(f"  {name:13s} skipped: nothing to refine", flush=True)
            return records[-1]
        records.append(rec)
        print(f"  {name:13s} Rwp={rec['Rwp']:.4f} GOF={rec['GOF']:.3f} nvar={len(rec['vary'])}", flush=True)
        # GSAS-II "ouch #4" (Aborted) keeps the last accepted values; only a missing Rwp is fatal.
        if rec["Rwp"] is None or not np.isfinite(rec["Rwp"]):
            raise RuntimeError(f"stage {name} failed: {rec['msg']}")
        return rec

    def scan():
        h = model.h.name
        rows = []
        for target in [ph.name for ph in model.proj.phases()]:
            base = {ph.name: list(ph.data["General"]["Cell"][1:8]) for ph in model.proj.phases()}
            scales = {ph.name: ph.data["Histograms"][h]["Scale"][0] for ph in model.proj.phases()}
            trial = []
            for s in SCAN:
                for ph in model.proj.phases():
                    ph.data["Histograms"][h]["Scale"][0] = scales[ph.name]
                    if ph.name == target:
                        cell = ph.data["General"]["Cell"]
                        cell[1:4] = [v * s for v in base[ph.name][:3]]
                        cell[7] = base[ph.name][6] * s ** 3
                set_blocks(model, ["phase_scales"])
                model.proj.refine()
                model.reload()
                trial.append((cov_data(model.proj).get("Rvals", {}).get("Rwp", np.inf), s))
            best = min(trial)[1]
            for ph in model.proj.phases():
                ph.data["Histograms"][h]["Scale"][0] = scales[ph.name]
                if ph.name == target:
                    cell = ph.data["General"]["Cell"]
                    cell[1:4] = [v * best for v in base[ph.name][:3]]
                    cell[7] = base[ph.name][6] * best ** 3
            model.proj.save()
            model.reload()
            rows.append({"phase": target, "best": best, "rwp": [float(r) for r, _ in trial]})
            print(f"    scan {target}: s={best}", flush=True)
        rec = one("lattice_scan", ["phase_scales"])
        rec["scan"] = {"grid": SCAN, "phases": rows}

    for name, blocks in HYDRATE_DEFAULT[:-1]:
        if name == "lattice_scan":
            scan()
            continue
        one(name, blocks)
    name, blocks = HYDRATE_DEFAULT[-1]
    prev, hits = one(name, blocks)["Rwp"], 0
    for loop in range(2, MAX_LOOPS + 1 if REPEAT_LAST else 2):
        rwp = one(f"{name}#{loop}", blocks)["Rwp"]
        hits = hits + 1 if abs(prev - rwp) < STOP_DRWP else 0
        prev = rwp
        if hits >= 2:
            break
    (folder / "stages.json").write_text(json.dumps(records, indent=1) + "\n", encoding="utf-8")
    return records


def finish(model: Model, folder: Path, case: str, start: dict, records: list[dict], extra: dict) -> dict:
    last = records[-1]
    final = plain({
        "schema": SCHEMA, "case": case, "Rwp": last["Rwp"], "GOF": last["GOF"],
        "histogram": histogram_block(model, start["histogram"]["data"]),
        "phases": phase_blocks(model), "sigma": last["sigma"],
        "occupancy": occupancy_table(model, last["sigma"]),
        "weight_fractions": weight_fractions(model), **extra,
    })
    (folder / "final.json").write_text(json.dumps(final, indent=1) + "\n", encoding="utf-8")
    evaluate(model)
    write_forward(model, folder / "forward_final.csv", bool(start["histogram"]["data"].get("local_only")))
    return final


def write_start(model: Model, folder: Path, case: str, data_ref: dict, notes: list[str], extra: dict) -> dict:
    start = plain({
        "schema": SCHEMA, "name": case, "histogram": histogram_block(model, data_ref),
        "phases": phase_blocks(model), "cages": cages_block(model), "constraints": constraints_block(model),
        "recipe": {"name": "hydrate_default", "stages": [{"name": n, "blocks": b} for n, b in HYDRATE_DEFAULT],
                   "max_cycles": MAX_CYC, "background_terms": N_BACK},
        "controls": {k: CONTROLS[k] for k in ("max cyc", "min dM/M", "SVDtol", "Marquardt")},
        "rules": {"guest_h_uiso": H_GUEST_U, "host_h_uiso": H_HOST_U, "sigma2_floor": 1.0},
        "notes": notes, **extra,
    })
    (folder / "start.json").write_text(json.dumps(start, indent=1) + "\n", encoding="utf-8")
    return start


# ---------------------------------------------------------------- GSAS-II derivatives

def capture_derivatives(model: Model, a_step: float = 1e-3):
    """Run one refinement cycle with the current flags and capture, at the first
    ``getPowderProfileDerv`` call: the vary list, x, GSAS-II's analytic derivatives (cell ties
    folded by ``Dict2Deriv``) and central differences of GSAS-II's own forward model per
    parameter (plus ``<p>::A0+tied``, which also moves the A terms the Laue class ties to A0)."""
    from GSASII import GSASIImapvars as G2mv
    from GSASII import GSASIIstrMath as G2stMth

    captured = []
    orig = G2stMth.getPowderProfileDerv

    def profile(parm, args):
        # Called twice: StructureFactor2 takes sin(theta)/lambda from the d values the previous
        # call stored (GSASIIstrMath.py:1215), so the first call only refreshes them.
        G2mv.Dict2Map(parm)
        for _ in range(2):
            yc, yb = G2stMth.getPowderProfile(parm, {}, args[1], args[2], args[3], args[4], args[6], args[7])
        return yc + yb

    def central(args, names, step):
        # GSAS-II's own forward model differenced; site-symmetry dependents follow via Dict2Map.
        parm = args[0]
        keep = {n: parm[n] for n in names}
        parm.update({n: v + step for n, v in keep.items()})
        up = profile(parm, args)
        parm.update({n: v - step for n, v in keep.items()})
        down = profile(parm, args)
        parm.update(keep)
        profile(parm, args)
        return (up - down) / (2 * step)

    def wrap(args):
        dmdv, dep = orig(args)
        try:
            grab(args, dmdv, dep)
        except Exception:  # GSAS-II swallows errors raised inside a refinement
            import traceback
            traceback.print_exc()
            raise
        return dmdv, dep

    def grab(args, dmdv, dep):
        if not captured:
            folded = np.array(dmdv, copy=True)
            G2mv.Dict2Deriv(args[2], dep, folded)
            # Steps are large because the GSAS-II profile (pypowder) works in single precision: a
            # peak position is rounded to ~4e-6 deg, so position-moving terms (cell, Zero,
            # displacement) need a shift of ~1e-2 deg. The Rust test differences its own model with
            # these same steps, so the truncation error is common to both.
            fd = {}
            for n in args[2]:
                v = args[0][n]
                step = (a_step * abs(v) if "::A" in n else 1e-4 if "::dA" in n else 1e-3 if "Afrac" in n
                        else 1e-4 if "AU" in n else 1e-2 if n.endswith("Zero")
                        else 100.0 if n.endswith(("Shift", "DisplaceX", "DisplaceY")) else 1.0 if ":Back;" in n
                        else 1e-2 * abs(v) if v else 1e-2)
                fd[n] = central(args, [n], step)
                if n.endswith("::A0"):
                    # Every A term the Laue class ties to A0 (cubic A1 A2, hexagonal A1 A3).
                    tied = [n] + [n[:-1] + k for k in "123" if abs(args[0].get(n[:-1] + k, 0.0) - v) < 1e-12 * v]
                    fd[n + "+tied"] = central(args, tied, step)
            captured.append((list(args[2]), np.array(args[1], float), folded, fd))

    # Single process, so the patched function is the one HessRefine calls.
    init_mp = G2stMth.G2mp.InitMP
    G2stMth.G2mp.InitMP = lambda *a, **k: (False, 1)
    G2stMth.getPowderProfileDerv = wrap
    try:
        model.proj.refine()
    except Exception as e:  # hist and phase scales together are singular; only the first call matters
        print(f"refine stopped after the derivative call: {e}")
    finally:
        G2stMth.getPowderProfileDerv = orig
        G2stMth.G2mp.InitMP = init_mp
    if not captured:
        raise SystemExit("derivative capture: getPowderProfileDerv was never called")
    return captured[0]


# ---------------------------------------------------------------- least-squares golden (P2-2 Todo 4)

LSQ = False
LSQ_CASE = "syn_si_ch4"
# One plain fit with no constraints: start from the truth model with only these terms moved.
LSQ_BLOCKS = ["background", "hist_scale", "Zero", "U", "V", "W", "X", "Y", "cells"]
LSQ_START = {"hist_scale": 36.0, "Zero": 0.0, "U": 2.0, "V": -2.0, "W": 4.0, "X": 0.3, "Y": 3.0, "a": 11.893,
             "background0": 380.0}


def lsq_dump(model: Model, folder: Path, truth: dict):
    """GSAS-II HessianLSQ on the truth model with ``LSQ_BLOCKS`` perturbed to ``LSQ_START``.
    Writes ``lsq.json``: vary list, true, start and refined values, sigma (``sig`` of the
    covariance, i.e. sqrt(diag(B)) * GOF), Rwp, GOF, chi^2 and cycle count."""
    model.proj.data["Constraints"]["data"]["Phase"] = []
    h = model.h
    inst = h.data["Instrument Parameters"][0]
    names = [f":0:Back;{k}" for k in range(N_BACK)] + [":0:Scale", ":0:Zero", ":0:U", ":0:V", ":0:W", ":0:X",
                                                         ":0:Y", "0::A0"]
    cell = model.proj.phases()[0].data["General"]["Cell"]
    true = truth["background"] + [0.0] * (N_BACK - len(truth["background"]))
    true += [truth["hist_scale"], truth["zero"]] + [SYN_INST[k] for k in "UVWXY"] + [1.0 / cell[1] ** 2]
    start = [LSQ_START["background0"]] + [0.0] * (N_BACK - 1) + [LSQ_START["hist_scale"]]
    start += [LSQ_START[k] for k in ("Zero", "U", "V", "W", "X", "Y")] + [1.0 / LSQ_START["a"] ** 2]
    h.data["Sample Parameters"]["Scale"][0] = LSQ_START["hist_scale"]
    for k in ("Zero", "U", "V", "W", "X", "Y"):
        inst[k][1] = LSQ_START[k]
    h.data["Background"][0] = ["chebyschev-1", False, N_BACK, LSQ_START["background0"]] + [0.0] * (N_BACK - 1)
    for k in (1, 2, 3):
        cell[k] = LSQ_START["a"]
    cell[7] = LSQ_START["a"] ** 3
    model.proj.save()
    model.reload()
    set_blocks(model, LSQ_BLOCKS)
    model.proj.refine()
    model.reload()
    cov = cov_data(model.proj)
    rv = cov["Rvals"]
    vary = [str(v) for v in cov["varyList"]]
    if sorted(vary) != sorted(names):
        raise SystemExit(f"unexpected vary list {vary}")
    after = dict(zip(vary, cov["variables"]))
    controls = {k: v for k, v in CONTROLS.items() if not isinstance(v, dict)}
    out = plain({"case": LSQ_CASE, "blocks": LSQ_BLOCKS, "controls": controls,
                 "vary": vary, "true": dict(zip(names, true)), "start": dict(zip(names, start)),
                 "values": {k: float(after[k]) for k in vary},
                 "sigma": dict(zip(vary, [float(s) for s in cov["sig"]])),
                 "Rwp": rv["Rwp"], "GOF": rv["GOF"], "chisq": rv["chisq"], "Nobs": rv["Nobs"],
                 "converged": rv.get("converged"), "lamMax": rv.get("lamMax"), "SVD0": rv.get("SVD0", 0)})
    # sigma again at the solution from J^T W J of GSAS-II's own model: with its analytic
    # derivatives ("sigma_analytic", reproduces "sigma"), and with the A0 column replaced by a
    # central difference that also moves the tied A1 A2 ("sigma_tied_a0"; dervRefine keeps only
    # dpdA[0] for m3m, see Todo 3). Step 1e-4 relative: about 4e-3 deg at 70 deg 2theta.
    model.proj.data["Controls"]["data"]["max cyc"] = 1
    model.proj.save()
    dvary, x, d, fd = capture_derivatives(model, a_step=1e-4)
    data = np.asarray(h.data["data"][1], float)
    lo, hi = h.data["Limits"][1]
    w = data[2][(data[0] >= lo) & (data[0] <= hi)]
    if len(w) != len(x):
        raise SystemExit(f"weights {len(w)} vs {len(x)} points")
    gof = out["GOF"]

    def sigma_of(cols):
        jac = np.array(cols)
        return dict(zip(dvary, (np.sqrt(np.diag(np.linalg.inv((jac * w) @ jac.T))) * gof).tolist()))

    out["sigma_analytic"] = sigma_of([d[j] for j in range(len(dvary))])
    out["sigma_tied_a0"] = sigma_of([fd[n + "+tied"] if n.endswith("::A0") else d[j] for j, n in enumerate(dvary)])
    (folder / "lsq.json").write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    for k in vary:
        z = (out["values"][k] - out["true"][k]) / out["sigma"][k]
        print(f"  {k:12s} true={out['true'][k]:.6g} fit={out['values'][k]:.6g} sig={out['sigma'][k]:.3g} z={z:+.2f}"
              f" sig_analytic={out['sigma_analytic'][k]:.3g} sig_tied_a0={out['sigma_tied_a0'][k]:.3g}")
    print(f"LSQ_OK {LSQ_CASE} Rwp={out['Rwp']:.4f} GOF={out['GOF']:.4f} nvar={len(vary)}")


# ---------------------------------------------------------------- derivative dump (P2-2 Todo 3)

DERV = False
DERV_CASE = "ra01_ch4"


def derv_dump(model: Model, folder: Path):
    """GSAS-II analytic d(y_calc)/dp at the start values (before weighting), written to
    ``derv.csv``: one column per GSAS-II vary-list name, cell ties folded in by ``Dict2Deriv``.
    Constraints are removed so each column is one plain parameter; values equal ``start.json``."""
    model.proj.data["Constraints"]["data"]["Phase"] = []
    set_blocks(model, ["background", "hist_scale", "phase_scales", "Zero", "U", "W", "X", "Y", "cells"])
    h = model.h
    sample = h.data["Sample Parameters"]
    sample["Shift" if "Shift" in sample else "DisplaceX"][1] = True
    for ph in model.proj.phases():
        hap = ph.data["Histograms"][h.name]
        hap["Size"][2][0] = True
        hap["Mustrain"][2][0] = True
    ph0 = model.proj.phases()[0]
    atoms = ph0.atoms()
    atoms[model.host(ph0, "O")[0]].refinement_flags = "XU"
    atoms[min(model.guest_indices(ph0))].refinement_flags = "F"
    model.proj.data["Controls"]["data"]["max cyc"] = 1
    model.proj.save()
    vary, x, d, fd = capture_derivatives(model)
    with open(folder / "derv.csv", "w", encoding="utf-8") as f:
        f.write(",".join(["two_theta"] + vary) + "\n")
        for i, xi in enumerate(x):
            f.write(",".join([fmt(xi)] + [fmt(d[j][i]) for j in range(len(vary))]) + "\n")
    names = list(fd)
    with open(folder / "derv_fd.csv", "w", encoding="utf-8") as f:
        f.write(",".join(["two_theta"] + names) + "\n")
        for i, xi in enumerate(x):
            f.write(",".join([fmt(xi)] + [fmt(fd[n][i]) for n in names]) + "\n")
    for j, n in enumerate(vary):
        b = fd[n]
        print(f"  {n:18} analytic vs GSAS-II central difference rel = "
              f"{np.linalg.norm(d[j] - b) / max(np.linalg.norm(b), 1e-300):.2e}")
    print(f"DERV_OK {folder.name} {len(vary)} columns x {len(x)} points")


# ---------------------------------------------------------------- constraint maps (P2-2 Todo 5)

def constraint_dump():
    """GSASIImapvars on constraint sets over the syn_si_ch4 start values, written to
    ``constraints.json``: message, independent vary list, relation matrices, dependent values after
    Map2Dict + Dict2Map and again after a shift of every independent value, and ComputeDepESD for a
    made-up covariance cov[i][j] = 1e-6 (min(i, j) + 1) (2 if i == j else 0.5)."""
    from GSASII import GSASIImapvars as mv
    start = json.loads((OUT / "syn_si_ch4/start.json").read_text())
    parm = {}
    for i, a in enumerate(start["phases"][0]["atoms"]):
        parm[f"0::Afrac:{i}"] = a["occ"]
        parm[f"0::AUiso:{i}"] = a["uiso"]

    def f(i):
        return f"0::Afrac:{i}"

    def u(i):
        return f"0::AUiso:{i}"

    def eqn(total, *terms):
        return {"kind": "equation", "vars": [t[0] for t in terms], "mults": [float(t[1]) for t in terms],
                "total": total}

    def equiv(*terms):
        return {"kind": "equiv", "vars": [t[0] for t in terms], "mults": [float(t[1]) for t in terms], "total": None}

    def hold(v):
        return {"kind": "hold", "vars": [v], "mults": [1.0], "total": None}

    every = [f(9), f(10), f(11), f(12), f(13), f(14), u(0), u(1), u(3), u(9), u(10), u(14)]
    cases = {
        "start_json": (start["constraints"], sorted({v for c in start["constraints"] for v in c["vars"]})),
        "sum_to_one": ([eqn(1.0, (f(9), 1), (f(14), 1))], every),
        "weighted_sum": ([eqn(8.0, (f(9), 2), (f(14), 6))], every),
        "equiv_weights": ([equiv((u(0), 1.2), (u(3), 1.2), (u(1), 1.0))], every),
        "equiv_chain": ([equiv((f(9), 1), (f(10), 1)), equiv((f(10), 1), (f(11), 2))], every),
        "equiv_repeated": ([equiv((f(9), 1), (f(11), 1)), equiv((f(10), 1), (f(11), 2))], every),
        "equiv_and_equation": ([equiv((f(9), 1), (f(10), 1)), eqn(1.0, (f(10), 1), (f(14), 1))], every),
        "hold_in_equation": ([hold(f(14)), eqn(1.0, (f(9), 1), (f(10), 1), (f(14), 0.5))], every),
        "unvaried_in_equation": ([eqn(2.0, (f(9), 1), (f(10), 1), (f(18), 0.5))], every),
        "all_unvaried": ([eqn(1.0, (f(17), 1), (f(18), 1))], every),
        "equiv_partly_varied": ([equiv((f(9), 1), (f(18), 1))], every),
        "equiv_with_hold": ([hold(f(10)), equiv((f(9), 1), (f(10), 1), (f(11), 1))], every),
        "duplicate": ([eqn(1.0, (f(9), 1), (f(14), 1)), eqn(1.0, (f(9), 1), (f(14), 1))], every),
        "fully_determined": ([eqn(1.0, (f(9), 1), (f(10), 1)), eqn(0.2, (f(9), 1), (f(10), -1))], every),
        "fallback_row": ([eqn(0.5, (f(11), 1)), eqn(1.2, (f(9), 1), (f(10), 1), (f(11), 1))], every),
        "three_of_five": ([eqn(1.0, (f(9), 1), (f(10), 1), (f(11), 1)), eqn(0.3, (f(10), 1), (f(12), -2)),
                           eqn(0.9, (f(11), 3), (f(13), 1))], every),
        "contradictory": ([eqn(1.0, (f(9), 1), (f(14), 1)), eqn(2.0, (f(9), 1), (f(14), 1))], every),
        "over_constrained": ([eqn(1.0, (f(9), 1), (f(10), 1)), eqn(0.2, (f(9), 1), (f(10), -1)),
                              eqn(0.7, (f(9), 1), (f(10), 2))], every),
    }
    out = {}
    for name, (rows, vary0) in cases.items():
        mv.InitVars()
        mv.ProcessOffsets({})
        cdict, fixed = [], []
        for c in rows:
            if c["kind"] == "hold":
                mv.StoreHold(c["vars"][0], "User supplied")
            elif c["kind"] == "equiv":
                mv.StoreEquivalence(c["vars"][0], [[v, c["mults"][0] / m] for v, m in zip(c["vars"][1:], c["mults"][1:])],
                                    False)
            else:
                cdict.append(dict(zip(c["vars"], c["mults"])))
                fixed.append(float(c["total"]))
        vary, p = list(vary0), dict(parm)
        errmsg, warning, _, _ = mv.GenerateConstraints(vary, cdict, fixed, p)
        row = {"constraints": rows, "vary": vary0, "error": errmsg, "warning": warning}
        if not errmsg:
            mv.Map2Dict(p, vary)
            mv.Dict2Map(p)
            row["independent"] = vary
            row["relations"] = [{"dependent": d, "independent": m, "inverse": np.asarray(i).tolist()}
                                for d, m, i in zip(mv.dependentParmList, mv.indParmList, mv.invarrayList)]
            row["values"] = {v: p[v] for v in sorted(set(vary0) | set(vary))}
            for k, v in enumerate(vary):
                p[v] += 0.001 * (k + 1)
            mv.Dict2Map(p)
            row["shifted"] = {v: p[v] for v in sorted(set(vary0) | set(vary))}
            cov = np.array([[1e-6 * (min(i, j) + 1) * (2 if i == j else 0.5) for j in range(len(vary))]
                            for i in range(len(vary))])
            row["dep_esd"] = {k: float(s) for k, s in mv.ComputeDepESD(cov, vary).items()}
        out[name] = row
        print(f"CONSTR {name} " + ("error" if errmsg else f"{len(vary)} independent"))
    (OUT / "constraints.json").write_text(json.dumps(plain(out), indent=1) + "\n", encoding="utf-8")


# ---------------------------------------------------------------- rigid bodies (P2-2 Todo 6)

def rigid_dump(tmp: Path):
    """UpdateRBXYZ of the residue bodies in the THF example's ``initial.gpx`` as stored, and of the
    first body in other cells and orientations, written to ``rigid_thf.json``."""
    from GSASII import GSASIIlattice as G2lat
    from GSASII import GSASIImath as G2mth
    gpx = tmp / "thf.gpx"
    shutil.copy2(RA / RA_CASES["ra02_thf"]["ex"] / "structure/initial.gpx", gpx)
    proj = G2sc.G2Project(gpxfile=str(gpx))
    data = proj.data["Rigid bodies"]["data"]
    rows = []

    def add(name, cell, obj, atoms):
        res = data["Residue"][obj["RBId"]]
        if obj.get("Invert") or any(t[0] for t in obj["Torsions"]):
            raise SystemExit(f"{name}: inverted body or torsion, not in scope")
        xyz, _ = G2mth.UpdateRBXYZ(G2lat.cell2AB(cell)[1], obj, data, "Residue")
        rows.append({"name": name, "cell": [float(c) for c in cell], "types": list(res["rbTypes"]),
                     "xyz": np.asarray(res["rbXYZ"], float).tolist(), "sym_axis": [float(v) for v in res["symAxis"]],
                     "origin": [float(v) for v in obj["Orig"][0]], "orient": [float(v) for v in obj["Orient"][0]],
                     "fractional": np.asarray(xyz).tolist(), "atoms": atoms})

    for ph in proj.phases():
        cell = ph.data["General"]["Cell"][1:7]
        by_id = {a.ranId: a for a in ph.atoms()}
        for k, obj in enumerate(ph.data.get("RBModels", {}).get("Residue", [])):
            add(f"{ph.name}_{k}", cell, obj, [[by_id[i].label, *map(float, by_id[i].coordinates)] for i in obj["Ids"]])
    first = next(obj for ph in proj.phases() for obj in ph.data.get("RBModels", {}).get("Residue", []))
    base = copy.deepcopy(first)
    tri = [9.1, 10.3, 11.7, 82.0, 97.0, 104.0]
    h = 0.5 ** 0.5
    for name, q in (("identity", [1, 0, 0, 0]), ("z90", [h, 0, 0, h]), ("z_minus90", [h, 0, 0, -h]),
                    ("x90", [h, h, 0, 0]), ("y180", [0, 0, 1, 0]), ("general", [0.3, -0.5, 0.7, 0.2]),
                    ("general_negative", [-0.6, 0.4, 0.1, -0.5])):
        for tag, cell in (("cubic", [17.2, 17.2, 17.2, 90.0, 90.0, 90.0]), ("triclinic", tri)):
            obj = copy.deepcopy(base)
            obj["Orient"][0] = np.array(q, float) / np.linalg.norm(q)
            obj["Orig"][0] = [0.11, 0.37, 0.62]
            add(f"{name}_{tag}", cell, obj, [])
    for axis in ([1.0, 0.0, 0.0], [1.0, 1.0, 1.0]):
        data["Residue"][base["RBId"]]["symAxis"] = axis
        obj = copy.deepcopy(base)
        obj["Orient"][0] = np.array([0.3, -0.5, 0.7, 0.2]) / np.linalg.norm([0.3, -0.5, 0.7, 0.2])
        obj["Orig"][0] = [0.11, 0.37, 0.62]
        add(f"axis_{int(sum(axis))}", tri, obj, [])
    (OUT / "rigid_thf.json").write_text(json.dumps(plain(rows), indent=1) + "\n", encoding="utf-8")
    for r in rows:
        off = max((abs(a - b) for at, x in zip(r["atoms"], r["fractional"]) for a, b in zip(at[1:], x)), default=0.0)
        print(f"RIGID {r['name']} {len(r['types'])} atoms, stored atoms off by {off:.2e}")


# ---------------------------------------------------------------- cases

def ra_case(case: str, spec: dict, tmp: Path) -> dict | None:
    ex = RA / spec["ex"]
    if not ex.is_dir():
        print(f"skipped: {ex} not present")
        return None
    analysis = json.loads((ex / "1D/analysis.json").read_text())
    inp = analysis["input"]
    data_path = (ex / "1D" / inp["path"]).resolve()
    x, y, w = read_columns(data_path, inp["columns"], inp["weight_mode"])
    lo, hi = inp["two_theta"]
    use = (x >= lo) & (x <= hi)
    x, y, w = x[use], y[use], w[use]
    if spec.get("no_irf"):
        instprm = write_instprm(tmp / f"{case}.instprm", GENERIC_INST)
    else:
        instprm = ex / "1D" / analysis["instrument"]
    gpx = tmp / f"{case}.gpx"
    shutil.copy2(ex / "structure/initial.gpx", gpx)
    proj = G2sc.G2Project(gpxfile=str(gpx))
    n_rb = sum(len(ph.data.get("RBModels", {}).get("Residue", [])) for ph in proj.phases())
    strip_project(proj)
    xye = tmp / f"{case}.xye"
    np.savetxt(xye, np.column_stack([x, y, 1 / np.sqrt(w)]))
    h = proj.add_powder_histogram(str(xye), str(instprm), phases="all", fmthint="xye")
    lam = h.data["Instrument Parameters"][0].get("Lam", h.data["Instrument Parameters"][0].get("Lam1"))[1]
    if abs(lam - inp["wavelength_A"]) > 1e-6:
        raise SystemExit(f"{case}: instrument wavelength {lam} differs from analysis.json")
    if analysis.get("temperature_K") is not None:
        h.data["Sample Parameters"]["Temperature"] = float(analysis["temperature_K"])
    frameworks = {ph.name: framework_of(ph.name, spec) for ph in proj.phases()}
    model = Model(proj, h.name, spec["groups"], frameworks)
    set_pattern(model, x, y, w)
    start_background(model, y)
    proj.save()
    model.reload()
    notes = normalise_groups(model)
    if DERV and case == DERV_CASE:
        derv_dump(model, OUT / case)
        return None
    if spec.get("proxy"):
        notes.append(f"guest atoms are the {spec['proxy']} placeholder atoms of initial.gpx (atomic proxy guests)")
    if spec.get("no_irf"):
        notes.append("no matched instrument file: generic start profile, U V W X Y refined directly")
    if n_rb:
        notes.append(f"{n_rb} residue rigid bodies removed; guest atoms kept at their start positions")
    rel = data_path.relative_to(ROOT)
    data_ref = {"path": str(rel), "columns": inp["columns"], "weight_mode": inp["weight_mode"],
                "two_theta": [lo, hi], "local_only": True, "sha256": sha256(data_path)}
    metrics = json.loads((ex / "1D/expected/metrics.json").read_text())
    extra = {"source": {"example": spec["ex"], "initial_gpx_sha256": sha256(ex / "structure/initial.gpx"),
                        "instrument_sha256": sha256(instprm) if not spec.get("no_irf") else None},
             "ra_reference_rwp": metrics["final"]["Rwp"]}
    return run_case(case, model, data_ref, notes, extra)


def tbpb_case(tmp: Path) -> dict | None:
    case = "tbpb_v1"
    if not TBPB_ZIP.is_file():
        print(f"skipped: {TBPB_ZIP} not present")
        return None
    zf = zipfile.ZipFile(TBPB_ZIP)
    gpx = tmp / "tbpb_v1.gpx"
    gpx.write_bytes(zf.read(TBPB_DIR + "0.gpx"))
    proj = G2sc.G2Project(gpxfile=str(gpx))
    h = proj.histograms()[0]
    a = np.asarray(h.data["data"][1], float)
    lo, hi = h.data["Limits"][1]
    use = (a[0] >= lo) & (a[0] <= hi) & (a[2] > 0)
    x, y, w = a[0][use], a[1][use], a[2][use]
    LOCAL.mkdir(parents=True, exist_ok=True)
    (LOCAL / ".gitignore").write_text("*\n", encoding="utf-8")
    dest = LOCAL / case
    dest.mkdir(exist_ok=True)
    data_path = dest / "TBPB_257_100k_15S_0067.xye"
    np.savetxt(data_path, np.column_stack([x, y, 1 / np.sqrt(w)]), fmt="%.10g")
    instprm = write_instprm(tmp / "tbpb.instprm", {k: (v[1] if isinstance(v, list) else v)
                                                    for k, v in h.data["Instrument Parameters"][0].items()
                                                    if k in ("Type", "Bank", "Lam", "Zero", "Polariz.", "Azimuth",
                                                             "U", "V", "W", "X", "Y", "Z", "SH/L")})
    strip_project(proj)
    h = proj.add_powder_histogram(str(data_path), str(instprm), phases="all", fmthint="xye")
    phase = proj.phases()[0]

    def cation(label: str) -> bool:
        # P1, C1A..C4D and their H (H1A1..H4D3); water H labels are all digits after "H".
        return label == "P1" or label.startswith("C") or (label.startswith("H") and label[2:3].isalpha())

    model = Model(proj, h.name, {phase.name: {"cation": cation}}, {phase.name: "TBPB"})
    xs, ys, ws = np.loadtxt(data_path, unpack=True)
    set_pattern(model, xs, ys, 1 / ws ** 2)
    start_background(model, ys)
    proj.save()
    model.reload()
    notes = normalise_groups(model)
    notes.append("TBP+ cation (P, C and their H) is one guest group; anisotropic atoms keep their Uij fixed")
    data_ref = {"path": str(data_path.relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                "two_theta": [float(lo), float(hi)], "local_only": True,
                "extract": {"zip": str(TBPB_ZIP.relative_to(ROOT)), "member": TBPB_DIR + "0.gpx"}}
    extra = {"source": {"zip_sha256": sha256(TBPB_ZIP), "member": TBPB_DIR + "0.gpx"}, "ra_reference_rwp": None}
    return run_case(case, model, data_ref, notes, extra)


def add_pseudo_atoms():
    """Register the pseudo atoms of ``src/data/pseudo_data.rs`` in this process's GSAS-II tables.
    Upstream has no such types; resonant terms are zero because Xsect.dat has no rows for them."""
    from GSASII import ElementTable as ET
    from GSASII import atmdata
    text = (ROOT / "src/data/pseudo_data.rs").read_text(encoding="utf-8")
    row = re.compile(r'symbol: "(\w+)".*?z: (\d+), fa: \[(.*?)\], fb: \[(.*?)\], fc: (.*?), constituents: &\[(.*?)\] \}')
    names = [e[0][0] for e in ET.ElTable]
    for sym, z, fa, fb, fc, parts in row.findall(text):
        numbers = lambda s: [float(v) for v in s.split(",")]  # noqa: E731
        mass = sum(int(n) * atmdata.AtmBlens[el + "_"]["Mass"] for el, n in re.findall(r'\("(\w+)", (\d+)\)', parts))
        atmdata.XrayFF[sym] = {"Z": int(z), "fa": numbers(fa), "fb": numbers(fb), "fc": float(fc)}
        atmdata.AtmSize[sym] = atmdata.AtmSize["O"]
        atmdata.ElecFF[sym] = dict(atmdata.ElecFF["O"])  # SetupGeneral needs an entry; X-ray fits never use it
        atmdata.AtmBlens[sym + "_"] = {"Mass": mass, "SL": [0.0, 0.0], "SA": 0.0}
        ET.ElTable.append(([sym],) + tuple(ET.ElTable[names.index("O")][1:]))


def united_atoms(ph, cations):
    """Water O -> Wa, CHn of the guest -> Xb or Xc, hydrogens removed; Wa and the guest get one
    isotropic U each, the mean of their U11 U22 U33."""
    from GSASII import GSASIIElem as G2elem
    from GSASII import GSASIIlattice as G2lat
    cx, ct, _, cia = ph.data["General"]["AtomPtrs"]
    amat = G2lat.cell2AB(ph.data["General"]["Cell"][1:7])[0]
    atoms = ph.data["Atoms"]
    carbons = [a for a in atoms if a[ct] == "C"]
    bonded = {a[0]: 0 for a in carbons}
    for a in atoms:
        if a[ct] == "H" and cations(a[0]):
            def dist(c):
                d = np.array(a[cx:cx + 3], float) - np.array(c[cx:cx + 3], float)
                return np.linalg.norm(amat @ (d - np.round(d)))
            near = min(carbons, key=dist)
            if dist(near) > 1.25 or near[cx + 3] != a[cx + 3]:
                raise SystemExit(f"{a[0]}: no carbon within 1.25 A with the same fraction")
            bonded[near[0]] += 1
    kept = [a for a in atoms if a[ct] != "H"]
    for a in kept:
        a[ct] = {"O": "Wa", "C": {2: "Xb", 3: "Xc"}.get(bonded.get(a[0]))}.get(a[ct], a[ct])
        if a[ct] is None:
            raise SystemExit(f"{a[0]}: {bonded[a[0]]} hydrogens")
    for group in ([a for a in kept if a[ct] == "Wa"], [a for a in kept if cations(a[0])]):
        u = float(np.mean([np.mean(a[cia + 2:cia + 5]) if a[cia] == "A" else a[cia + 1] for a in group])) if group else 0.0
        for a in group:
            a[cia], a[cia + 1] = "I", u
    ph.data["Atoms"] = kept
    G2elem.SetupGeneral(ph.data, None)


def tbpb2_case(tmp: Path) -> dict | None:
    from PIL import Image

    from make_golden_image import integrate_image, read_controls
    case = "tbpb_v2"
    if not TBPB_ZIP.is_file():
        print(f"skipped: {TBPB_ZIP} not present")
        return None
    zf = zipfile.ZipFile(TBPB_ZIP)
    dest = LOCAL / case
    dest.mkdir(parents=True, exist_ok=True)
    (LOCAL / ".gitignore").write_text("*\n", encoding="utf-8")
    files = {"image": "TBPB_257_100k_15S_0067.tif", "mask": "mask.bmp", "imctrl": "240327_6D.imctrl"}
    for name in files.values():
        (dest / name).write_bytes(zf.read(TBPB2_DIR + name))
    instprm = tmp / "tbpb2.instprm"
    instprm.write_bytes(zf.read(TBPB2_DIR + "240327_6D_image.instprm"))
    gpx = tmp / "tbpb2.gpx"
    gpx.write_bytes(zf.read(TBPB2_DIR + "0.gpx"))

    proj = G2sc.G2Project(gpxfile=str(gpx))
    h0 = proj.histograms()[0]
    lab = np.asarray(h0.data["data"][1], float)
    lo, hi = (float(v) for v in h0.data["Limits"][1])
    strip_project(proj)
    for im in proj.images():
        del proj.data[im.name]
        proj.names[:] = [r for r in proj.names if r[0] != im.name]

    extra = {"pixelSize": [78.125, 78.125], "det2theta": 0.0}
    with Image.open(dest / files["mask"]) as im:
        black = np.all(np.asarray(im.convert("RGB")) == 0, axis=2)
    x, y = integrate_image(dest / files["image"], {**read_controls(dest / files["imctrl"]), **extra}, black, tmp)
    use = (x >= lo) & (x <= hi) & (y > 0)
    print(f"  {len(x)} bins, {use.sum()} used; {black.sum()} masked pixels")
    if len(x) == lab.shape[1]:
        k = np.sum(y * lab[1]) / np.sum(lab[1] ** 2)
        print(f"  lab 0.gpx pattern x {k:.4f}: Rwp {100 * np.sqrt(np.sum((y - k * lab[1])[use] ** 2 / y[use]) / np.sum(y[use])):.3f} %")
    x, y = x[use], y[use]
    data_path = dest / "TBPB_257_100k_15S_0067.xye"
    np.savetxt(data_path, np.column_stack([x, y, np.sqrt(y)]), fmt="%.10g")
    x, y, s = np.loadtxt(data_path, unpack=True)

    def cation(label: str) -> bool:
        return label == "P1" or label.startswith("C") or (label.startswith("H") and label[2:3].isalpha())

    add_pseudo_atoms()
    for ph in proj.phases():
        united_atoms(ph, cation if ph.name.startswith("TBPB") else (lambda _: False))
    proj.save()
    h = proj.add_powder_histogram(str(data_path), str(instprm), phases="all", fmthint="xye")
    tbpb = next(ph.name for ph in proj.phases() if ph.name.startswith("TBPB"))
    frameworks = {ph.name: "TBPB" if ph.name == tbpb else None for ph in proj.phases()}
    model = Model(proj, h.name, {tbpb: {"cation": cation}}, frameworks)
    set_pattern(model, x, y, 1 / s ** 2)
    start_background(model, y)
    proj.save()
    model.reload()
    notes = normalise_groups(model)
    notes.append("TBP+ cation (P, Xb, Xc) is one guest group; water is Wa; Br keeps its Uij fixed")
    rel = lambda p: str(p.relative_to(ROOT))  # noqa: E731
    data_ref = {"path": rel(data_path), "columns": [1, 2, 3], "weight_mode": "sigma",
                "two_theta": [lo, hi], "local_only": True,
                "integration": {k: rel(dest / v) for k, v in files.items()} | {"extra": extra},
                "extract": {"zip": rel(TBPB_ZIP), "member": TBPB2_DIR}}
    lst = zf.read(TBPB2_DIR + "2.lst").decode(errors="replace")
    ref = float(re.findall(r"Final refinement wR = +([0-9.]+)%", lst)[-1])
    extra_out = {"source": {"zip_sha256": sha256(TBPB_ZIP), "member": TBPB2_DIR + "0.gpx"}, "ra_reference_rwp": None,
                 "lab_2_gpx_rwp_for_reference": ref}
    return run_case(case, model, data_ref, notes, extra_out)


def syn_case(case: str, spec: dict, tmp: Path) -> dict | None:
    lo, hi, step = SYN_RANGE
    folder = OUT / case
    folder.mkdir(parents=True, exist_ok=True)
    instprm = write_instprm(tmp / f"{case}.instprm", SYN_INST)
    proj = G2sc.G2Project(newgpx=str(tmp / f"{case}.gpx"))
    phases = [proj.add_phase(str(STRUCT / f"{name}.cif"), phasename=name, fmthint="CIF") for name in spec["phases"]]
    h = proj.add_simulated_powder_histogram(case, str(instprm), lo, hi, Tstep=step, phases=phases)
    hist_name = h.name
    frameworks = {name: SYN_FRAMEWORK[name] for name in spec["phases"]}
    groups = {k: v for k, v in SYN_GROUPS.items() if k in spec["phases"]}
    model = Model(proj, hist_name, groups, frameworks)

    def apply(values: dict, scales: dict, hist_scale: float, background: list[float], profile: dict | None):
        model.h.data["Sample Parameters"]["Scale"] = [hist_scale, False]
        bk = list(background) + [0.0] * (N_BACK - len(background))
        model.h.data["Background"][0] = ["chebyschev-1", False, N_BACK] + bk
        inst = model.h.data["Instrument Parameters"][0]
        inst["Zero"][1] = values["zero"]
        for k, v in (profile or {}).items():
            inst[k][1] = v
        for ph in model.proj.phases():
            ph.data["Histograms"][model.h.name]["Scale"] = [scales[ph.name], False]
            cell = ph.data["General"]["Cell"]
            ratio = values["a"][ph.name] / cell[1]
            for k in (1, 2, 3):
                cell[k] *= ratio
            cell[7] = float(np.prod(cell[1:4])) * (np.sqrt(3) / 2 if abs(cell[6] - 120) < 1e-6 else 1.0)
        model.proj.save()
        model.reload()

    truth = spec["truth"]
    apply(truth, spec["phases"], spec["hist_scale"], spec["background"], None)
    if not model.proj.data["Constraints"]["data"].get("Phase"):
        normalise_groups(model, truth["theta"], truth["guest_u"], truth["host_u"])
    evaluate(model)
    a = np.asarray(model.h.data["data"][1], float)
    rng = np.random.default_rng(spec["seed"])
    yobs = rng.poisson(np.maximum(a[3], 0.0)).astype(float)
    sig = np.sqrt(np.maximum(yobs, 1.0))
    with open(folder / "data.csv", "w", encoding="utf-8") as f:
        f.write("two_theta,intensity,sigma\n")
        for x, yv, s in zip(a[0], yobs, sig):
            f.write(f"{fmt(x)},{fmt(yv)},{fmt(s)}\n")
    truth_record = {"phases": phase_blocks(model), "histogram": histogram_block(model, {}),
                    "occupancy": occupancy_table(model, {}), "weight_fractions": weight_fractions(model)}
    set_pattern(model, a[0], yobs, 1.0 / sig ** 2)
    if LSQ:
        lsq_dump(model, folder, {**truth, "hist_scale": spec["hist_scale"], "background": spec["background"]})
        return None
    st = spec["start"]
    scales = {name: st.get("phase_scales", {}).get(name, s) for name, s in spec["phases"].items()}
    apply(st, scales, st["hist_scale"], [], st["profile"])
    start_background(model, yobs)
    model.proj.save()
    model.reload()
    def special(c: float) -> bool:
        return abs((c * 12 + 0.5) % 1 - 0.5) < 1e-3

    for ph in model.proj.phases():
        atoms = ph.atoms()
        for i in model.host(ph, "O"):
            xyz = list(atoms[i].coordinates)
            atoms[i].coordinates = [c if special(c) else c + 0.003 for c in xyz]
    model.proj.save()
    model.reload()
    notes = normalise_groups(model, st["theta"], st["guest_u"], st["host_u"], add_constraints=False)
    notes.append("synthetic: GSAS-II simulation from the truth block plus seeded Poisson noise")
    data_ref = {"path": str((folder / "data.csv").relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                "two_theta": [lo, hi], "local_only": False}
    extra = {"truth": truth_record, "seed": spec["seed"], "ra_reference_rwp": None}
    return run_case(case, model, data_ref, notes, extra)


def run_case(case: str, model: Model, data_ref: dict, notes: list[str], extra: dict) -> dict:
    folder = OUT / case
    folder.mkdir(parents=True, exist_ok=True)
    print(f"{case}:", flush=True)
    start = write_start(model, folder, case, data_ref, notes, extra)
    evaluate(model)
    write_forward(model, folder / "forward.csv", bool(data_ref.get("local_only")))
    write_reflections(model, folder)
    records = run_stages(model, folder)
    final = finish(model, folder, case, start, records, {"ra_reference_rwp": extra.get("ra_reference_rwp")})
    return {"case": case, "Rwp": final["Rwp"], "ra_reference_rwp": extra.get("ra_reference_rwp")}


def main(argv: list[str]) -> int:
    global DERV, LSQ
    OUT.mkdir(parents=True, exist_ok=True)
    if "--derv" in argv:
        # Derivative dump only: rebuild the derivative case's start model, no stages.
        DERV = True
        argv = [DERV_CASE]
    if "--lsq" in argv:
        LSQ = True
        argv = [LSQ_CASE]
    if "--constr" in argv:
        constraint_dump()
    wanted = set(argv)
    results = []
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        if "--rigid" in argv:
            rigid_dump(tmp)
        for case, spec in SYN_CASES.items():
            if not wanted or case in wanted:
                r = syn_case(case, spec, tmp)
                if r:
                    results.append(r)
        for case, spec in RA_CASES.items():
            if not wanted or case in wanted:
                r = ra_case(case, spec, tmp)
                if r:
                    results.append(r)
        if not wanted or "tbpb_v1" in wanted:
            r = tbpb_case(tmp)
            if r:
                results.append(r)
        if not wanted or "tbpb_v2" in wanted:
            r = tbpb2_case(tmp)
            if r:
                results.append(r)
    # Plan rule: an RA case whose Rwp exceeds twice the RA reference is BLOCKED and leaves the
    # golden set; its folder is removed so no test can pick it up.
    blocked = [r for r in results if r["ra_reference_rwp"] and r["Rwp"] > 2 * r["ra_reference_rwp"]]
    for r in blocked:
        shutil.rmtree(OUT / r["case"])
        r["reason"] = f"Rwp {r['Rwp']:.4f} > 2 x RA reference {r['ra_reference_rwp']:.4f}"
    results = [r for r in results if r not in blocked]
    git = {}
    try:
        from GSASII import git_verinfo as gv
        git = {"git_version": gv.git_version}
    except Exception:  # version file is optional in a source build
        pass
    files = sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "manifest.json")
    manifest = {"generator": "tools/golden/make_golden_refine.py",
                "gsas2": {"version": GSASIIpath.GetVersionNumber(), **git},
                "cases": results, "blocked": blocked,
                "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files}}
    # Cases not run now (not asked for, or skipped because their input is absent) keep their
    # previous entry while their folder exists.
    old = OUT / "manifest.json"
    if old.is_file():
        prev = json.loads(old.read_text())
        done = {r["case"] for r in results + blocked}
        manifest["cases"] = [c for c in prev.get("cases", [])
                             if c["case"] not in done and (OUT / c["case"]).is_dir()] + results
        manifest["blocked"] = [c for c in prev.get("blocked", []) if c["case"] not in done] + blocked
    (OUT / "manifest.json").write_text(json.dumps(plain(manifest), indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for r in results:
        ref = r["ra_reference_rwp"]
        print(f"CASE_OK {r['case']} rwp={r['Rwp']:.4f}" + (f" ra_reference={ref:.4f}" if ref else ""))
    for r in blocked:
        print(f"CASE_BLOCKED {r['case']} {r['reason']}")
    ra_left = sum(1 for c in manifest["cases"] if c["case"].startswith("ra"))
    if not wanted and ra_left < 4:
        print(f"GOLDEN_FAIL only {ra_left} of {len(RA_CASES)} RA cases left (plan needs 4)")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
