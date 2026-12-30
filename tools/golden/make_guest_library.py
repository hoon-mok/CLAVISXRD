#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
"""The built-in guest molecules of ``src/refine/guests.rs``: ``fixtures/structures/guests.json``.

Each molecule is a list of elements and mass-centred Cartesian coordinates (Å). Where they come
from:

- CH4, THF: one molecule of the committed reference structures (cubic cells, so Cartesian is the
  cell edge times the fractional coordinate);
- CO2: linear with C=O 1.16 Å, along z;
- neohexane, Xe: ``fixtures/golden/guests/molecules.json`` (neohexane of the sH reference);
- R22, N2: the molecules the lab's GSAS-II driver script 0.2.0 places in its examples 03 and 04, as recorded in
  ``fixtures/golden/lab/validation.json``; N2 is laid along z;
- EtOH: the anti conformer built here from standard bond lengths and angles;
- every other molecule: ``tools/golden/guest_catalogue.json``, the literature draft of hydrate guests
  (gases and the liquid sII and sH formers; ``docs/guest-library.md`` is its record). A molecule
  there is built from experimental gas-phase bond lengths and angles (``"geometry": "analytic"``) or
  from its SMILES with RDKit (``"geometry": "rdkit"``: ETKDGv3 with seed 7, 30 conformers, MMFF94,
  the conformer of lowest energy; ``"conformer": "gauche"`` takes the lowest one whose first
  heavy-atom dihedral is below 90 degrees).

Run with ``python make_guest_library.py`` (needs numpy, and RDKit for the catalogue; without RDKit
the catalogue molecules already in guests.json are kept as they are).
"""
from __future__ import annotations

import json
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/structures/guests.json"
CATALOGUE = Path(__file__).resolve().parent / "guest_catalogue.json"
MASS = {"C": 12.011, "F": 18.998403, "H": 1.00794, "Cl": 35.453, "N": 14.0067, "O": 15.999, "Xe": 131.293}
# Masses the catalogue needs beside the first eight; kept apart so that "mass" of guests.json stays as it was.
MORE_MASS = {"S": 32.065, "Ar": 39.948, "Kr": 83.798, "Si": 28.0855}
SEED, CONFORMERS = 7, 30


def centred(elements: list[str], xyz) -> list[list[float]]:
    xyz = np.asarray(xyz, float)
    xyz = xyz - np.average(xyz, axis=0, weights=[(MASS | MORE_MASS)[e] for e in elements])
    return [[round(float(v), 6) for v in row] for row in xyz]


def cif_molecule(name: str, labels: list[str]) -> tuple[list[str], np.ndarray]:
    """Elements and Cartesian coordinates of the named atoms of a cubic reference structure."""
    text = (ROOT / "fixtures/structures" / name).read_text(encoding="utf-8")
    edge = next(float(line.split()[1]) for line in text.splitlines() if line.startswith("_cell_length_a"))
    rows = {}
    for line in text.splitlines():
        part = line.split()
        if len(part) >= 5 and part[0] in labels:
            rows[part[0]] = (part[1], [edge * float(v) for v in part[2:5]])
    missing = [label for label in labels if label not in rows]
    if missing:
        raise SystemExit(f"{name}: no atom {missing}")
    return [rows[label][0] for label in labels], np.array([rows[label][1] for label in labels])


def bonded(a, b, c, length: float, angle: float, dihedral: float) -> np.ndarray:
    """The position bonded to ``c`` at ``length``, with angle b-c-new and dihedral a-b-c-new (degrees)."""
    a, b, c = (np.asarray(v, float) for v in (a, b, c))
    bc = (c - b) / np.linalg.norm(c - b)
    n = np.cross(b - a, bc)
    n /= np.linalg.norm(n)
    m = np.cross(n, bc)
    t, p = np.radians(angle), np.radians(dihedral)
    local = np.array([-length * np.cos(t), length * np.sin(t) * np.cos(p), length * np.sin(t) * np.sin(p)])
    return c + local[0] * bc + local[1] * m + local[2] * n


def ethanol() -> tuple[list[str], np.ndarray]:
    c1 = np.zeros(3)
    c2 = np.array([1.512, 0.0, 0.0])
    o = bonded([0.0, 1.0, 0.0], c1, c2, 1.431, 107.8, 180.0)
    ho = bonded(c1, c2, o, 0.971, 108.0, 180.0)
    methyl = [bonded(o, c2, c1, 1.094, 110.5, d) for d in (180.0, 60.0, -60.0)]
    methylene = [bonded(ho, o, c2, 1.094, 110.0, d) for d in (60.0, -60.0)]
    return ["C", "C", "O", "H", "H", "H", "H", "H", "H"], np.array([c1, c2, o, ho, *methyl, *methylene])


def analytic(build: dict) -> tuple[list[str], np.ndarray]:
    """A small molecule from experimental bond lengths (Å) and angles (degrees)."""
    el, kind = build["elements"], build["kind"]
    r = build.get("r", 0.0)
    if kind == "atom":
        xyz = [[0, 0, 0]]
    elif kind == "diatomic":
        xyz = [[0, 0, 0], [0, 0, r]]
    elif kind == "linear":
        xyz = [[0, 0, z] for z in build["z"]]
    elif kind == "bent":
        half = np.radians(build["angle"]) / 2
        xyz = [[0, 0, 0], [r * np.sin(half), 0, r * np.cos(half)], [-r * np.sin(half), 0, r * np.cos(half)]]
    elif kind == "tetrahedral":
        t = r / np.sqrt(3)
        xyz = [[0, 0, 0], [t, t, t], [t, -t, -t], [-t, t, -t], [-t, -t, t]]
    elif kind == "octahedral":
        xyz = [[0, 0, 0], [r, 0, 0], [-r, 0, 0], [0, r, 0], [0, -r, 0], [0, 0, r], [0, 0, -r]]
    else:
        raise SystemExit(f"unknown build {kind!r}")
    return el, np.array(xyz, float)


