# SPDX-License-Identifier: Apache-2.0
"""Smoke test: simulate the PbSO4 example shipped with the GSAS-II source.

Usage: conda run -n gsas2-golden python tools/golden/smoke.py
"""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc  # noqa: E402

TESTINP = Path(__file__).resolve().parent / ".gsas2-src" / "GSAS-II-main" / "tests" / "testinp"


def main() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        proj = G2sc.G2Project(newgpx=str(Path(tmp) / "smoke.gpx"))
        phase = proj.add_phase(str(TESTINP / "PbSO4-Wyckoff.cif"), phasename="PbSO4", fmthint="CIF")
        hist = proj.add_simulated_powder_histogram(
            "sim", str(TESTINP / "INST_XRY.PRM"), 10.0, 100.0, Tstep=0.02, phases=[phase])
        proj.data["Controls"]["data"]["max cyc"] = 0
        proj.refine()
        ycalc = hist.getdata("ycalc")
        nrefl = len(hist.reflections()[phase.name]["RefList"])
        print(f"max_ycalc={float(ycalc.max()):.6g} points={len(ycalc)} reflections={nrefl}")
        return 0 if ycalc.max() > 0 and nrefl > 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
