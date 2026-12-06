# SPDX-License-Identifier: Apache-2.0
"""Goldens for the MMFF94 and MMFF94s force fields of the molecule builder (plan P3-I), from RDKit.

Writes ``<out>/<name>.json`` and ``<out>/manifest.json`` (``--out``, default
``fixtures/golden/mmff``). Each molecule is built from its SMILES with explicit hydrogens and
embedded with a fixed seed; the embedded coordinates are the input geometry. Each file holds:

- ``elements``, ``xyz`` (Å), ``bonds`` as ``[a, b, order]`` (Kekulé orders 1, 2, 3; ``aromatic``
  lists the aromatic bonds RDKit sees; ``charges`` lists the formal charge of every atom and is
  present only for an ion or a zwitterion);
- for each variant (``MMFF94``, ``MMFF94s``):
  - ``types``, ``formal_charges`` and ``partial_charges`` per atom;
  - the term parameters RDKit uses, each with ``estimated`` (no table row was found, so one of
    MMFF's fallback rules gave the value): bond ``[a, b, bt, kb, r0, est]``, angle
    ``[a, centre, c, at, ka, theta0, est]``, stretch-bend ``[a, centre, c, sbt, kbaIJK, kbaKJI,
    est]``, torsion ``[a, b, c, d, tt, V1, V2, V3, est]``, out-of-plane ``[a, centre, c, d, koop]``
    and van der Waals ``[a, b, R*, eps]`` for every pair three or more bonds apart in one fragment;
  - ``term_energy``: the energy of each of the seven terms alone at the input geometry;
  - ``energy`` (kcal/mol) and ``gradient`` (kcal/mol/Å, flat) at the input geometry;
  - ``minimized``: coordinates and energy at RDKit's minimum from the input geometry.

``estimated`` follows RDKit's own lookup (``Code/ForceField/MMFF/Params.h`` and
``MMFFMolProperties::get*Params`` in ``AtomTyper.cpp`` at the pinned commit): bonds by exact
type key, angles and torsions through the MMFFDEF equivalence levels, stretch-bends by exact key
before the MMFFDFSB row defaults. The keys are read from ``src/molecule/mmff/data/*.par``; for
each tabulated term the generator checks that RDKit's values equal the table row it found.

Usage (repo root): node .litclaude/tmp/p3i.mjs rdkit tools/golden/make_golden_mmff.py [--out DIR]
"""
from __future__ import annotations

import argparse
import hashlib
import json
from itertools import combinations
from pathlib import Path

import rdkit
from rdkit import Chem
from rdkit.Chem import AllChem

