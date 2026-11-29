# SPDX-License-Identifier: Apache-2.0
"""Goldens for the instrument profile from a standard (plan P3-C), from upstream GSAS-II.

Writes ``fixtures/golden/irf/`` from one simulated LaB6 pattern (``fixtures/structures/LaB6.cif``,
crystallite size 0.8 um, no microstrain) with seeded Poisson noise:

- ``data.csv``      the simulated pattern;
- ``truth.json``    the model it was simulated from, with its Rwp against the noisy pattern;
- ``forward.csv``   y_calc and background at the truth;
- ``start.json``    the truth with a flat background and wrong Zero, U, V, W, X, Y;
- ``stages.json``   GSAS-II refinements from there, one record per stage of ``STAGES``;
- ``fwhm.json``     Gaussian and Lorentzian widths and the FWHM of the truth profile over 2-theta.

``lab_profiles.json`` in the same folder is written by hand from the lab's accepted profiles and is
only hashed here.

Usage (repo root): node .litclaude/tmp/sh.mjs g2.sh make_golden_irf.py
"""
from __future__ import annotations

import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402
from GSASII import GSASIIpwd as G2pwd  # noqa: E402
import make_golden_refine as R  # noqa: E402
import make_golden_robust as B  # noqa: E402

ROOT = R.ROOT
OUT = ROOT / "fixtures/golden/irf"
SEED = 20261130
RANGE = (18.0, 130.0, 0.02)
PEAK_COUNTS = 50000.0
BACKGROUND = [200.0, -30.0, 10.0]
SIZE_UM = 0.8
TRUTH = {"Zero": 0.012, "U": 2.4, "V": -2.1, "W": 4.2, "X": 0.45, "Y": 3.2}
START = {"Zero": 0.0, "U": 1.0, "V": -1.0, "W": 2.0, "X": 0.2, "Y": 1.5}
PROFILE = ["Zero", "U", "V", "W", "X", "Y"]
STAGES = [
    ("background", ["background", "hist_scale"]),
    ("zero", ["Zero"]),
    ("W", ["W"]),
    ("UVW", ["U", "V", "W"]),
    ("XY", ["X", "Y"]),
    ("final", ["background", "hist_scale"] + PROFILE),
]
FINAL_CALLS = 3


def set_inst(model: R.Model, values: dict):
    inst = model.h.data["Instrument Parameters"][0]
    for k, v in values.items():
        inst[k][1] = v


