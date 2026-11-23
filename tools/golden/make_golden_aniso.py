# SPDX-License-Identifier: Apache-2.0
"""Golden |F|^2 for anisotropic displacement parameters (P2-1 task 3).

Writes two synthetic CIFs with U_ij on general and special positions (orthorhombic P m m a and
monoclinic P 1 21/c 1), reads each into a fresh GSAS-II 5.10.3 project, simulates it with the
cu1 instrument and no refinement, and dumps the reflection list to fixtures/golden/aniso/.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_aniso.py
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
OUT = ROOT / "fixtures/golden/aniso"
INSTPRM = ROOT / "fixtures/golden/instrument_cu1.instprm"
RANGE = (5.0, 80.0, 0.01)

# name -> (cell, H-M, operators, iso atoms, aniso atoms (label, type, xyz, U11 U22 U33 U12 U13 U23))
CASES = {
    "aniso-Pmma": (
        (7.1, 5.3, 6.2, 90.0, 90.0, 90.0), "P m m a",
        ["x,y,z", "-x+1/2,-y,z", "-x,y,-z", "x+1/2,-y,-z", "-x,-y,-z", "x+1/2,y,-z", "x,-y,z", "-x+1/2,y,z"],
        [("Xe1", "Xe", (0.0, 0.5, 0.5), 0.04)],
        [("O1", "O", (0.13, 0.21, 0.37), (0.020, 0.031, 0.017, 0.004, -0.006, 0.003)),
         ("C1", "C", (0.31, 0.0, 0.72), (0.025, 0.012, 0.030, 0.0, 0.007, 0.0))],
    ),
    "aniso-P21c": (
        (6.5, 7.7, 8.3, 90.0, 104.5, 90.0), "P 1 21/c 1",
        ["x,y,z", "-x,y+1/2,-z+1/2", "-x,-y,-z", "x,-y+1/2,z+1/2"],
        [("H1", "H", (0.41, 0.12, 0.66), 0.05)],
        [("O1", "O", (0.17, 0.23, 0.11), (0.018, 0.026, 0.021, 0.003, 0.006, -0.004)),
         ("Br1", "Br", (0.62, 0.38, 0.29), (0.032, 0.024, 0.041, -0.005, 0.012, 0.002))],
    ),
}


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fmt(v: float) -> str:
    return f"{float(v):.10g}"


def write_cif(name: str) -> Path:
    cell, hm, ops, iso, aniso = CASES[name]
    lines = [f"data_{name}", "_audit_creation_method 'CLAVISXRD make_golden_aniso.py (synthetic)'"]
    for tag, v in zip(("a", "b", "c"), cell[:3]):
        lines.append(f"_cell_length_{tag} {v}")
    for tag, v in zip(("alpha", "beta", "gamma"), cell[3:]):
        lines.append(f"_cell_angle_{tag} {v}")
    lines += [f"_symmetry_space_group_name_H-M '{hm}'", "loop_", "_symmetry_equiv_pos_as_xyz"]
    lines += [f"'{o}'" for o in ops]
    lines += ["loop_", "_atom_site_label", "_atom_site_type_symbol", "_atom_site_fract_x", "_atom_site_fract_y",
              "_atom_site_fract_z", "_atom_site_occupancy", "_atom_site_adp_type", "_atom_site_U_iso_or_equiv"]
    for lab, typ, xyz, u in iso:
        lines.append(f"{lab} {typ} {xyz[0]} {xyz[1]} {xyz[2]} 1.0 Uiso {u}")
    for lab, typ, xyz, u in aniso:
        lines.append(f"{lab} {typ} {xyz[0]} {xyz[1]} {xyz[2]} 1.0 Uani {sum(u[:3]) / 3:.6f}")
    lines += ["loop_", "_atom_site_aniso_label"] + [f"_atom_site_aniso_U_{k}" for k in ("11", "22", "33", "12", "13", "23")]
    for lab, _, _, u in aniso:
        lines.append(lab + " " + " ".join(str(x) for x in u))
    path = OUT / f"{name}.cif"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def simulate(name: str, cif: Path, tmp: Path) -> dict:
    lo, hi, step = RANGE
    gpx = tmp / f"{name}.gpx"
    proj = G2sc.G2Project(newgpx=str(gpx))
    phase = proj.add_phase(str(cif), phasename=name, fmthint="CIF")
    hist = proj.add_simulated_powder_histogram(name, str(INSTPRM), lo, hi, Tstep=step, phases=[phase])
    hist.data["Sample Parameters"]["Scale"] = [1.0, False]
    hist.data["Background"][0] = ["chebyschev-1", False, 1, 0.0]
    phase.data["Histograms"][hist.name]["Scale"] = [1.0, False]
    proj.data["Controls"]["data"]["max cyc"] = 0
    hist_name = hist.name
    proj.save()
    proj.refine()
    proj = G2sc.G2Project(gpxfile=str(gpx))
    phase = proj.phase(name)
    refl = np.asarray(proj.histogram(hist_name).reflections()[name]["RefList"])
    with open(OUT / f"{name}_refl.csv", "w", encoding="utf-8") as f:
        f.write("h,k,l,mult,d,two_theta,fcalc_sq,icorr\n")
        for r in refl:
            f.write(",".join([str(int(round(r[0]))), str(int(round(r[1]))), str(int(round(r[2]))),
                              str(int(round(r[3]))), fmt(r[4]), fmt(r[5]), fmt(r[9]), fmt(r[11])]) + "\n")
    atoms = {}
    for a in phase.atoms():
        u = a.ADP
        atoms[a.label] = {"adp": a.adp_flag, "mult": int(a.mult),
                          "u": [float(x) for x in u] if a.adp_flag == "A" else float(u)}
    return {"cif": cif.name, "refl_csv": f"{name}_refl.csv", "reflections": int(len(refl)), "atoms": atoms}


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        cases = {name: simulate(name, write_cif(name), Path(t)) for name in CASES}
    files = sorted(OUT.glob("*.cif")) + sorted(OUT.glob("*_refl.csv"))
    manifest = {
        "generator": "tools/golden/make_golden_aniso.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "instrument": str(INSTPRM.relative_to(ROOT)), "range": RANGE, "cases": cases,
        "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in files},
    }
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for name, c in cases.items():
        print(name, c["reflections"], c["atoms"])
    print(f"ANISO_GOLDEN_WRITTEN {len(cases)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
