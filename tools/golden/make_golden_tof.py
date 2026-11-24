# SPDX-License-Identifier: Apache-2.0
"""Golden time-of-flight neutron (PNT) simulations and one refinement (P2-3 task 4).

Simulates two reference structures with the GSAS-II default "10m TOF 90deg bank" instrument
(``defaultIparms.py``) in GSAS-II 5.10.3 and writes reflections and patterns to
fixtures/golden/tof/. ``fit/`` holds a noisy sI-CH4 pattern made from the same model (seeded
Poisson noise) with a slower rise (alpha 0.3, so that alpha shapes the peaks; at 5 it does not),
its start project and the GSAS-II refinement of it.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_tof.py
"""
from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from make_golden_refine import (  # noqa: E402
    CONTROLS, SCHEMA, Model, clear_flags, cov_data, evaluate, fmt, phase_blocks, plain, set_pattern, sha256)

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/golden/tof"
STRUCT_DIR = ROOT / "fixtures/structures"
BANK = "10m TOF 90deg bank"
RANGE_MS = (3.0, 32.0, 0.0005)  # ms, ms, deltaT/T
REFERENCES = ("Ih", "sI-CH4")
FIT_KEYS = ["difC", "Zero", "alpha", "beta-0", "sig-1"]
JSON_KEYS = ["fltPath", "2-theta", "Zero", "difC", "difA", "difB", "alpha", "beta-0", "beta-1", "beta-q", "sig-0", "sig-1",
             "sig-2", "sig-q", "X", "Y", "Z"]
FIT = {"hist_scale": 4000.0, "background": [300.0, -60.0, 20.0], "alpha": 0.3, "seed": 20261125,
       "start": {"hist_scale": 3200.0, "background": [250.0, 0.0, 0.0], "difC": 3502.0, "Zero": -2.0, "alpha": 0.4,
                 "beta-0": 0.035, "sig-1": 90.0}}


def write_instprm() -> Path:
    from GSASII import defaultIparms
    i = defaultIparms.defaultIparm_lbl.index(BANK)
    path = OUT / "instrument_pnt.instprm"
    lines = ["#GSAS-II instrument parameter file; GSAS-II default '" + BANK + "'"]
    for line in defaultIparms.defaultIparms[i]:
        lines += [p.strip() for p in line.split(";") if ":" in p and not p.startswith("#")]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def simulate(ref: str, instprm: Path, tmp: Path) -> dict:
    lo, hi, step = RANGE_MS
    gpx = tmp / f"pnt_{ref}.gpx"
    proj = G2sc.G2Project(newgpx=str(gpx))
    phase = proj.add_phase(str(STRUCT_DIR / f"{ref}.cif"), phasename=ref, fmthint="CIF")
    hist = proj.add_simulated_powder_histogram(f"{ref}_pnt", str(instprm), lo, hi, Tstep=step, phases=[phase])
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
    stem = OUT / f"{ref}_pnt"
    with open(f"{stem}_refl.csv", "w", encoding="utf-8") as f:
        f.write("h,k,l,mult,d,tof,fcalc_sq,icorr,sig,gam,alp,bet\n")
        for r in refl:
            f.write(",".join([str(int(round(r[0]))), str(int(round(r[1]))), str(int(round(r[2]))), str(int(round(r[3]))),
                              *(fmt(r[k]) for k in (4, 5, 9, 11, 6, 7, 12, 13))]) + "\n")
    x, y = hist.getdata("x"), hist.getdata("ycalc")
    with open(f"{stem}_pattern.csv", "w", encoding="utf-8") as f:
        f.write("tof,ycalc\n")
        for a, b in zip(x, y):
            f.write(f"{fmt(a)},{fmt(b)}\n")
    return {"reference": ref, "reflections": int(len(refl)), "points": int(len(x)), "max_ycalc": float(np.max(y)),
            "refl_csv": f"{stem.name}_refl.csv", "pattern_csv": f"{stem.name}_pattern.csv"}


def set_values(model: Model, values: dict):
    """``values``: hist_scale, background and any instrument keys."""
    h = model.h
    h.data["Sample Parameters"]["Scale"] = [values["hist_scale"], False]
    bk = values["background"]
    h.data["Background"][0] = ["chebyschev-1", False, len(bk)] + list(bk)
    for k in FIT_KEYS:
        if k in values:
            h.data["Instrument Parameters"][0][k][1] = values[k]
    model.proj.save()
    model.reload()


