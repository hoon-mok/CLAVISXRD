# SPDX-License-Identifier: Apache-2.0
"""Goldens for the refinement-robustness work (plan P3-A), from upstream GSAS-II.

Writes ``fixtures/golden/robust/``, all from one simulated sI CH4 + ice Ih pattern with size and
microstrain broadening and seeded Poisson noise:

- ``data.csv``            the simulated pattern;
- ``truth.json``          the model it was simulated from (``clavisxrd.project/v1``);
- ``sample_start.json``   the truth with size and microstrain reset to GSAS-II's defaults;
- ``sample_stages.json``  refinement of microstrain, size and the Lorentzian fraction from there;
- ``lebail_start.json``   the truth with wrong guest occupancies (the Le Bail start intensities);
- ``lebail.json`` and ``lebail_<phase>.csv``: ``DoLeBail`` after 1 and after 10 cycles;
- ``bkgpeaks.json`` and ``bkgpeaks_forward.csv``: the truth plus two background peaks.

and ``fixtures/golden/lab/``: start models of the examples of the lab's GSAS-II driver script 0.2.0 whose patterns
stay on this computer (``.litclaude/local-data/lab/``), with ``validation.json`` holding the
numbers of the lab script's ``docs/VALIDATION.md`` and, for the mixed-guest examples 03 and 04, the
molecules and start orientations the lab script places. An example missing from the release folder
keeps its committed start model.

Usage (repo root):
  node .litclaude/tmp/sh.mjs g2.sh make_golden_robust.py [robust] [lab <release folder>]
"""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from GSASII import GSASIIstrMain as G2strMain  # noqa: E402
import make_golden_refine as R  # noqa: E402

ROOT = R.ROOT
OUT = ROOT / "fixtures/golden/robust"
CR_OUT = ROOT / "fixtures/golden/lab"
LOCAL = ROOT / ".litclaude/local-data/lab"

SEED = 20261128
PHASES = {"sI-CH4": 1.0, "Ih": 0.3}
HIST_SCALE = 40.0
BACKGROUND = [300.0, -40.0, 15.0, 0.0]
TRUTH = {"zero": -0.01, "theta": {"SC": 0.85, "LC": 0.97}, "guest_u": 0.05, "host_u": 0.02,
         "a": {"sI-CH4": 11.88, "Ih": 4.50}}
# (size µm, size mix), (microstrain, microstrain mix) per phase.
SAMPLE = {"sI-CH4": ((0.15, 1.0), (4000.0, 0.7)), "Ih": ((1.0, 1.0), (2500.0, 1.0))}
DEFAULT_SAMPLE = ((1.0, 1.0), (1000.0, 1.0))
SAMPLE_STAGES = [
    ("mustrain", [("sI-CH4", "Mustrain", 0), ("Ih", "Mustrain", 0)]),
    ("size", [("sI-CH4", "Size", 0)]),
    ("mustrain_size", [("sI-CH4", "Mustrain", 0), ("Ih", "Mustrain", 0), ("sI-CH4", "Size", 0)]),
    ("lgmix", [("sI-CH4", "Mustrain", 0), ("Ih", "Mustrain", 0), ("sI-CH4", "Size", 0), ("sI-CH4", "Mustrain", 2)]),
]
LEBAIL_THETA = {"SC": 0.5, "LC": 0.6}
# position (deg), intensity, sigma (centideg^2), gamma (centideg), as GSAS-II peaksList holds them.
BKG_PEAKS = [(22.0, 60000.0, 40000.0, 100.0), (41.5, 20000.0, 9000.0, 300.0)]


def build(tmp: Path, name: str) -> R.Model:
    lo, hi, step = R.SYN_RANGE
    instprm = R.write_instprm(tmp / f"{name}.instprm", R.SYN_INST)
    proj = G2sc.G2Project(newgpx=str(tmp / f"{name}.gpx"))
    phases = [proj.add_phase(str(R.STRUCT / f"{p}.cif"), phasename=p, fmthint="CIF") for p in PHASES]
    h = proj.add_simulated_powder_histogram(name, str(instprm), lo, hi, Tstep=step, phases=phases)
    return R.Model(proj, h.name, dict(R.SYN_GROUPS), {p: R.SYN_FRAMEWORK[p] for p in PHASES})