def state(model: R.Model) -> dict:
    inst = model.h.data["Instrument Parameters"][0]
    bk = model.h.data["Background"][0]
    return {"instrument": {k: float(inst[k][1]) for k in R.INST_KEYS},
            "hist_scale": float(model.h.data["Sample Parameters"]["Scale"][0]),
            "background": [float(v) for v in bk[3:3 + bk[2]]]}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    lo, hi, step = RANGE
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        instprm = R.write_instprm(tmp / "irf.instprm", R.SYN_INST)
        proj = G2sc.G2Project(newgpx=str(tmp / "irf.gpx"))
        ph = proj.add_phase(str(R.STRUCT / "LaB6.cif"), phasename="LaB6", fmthint="CIF")
        h = proj.add_simulated_powder_histogram("irf", str(instprm), lo, hi, Tstep=step, phases=[ph])
        model = R.Model(proj, h.name, {}, {"LaB6": None})
        hap = ph.data["Histograms"][model.h.name]
        hap["Scale"] = [1.0, False]
        hap["Size"][1][0], hap["Mustrain"][1][0] = SIZE_UM, 0.0
        bk = BACKGROUND + [0.0] * (R.N_BACK - len(BACKGROUND))
        model.h.data["Background"][0] = ["chebyschev-1", False, R.N_BACK] + bk
        model.h.data["Sample Parameters"]["Scale"] = [1.0, False]
        set_inst(model, TRUTH)
        model.proj.save()
        model.reload()
        R.evaluate(model)
        a = np.asarray(model.h.data["data"][1], float)
        scale = PEAK_COUNTS / float(np.max(a[3] - a[4]))
        model.h.data["Sample Parameters"]["Scale"] = [scale, False]
        model.proj.save()
        model.reload()
        R.evaluate(model)
        a = np.asarray(model.h.data["data"][1], float)
        yobs = np.random.default_rng(SEED).poisson(np.maximum(a[3], 0.0)).astype(float)
        sig = np.sqrt(np.maximum(yobs, 1.0))
        with open(OUT / "data.csv", "w", encoding="utf-8") as f:
            f.write("two_theta,intensity,sigma\n")
            for x, yv, s in zip(a[0], yobs, sig):
                f.write(f"{R.fmt(x)},{R.fmt(yv)},{R.fmt(s)}\n")
        data_ref = {"path": str((OUT / "data.csv").relative_to(ROOT)), "columns": [1, 2, 3], "weight_mode": "sigma",
                    "two_theta": [lo, hi], "local_only": False}
        R.set_pattern(model, a[0], yobs, 1.0 / sig ** 2)
        model.proj.save()
        model.reload()
        R.evaluate(model)
        truth = B.project_json(model, "irf_truth", data_ref, ["synthetic LaB6: GSAS-II simulation plus seeded Poisson noise"])
        truth["Rwp"] = B.rwp_of(model)
        B.dump(OUT / "truth.json", truth)
        R.write_forward(model, OUT / "forward.csv", False)

        inst = model.h.data["Instrument Parameters"][0]
        rows = []
        for tth in np.arange(20.0, 130.1, 10.0):
            tan, cos = np.tan(np.radians(tth / 2)), np.cos(np.radians(tth / 2))
            sig2 = TRUTH["U"] * tan ** 2 + TRUTH["V"] * tan + TRUTH["W"]
            gam = TRUTH["X"] / cos + TRUTH["Y"] * tan
            rows.append({"two_theta": float(tth), "sigma2_centideg2": float(sig2), "gamma_centideg": float(gam),
                         "fwhm_deg": float(G2pwd.getgamFW(gam, np.sqrt(sig2)) / 100.0)})
        B.dump(OUT / "fwhm.json", {"note": "instrument part only (no size or strain term): sigma^2 = U tan^2 + V tan + W, "
                                           "gamma = X / cos + Y tan, FWHM by GSASIIpwd.getgamFW(gamma, sigma)",
                                   "profile": {k: float(inst[k][1]) for k in R.INST_KEYS}, "rows": rows})

        set_inst(model, START)
        flat = [float(np.percentile(yobs, 10))] + [0.0] * (R.N_BACK - 1)
        model.h.data["Background"][0] = ["chebyschev-1", False, R.N_BACK] + flat
        model.proj.save()
        model.reload()
        R.evaluate(model)
        start = B.project_json(model, "irf_start", data_ref, ["truth with a flat background and Zero, U, V, W, X, Y of " + str(START)])
        start["Rwp"] = B.rwp_of(model)
        start["truth_profile"] = TRUTH
        B.dump(OUT / "start.json", start)
        records = []
        for name, blocks in STAGES:
            for call in range(FINAL_CALLS if name == "final" else 1):
                R.set_blocks(model, blocks)
                model.proj.refine()
                model.reload()
                rec = R.stage_record(model, name, blocks) | state(model)
                print(f"  {name:10s} Rwp={rec['Rwp']:.4f} GOF={rec['GOF']:.3f} "
                      + " ".join(f"{k}={rec['instrument'][k]:.4f}" for k in PROFILE), flush=True)
                records.append(rec)
        B.dump(OUT / "stages.json", {"stages": [[n, b] for n, b in STAGES], "final_calls": FINAL_CALLS,
                                     "start_Rwp": start["Rwp"], "truth_Rwp": truth["Rwp"], "truth_profile": TRUTH,
                                     "records": records})
        last = records[-1]
        print(f"GOLDEN irf Rwp start {start['Rwp']:.3f} -> {last['Rwp']:.4f} (truth {truth['Rwp']:.4f}); "
              + " ".join(f"{k}={last['instrument'][k]:.4f}±{last['sigma'].get(':0:' + k, float('nan')):.4f} (truth {TRUTH[k]})"
                         for k in PROFILE))
    files = sorted(p for p in OUT.rglob("*") if p.is_file() and p.name != "manifest.json")
    B.dump(OUT / "manifest.json", {"generator": "tools/golden/make_golden_irf.py",
                                   "gsas2": {"version": GSASIIpath.GetVersionNumber()},
                                   "sha256": {str(p.relative_to(ROOT)): R.sha256(p) for p in files}})
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