def from_smiles(entry: dict) -> tuple[list[str], np.ndarray]:
    """The MMFF94 conformer of lowest energy of a SMILES, heavy atoms first as RDKit orders them."""
    from rdkit import Chem
    from rdkit.Chem import AllChem, rdMolTransforms

    mol = Chem.AddHs(Chem.MolFromSmiles(entry["smiles"]))
    params = AllChem.ETKDGv3()
    params.randomSeed = SEED
    ids = list(AllChem.EmbedMultipleConfs(mol, CONFORMERS, params))
    done = AllChem.MMFFOptimizeMoleculeConfs(mol, maxIters=5000, mmffVariant="MMFF94")
    if not ids or any(flag != 0 for flag, _ in done):
        raise SystemExit(f"{entry['name']}: MMFF94 did not converge")
    order = sorted(ids, key=lambda i: done[i][1])
    if entry.get("conformer") == "gauche":
        order = [i for i in order if abs(rdMolTransforms.GetDihedralDeg(mol.GetConformer(i), 0, 1, 2, 3)) < 90]
        if not order:
            raise SystemExit(f"{entry['name']}: no gauche conformer among {CONFORMERS}")
    xyz = mol.GetConformer(order[0]).GetPositions()
    return [a.GetSymbol() for a in mol.GetAtoms()], np.array(xyz, float)


def catalogue(kept: dict) -> list[dict]:
    """The catalogue molecules as rows of guests.json; without RDKit the rows already written are kept."""
    try:
        import rdkit  # noqa: F401
        have = True
    except ImportError:
        have = False
    rows = []
    for e in json.loads(CATALOGUE.read_text(encoding="utf-8"))["molecules"]:
        if e["geometry"] == "analytic":
            el, xyz = analytic(e["build"])
            source = "experimental gas-phase geometry (tools/golden/guest_catalogue.json)"
        elif have:
            el, xyz = from_smiles(e)
            source = f"RDKit ETKDGv3 seed {SEED}, {CONFORMERS} conformers, MMFF94, lowest energy" + (", gauche" if e.get("conformer") == "gauche" else "") + f"; SMILES {e['smiles']}"
        elif e["name"] in kept:
            rows.append(kept[e["name"]])
            continue
        else:
            raise SystemExit(f"{e['name']}: RDKit is needed to build it")
        row = {"name": e["name"], "title": e["title"], "elements": list(el), "xyz": centred(el, xyz), "source": source}
        row |= {k: e[k] for k in ("formula", "state", "structure", "cage", "help_gas", "tier", "evidence", "reference", "doi", "lattice", "note") if k in e}
        rows.append(row)
    return rows


def main() -> int:
    golden = json.loads((ROOT / "fixtures/golden/guests/molecules.json").read_text())["molecules"]
    lab = json.loads((ROOT / "fixtures/golden/lab/validation.json").read_text())["molecules"]
    thf = ["RbO11", "RbC12", "RbC13", "RbC14", "RbC17", "RbH15", "RbH16", "RbH18", "RbH19", "RbH20", "RbH21", "RbH22", "RbH23"]
    n2 = float(np.linalg.norm(np.subtract(*lab["N2"]["xyz"])))
    rows = [
        ("CH4", "methane", *cif_molecule("sI-CH4.cif", ["LMC", "LMH1", "LMH2", "LMH3", "LMH4"]), "fixtures/structures/sI-CH4.cif"),
        ("CO2", "carbon dioxide", ["C", "O", "O"], np.array([[0, 0, 0], [0, 0, 1.16], [0, 0, -1.16]]), "linear, C=O 1.16 A, along z"),
        ("N2", "nitrogen", ["N", "N"], np.array([[0, 0, n2 / 2], [0, 0, -n2 / 2]]), "The lab's GSAS-II driver script 0.2.0 N2.pdb, along z"),
        ("THF", "tetrahydrofuran", *cif_molecule("sII-THF.cif", thf), "fixtures/structures/sII-THF.cif"),
        ("R22", "chlorodifluoromethane", lab["R22"]["elements"], np.array(lab["R22"]["xyz"]), "The lab's GSAS-II driver script 0.2.0 R22.pdb"),
        ("EtOH", "ethanol", *ethanol(), "anti conformer from standard bond lengths and angles"),
        ("Xe", "xenon", ["Xe"], np.zeros((1, 3)), "single atom"),
        ("NH", "neohexane", golden["NH"]["elements"], np.array(golden["NH"]["xyz"]), "fixtures/structures/sH-Xe-NH.cif"),
    ]
    out = {"mass": MASS, "molecules": [{"name": name, "title": title, "elements": list(el), "xyz": centred(el, xyz), "source": source}
                                       for name, title, el, xyz, source in rows]}
    kept = {m["name"]: m for m in json.loads(OUT.read_text(encoding="utf-8"))["molecules"]} if OUT.exists() else {}
    out["molecules"] += catalogue(kept)
    OUT.write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
    for m in out["molecules"]:
        xyz = np.array(m["xyz"])
        bonds = sorted(float(np.linalg.norm(xyz[i] - xyz[j])) for i in range(len(xyz)) for j in range(i))
        print(f"{m['name']:5} {len(xyz):2} atoms, shortest distances {[round(b, 3) for b in bonds[:4]]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
