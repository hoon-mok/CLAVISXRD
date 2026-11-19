# SPDX-License-Identifier: Apache-2.0
"""Single-peak answer key: GSAS-II 5.10.3 `GSASIIpwd.getFCJVoigt3` (Fortran PSVFCJO).

Writes fixtures/golden/fcj_peaks.csv with columns pos,sig,gam,shl,x,value
(pos and x in degrees 2-theta, sig in centideg^2, gam in centideg). Run in gsas2-golden:
    python tools/golden/make_fcj_fixture.py
"""
import pathlib

import numpy as np

import g2env  # noqa: F401  (isolated GSAS-II import)
from GSASII import GSASIIpwd as G2pwd

OUT = pathlib.Path(__file__).resolve().parents[2] / "fixtures" / "golden" / "fcj_peaks.csv"

# Low angle (strong asymmetry), mid angle, the 45 deg branch switch, high angle;
# Gaussian-dominated, mixed and Lorentzian-dominated widths.
PEAKS = [
    (8.0, 5.0, 0.5, 0.002),
    (15.0, 3.0, 8.0, 0.002),
    (30.0, 4.0, 2.0, 0.002),
    (44.0, 6.0, 4.0, 0.01),
    (46.0, 6.0, 4.0, 0.01),
    (70.0, 10.0, 12.0, 0.002),
    (120.0, 30.0, 20.0, 0.002),
    (25.0, 4.0, 2.0, 0.0),
]


def main():
    rows = []
    for pos, sig, gam, shl in PEAKS:
        _, fmin, fmax = G2pwd.getWidthsCW(pos, sig, gam, shl)
        x = np.linspace(pos - min(fmin, 3.0), pos + min(fmax, 3.0), 241)
        y = G2pwd.getFCJVoigt3(pos, sig, gam, shl, x)[0]
        rows += [(pos, sig, gam, shl, xi, yi) for xi, yi in zip(x, y)]
    with OUT.open("w") as f:
        f.write("pos,sig,gam,shl,x,value\n")
        for r in rows:
            f.write(",".join("%.10g" % v for v in r) + "\n")
    print("FCJ_FIXTURE_WRITTEN", OUT.name, len(rows))


if __name__ == "__main__":
    main()