ROOT = Path(__file__).resolve().parents[2]
DATA = ROOT / "src/molecule/mmff/data"
SEED = 7
NONBONDED_THRESH = 100.0
FRAGMENT_GAP = 4.0
DIELECTRIC = 1.0
VARIANTS = ("MMFF94", "MMFF94s")
TERMS = ("Bond", "Angle", "StretchBend", "Oop", "Torsion", "VdW", "Ele")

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
    ("PH3", "P"),
    ("CH3I", "CI"),
    ("H2O", "O"),
    ("NH3", "N"),
    ("pyridine", "c1ccncc1"),
    ("DMSO", "CS(C)=O"),
    ("furan", "c1ccoc1"),
    ("formamide", "NC=O"),
    ("aniline", "Nc1ccccc1"),
    ("acetic_acid", "CC(=O)O"),
    ("methylamine", "CN"),
    # Charged, hypervalent, cage and small-ring cases: the rules for ions, nitro, N-oxide and
    # sulfonyl groups, the shared charge of carboxylate and amidinium, rings that need
    # symmetrisation, and the 3- and 4-ring angle and stretch-bend types.
    ("nitromethane", "C[N+](=O)[O-]"),
    ("acetate", "CC(=O)[O-]"),
    ("methylammonium", "C[NH3+]"),
    ("imidazole", "c1cnc[nH]1"),
    ("imidazolium", "c1c[nH+]c[nH]1"),
    ("pyrrole", "c1cc[nH]c1"),
    ("pyridine_N_oxide", "[O-][n+]1ccccc1"),
    ("dimethyl_sulfone", "CS(C)(=O)=O"),
    ("methanesulfonamide", "CS(N)(=O)=O"),
    ("guanidinium", "NC(=[NH2+])N"),
    ("naphthalene", "c1ccc2ccccc2c1"),
    ("bicyclooctane", "C1CC2CCC1CC2"),
    ("cyclopropane", "C1CC1"),
    ("oxirane", "C1CO1"),
    ("cyclobutane", "C1CCC1"),
    # Plan P3-J: silicon (type 19) and the ions MMFF94 defines (types 87-99). An ion is a fragment
    # of its own; like RDKit's default, no term crosses fragments, so an ion has types and charges
    # but no energy.
    ("TMS", "C[Si](C)(C)C"),
    ("silane", "[SiH4]"),
    ("trimethylsilanol", "C[Si](C)(C)O"),
    ("hexamethyldisiloxane", "C[Si](C)(C)O[Si](C)(C)C"),
    ("SiF4", "F[Si](F)(F)F"),
    ("phenylsilane", "c1ccccc1[SiH3]"),
    ("NaCl", "[Na+].[Cl-]"),
    ("LiF", "[Li+].[F-]"),
    ("KBr", "[K+].[Br-]"),
    ("MgCl2", "[Mg+2].[Cl-].[Cl-]"),
    ("Ca_water", "[Ca+2].O.O"),
    ("Zn_water", "[Zn+2].O.O"),
    ("Fe2_water", "[Fe+2].O"),
    ("Fe3_water", "[Fe+3].O"),
    ("Cu1_water", "[Cu+].O"),
    ("Cu2_water", "[Cu+2].O"),
    ("sodium_acetate", "CC(=O)[O-].[Na+]"),
]


def rows(name: str) -> list[list[str]]:
    """The data rows of a .par table (comment lines start with '*'; the angle table ends 'EOS')."""
    out = []
    for line in (DATA / name).read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("*") or line.startswith("$") or line.strip() == "EOS":
            continue
        out.append(line.split())
    return out


def load_tables() -> dict:
    eq = {}
    for r in rows("mmffdef.par"):
        t = int(r[1])
        eq.setdefault(t, [int(x) for x in r[2:6]])
    bond = {(int(r[0]), int(r[1]), int(r[2])): (float(r[3]), float(r[4])) for r in rows("mmffbond.par")}
    angle = {(int(r[0]), int(r[1]), int(r[2]), int(r[3])): (float(r[4]), float(r[5])) for r in rows("mmffang.par")}
    stbn = {(int(r[0]), int(r[1]), int(r[2]), int(r[3])): (float(r[4]), float(r[5])) for r in rows("mmffstbn.par")}
    tor = {}
    for variant, file in (("MMFF94", "mmfftor.par"), ("MMFF94s", "mmffstor.par")):
        tor[variant] = {(int(r[0]), int(r[1]), int(r[2]), int(r[3]), int(r[4])): tuple(float(x) for x in r[5:8])
                        for r in rows(file)}
    return {"eq": eq, "bond": bond, "angle": angle, "stbn": stbn, "tor": tor}


def bond_found(t, bt, i, j):
    return t["bond"].get((bt, min(i, j), max(i, j)))


def angle_found(t, at, i, j, k):
    for it in range(4):
        a, c = t["eq"][i][it], t["eq"][k][it]
        row = t["angle"].get((at, min(a, c), j, max(a, c)))
        if row is not None:
            return row
    return None


def stbn_found(t, sbt, i, j, k):
    return t["stbn"].get((sbt, min(i, k), j, max(i, k)))


def torsion_found(t, variant, tt, i, j, k, l):
    for it in range(4):
        iw, lw = {1: (1, 3), 2: (3, 1)}.get(it, (it, it))
        a, b, c, d = t["eq"][i][iw], j, k, t["eq"][l][lw]
        if b > c:
            a, b, c, d = d, c, b, a
        elif b == c and a > d:
            a, d = d, a
        row = t["tor"][variant].get((tt, a, b, c, d))
        if row is not None:
            return row
    return None


def close(a, b) -> bool:
    return all(abs(x - y) <= 1e-9 for x, y in zip(a, b))


