# SPDX-License-Identifier: Apache-2.0
"""Golden simulations of the third-party reference CIFs (P2-1 task 6).

The semiclathrates and dry ice come from published CIFs (see fixtures/structures/PROVENANCE.md),
not from the RA projects, so they live beside make_golden.py instead of inside it and leave the
P1 goldens untouched. Each CIF is read by GSAS-II 5.10.3 and simulated without refinement on the
existing cu1 and sync instruments; output goes to fixtures/golden/refs/.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_refs.py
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
from make_golden import INSTRUMENTS, fmt  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
STRUCT_DIR = ROOT / "fixtures/structures"
GOLDEN_DIR = ROOT / "fixtures/golden"
OUT = GOLDEN_DIR / "refs"
REFERENCES = ("TBAB-P-4", "TBPB-Pmma", "CO2-I")
CASES = [(ref, inst) for ref in REFERENCES for inst in ("cu1", "sync")]


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def simulate(ref: str, inst: str, tmp: Path) -> dict:
    lo, hi, step = INSTRUMENTS[inst]["range"]
    gpx = tmp / f"ref_{ref}_{inst}.gpx"
    proj = G2sc.G2Project(newgpx=str(gpx))
    phase = proj.add_phase(str(STRUCT_DIR / f"{ref}.cif"), phasename=ref, fmthint="CIF")
    instprm = GOLDEN_DIR / f"instrument_{inst}.instprm"
    hist = proj.add_simulated_powder_histogram(f"{ref}_{inst}", str(instprm), lo, hi, Tstep=step, phases=[phase])
    hist.data["Sample Parameters"]["Scale"] = [1.0, False]
    hist.data["Background"][0] = ["chebyschev-1", False, 1, 0.0]
    phase.data["Histograms"][hist.name]["Scale"] = [1.0, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    hist_name = hist.name
    proj.save()
    proj.refine()
    proj = G2sc.G2Project(gpxfile=str(gpx))
    hist = proj.histogram(hist_name)
    phase = proj.phase(ref)
    refl = np.asarray(hist.reflections()[ref]["RefList"])
    stem = OUT / f"{ref}_{inst}"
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
    atoms = {a.label: {"type": a.type, "adp": a.adp_flag, "mult": int(a.mult), "occ": float(a.occupancy)}
             for a in phase.atoms()}
    return {"reference": ref, "instrument": inst, "reflections": int(len(refl)), "points": int(len(x)),
            "max_ycalc": float(np.max(y)), "sites": len(atoms), "site_mult": {k: v["mult"] for k, v in atoms.items()},
            "types": sorted({v["type"] for v in atoms.values()}),
            "sample": {k: phase.data["Histograms"][hist.name][k] for k in ("Size", "Mustrain", "Extinction")},
            "hist_sample": {k: hist.data["Sample Parameters"][k] for k in ("Scale", "Shift", "Transparency", "SurfRoughA", "SurfRoughB") if k in hist.data["Sample Parameters"]},
            "refl_csv": f"{stem.name}_refl.csv", "pattern_csv": f"{stem.name}_pattern.csv"}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        cases = [simulate(ref, inst, Path(t)) for ref, inst in CASES]
    files = [STRUCT_DIR / f"{r}.cif" for r in REFERENCES] + sorted(OUT.glob("*_refl.csv")) + \
        sorted(OUT.glob("*_pattern.csv"))
    manifest = {
        "generator": "tools/golden/make_golden_refs.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "cases": cases,
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        print(c["reference"], c["instrument"], c["reflections"], c["sites"], c["types"], f"{c['max_ycalc']:.5g}")
    print(f"REFS_GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
