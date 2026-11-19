# SPDX-License-Identifier: Apache-2.0
"""GSAS-II golden fixtures for MD frames treated as P1 supercells (P1.5).

Each .gro frame is written as a P1 CIF by gro_to_cif.py (same atoms CLAVISXRD reads), then
simulated by GSAS-II with the P1 golden profile (instrument_cu1.instprm) and no refinement.
Outputs go to fixtures/golden/md/ with their own manifest, so the P1 golden files stay as
they are.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_md.py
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
from gro_to_cif import to_cif  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
MD_DIR = ROOT / "fixtures/md"
OUT = ROOT / "fixtures/golden/md"
INSTPRM = ROOT / "fixtures/golden/instrument_cu1.instprm"
RANGE = (5.0, 60.0, 0.01)
UISO = 0.01
# Keep reflections down to this fraction of the strongest one; the rest are noise in a supercell.
REL_FLOOR = 1e-4
CASES = {"md-sI_222": "sI_222.gro", "md-sI_CH4_222": "sI_CH4_222.gro"}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fmt(v: float) -> str:
    return f"{float(v):.10g}"


def simulate(case: str, cif: Path, tmp: Path) -> dict:
    lo, hi, step = RANGE
    gpx = tmp / f"{case}.gpx"
    proj = G2sc.G2Project(newgpx=str(gpx))
    phase = proj.add_phase(str(cif), phasename=case, fmthint="CIF")
    hist = proj.add_simulated_powder_histogram(case, str(INSTPRM), lo, hi, Tstep=step, phases=[phase])
    hist.data["Sample Parameters"]["Scale"] = [1.0, False]
    hist.data["Background"][0] = ["chebyschev-1", False, 1, 0.0]
    phase.data["Histograms"][hist.name]["Scale"] = [1.0, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    name = hist.name
    proj.save()
    proj.refine()
    proj = G2sc.G2Project(gpxfile=str(gpx))
    hist = proj.histogram(name)
    refl = np.asarray(hist.reflections()[case]["RefList"])
    inten = refl[:, 9] * refl[:, 11]
    keep = refl[inten >= REL_FLOOR * inten.max()]
    with open(OUT / f"{case}_refl.csv", "w", encoding="utf-8") as f:
        f.write("h,k,l,mult,d,two_theta,fcalc_sq,icorr\n")
        for r in keep:
            f.write(",".join([str(int(round(r[0]))), str(int(round(r[1]))), str(int(round(r[2]))),
                              str(int(round(r[3]))), fmt(r[4]), fmt(r[5]), fmt(r[9]), fmt(r[11])]) + "\n")
    x, y = hist.getdata("x"), hist.getdata("ycalc")
    with open(OUT / f"{case}_pattern.csv", "w", encoding="utf-8") as f:
        f.write("two_theta,ycalc\n")
        for a, b in zip(x, y):
            f.write(f"{fmt(a)},{fmt(b)}\n")
    return {"reflections_total": int(len(refl)), "reflections_kept": int(len(keep)), "points": int(len(x)),
            "max_ycalc": float(np.max(y)), "max_multiplicity": int(refl[:, 3].max())}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    cases = {}
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        for case, gro in CASES.items():
            src = MD_DIR / gro
            text, counts = to_cif(src.read_text(encoding="utf-8"), case, UISO)
            cif = OUT / f"{case}.cif"
            cif.write_text(text, encoding="utf-8")
            info = simulate(case, cif, tmp)
            cases[case] = {"gro": f"fixtures/md/{gro}", "elements": counts, "uiso": UISO, **info,
                           "refl_csv": f"{case}_refl.csv", "pattern_csv": f"{case}_pattern.csv", "cif": cif.name}
    files = [MD_DIR / g for g in CASES.values()] + sorted(OUT.glob("*.cif")) + sorted(OUT.glob("*.csv")) + [INSTPRM]
    manifest = {
        "generator": "tools/golden/make_golden_md.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "instrument": INSTPRM.name, "range": RANGE, "rel_floor": REL_FLOOR, "cases": cases,
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for case, c in cases.items():
        print(f"{case:15s} {c['elements']} refl={c['reflections_total']} kept={c['reflections_kept']} "
              f"maxmult={c['max_multiplicity']} max_ycalc={c['max_ycalc']:.5g}")
    print(f"GOLDEN_MD_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