def props_for(mol, variant, only=None):
    p = AllChem.MMFFGetMoleculeProperties(mol, mmffVariant=variant)
    p.SetMMFFDielectricConstant(DIELECTRIC)
    if only is not None:
        for term in TERMS:
            getattr(p, f"SetMMFF{term}Term")(term == only)
    return p


def field(mol, props):
    return AllChem.MMFFGetMoleculeForceField(mol, props, nonBondedThresh=NONBONDED_THRESH,
                                             ignoreInterfragInteractions=True)


def variant_data(name: str, mol, variant: str, t: dict, dist) -> dict:
    n = mol.GetNumAtoms()
    p = props_for(mol, variant)
    types = [p.GetMMFFAtomType(i) for i in range(n)]
    nbrs = [sorted(x.GetIdx() for x in a.GetNeighbors()) for a in mol.GetAtoms()]

    bonds = []
    for b in mol.GetBonds():
        a, c = b.GetBeginAtomIdx(), b.GetEndAtomIdx()
        bt, kb, r0 = p.GetMMFFBondStretchParams(mol, a, c)
        row = bond_found(t, bt, types[a], types[c])
        if row is not None and not close(row, (kb, r0)):
            raise RuntimeError(f"{name} {variant}: bond {a}-{c} table {row} vs RDKit {(kb, r0)}")
        bonds.append([a, c, bt, kb, r0, row is None])

    angles, stbns = [], []
    for j in range(n):
        for i, k in combinations(nbrs[j], 2):
            r = p.GetMMFFAngleBendParams(mol, i, j, k)
            if r is None:
                continue
            at, ka, theta0 = r
            row = angle_found(t, at, types[i], types[j], types[k])
            est = row is None or row[0] == 0.0
            if not est and not close(row, (ka, theta0)):
                raise RuntimeError(f"{name} {variant}: angle {i}-{j}-{k} table {row} vs RDKit {(ka, theta0)}")
            angles.append([i, j, k, at, ka, theta0, est])
            s = p.GetMMFFStretchBendParams(mol, i, j, k)
            if s is not None:
                sbt, kij, kkj = s
                srow = stbn_found(t, sbt, types[i], types[j], types[k])
                if srow is not None and not (close(srow, (kij, kkj)) or close(srow, (kkj, kij))):
                    raise RuntimeError(f"{name} {variant}: stbn {i}-{j}-{k} table {srow} vs RDKit {(kij, kkj)}")
                stbns.append([i, j, k, sbt, kij, kkj, srow is None])

    torsions = []
    for b in mol.GetBonds():
        j, k = b.GetBeginAtomIdx(), b.GetEndAtomIdx()
        for i in nbrs[j]:
            if i == k:
                continue
            for l in nbrs[k]:
                if l in (j, i):
                    continue
                r = p.GetMMFFTorsionParams(mol, i, j, k, l)
                if r is None:
                    continue
                tt, v1, v2, v3 = r
                row = torsion_found(t, variant, tt, types[i], types[j], types[k], types[l])
                if row is not None and not close(row, (v1, v2, v3)):
                    raise RuntimeError(f"{name} {variant}: torsion {i}-{j}-{k}-{l} table {row} vs RDKit {(v1, v2, v3)}")
                torsions.append([i, j, k, l, tt, v1, v2, v3, row is None])

    oops = []
    for j in range(n):
        if len(nbrs[j]) != 3:
            continue
        i, k, l = nbrs[j]
        for a, c, d in ((i, k, l), (i, l, k), (k, l, i)):
            koop = p.GetMMFFOopBendParams(mol, a, j, c, d)
            if koop is not None:
                oops.append([a, j, c, d, koop])

    vdw = []
    for a, b in combinations(range(n), 2):
        # Atoms of two fragments are 1e8 apart in RDKit's distance matrix; they have no pair.
        if 3 <= dist[a][b] < 1e6:
            _, _, rstar, eps = p.GetMMFFVdWParams(a, b)
            vdw.append([a, b, rstar, eps])

    term_energy = {}
    for term in TERMS:
        term_energy[term] = field(mol, props_for(mol, variant, only=term)).CalcEnergy()

    ff = field(mol, p)
    energy = ff.CalcEnergy()
    gradient = list(ff.CalcGrad())
    for _ in range(50):
        if ff.Minimize(maxIts=100000, forceTol=1e-9, energyTol=1e-14) == 0:
            break
    else:
        raise RuntimeError(f"{name} {variant}: minimization did not converge")
    pos = ff.Positions()
    minimized = {"xyz": [[pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]] for i in range(n)],
                 "energy": ff.CalcEnergy()}

    return {
        "types": types,
        "formal_charges": [p.GetMMFFFormalCharge(i) for i in range(n)],
        "partial_charges": [p.GetMMFFPartialCharge(i) for i in range(n)],
        "terms": {"bond": bonds, "angle": angles, "stretch_bend": stbns, "torsion": torsions,
                  "oop": oops, "vdw": vdw},
        "term_energy": term_energy,
        "energy": energy,
        "gradient": gradient,
        "minimized": minimized,
    }


