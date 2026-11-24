# SPDX-License-Identifier: Apache-2.0
"""Golden numbers for the MD thermal link (P2-4), from the lab's EtOH60 package.

``CLAVISXRD_ETOH60`` names the extracted ``collaboration`` folder of ``MD+XRD.zip``. Only derived
numbers go to fixtures/golden/md_thermal/: boxes and a few coordinates of two trajectory frames (read
with this script's own struct reader), the lab's Uiso table, its reflection list and its Rwp values.
The lab's sampled geometry goes next to the package, not into the repository.

Usage (repo root): CLAVISXRD_ETOH60=... python -I tools/golden/make_golden_md_thermal.py
"""
from __future__ import annotations

import csv
import hashlib
import json
import os
import re
import struct
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/golden/md_thermal"
PKG = Path(os.environ["CLAVISXRD_ETOH60"])
XRD = PKG / "1_Center_off_guest_refine/MD_XRD_EtOH60"
AVG = XRD / "results/md_structure_factor_average"
REPS = [PKG / f"1_Center_off_guest_refine/MD_XRD_EtOH60_raw_trajectories/MD/Ethanol_SC_0.7{s}/CO2_0.4_Et_0.6_SC0.7_TIP4P_ice"
        for s in ("", "_2", "_3")]

# 2_Uiso_screening/README.md and MD_Uiso_screening.md (Å²): table values, and the values per replicate
# where the lab gives them.
UISO = {
    "SC CO2 C": {"table": 0.026, "replicates": [0.02667, 0.02507, 0.02703]},
    "SC CO2 O": {"table": 0.058, "replicates": [[0.06043, 0.05521, 0.05882], [0.06024, 0.05551, 0.05958]]},
    "LC CO2 C": {"table": 0.072},
    "LC CO2 O": {"table": 0.099},
    "LC EtOH heavy": {"table": 0.0487},
    "LC EtOH methyl C": {"table": 0.0537},
    "LC EtOH methylene C": {"table": 0.0376},
    "LC EtOH O": {"table": 0.0549},
}


def trr_frames(path: Path, wanted: list[int]) -> tuple[int, list[dict]]:
    out, n = [], 0
    with open(path, "rb") as f:
        while head := f.read(24):
            magic, _, tag = struct.unpack(">3i", head[:12])
            assert magic == 1993 and tag == 12 and head[12:] == b"GMX_trn_file"
            ints = struct.unpack(">13i", f.read(52))
            cell, x, v, frc, atoms, step = ints[2], ints[7], ints[8], ints[9], ints[10], ints[11]
            assert cell == 36 and x == 12 * atoms and sum(ints[k] for k in (0, 1, 3, 4, 5, 6)) == 0
            time, _ = struct.unpack(">2f", f.read(8))
            if n in wanted:
                box = struct.unpack(">9f", f.read(cell))
                rows = np.frombuffer(f.read(x), ">f4").reshape(-1, 3)
                f.seek(v + frc, 1)
                out.append({"frame": n, "step": step, "time": time, "atoms": atoms, "box": box,
                            "x": {str(i): rows[i].astype(float).tolist() for i in (0, 4968, atoms - 1)}})
            else:
                f.seek(cell + x + v + frc, 1)
            n += 1
    return n, out


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    count, frames = trr_frames(REPS[0] / "prod.trr", [0, 1600])
    summary = json.loads((AVG / "summary.json").read_text(encoding="utf-8"))
    lst = {}
    for case in ("offcenter_MD",):
        text = (PKG / f"2_Uiso_screening/{case}.lst").read_text(encoding="utf-8", errors="replace")
        lst[case] = [float(v) for v in re.findall(r"Final refinement wR\s*=\s*([\d.]+)%", text)]
        print(case, lst[case], re.findall(r".*wR.*", text)[-4:])

    with open(AVG / "reflection_structure_factors.csv", encoding="utf-8-sig") as f:
        rows = list(csv.DictReader(f))
    keep = ["h", "k", "l", "d_A", "two_theta_deg", "F_fixed_real", "F_fixed_imag", "ensemble_F_EtOH_real", "ensemble_F_EtOH_imag",
            "ensemble_total_F2"]
    print(list(rows[0]))
    with open(OUT / "reflections.csv", "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(keep)
        w.writerows([r[k] for k in keep] for r in rows)

    npz = np.load(XRD / "results/md_sampled_lc_geometry.npz", allow_pickle=False)
    local = PKG.parent / "golden_local"
    local.mkdir(exist_ok=True)
    shapes = {}
    for k in ("rep_1", "rep_2", "rep_3"):
        (local / f"{k}.f64").write_bytes(npz[k].astype("<f8").tobytes())
        shapes[k] = list(npz[k].shape)

    golden = {"trajectory": {"frames": count, "read": frames}, "uiso": UISO, "geometry_shapes": shapes, "summary": summary,
              "lst_final_rwp": lst}
    (OUT / "goldens.json").write_text(json.dumps(golden, indent=1) + "\n", encoding="utf-8")
    files = [OUT / "goldens.json", OUT / "reflections.csv"]
    digests = {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
    (OUT / "manifest.json").write_text(json.dumps({"source": "REF_Notion-extra/MD+XRD.zip (EtOH60)", "sha256": digests}, indent=1) + "\n",
                                       encoding="utf-8")
    print(f"MD_THERMAL_GOLDEN_WRITTEN {len(files)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
