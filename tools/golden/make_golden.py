# SPDX-License-Identifier: Apache-2.0
"""Export the reference structures and generate GSAS-II golden fixtures (T3).

Step A exports the four reference phases from the lab-refined Rietveld_Automation
projects (`examples/<ex>/1D/expected/final.gpx`) to CIF. Step B reads those CIFs back
into fresh GSAS-II projects and simulates each case with no refinement, so CLAVISXRD
and GSAS-II start from the same files.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden.py
"""
from __future__ import annotations

import hashlib
import json
import shutil
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from GSASII import GSASIIElem as G2el  # noqa: E402
from GSASII import GSASIImath as G2mth  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
RA = ROOT / "2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples"
STRUCT_DIR = ROOT / "fixtures/structures"
GOLDEN_DIR = ROOT / "fixtures/golden"

# reference id -> (RA example, phase name inside the GPX)
REFERENCES = {
    "sI-CH4": ("01_CH4", "sI"),
    "Ih": ("01_CH4", "Ih"),
    "sII-THF": ("02_THF", "sII"),
    "sH-Xe-NH": ("05_Xe_NH_sH", "sH"),
}

PROFILE = {"U": 2.0, "V": -2.0, "W": 5.0, "X": 0.0, "Y": 8.0, "Z": 0.0, "SH/L": 0.002}
POLARIZ = 0.99
INSTRUMENTS = {
    "cu1": {"lam": {"Lam": 1.540598}, "range": (5.0, 80.0, 0.01)},
    "cu12": {"lam": {"Lam1": 1.540598, "Lam2": 1.544426, "I(L2)/I(L1)": 0.5}, "range": (5.0, 80.0, 0.01)},
    "sync": {"lam": {"Lam": 0.65303}, "range": (2.0, 35.0, 0.005)},
}
# The doublet case is run for one phase only; the profile code is phase independent.
CASES = [(ref, inst) for ref in REFERENCES for inst in ("cu1", "sync")] + [("sI-CH4", "cu12")]
SINTHL = (0.0, 0.2, 0.5, 1.0)


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fmt(v: float) -> str:
    return f"{float(v):.10g}"


def write_instprm(name: str, spec: dict) -> Path:
    lines = ["#GSAS-II instrument parameter file; CLAVISXRD synthetic golden profile", "Type:PXC", "Bank:1.0"]
    lines += [f"{k}:{v}" for k, v in spec["lam"].items()]
    lines += [f"Polariz.:{POLARIZ}", "Azimuth:0.0", "Zero:0.0"]
    lines += [f"{k}:{v}" for k, v in PROFILE.items()]
    path = GOLDEN_DIR / f"instrument_{name}.instprm"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def widths_positive(lo: float, hi: float, n: int = 2048) -> bool:
    """sigma^2 > 0 and gamma > 0 over [lo, hi], including the vertex of the tan(theta) quadratic."""
    tth = list(np.linspace(lo, hi, n))
    U, V = PROFILE["U"], PROFILE["V"]
    if U > 0 and -V / (2 * U) > 0:
        vertex = 2 * np.degrees(np.arctan(-V / (2 * U)))
        if lo <= vertex <= hi:
            tth.append(vertex)
    th = np.radians(np.asarray(tth) / 2)
    t = np.tan(th)
    sig2 = U * t * t + V * t + PROFILE["W"]
    gam = PROFILE["X"] / np.cos(th) + PROFILE["Y"] * t + PROFILE["Z"]
    return bool(sig2.min() > 0 and gam.min() > 0)


def site_table(phase) -> list[dict]:
    rows = []
    for a in phase.atoms():
        rows.append({"label": a.label, "type": a.type, "xyz": [float(v) for v in a.coordinates],
                     "occ": float(a.occupancy), "uiso": float(a.uiso) if a.adp_flag == "I" else None,
                     "adp": a.adp_flag, "mult": int(a.mult), "ranId": a.ranId})
    return rows


