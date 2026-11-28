# SPDX-License-Identifier: Apache-2.0
"""Check that the golden fixtures are complete and consistent with their manifest.

Usage: python3 tools/golden/check_fixtures.py [--root <dir containing fixtures/>]
Standard library only, so it runs without the GSAS-II environment.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import shlex
from pathlib import Path

REFERENCES = ("sI-CH4", "Ih", "sII-THF", "sH-Xe-NH")
GUEST_BEARING = {"sI-CH4": {"C"}, "sII-THF": {"C"}, "sH-Xe-NH": {"C", "Xe"}}


def cif_sites(path: Path) -> dict[str, float]:
    """label -> occupancy from the _atom_site loop of a GSAS-II exported CIF."""
    lines = path.read_text(encoding="utf-8").splitlines()
    sites: dict[str, float] = {}
    i = 0
    while i < len(lines):
        if lines[i].strip() == "loop_" and i + 1 < len(lines) and lines[i + 1].strip().startswith("_atom_site_"):
            names = []
            i += 1
            while i < len(lines) and lines[i].strip().startswith("_"):
                names.append(lines[i].strip())
                i += 1
            if "_atom_site_label" not in names or "_atom_site_occupancy" not in names:
                continue
            lab, occ = names.index("_atom_site_label"), names.index("_atom_site_occupancy")
            while i < len(lines) and lines[i].strip() and not lines[i].strip().startswith(("loop_", "_", "#")):
                f = shlex.split(lines[i])
                sites[f[lab]] = float(f[occ].split("(")[0])
                i += 1
            continue
        i += 1
    return sites


REFINE_CSV = {"forward.csv": "two_theta,ycalc,ybkg", "forward_final.csv": "two_theta,ycalc,ybkg",
              "data.csv": "two_theta,intensity,sigma"}


def csv_ok(path: Path, header: str) -> bool:
    with open(path, encoding="utf-8") as f:
        rows = list(csv.reader(f))
    return len(rows) >= 2 and ",".join(rows[0]) == header


def check_refine(root: Path, refine: Path, errors: list[str]) -> int:
    """P2-2 refinement goldens: manifest hashes, per-case files, plan floor of 4 RA cases."""
    manifest = refine / "manifest.json"
    if not manifest.is_file():
        errors.append("refine/manifest.json missing")
        return 0
    m = json.loads(manifest.read_text(encoding="utf-8"))
    for rel, digest in m["sha256"].items():
        p = root / rel
        if not p.is_file():
            errors.append(f"missing {rel}")
        elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
            errors.append(f"hash mismatch {rel}")
    for c in m["cases"]:
        folder = refine / c["case"]
        need = ["start.json", "stages.json", "final.json", "forward.csv", "forward_final.csv"]
        if c["case"].startswith("syn_"):
            need.append("data.csv")
        for name in need:
            p = folder / name
            if not p.is_file():
                errors.append(f"refine/{c['case']}: missing {name}")
            elif name in REFINE_CSV and not csv_ok(
                    p, REFINE_CSV[name] if c["case"].startswith("syn_") else REFINE_CSV[name].removesuffix(",ybkg")):
                errors.append(f"refine/{c['case']}: bad or empty {name}")
        if not list(folder.glob("refl_*.csv")):
            errors.append(f"refine/{c['case']}: no refl_<phase>.csv")
        ref = c.get("ra_reference_rwp")
        if ref and c["Rwp"] > 2 * ref:
            errors.append(f"refine/{c['case']}: Rwp {c['Rwp']} above 2 x RA reference {ref}")
        if (folder / "data.csv").is_file() and not c["case"].startswith("syn_"):
            errors.append(f"refine/{c['case']}: measured data must not be committed")
    for c in m.get("blocked", []):
        if (refine / c["case"]).exists():
            errors.append(f"refine/{c['case']}: blocked case still has a folder")
    n_ra = sum(1 for c in m["cases"] if c["case"].startswith("ra"))
    if n_ra < 4:
        errors.append(f"refine: {n_ra} RA cases, plan needs at least 4")
    return len(m["cases"])


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    root = Path(ap.parse_args().root)
    golden, structures = root / "fixtures/golden", root / "fixtures/structures"
    errors: list[str] = []
    manifest_path = golden / "manifest.json"
    if not manifest_path.is_file():
        print("FIXTURES_FAIL manifest.json missing")
        return 1
    m = json.loads(manifest_path.read_text(encoding="utf-8"))

    for ref in REFERENCES:
        if not (structures / f"{ref}.cif").is_file():
            errors.append(f"missing CIF {ref}")
    for rel, digest in m["sha256"].items():
        p = root / rel
        if not p.is_file():
            errors.append(f"missing {rel}")
        elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
            errors.append(f"hash mismatch {rel}")

    n_cases = 0
    for c in m["cases"]:
        for key, header in (("refl_csv", "h,k,l,mult,d,two_theta,fcalc_sq,icorr"), ("pattern_csv", "two_theta,ycalc")):
            p = golden / c[key]
            if not p.is_file():
                errors.append(f"missing {c[key]}")
                continue
            with open(p, encoding="utf-8") as f:
                rows = list(csv.reader(f))
            if not rows or ",".join(rows[0]) != header or len(rows) < 2:
                errors.append(f"bad or empty {c[key]}")
        n_cases += 1
    if n_cases != 9:
        errors.append(f"expected 9 cases, manifest lists {n_cases}")

    for r in m["references"]:
        p = structures / r["cif"]
        if not p.is_file():
            continue
        sites = cif_sites(p)
        types = {s["type"] for s in r["sites"]}
        need = GUEST_BEARING.get(r["reference"], set())
        if not need <= types:
            errors.append(f"{r['reference']}: guest elements {need - types} missing")
        for s in r["sites"]:
            if s["label"] not in sites:
                errors.append(f"{r['reference']}: site {s['label']} missing from CIF")
            elif abs(sites[s["label"]] - s["occ"]) > 5e-4:
                errors.append(f"{r['reference']}: {s['label']} occupancy CIF {sites[s['label']]} vs manifest {s['occ']}")

    md_manifest = golden / "md/manifest.json"
    if not md_manifest.is_file():
        errors.append("md/manifest.json missing")
    else:
        md = json.loads(md_manifest.read_text(encoding="utf-8"))
        for rel, digest in md["sha256"].items():
            p = root / rel
            if not p.is_file():
                errors.append(f"missing {rel}")
            elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
                errors.append(f"hash mismatch {rel}")
        for name, c in md["cases"].items():
            for key in ("refl_csv", "pattern_csv"):
                if not (golden / "md" / c[key]).is_file():
                    errors.append(f"{name}: missing md/{c[key]}")
            n_cases += 1
        if len(md["cases"]) != 2:
            errors.append(f"expected 2 MD cases, md manifest lists {len(md['cases'])}")

    for sub in ("aniso", "neutron", "refs", "tof", "gpx", "md_thermal", "robust", "clathriet"):
        sub_manifest = golden / sub / "manifest.json"
        if not sub_manifest.is_file():
            errors.append(f"{sub}/manifest.json missing")
            continue
        for rel, digest in json.loads(sub_manifest.read_text(encoding="utf-8"))["sha256"].items():
            p = root / rel
            if not p.is_file():
                errors.append(f"missing {rel}")
            elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
                errors.append(f"hash mismatch {rel}")

    for path in sorted((golden / "gpx").glob("*.json")):
        hist = json.loads(path.read_text(encoding="utf-8")).get("histogram")
        if not path.name.startswith(("syn", "manifest")) and hist and {"x", "y", "w"} & set(hist["points"]):
            errors.append(f"gpx/{path.name}: measured data must not be committed")

    for name in ("truth.json", "sample_start.json", "sample_stages.json", "lebail_start.json", "lebail.json",
                 "bkgpeaks.json", "bkgpeaks_forward.csv", "data.csv"):
        if not (golden / "robust" / name).is_file():
            errors.append(f"robust: missing {name}")
    for path in sorted((golden / "clathriet").rglob("*")):
        if path.suffix in (".dat", ".xye", ".xy", ".csv", ".gpx", ".pdb"):
            errors.append(f"clathriet/{path.name}: lab files must stay in .litclaude/local-data")
    for path in sorted((golden / "clathriet").glob("*/start.json")):
        data = json.loads(path.read_text(encoding="utf-8"))["histogram"]["data"]
        if not data["path"].startswith(".litclaude/local-data/"):
            errors.append(f"clathriet/{path.parent.name}: the pattern must stay in .litclaude/local-data")
        n_cases += 1

    n_cases += check_refine(root, golden / "refine", errors)

    image_manifest = golden / "image/cases.json"
    if not image_manifest.is_file():
        errors.append("image/cases.json missing")
    else:
        im = json.loads(image_manifest.read_text(encoding="utf-8"))
        for rel, digest in im["sha256"].items():
            p = root / rel
            if not p.is_file():
                errors.append(f"missing {rel}")
            elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
                errors.append(f"hash mismatch {rel}")
        for name, c in im["cases"].items():
            if c.get("local_only") and not c["pattern"].startswith(".litclaude/local-data/"):
                errors.append(f"image/{name}: a lab pattern must stay in .litclaude/local-data")
            n_cases += 1

    tables_manifest = golden / "tables_manifest.json"
    if not tables_manifest.is_file():
        errors.append("tables_manifest.json missing")
    else:
        for name, digest in json.loads(tables_manifest.read_text(encoding="utf-8"))["sha256"].items():
            p = root / "src/data" / name
            if not p.is_file():
                errors.append(f"missing src/data/{name}")
            elif hashlib.sha256(p.read_bytes()).hexdigest() != digest:
                errors.append(f"hash mismatch src/data/{name} (regenerate with tools/golden/gen_tables.py)")

    if errors:
        for e in errors:
            print("FIXTURES_FAIL", e)
        return 1
    print(f"FIXTURES_OK {n_cases}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
