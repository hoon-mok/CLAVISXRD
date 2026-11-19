# SPDX-License-Identifier: Apache-2.0
"""Write one frame of a GROMACS .gro file as a P1 CIF (all atoms, occupancy 1, one Uiso).

The column rules and the atom-name -> element table mirror src/gro.rs, so GSAS-II and
CLAVISXRD see the same atoms. Standard library only.

Usage: python3 tools/golden/gro_to_cif.py <in.gro> <out.cif> [--uiso 0.01] [--frame 0]
"""
from __future__ import annotations

import argparse
import math
from pathlib import Path

WATER_RESIDUES = {"SOL", "WAT", "HOH", "H2O", "TIP3", "TIP4", "TIP5", "SPC"}
NOT_FIRST_LETTER = {"NA", "CL", "CA", "CU", "HG", "NI", "CLA", "CAL"}


def element_for(atom: str, residue: str) -> str | None:
    """Element symbol, or None for a virtual site. Raises ValueError for an unknown name."""
    s = atom.strip().lstrip("0123456789")
    letters = ""
    for c in s:
        if not c.isascii() or not c.isalpha():
            break
        letters += c
    letters = letters.upper()
    water = residue.strip().upper() in WATER_RESIDUES
    if letters.startswith(("MW", "LP", "EP", "VS", "DUM")) or (water and letters.startswith("M")):
        return None
    for prefix, el in (("XE", "Xe"), ("KR", "Kr"), ("AR", "Ar")):
        if letters.startswith(prefix):
            return el
    if letters in NOT_FIRST_LETTER or not letters or letters[0] not in "OHCN":
        raise ValueError(f"unsupported atom name {atom.strip()!r}")
    return letters[0]


def read_frame(text: str, frame: int = 0):
    lines = text.splitlines()
    i, k = 0, 0
    while True:
        n = int(lines[i + 1].strip())
        if k == frame:
            break
        i += n + 3
        k += 1
    atoms = []
    for line in lines[i + 2:i + 2 + n]:
        el = element_for(line[10:15], line[5:10])
        if el is None:
            continue
        tail = line[20:]
        dots = [j for j, c in enumerate(tail) if c == "."][:2]
        w = dots[1] - dots[0] if len(dots) == 2 and dots[1] > dots[0] else 8
        atoms.append((el, [float(tail[q * w:(q + 1) * w]) * 10.0 for q in range(3)]))
    v = [float(t) for t in lines[i + 2 + n].split()]
    if len(v) == 3:
        vec = [[v[0], 0, 0], [0, v[1], 0], [0, 0, v[2]]]
    elif len(v) == 9:
        vec = [[v[0], v[3], v[4]], [v[5], v[1], v[6]], [v[7], v[8], v[2]]]
    else:
        raise ValueError("box line needs 3 or 9 values")
    vec = [[x * 10.0 for x in r] for r in vec]
    return atoms, vec


def inverse_columns(vec):
    """Inverse of the matrix whose columns are the cell vectors (rows give a*, b*, c*)."""
    m = [[vec[c][r] for c in range(3)] for r in range(3)]
    det = (m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
           + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]))
    cof = [[(m[(r + 1) % 3][(c + 1) % 3] * m[(r + 2) % 3][(c + 2) % 3]
             - m[(r + 1) % 3][(c + 2) % 3] * m[(r + 2) % 3][(c + 1) % 3]) for c in range(3)] for r in range(3)]
    return [[cof[c][r] / det for c in range(3)] for r in range(3)]


def parameters(vec):
    norm = [math.sqrt(sum(x * x for x in r)) for r in vec]

    def ang(i, j):
        return math.degrees(math.acos(sum(vec[i][q] * vec[j][q] for q in range(3)) / (norm[i] * norm[j])))
    return norm + [ang(1, 2), ang(0, 2), ang(0, 1)]


def to_cif(text: str, name: str, uiso: float, frame: int = 0) -> tuple[str, dict[str, int]]:
    atoms, vec = read_frame(text, frame)
    inv = inverse_columns(vec)
    a, b, c, al, be, ga = parameters(vec)
    out = [f"data_{name}", f"_cell_length_a {a:.8f}", f"_cell_length_b {b:.8f}", f"_cell_length_c {c:.8f}",
           f"_cell_angle_alpha {al:.8f}", f"_cell_angle_beta {be:.8f}", f"_cell_angle_gamma {ga:.8f}",
           "_symmetry_space_group_name_H-M 'P 1'", "_symmetry_Int_Tables_number 1",
           "loop_", "_space_group_symop_operation_xyz", "'x, y, z'",
           "loop_", "_atom_site_label", "_atom_site_type_symbol", "_atom_site_fract_x", "_atom_site_fract_y",
           "_atom_site_fract_z", "_atom_site_occupancy", "_atom_site_U_iso_or_equiv", "_atom_site_adp_type"]
    counts: dict[str, int] = {}
    for el, xyz in atoms:
        counts[el] = counts.get(el, 0) + 1
        f = [sum(inv[r][q] * xyz[q] for q in range(3)) % 1.0 for r in range(3)]
        out.append(f"{el}{counts[el]} {el} {f[0]:.8f} {f[1]:.8f} {f[2]:.8f} 1.0 {uiso:.6f} Uiso")
    return "\n".join(out) + "\n", counts


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("gro")
    ap.add_argument("cif")
    ap.add_argument("--uiso", type=float, default=0.01)
    ap.add_argument("--frame", type=int, default=0)
    a = ap.parse_args()
    text, counts = to_cif(Path(a.gro).read_text(encoding="utf-8"), Path(a.cif).stem, a.uiso, a.frame)
    Path(a.cif).write_text(text, encoding="utf-8")
    print(a.cif, counts)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