def sanity(phase, rows: list[dict]) -> list[str]:
    problems = []
    for r in rows:
        if not 0.0 <= r["occ"] <= 1.0:
            problems.append(f"{r['label']} occupancy {r['occ']}")
        if r["adp"] != "I":
            problems.append(f"{r['label']} has anisotropic ADP")
        elif not r["uiso"] > 0:
            problems.append(f"{r['label']} Uiso {r['uiso']}")
    rb_ids = {i for rb in phase.data.get("RBModels", {}).get("Residue", []) for i in rb.get("Ids", [])}
    host = [r for r in rows if r["ranId"] not in rb_ids and r["type"] in ("O", "H")]
    n_o = sum(r["mult"] * r["occ"] for r in host if r["type"] == "O")
    n_h = sum(r["mult"] * r["occ"] for r in host if r["type"] == "H")
    if not (n_o > 0 and abs(n_h - 2 * n_o) <= 1e-3 * n_o):
        problems.append(f"host water N_H={n_h:.4f} != 2*N_O={2 * n_o:.4f}")
    return problems


def export_reference(ref: str, ex: str, phase_name: str, tmp: Path) -> dict:
    record: dict = {"reference": ref, "example": ex, "phase": phase_name, "attempts": []}
    for source in ("1D/expected/final.gpx", "structure/initial.gpx"):
        src = RA / ex / source
        work = tmp / f"{ref}_{src.parent.name}.gpx"
        shutil.copy2(src, work)
        proj = G2sc.G2Project(gpxfile=str(work))
        before = {r["ranId"]: r["xyz"] for r in site_table(proj.phase(phase_name))}
        proj.data["Controls"]["data"]["max cyc"] = 0
        proj.refine()
        proj = G2sc.G2Project(gpxfile=str(work))
        phase = proj.phase(phase_name)
        rows = site_table(phase)
        shift = 0.0
        cell = phase.get_cell()
        for r in rows:
            if r["ranId"] in before:
                d = np.asarray(r["xyz"]) - np.asarray(before[r["ranId"]])
                shift = max(shift, float(np.linalg.norm(d * [cell["length_a"], cell["length_b"], cell["length_c"]])))
        problems = sanity(phase, rows)
        record["attempts"].append({"source": source, "problems": problems})
        if problems:
            continue
        n_rb = len(phase.data.get("RBModels", {}).get("Residue", []))
        phase.data["RBModels"] = {}
        cif = STRUCT_DIR / f"{ref}.cif"
        phase.export_CIF(str(cif))
        record.update({"source": source, "source_sha256": sha256(src), "rb_max_shift_A": shift,
                       "rigid_bodies": n_rb,
                       "cif": cif.name, "sites": [{k: r[k] for k in ("label", "type", "occ", "uiso", "mult")}
                                                  for r in rows]})
        return record
    raise SystemExit(f"{ref}: no source GPX passed the sanity gate: {record['attempts']}")


