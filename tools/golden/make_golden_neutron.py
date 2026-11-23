# SPDX-License-Identifier: Apache-2.0
"""Golden constant-wavelength neutron (PNC) simulations (P2-1 task 5).

Simulates two reference structures with a synthetic PNC instrument in GSAS-II 5.10.3 (no
refinement) and writes reflections and patterns to fixtures/golden/neutron/. The instrument
file carries Polariz. = 0.5 on purpose: GSAS-II applies polarisation to X-ray data only.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_neutron.py
"""
from __future__ import annotations

import hashlib
import json
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/golden/neutron"
STRUCT_DIR = ROOT / "fixtures/structures"
PROFILE = {"U": 2.0, "V": -2.0, "W": 5.0, "X": 0.0, "Y": 8.0, "Z": 0.0, "SH/L": 0.002}
LAM = 1.5
POLARIZ = 0.5
RANGE = (5.0, 120.0, 0.02)
REFERENCES = ("Ih", "sI-CH4")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fmt(v: float) -> str:
    return f"{float(v):.10g}"


def write_instprm() -> Path:
    lines = ["#GSAS-II instrument parameter file; CLAVISXRD synthetic neutron golden profile", "Type:PNC", "Bank:1.0",
             f"Lam:{LAM}", f"Polariz.:{POLARIZ}", "Azimuth:0.0", "Zero:0.0"]
    lines += [f"{k}:{v}" for k, v in PROFILE.items()]
    path = OUT / "instrument_pnc.instprm"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def simulate(ref: str, instprm: Path, tmp: Path) -> dict:
    lo, hi, step = RANGE
    gpx = tmp / f"pnc_{ref}.gpx"
    proj = G2sc.G2Project(newgpx=str(gpx))
    phase = proj.add_phase(str(STRUCT_DIR / f"{ref}.cif"), phasename=ref, fmthint="CIF")
    hist = proj.add_simulated_powder_histogram(f"{ref}_pnc", str(instprm), lo, hi, Tstep=step, phases=[phase])
    hist.data["Sample Parameters"]["Scale"] = [1.0, False]
    hist.data["Background"][0] = ["chebyschev-1", False, 1, 0.0]
    phase.data["Histograms"][hist.name]["Scale"] = [1.0, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    hist_name = hist.name
    proj.save()
    proj.refine()
    proj = G2sc.G2Project(gpxfile=str(gpx))
    hist = proj.histogram(hist_name)
    refl = np.asarray(hist.reflections()[ref]["RefList"])
    stem = OUT / f"{ref}_pnc"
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
    return {"reference": ref, "reflections": int(len(refl)), "points": int(len(x)), "max_ycalc": float(np.max(y)),
            "refl_csv": f"{stem.name}_refl.csv", "pattern_csv": f"{stem.name}_pattern.csv"}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    instprm = write_instprm()
    with tempfile.TemporaryDirectory() as t:
        cases = [simulate(ref, instprm, Path(t)) for ref in REFERENCES]
    files = [instprm] + sorted(OUT.glob("*_refl.csv")) + sorted(OUT.glob("*_pattern.csv"))
    manifest = {
        "generator": "tools/golden/make_golden_neutron.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "lam": LAM, "polariz_in_file": POLARIZ, "profile": PROFILE, "range": RANGE, "cases": cases,
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        print(c)
    print(f"NEUTRON_GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