def set_sample(model: R.Model, sample: dict | None):
    for ph in model.proj.phases():
        (size, smix), (strain, mmix) = sample[ph.name] if sample else DEFAULT_SAMPLE
        hap = ph.data["Histograms"][model.h.name]
        hap["Size"][1][0], hap["Size"][1][2] = size, smix
        hap["Mustrain"][1][0], hap["Mustrain"][1][2] = strain, mmix
    model.proj.save()
    model.reload()


def apply_truth(model: R.Model):
    model.h.data["Sample Parameters"]["Scale"] = [HIST_SCALE, False]
    bk = BACKGROUND + [0.0] * (R.N_BACK - len(BACKGROUND))
    model.h.data["Background"][0] = ["chebyschev-1", False, R.N_BACK] + bk
    model.h.data["Instrument Parameters"][0]["Zero"][1] = TRUTH["zero"]
    for ph in model.proj.phases():
        ph.data["Histograms"][model.h.name]["Scale"] = [PHASES[ph.name], False]
        cell = ph.data["General"]["Cell"]
        ratio = TRUTH["a"][ph.name] / cell[1]
        for k in (1, 2, 3):
            cell[k] *= ratio
        cell[7] = float(np.prod(cell[1:4])) * (np.sqrt(3) / 2 if abs(cell[6] - 120) < 1e-6 else 1.0)
    model.proj.save()
    model.reload()


def project_json(model: R.Model, name: str, data_ref: dict, notes: list[str]) -> dict:
    return R.plain({"schema": R.SCHEMA, "name": name, "histogram": R.histogram_block(model, data_ref),
                    "phases": R.phase_blocks(model), "cages": R.cages_block(model),
                    "constraints": R.constraints_block(model),
                    "rules": {"guest_h_uiso": R.H_GUEST_U, "host_h_uiso": R.H_HOST_U, "sigma2_floor": 1.0},
                    "notes": notes})


def dump(path: Path, value):
    path.write_text(json.dumps(R.plain(value), indent=1) + "\n", encoding="utf-8")


def rwp_of(model: R.Model) -> float:
    """Rwp (%) of the stored y_calc; a zero-cycle GSAS-II run leaves no Rvals."""
    _, y, w, yc = np.asarray(model.h.data["data"][1], float)[:4]
    return float(np.sqrt(np.sum(w * (y - yc) ** 2) / np.sum(w * y * y)) * 100.0)


def refl_fosq(model: R.Model) -> dict[str, np.ndarray]:
    return {name: np.asarray(r["RefList"], float) for name, r in model.h.reflections().items()}