def simulate(ref: str, inst: str, instprm: Path, tmp: Path) -> dict:
    lo, hi, step = INSTRUMENTS[inst]["range"]
    proj = G2sc.G2Project(newgpx=str(tmp / f"sim_{ref}_{inst}.gpx"))
    phase = proj.add_phase(str(STRUCT_DIR / f"{ref}.cif"), phasename=ref, fmthint="CIF")
    hist = proj.add_simulated_powder_histogram(f"{ref}_{inst}", str(instprm), lo, hi, Tstep=step, phases=[phase])
    hist.data["Sample Parameters"]["Scale"] = [1.0, False]
    hist.data["Background"][0] = ["chebyschev-1", False, 1, 0.0]
    hap = phase.data["Histograms"][hist.name]
    hap["Scale"] = [1.0, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    hist_name = hist.name
    proj.save()
    proj.refine()
    proj = G2sc.G2Project(gpxfile=str(tmp / f"sim_{ref}_{inst}.gpx"))
    hist = proj.histogram(hist_name)
    phase = proj.phase(ref)
    hap = phase.data["Histograms"][hist.name]
    refl = np.asarray(hist.reflections()[ref]["RefList"])
    stem = GOLDEN_DIR / f"{ref}_{inst}"
    with open(f"{stem}_refl.csv", "w", encoding="utf-8") as f:
        f.write("h,k,l,mult,d,two_theta,fcalc_sq,icorr\n")
        for r in refl:
            f.write(",".join([str(int(round(r[0]))), str(int(round(r[1]))), str(int(round(r[2]))),
                              str(int(round(r[3]))), fmt(r[4]), fmt(r[5]), fmt(r[9]), fmt(r[11])]) + "\n")
    x, y = hist.getdata("x"), hist.getdata("ycalc")
    with open(f"{stem}_pattern.csv", "w", encoding="utf-8") as f:
        f.write("two_theta,ycalc\n")
        for a, b in zip(x, y):
            f.write(f"{fmt(a)},{fmt(b)}\n")
    site_mult = {a.label: int(a.mult) for a in phase.atoms()}
    return {"reference": ref, "instrument": inst, "reflections": int(len(refl)), "points": int(len(x)),
            "max_ycalc": float(np.max(y)), "sites_in_cell": sum(site_mult.values()), "site_mult": site_mult,
            "sample": {k: hap[k] for k in ("Size", "Mustrain") if k in hap},
            "refl_csv": f"{stem.name}_refl.csv", "pattern_csv": f"{stem.name}_pattern.csv"}


def scattering_tables(elements: list[str]) -> dict:
    out = {}
    for el in elements:
        table = G2el.GetFFtable([el])[el]
        f0 = {fmt(s): float(G2el.ScatFac(table, np.array([s * s]))[0]) for s in SINTHL}
        orbs = G2el.GetXsectionCoeff(el)
        anom = {}
        for inst, spec in INSTRUMENTS.items():
            lam = spec["lam"].get("Lam", spec["lam"].get("Lam1"))
            fp, fpp, _ = G2el.FPcalc(orbs, G2mth.wavekE(lam))
            anom[fmt(lam)] = {"fp": float(fp), "fpp": float(fpp)}
        out[el] = {"f0": f0, "fa": list(map(float, table["fa"])), "fb": list(map(float, table["fb"])),
                   "fc": float(table["fc"]), "anomalous": anom}
    return out


def main() -> int:
    STRUCT_DIR.mkdir(parents=True, exist_ok=True)
    GOLDEN_DIR.mkdir(parents=True, exist_ok=True)
    instprm = {}
    for name, spec in INSTRUMENTS.items():
        lo, hi, _ = spec["range"]
        if not widths_positive(lo, hi):
            raise SystemExit(f"synthetic profile has non-positive width in {name} range")
        instprm[name] = write_instprm(name, spec)
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        refs = [export_reference(ref, ex, ph, tmp) for ref, (ex, ph) in REFERENCES.items()]
        cases = [simulate(ref, inst, instprm[inst], tmp) for ref, inst in CASES]
    elements = sorted({s["type"] for r in refs for s in r["sites"]})
    git = {}
    try:
        from GSASII import git_verinfo as gv
        git = {"git_version": gv.git_version, "git_tags": list(gv.git_tags), "git_prevtags": list(gv.git_prevtags)}
    except Exception:  # version file is optional in a source build
        pass
    files = sorted(STRUCT_DIR.glob("*.cif")) + sorted(GOLDEN_DIR.glob("*.instprm")) + \
        sorted(GOLDEN_DIR.glob("*_refl.csv")) + sorted(GOLDEN_DIR.glob("*_pattern.csv"))
    manifest = {
        "generator": "tools/golden/make_golden.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber(), **git},
        "profile": PROFILE, "polariz": POLARIZ, "instruments": INSTRUMENTS,
        "references": refs, "cases": cases, "scattering": scattering_tables(elements),
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (GOLDEN_DIR / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        print(f"{c['reference']:9s} {c['instrument']:5s} refl={c['reflections']:5d} max_ycalc={c['max_ycalc']:.5g}")
    print(f"GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
