# SPDX-License-Identifier: Apache-2.0
"""Goldens for the UFF force field of the molecule builder (plan P3-H), from RDKit.

Writes ``fixtures/golden/uff/<name>.json`` and ``manifest.json``. Each molecule is built from its
SMILES with explicit hydrogens and embedded with a fixed seed; the embedded coordinates are the
input geometry. Each file holds:

- ``elements``, ``xyz`` (Å), ``bonds`` as ``[a, b, order]`` with RDKit's UFF order (1, 1.5, 2, 3)
  and ``kekule`` with the Kekulé orders (1, 2, 3);
- per atom: the UFF label, the hybridization, aromaticity and whether it has a conjugated bond;
- the term parameters RDKit uses: bond ``[a, b, kb, r0]``, angle ``[a, centre, c, ka, theta0]``,
  torsion ``[a, b, c, d, V]``, inversion ``[a, centre, c, d, K]`` and van der Waals ``[a, b, x, D]``;
- ``energy`` (kcal/mol) and ``gradient`` (kcal/mol/Å, flat) at the input geometry;
- ``minimized``: coordinates and energy at RDKit's minimum from the input geometry;
- ``perceived``: the bonds ``rdDetermineBonds`` finds from the input coordinates alone (Kekulé).

The UFF label is RDKit's own rule (``Tools::getAtomLabel`` in
``Code/GraphMol/ForceFieldHelpers/UFF/AtomTyper.cpp``) applied to RDKit's atom state; RDKit has no
Python call that returns it. The term parameters come from RDKit and pin the labels in the tests.

Usage (repo root): node .litclaude/tmp/p3h.mjs rdkit tools/golden/make_golden_uff.py
"""
from __future__ import annotations

import hashlib
import json
from itertools import combinations
from pathlib import Path

import rdkit
from rdkit import Chem
from rdkit.Chem import AllChem, rdDetermineBonds
from rdkit.Chem import rdForceFieldHelpers as H

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/golden/uff"
SEED = 7
VDW_THRESH = 10.0

MOLECULES = [
    ("CO2", "O=C=O"),
    ("N2", "N#N"),
    ("CH4", "C"),
    ("H2S", "S"),
    ("THF", "C1CCOC1"),
    ("EtOH", "CCO"),
    ("R22", "FC(F)Cl"),
    ("propane", "CCC"),
    ("cyclopentane", "C1CCCC1"),
    ("neohexane", "CC(C)(C)CC"),
    ("acetone", "CC(C)=O"),
    ("acetonitrile", "CC#N"),
    ("benzene", "c1ccccc1"),
    ("CH3Br", "CBr"),
    ("pyridine", "c1ccncc1"),
    ("pyrrole", "c1cc[nH]c1"),
    ("furan", "c1ccoc1"),
    ("thiophene", "c1ccsc1"),
    ("DMSO", "CS(C)=O"),
    ("acetamide", "CC(N)=O"),
    ("methylamine", "CN"),
    ("SiH4", "[SiH4]"),
    ("PH3", "P"),
]

HYB = {
    Chem.HybridizationType.UNSPECIFIED: "UNSPECIFIED",
    Chem.HybridizationType.S: "S",
    Chem.HybridizationType.SP: "SP",
    Chem.HybridizationType.SP2: "SP2",
    Chem.HybridizationType.SP3: "SP3",
    Chem.HybridizationType.SP2D: "SP2D",
    Chem.HybridizationType.SP3D: "SP3D",
    Chem.HybridizationType.SP3D2: "SP3D2",
}


def label(atom: Chem.Atom) -> str:
    """RDKit's UFF label of an atom, for the main-group elements of the guests."""
    table = Chem.GetPeriodicTable()
    n = atom.GetAtomicNum()
    key = atom.GetSymbol()
    if len(key) == 1:
        key += "_"
    if table.GetDefaultValence(n) == -1 or table.GetNOuterElecs(n) not in (1, 7):
        if n in (12, 13, 14, 15, 50, 51, 52, 81, 82, 83, 84):
            key += "3"
        elif n == 80:
            key += "1"
        else:
            hyb = atom.GetHybridization()
            conjugated = any(b.GetIsConjugated() for b in atom.GetBonds())
            if hyb == Chem.HybridizationType.SP:
                key += "1"
            elif hyb == Chem.HybridizationType.SP2:
                key += "R" if (atom.GetIsAromatic() or conjugated) and n in (6, 7, 8, 16) else "2"
            elif hyb == Chem.HybridizationType.SP3:
                key += "3"
            elif hyb != Chem.HybridizationType.S:
                raise ValueError(f"atom {atom.GetIdx()}: hybridization {hyb} not covered")
    v = atom.GetTotalValence()
    if n == 15:
        key += {3: "+3", 5: "+5"}[v]
    elif n == 16 and atom.GetHybridization() != Chem.HybridizationType.SP2:
        key += {2: "+2", 4: "+4", 6: "+6"}[v]
    elif n in (2, 18, 36, 54):
        key += "+4"
    return key