def histogram_json(model: Model, data_ref: dict) -> dict:
    h = model.h
    inst = h.data["Instrument Parameters"][0]
    sample = h.data["Sample Parameters"]
    bk = h.data["Background"][0]
    return plain({"data": data_ref, "limits": [float(v) for v in h.data["Limits"][1]],
                  "scale": float(sample["Scale"][0]),
                  "instrument": {"type": inst["Type"][0], "azimuth": float(inst["Azimuth"][1]),
                                 "tof": {k: float(inst[k][1]) for k in JSON_KEYS}},
                  "geometry": sample["Type"], "gonio_radius": float(sample["Gonio. radius"]),
                  "absorption": {"Absorption": float(sample["Absorption"][0])},
                  "background": {"type": bk[0], "coeffs": [float(v) for v in bk[3:3 + bk[2]]]}})


def fit_case(instprm: Path, tmp: Path) -> dict:
    ref = "sI-CH4"
    folder = OUT / "fit"
    folder.mkdir(parents=True, exist_ok=True)
    proj = G2sc.G2Project(newgpx=str(tmp / "pnt_fit.gpx"))
    phase = proj.add_phase(str(STRUCT_DIR / f"{ref}.cif"), phasename=ref, fmthint="CIF")
    lo, hi, step = RANGE_MS
    hist = proj.add_simulated_powder_histogram("tof_fit", str(instprm), lo, hi, Tstep=step, phases=[phase])
    phase.data["Histograms"][hist.name]["Scale"] = [1.0, False]
    proj.save()
    model = Model(proj, hist.name, {}, {})
    set_values(model, FIT)
    evaluate(model)
    a = np.asarray(model.h.data["data"][1], float)
    yobs = np.random.default_rng(FIT["seed"]).poisson(np.maximum(a[3], 0.0)).astype(float)
    sig = np.sqrt(np.maximum(yobs, 1.0))
    data = folder / "data.csv"
    with open(data, "w", encoding="utf-8") as f:
        f.write("tof,intensity,sigma\n")
        for row in zip(a[0], yobs, sig):
            f.write(",".join(fmt(v) for v in row) + "\n")
    x, y, s = np.loadtxt(data, delimiter=",", skiprows=1, unpack=True)
    set_pattern(model, x, y, 1.0 / s ** 2)
    data_ref = {"path": str(data.relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                "two_theta": [float(x[0]), float(x[-1])], "local_only": False}
    inst = model.h.data["Instrument Parameters"][0]
    true = {":0:Scale": FIT["hist_scale"], **{f":0:Back;{i}": v for i, v in enumerate(FIT["background"])},
            **{f":0:{k}": float(inst[k][1]) for k in FIT_KEYS}}
    set_values(model, FIT["start"])
    start = {"schema": SCHEMA, "name": "tof_fit", "histogram": histogram_json(model, data_ref), "phases": phase_blocks(model),
             "cages": [], "constraints": []}
    (folder / "start.json").write_text(json.dumps(start, indent=1) + "\n", encoding="utf-8")
    clear_flags(model)
    model.h.data["Background"][0][1] = True
    model.h.data["Sample Parameters"]["Scale"][1] = True
    for k in FIT_KEYS:
        model.h.data["Instrument Parameters"][0][k][2] = True
    model.proj.data["Controls"]["data"].update(CONTROLS)
    model.proj.save()
    model.proj.refine()
    model.reload()
    cov = cov_data(model.proj)
    rv = cov["Rvals"]
    vary = [str(v) for v in cov["varyList"]]
    out = plain({"controls": {k: v for k, v in CONTROLS.items() if not isinstance(v, dict)}, "vary": vary, "true": true,
                 "values": dict(zip(vary, [float(v) for v in cov["variables"]])),
                 "sigma": dict(zip(vary, [float(v) for v in cov["sig"]])),
                 "Rwp": rv["Rwp"], "GOF": rv["GOF"], "Nobs": rv["Nobs"], "converged": rv.get("converged")})
    (folder / "fit.json").write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    for k in vary:
        print(f"  {k:12s} true={true[k]:.6g} fit={out['values'][k]:.6g} sig={out['sigma'][k]:.3g}"
              f" z={(out['values'][k] - true[k]) / out['sigma'][k]:+.2f}")
    print(f"TOF_FIT_OK Rwp={rv['Rwp']:.4f} GOF={rv['GOF']:.4f}")
    return {"Rwp": rv["Rwp"], "max_yobs": float(y.max())}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    instprm = write_instprm()
    with tempfile.TemporaryDirectory() as t:
        cases = [simulate(ref, instprm, Path(t)) for ref in REFERENCES]
        fit = fit_case(instprm, Path(t))
    files = [instprm] + sorted(OUT.glob("*.csv")) + sorted((OUT / "fit").glob("*"))
    manifest = {
        "generator": "tools/golden/make_golden_tof.py", "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "bank": BANK, "range_ms": RANGE_MS, "cases": cases, "fit": fit,
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        print(c)
    print(f"TOF_GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