def build(name: str, smiles: str, t: dict) -> dict:
    mol = Chem.AddHs(Chem.MolFromSmiles(smiles))
    if AllChem.EmbedMolecule(mol, randomSeed=SEED) != 0:
        raise RuntimeError(f"{name}: embedding failed")
    if not AllChem.MMFFHasAllMoleculeParams(mol):
        raise RuntimeError(f"{name}: RDKit has no MMFF parameters")
    conf = mol.GetConformer()
    # RDKit embeds every fragment about the origin; fragment k moves FRAGMENT_GAP * k along x.
    for k, frag in enumerate(Chem.GetMolFrags(mol)):
        for i in frag:
            p = conf.GetAtomPosition(i)
            conf.SetAtomPosition(i, (p.x + FRAGMENT_GAP * k, p.y, p.z))
    n = mol.GetNumAtoms()
    xyz = [[float(c) for c in conf.GetAtomPosition(i)] for i in range(n)]
    kek = Chem.Mol(mol)
    Chem.Kekulize(kek, clearAromaticFlags=True)
    bonds = [[b.GetBeginAtomIdx(), b.GetEndAtomIdx(), int(b.GetBondTypeAsDouble())] for b in kek.GetBonds()]
    aromatic = [[b.GetBeginAtomIdx(), b.GetEndAtomIdx()] for b in mol.GetBonds() if b.GetIsAromatic()]
    charges = [a.GetFormalCharge() for a in mol.GetAtoms()]
    dist = Chem.GetDistanceMatrix(mol)
    data = {
        "name": name,
        "smiles": smiles,
        "rdkit": rdkit.__version__,
        "settings": {"seed": SEED, "nonBondedThresh": NONBONDED_THRESH, "dielectric": DIELECTRIC,
                     "dielectricModel": "constant", "ignoreInterfragInteractions": True},
        "elements": [a.GetSymbol() for a in mol.GetAtoms()],
        "xyz": xyz,
        "bonds": bonds,
        "aromatic": aromatic,
        # Each variant gets its own copy: RDKit's force field holds the conformer by reference,
        # so minimizing one variant would otherwise move the input geometry of the next.
        "variants": {v: variant_data(name, Chem.Mol(mol), v, t, dist) for v in VARIANTS},
    }
    if any(charges):
        data["charges"] = charges
    return data


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(ROOT / "fixtures/golden/mmff"))
    out = Path(ap.parse_args().out)
    out.mkdir(parents=True, exist_ok=True)
    t = load_tables()
    digests = {}
    for name, smiles in MOLECULES:
        data = build(name, smiles, t)
        path = out / f"{name}.json"
        path.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
        digests[f"fixtures/golden/mmff/{name}.json"] = hashlib.sha256(path.read_bytes()).hexdigest()
        v = data["variants"]["MMFF94"]
        est = sum(1 for kind in ("bond", "angle", "stretch_bend", "torsion") for term in v["terms"][kind] if term[-1])
        print(name, len(data["elements"]), "atoms", v["types"][:4], f"estimated {est}",
              f"E {v['energy']:.4f} -> {v['minimized']['energy']:.6f}")
    manifest = {"generator": "tools/golden/make_golden_mmff.py", "rdkit": rdkit.__version__,
                "sha256": dict(sorted(digests.items()))}
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