def build(name: str, smiles: str) -> dict:
    mol = Chem.AddHs(Chem.MolFromSmiles(smiles))
    if AllChem.EmbedMolecule(mol, randomSeed=SEED) != 0:
        raise RuntimeError(f"{name}: embedding failed")
    if not H.UFFHasAllMoleculeParams(mol):
        raise RuntimeError(f"{name}: RDKit has no UFF parameters")
    conf = mol.GetConformer()
    n = mol.GetNumAtoms()
    xyz = [[float(c) for c in conf.GetAtomPosition(i)] for i in range(n)]

    kek = Chem.Mol(mol)
    Chem.Kekulize(kek, clearAromaticFlags=True)
    bonds = [[b.GetBeginAtomIdx(), b.GetEndAtomIdx(), b.GetBondTypeAsDouble()] for b in mol.GetBonds()]
    kekule = [[b.GetBeginAtomIdx(), b.GetEndAtomIdx(), int(b.GetBondTypeAsDouble())] for b in kek.GetBonds()]

    atoms = [{
        "label": label(a),
        "hybridization": HYB[a.GetHybridization()],
        "aromatic": a.GetIsAromatic(),
        "conjugated": any(b.GetIsConjugated() for b in a.GetBonds()),
    } for a in mol.GetAtoms()]

    nbrs = [sorted(x.GetIdx() for x in a.GetNeighbors()) for a in mol.GetAtoms()]
    bond_terms = []
    for a, b, _ in bonds:
        kb, r0 = AllChem.GetUFFBondStretchParams(mol, a, b)
        bond_terms.append([a, b, kb, r0])
    angle_terms = []
    for j in range(n):
        for i, k in combinations(nbrs[j], 2):
            ka, theta0 = AllChem.GetUFFAngleBendParams(mol, i, j, k)
            angle_terms.append([i, j, k, ka, theta0])
    torsion_terms = []
    for b, c, _ in bonds:
        for a in nbrs[b]:
            if a == c:
                continue
            for d in nbrs[c]:
                if d in (b, a):
                    continue
                p = AllChem.GetUFFTorsionParams(mol, a, b, c, d)
                if p is not None:
                    torsion_terms.append([a, b, c, d, p])
    inversion_terms = []
    for j in range(n):
        if len(nbrs[j]) == 3:
            i, k, l = nbrs[j]
            p = AllChem.GetUFFInversionParams(mol, i, j, k, l)
            if p is not None:
                inversion_terms.append([i, j, k, l, p])
    dist = Chem.GetDistanceMatrix(mol)
    vdw_terms = []
    for a, b in combinations(range(n), 2):
        if dist[a][b] >= 3:
            x, d = AllChem.GetUFFVdWParams(mol, a, b)
            vdw_terms.append([a, b, x, d])

    ff = AllChem.UFFGetMoleculeForceField(mol, vdwThresh=VDW_THRESH, ignoreInterfragInteractions=True)
    energy = ff.CalcEnergy()
    gradient = list(ff.CalcGrad())

    for _ in range(50):
        if ff.Minimize(maxIts=100000, forceTol=1e-9, energyTol=1e-14) == 0:
            break
    else:
        raise RuntimeError(f"{name}: minimization did not converge")
    pos = ff.Positions()
    minimized = {"xyz": [[pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]] for i in range(n)],
                 "energy": ff.CalcEnergy()}

    block = f"{n}\n{name}\n" + "".join(
        f"{a.GetSymbol()} {x:.10f} {y:.10f} {z:.10f}\n" for a, (x, y, z) in zip(mol.GetAtoms(), xyz))
    raw = Chem.MolFromXYZBlock(block)
    rdDetermineBonds.DetermineBonds(raw, charge=0)
    Chem.Kekulize(raw, clearAromaticFlags=True)
    perceived = sorted([sorted([b.GetBeginAtomIdx(), b.GetEndAtomIdx()]) + [int(b.GetBondTypeAsDouble())]
                        for b in raw.GetBonds()])

    return {
        "name": name,
        "smiles": smiles,
        "rdkit": rdkit.__version__,
        "settings": {"seed": SEED, "vdwThresh": VDW_THRESH, "ignoreInterfragInteractions": True,
                     "electrostatics": False},
        "elements": [a.GetSymbol() for a in mol.GetAtoms()],
        "xyz": xyz,
        "bonds": bonds,
        "kekule": kekule,
        "atoms": atoms,
        "terms": {"bond": bond_terms, "angle": angle_terms, "torsion": torsion_terms,
                  "inversion": inversion_terms, "vdw": vdw_terms},
        "energy": energy,
        "gradient": gradient,
        "minimized": minimized,
        "perceived": perceived,
    }


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    digests = {}
    for name, smiles in MOLECULES:
        data = build(name, smiles)
        path = OUT / f"{name}.json"
        path.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
        digests[f"fixtures/golden/uff/{name}.json"] = hashlib.sha256(path.read_bytes()).hexdigest()
        print(name, len(data["elements"]), "atoms", [a["label"] for a in data["atoms"]][:4],
              f"E {data['energy']:.4f} -> {data['minimized']['energy']:.6f}")
    manifest = {"generator": "tools/golden/make_golden_uff.py", "rdkit": rdkit.__version__,
                "sha256": dict(sorted(digests.items()))}
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