def robust(tmp: Path):
    OUT.mkdir(parents=True, exist_ok=True)
    model = build(tmp, "robust")
    apply_truth(model)
    R.normalise_groups(model, TRUTH["theta"], TRUTH["guest_u"], TRUTH["host_u"])
    set_sample(model, SAMPLE)
    R.evaluate(model)
    a = np.asarray(model.h.data["data"][1], float)
    rng = np.random.default_rng(SEED)
    yobs = rng.poisson(np.maximum(a[3], 0.0)).astype(float)
    sig = np.sqrt(np.maximum(yobs, 1.0))
    with open(OUT / "data.csv", "w", encoding="utf-8") as f:
        f.write("two_theta,intensity,sigma\n")
        for x, yv, s in zip(a[0], yobs, sig):
            f.write(f"{R.fmt(x)},{R.fmt(yv)},{R.fmt(s)}\n")
    lo, hi, _ = R.SYN_RANGE
    data_ref = {"path": str((OUT / "data.csv").relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                "two_theta": [lo, hi], "local_only": False}
    R.set_pattern(model, a[0], yobs, 1.0 / sig ** 2)
    model.proj.save()
    model.reload()
    R.evaluate(model)
    truth = project_json(model, "robust_truth", data_ref, ["synthetic: GSAS-II simulation plus seeded Poisson noise"])
    truth["Rwp"] = rwp_of(model)
    dump(OUT / "truth.json", truth)

    # (c) background peaks on the truth model.
    extra = model.h.data["Background"][1]
    extra["nPeaks"] = len(BKG_PEAKS)
    extra["peaksList"] = [[p, False, i, False, s, False, g, False] for p, i, s, g in BKG_PEAKS]
    model.proj.save()
    model.reload()
    R.evaluate(model)
    pk = project_json(model, "robust_bkgpeaks", data_ref, ["truth plus two background peaks"])
    pk["histogram"]["background"]["peaks"] = [{"pos": p, "int": i, "sig": s, "gam": g} for p, i, s, g in BKG_PEAKS]
    dump(OUT / "bkgpeaks.json", pk)
    R.write_forward(model, OUT / "bkgpeaks_forward.csv", False)
    extra["nPeaks"], extra["peaksList"] = 0, []
    model.proj.save()
    model.reload()

    # (a) Le Bail: start intensities from a structure with wrong guest occupancies.
    R.normalise_groups(model, LEBAIL_THETA, TRUTH["guest_u"], TRUTH["host_u"], add_constraints=False)
    R.evaluate(model)
    start = project_json(model, "robust_lebail", data_ref, ["truth with guest occupancies " + json.dumps(LEBAIL_THETA)])
    start["Rwp"] = rwp_of(model)
    dump(OUT / "lebail_start.json", start)
    for ph in model.proj.phases():
        ph.data["Histograms"][model.h.name]["LeBail"] = True
    model.proj.data["Controls"]["data"]["newLeBail"] = False
    model.proj.save()
    gpx = model.proj.filename
    record = {"cycles": {}, "note": "Rwp and ycalc of cycle n use the intensities after n-1 extractions; "
                                    "fosq_n are the intensities after n extractions"}
    lists = {}
    done = 0
    for upto in (1, 10):
        ok, rvals = G2strMain.DoLeBail(gpx, cycles=upto - done)
        if not ok:
            raise SystemExit(f"DoLeBail failed: {rvals}")
        done = upto
        model.proj.reload()
        model.reload()
        record["cycles"][str(upto)] = {"Rwp": rvals["Rwp"], "GOF": rvals["GOF"]}
        y = np.asarray(model.h.data["data"][1], float)
        with open(OUT / f"lebail_forward_{upto}.csv", "w", encoding="utf-8") as f:
            f.write("two_theta,ycalc,ybkg\n")
            for x, yc, yb in zip(y[0], y[3], y[4]):
                f.write(f"{R.fmt(x)},{R.fmt(yc)},{R.fmt(yb)}\n")
        for name, rows in refl_fosq(model).items():
            lists.setdefault(name, {})[upto] = rows
    for name, by in lists.items():
        with open(OUT / f"lebail_{name}.csv", "w", encoding="utf-8") as f:
            f.write("h,k,l,mult,two_theta,fosq_1,fosq_10\n")
            for r1, r10 in zip(by[1], by[10]):
                f.write(",".join([str(int(round(v))) for v in r1[:4]] + [R.fmt(r1[5]), R.fmt(r1[8]), R.fmt(r10[8])]) + "\n")
    dump(OUT / "lebail.json", record)
    for ph in model.proj.phases():
        ph.data["Histograms"][model.h.name]["LeBail"] = False
    model.proj.save()
    model.reload()

    # (b) size and microstrain from GSAS-II's defaults, everything else at the truth.
    R.normalise_groups(model, TRUTH["theta"], TRUTH["guest_u"], TRUTH["host_u"], add_constraints=False)
    set_sample(model, None)
    R.evaluate(model)
    start = project_json(model, "robust_sample", data_ref, ["truth with size 1 um and microstrain 1000 in both phases"])
    start["Rwp"] = rwp_of(model)
    dump(OUT / "sample_start.json", start)
    records = []
    for stage, flags in SAMPLE_STAGES:
        R.clear_flags(model)
        for phase, key, k in flags:
            model.proj.phase(phase).data["Histograms"][model.h.name][key][2][k] = True
        model.proj.data["Controls"]["data"].update(R.copy.deepcopy(R.CONTROLS))
        model.proj.save()
        model.proj.refine()
        model.reload()
        rec = R.stage_record(model, stage, [f"{p}:{key}:{k}" for p, key, k in flags])
        rec["phases"] = R.phase_blocks(model)
        cov = R.cov_data(model.proj)
        rec["sigma"] = {str(v): float(s) for v, s in zip(cov["varyList"], cov["sig"])}
        print(f"  {stage:14s} Rwp={rec['Rwp']:.4f} GOF={rec['GOF']:.3f} {rec['values']} {rec['sigma']}", flush=True)
        records.append(rec)
    dump(OUT / "sample_stages.json", records)
    manifest(OUT, "robust")


def manifest(folder: Path, what: str):
    files = sorted(p for p in folder.rglob("*") if p.is_file() and p.name != "manifest.json")
    dump(folder / "manifest.json", {"generator": "tools/golden/make_golden_robust.py " + what,
                                    "gsas2": {"version": GSASIIpath.GetVersionNumber()},
                                    "sha256": {str(p.relative_to(ROOT)): R.sha256(p) for p in files}})


# ---------------------------------------------------------------- lab examples

def tbpb_cation(label: str) -> bool:
    return label == "P1" or label.startswith("C") or (label.startswith("H") and label[2:3].isalpha())


# The lab script VALIDATION.md rows (version 0.2.0). Rwp in %, fractions as weight fraction.
VALIDATION = {
    "source": "The lab's GSAS-II driver script 0.2.0 docs/VALIDATION.md",
    "cases": {
        "01_CH4": {"line": 10, "Rwp": 4.70, "GOF": 1.16, "calls": 365, "reference_Rwp": 5.57,
                   "fraction": {"sI": 0.878}, "start": "fixtures/golden/refine/ra01_ch4/start.json"},
        "02_THF": {"line": 11, "Rwp": 7.25, "GOF": 4.55, "calls": 320, "reference_Rwp": 5.68,
                   "fraction": {"sII": 0.995}, "start": "fixtures/golden/refine/ra02_thf/start.json",
                   "note": "The lab script keeps the guest orientation of the input (VALIDATION.md:18)"},
        "03_R22_N2_sI": {"line": 12, "Rwp": 11.42, "GOF": 8.46, "calls": 274, "reference_Rwp": 8.63,
                         "fraction": {"sI": 0.434}, "reference_fraction": {"sI": 0.392}, "hypothesis": "SC_only",
                         "theta": {"R22/LC": 1.0, "N2/SC": 0.415}, "reference_theta": {"N2/SC": 0.290},
                         "fixed_theta": ["R22/LC"], "start": "fixtures/golden/lab/cr03_r22n2_si/start.json",
                         "note": "the reference run refines the guest orientation; the lab script takes the best of three "
                                 "start orientations by Rwp (VALIDATION.md:18)"},
        "04_R22_N2_sII": {"line": 13, "Rwp": 3.84, "GOF": 2.06, "calls": 171, "reference_Rwp": 3.93,
                          "fraction": {"sII": 0.371}, "reference_fraction": {"sII": 0.376}, "hypothesis": "SC_only",
                          "theta": {"R22/LC": 1.0, "N2/SC": 0.787}, "reference_theta": {"N2/SC": 0.797},
                          "fixed_theta": ["R22/LC"], "start": "fixtures/golden/lab/cr04_r22n2_sii/start.json"},
        "05_Xe_NH_sH": {"line": 14, "Rwp": 6.23, "GOF": 35.5, "calls": 521, "reference_Rwp": 7.00,
                        "fraction": {"sH": 0.175}, "reference_fraction": {"sH": 0.175},
                        "theta": {"Xe/SC": 0.892, "Xe/MC": 0.913, "NH/LC": 1.0},
                        "reference_theta": {"Xe/SC": 0.902, "Xe/MC": 0.922}, "fixed_theta": ["NH/LC"],
                        "start": "fixtures/golden/lab/cr05_xe_nh_sh/start.json"},
        "07_TBPB": {"line": 16, "Rwp": 3.05, "GOF": 0.87, "calls": 249, "reference_Rwp": 2.61,
                    "fraction": {"TBPB_38H2O": 0.991}, "start": "fixtures/golden/lab/cr07_tbpb/start.json",
                    "note": "the manual reference used another 2theta range (VALIDATION.md:19)"},
        "08_insitu": {"start": "fixtures/golden/lab/cr08_insitu/start.json", "frames": {
            "0": {"line": 27, "Rwp": 4.50, "fraction": {"sI": 0.041}},
            "20": {"line": 28, "Rwp": 9.49, "fraction": {"sI": 0.008}, "unresolved": True},
            "30": {"line": 29, "Rwp": 6.77, "fraction": {"sI": 0.263}},
            "48": {"line": 30, "Rwp": 5.38, "fraction": {"sI": 0.539}},
            "128": {"line": 31, "Rwp": 2.93, "fraction": {"sI": 0.976}},
            "134": {"line": 32, "Rwp": 4.73, "fraction": {"sI": 0.948}},
            "152": {"line": 33, "Rwp": 2.81, "fraction": {"sI": 0.985}},
            "160": {"line": 34, "Rwp": 1.16, "fraction": {"sI": 0.494}},
        }},
    },
}


def frame_minutes(name: str) -> str | None:
    """Minutes of an in-situ frame file name, e.g. ``..._152min...``."""
    m = R.re.search(r"_(\d+)min", name)
    return m.group(1) if m else None


def residue_bodies(proj) -> dict[str, list[dict]]:
    """The residue rigid bodies of each phase in the project JSON form (``src/refine/rigid.rs``)."""
    from GSASII import GSASIIlattice as G2lat
    from GSASII import GSASIImath as G2mth
    data = proj.data["Rigid bodies"]["data"]
    out = {}
    for ph in proj.phases():
        by_id = {a.ranId: a for a in ph.atoms()}
        bmat = G2lat.cell2AB(ph.data["General"]["Cell"][1:7])[1]
        amat = G2lat.cell2AB(ph.data["General"]["Cell"][1:7])[0]
        for obj in ph.data.get("RBModels", {}).get("Residue", []):
            res = data["Residue"][obj["RBId"]]
            if obj.get("Invert") or any(t[0] for t in obj["Torsions"]):
                raise SystemExit(f"{ph.name}/{obj['RBname']}: inverted body or torsion, not in scope")
            xyz, _ = G2mth.UpdateRBXYZ(bmat, obj, data, "Residue")
            off = max(float(np.linalg.norm(amat @ (np.asarray(x) - np.asarray(by_id[i].coordinates))))
                      for x, i in zip(xyz, obj["Ids"]))
            out.setdefault(ph.name, []).append({
                "name": str(obj["RBname"]), "atoms": [by_id[i].label for i in obj["Ids"]],
                "xyz": np.asarray(res["rbXYZ"], float).tolist(), "sym_axis": [float(v) for v in res["symAxis"]],
                "origin": [float(v) for v in obj["Orig"][0]], "orient": [float(v) for v in obj["Orient"][0]],
                "stored_atoms_off_by_A": off})
    return out


def read_pdb(path: Path) -> dict:
    """Elements and mass-centred Cartesian coordinates of a molecule PDB, as the lab script ``guests.read_pdb``."""
    mass = {"C": 12.011, "F": 18.998403, "H": 1.00794, "Cl": 35.453, "N": 14.0067, "O": 15.999}
    rows = []
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if line[:6].strip() in ("ATOM", "HETATM"):
            el = line[76:78].strip().capitalize() or "".join(c for c in line[12:16].strip() if c.isalpha()).capitalize()
            rows.append((el, [float(line[30:38]), float(line[38:46]), float(line[46:54])]))
    elements = [r[0] for r in rows]
    xyz = np.array([r[1] for r in rows], float)
    xyz -= np.average(xyz, axis=0, weights=[mass[e] for e in elements])
    return {"elements": elements, "xyz": xyz.tolist()}


# The lab script guests.py: the three R22 start orientations (Euler x, y, z in degrees, fixed axes) and
# the axis the N2 bond is laid along.
R22_SEEDS = ([31, 47, 19], [110, 25, 73], [63, 122, 151])
N2_AXIS = [0.38, 0.53, 0.76]


def euler_xyz(angles_deg) -> list[list[float]]:
    """Rotation matrix Rz Ry Rx, the fixed-axis convention the lab script uses (SciPy ``from_euler("xyz")``)."""
    x, y, z = np.radians(angles_deg)
    rx = np.array([[1, 0, 0], [0, np.cos(x), -np.sin(x)], [0, np.sin(x), np.cos(x)]])
    ry = np.array([[np.cos(y), 0, np.sin(y)], [0, 1, 0], [-np.sin(y), 0, np.cos(y)]])
    rz = np.array([[np.cos(z), -np.sin(z), 0], [np.sin(z), np.cos(z), 0], [0, 0, 1]])
    return (rz @ ry @ rx).tolist()


def lab_case(case: str, ex: Path, gpx_rel: str, groups: dict, frameworks: dict, tmp: Path, frames: bool,
                   proxy: str | None = None) -> dict:
    analysis = json.loads((ex / "1D/analysis.json").read_text())
    inp = analysis["input"]
    main_path = (ex / "1D" / inp["path"]).resolve()
    dest = LOCAL / case
    dest.mkdir(parents=True, exist_ok=True)
    (LOCAL.parent / ".gitignore").write_text("*\n", encoding="utf-8")
    wanted = set(VALIDATION["cases"]["08_insitu"]["frames"]) if frames else set()
    sources = [main_path]
    if frames:
        by_min = {}
        for p in sorted(main_path.parent.glob("*.dat")):
            minutes = frame_minutes(p.name)
            if minutes in wanted and "CO2" in p.name.upper():
                by_min.setdefault(minutes, p)
        sources = [by_min[m] for m in sorted(by_min, key=int)]
        missing = wanted - set(by_min)
        if missing:
            print(f"  {case}: no file for frames {sorted(missing)}")
    refs = {}
    for p in sources:
        x, y, w = R.read_columns(p, inp["columns"], inp["weight_mode"])
        lo, hi = inp.get("two_theta") or (float(x[0]), float(x[-1]))
        use = (x >= lo) & (x <= hi) & (w > 0)
        out = dest / (p.stem + ".xye")
        np.savetxt(out, np.column_stack([x[use], y[use], 1 / np.sqrt(w[use])]), fmt="%.10g")
        key = frame_minutes(p.name) if frames else "main"
        refs[key] = {"path": str(out.relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                     "two_theta": [float(x[use][0]), float(x[use][-1])], "local_only": True, "sha256": R.sha256(out)}
    main_key = "152" if frames else "main"
    main = refs[main_key]
    if "instrument" in analysis:
        instprm = ex / "1D" / analysis["instrument"]
    else:
        v = analysis["instrument_values"]
        instprm = R.write_instprm(tmp / f"{case}.instprm", {**R.GENERIC_INST, "Lam": inp["wavelength_A"], **v})
    gpx = tmp / f"{case}.gpx"
    shutil.copy2(ex / gpx_rel, gpx)
    proj = G2sc.G2Project(gpxfile=str(gpx))
    n_rb = sum(len(ph.data.get("RBModels", {}).get("Residue", [])) for ph in proj.phases())
    bodies = residue_bodies(proj) if proxy is None and not frames and case != "cr07_tbpb" else {}
    R.strip_project(proj)
    h = proj.add_powder_histogram(str(ROOT / main["path"]), str(instprm), phases="all", fmthint="xye")
    if analysis.get("temperature_K") is not None:
        h.data["Sample Parameters"]["Temperature"] = float(analysis["temperature_K"])
    model = R.Model(proj, h.name, groups, frameworks)
    xs, ys, ss = np.loadtxt(ROOT / main["path"], unpack=True)
    R.set_pattern(model, xs, ys, 1 / ss ** 2)
    R.start_background(model, ys)
    proj.save()
    model.reload()
    notes = R.normalise_groups(model)
    if proxy:
        notes.append(f"guest atoms are the {proxy} placeholder atoms of initial.gpx, one per cage centre")
    if bodies:
        notes += [f"{p}/{b['name']}: residue rigid body kept; its stored atoms lie {b.pop('stored_atoms_off_by_A'):.1e} A "
                  "from the body's positions" for p, rows in bodies.items() for b in rows]
    elif n_rb:
        notes.append(f"{n_rb} residue rigid bodies removed; guest atoms kept at their start positions")
    start = project_json(model, case, main, notes)
    for ph in start["phases"]:
        if ph["name"] in bodies:
            ph["bodies"] = bodies[ph["name"]]
    start["analysis"] = {k: analysis[k] for k in ("purpose", "structure", "background", "temperature_K") if k in analysis}
    if frames:
        start["frames"] = refs
    folder = CR_OUT / case
    folder.mkdir(parents=True, exist_ok=True)
    dump(folder / "start.json", start)
    R.evaluate(model)
    rwp = rwp_of(model)
    print(f"CASE_OK {case} start Rwp={rwp:.3f} phases={[p.name for p in proj.phases()]} frames={sorted(refs)}")
    return {"case": case, "start_Rwp": rwp}


def lab_examples(release: Path, tmp: Path):
    ex = release / "examples"
    CR_OUT.mkdir(parents=True, exist_ok=True)
    before = json.loads((CR_OUT / "validation.json").read_text()) if (CR_OUT / "validation.json").is_file() else {}
    built = {row["case"]: row for row in before.get("built", [])}
    xe = {"sH": {"SC": R.named("SC"), "MC": R.named("MC"), "LC": R.startswith("NH_LC")}}
    cases = [
        ("03_R22_N2_sI", "cr03_r22n2_si", "03_R22_N2_sI", "structure/initial.gpx",
         {"sI": {"SC": R.named("SC"), "LC": R.named("LC")}}, {"sI": "sI", "Ih": None}, False, "Xe"),
        ("04_R22_N2_sII", "cr04_r22n2_sii", "04_R22_N2_sII", "structure/initial.gpx",
         {"sII": {"SC": R.named("SC"), "LC": R.named("LC")}}, {"sII": "sII", "Ih": None}, False, "Kr"),
        ("05_Xe_NH_sH", "cr05_xe_nh_sh", "05_Xe_NH_sH", "structure/initial.gpx", xe, {"sH": "sH", "Ih": None}, False, None),
        ("07_TBPB", "cr07_tbpb", "07_TBPB_semiclathrate", "structure/initial_with_Ih.gpx",
         {"TBPB_38H2O": {"cation": tbpb_cation}}, {"TBPB_38H2O": "TBPB", "Ih": None}, False, None),
        ("08_insitu", "cr08_insitu", "08_insitu_ice_to_CO2_hydrate", "structure/initial_clathriet.gpx",
         {"sI": {"SC": R.startswith("CO2_SC"), "LC": R.startswith("CO2_LC")}}, {"sI": "sI", "Ih": None}, True, None),
    ]
    for row, case, folder, gpx, groups, frameworks, frames, proxy in cases:
        if not (ex / folder).is_dir():
            # An example that is not in this release folder keeps what an earlier run committed.
            if "blocked" in before.get("cases", {}).get(row, {}):
                VALIDATION["cases"][row]["blocked"] = before["cases"][row]["blocked"]
            print(f"skipped: {folder} not present, {case} kept as committed")
            continue
        try:
            built[case] = lab_case(case, ex / folder, gpx, groups, frameworks, tmp, frames, proxy)
        except Exception as e:  # a case that cannot be built is recorded, the others go on
            VALIDATION["cases"][row]["blocked"] = str(e)
            built.pop(case, None)
            print(f"CASE_BLOCKED {case}", e)
    pdb = ex / "03_R22_N2_sI/structure"
    if (pdb / "R22.pdb").is_file():
        same = all((ex / "04_R22_N2_sII/structure" / f).read_bytes() == (pdb / f).read_bytes() for f in ("R22.pdb", "N2.pdb"))
        VALIDATION["molecules"] = {
            "source": "The lab's GSAS-II driver script 0.2.0 examples 03 and 04, structure/R22.pdb and N2.pdb (mass-centred, guests.py:36-52)"
                      + ("" if same else "; example 04 ships other files, these are those of 03"),
            "R22": read_pdb(pdb / "R22.pdb"), "N2": read_pdb(pdb / "N2.pdb"),
            "r22_orientations_deg": [list(s) for s in R22_SEEDS],
            "r22_rotations": [euler_xyz(s) for s in R22_SEEDS], "n2_axis": N2_AXIS,
            "guest_uiso": {"H": 0.045, "other": 0.03},
            "hypotheses": {"SC_only": [["R22", "LC", 1.0], ["N2", "SC", 0.5]],
                           "SC_LC": [["R22", "LC", 0.8], ["N2", "SC", 0.5], ["N2", "LC", 0.2]],
                           "pure_R22": [["R22", "LC", 1.0]]}}
    elif "molecules" in before:
        VALIDATION["molecules"] = before["molecules"]
    order = [c[1] for c in cases]
    VALIDATION["built"] = [built[c] for c in order if c in built]
    dump(CR_OUT / "validation.json", VALIDATION)
    manifest(CR_OUT, "lab")


def main(argv: list[str]) -> int:
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        if not argv or "robust" in argv:
            robust(tmp)
        if "lab" in argv:
            lab_examples(Path(argv[argv.index("lab") + 1]), tmp)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
