# SPDX-License-Identifier: Apache-2.0
"""Export bundles rebuilt in GSAS-II (P2-3 task 6).

For each case: export a bundle with the CLAVISXRD library (`examples/bundle.rs`), run its
``make_gpx.py`` in a fresh process, evaluate the ``.gpx`` in GSAS-II with ``max cyc = 0`` and compare
Rwp with CLAVISXRD's on the same project. The ``.gpx`` is then read back and must hold the project.
Cases on local data are skipped when it is absent.

Usage (repo root): conda run -n gsas2-golden python tools/golden/check_bundle.py
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc  # noqa: E402
from GSASII import GSASIIstrIO as G2stIO  # noqa: E402
from make_golden_refine import ROOT, add_pseudo_atoms  # noqa: E402

GOLDEN = ROOT / "fixtures/golden"
RWP_PP = 0.1
TOL = 1e-9
EXE = ROOT / "target/release/examples/bundle"


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def with_points(project: dict) -> dict | None:
    """The project with its pattern inside, weighted as the golden generators do."""
    ref = project["histogram"]["data"]
    path = ROOT / ref["path"]
    if not path.is_file():
        print(f"skipped: {ref['path']} not present")
        return None
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            rows.append([float(v) for v in re.split(r"[,\s]+", line.strip())])
        except ValueError:
            continue
    cols = np.array([[r[c - 1] for c in ref["columns"]] for r in rows])
    cols = cols[(cols[:, 0] >= ref["two_theta"][0]) & (cols[:, 0] <= ref["two_theta"][1])]
    x, y = cols[:, 0], cols[:, 1]
    sigma = np.sqrt(np.maximum(y, 1.0)) if ref["weight_mode"] == "poisson" else cols[:, 2]
    ref["points"] = {"two_theta": x.tolist(), "intensity": y.tolist(), "sigma": sigma.tolist()}
    return project


def refined(case: str) -> dict | None:
    """The last state of a refinement golden with its constraints and last vary list."""
    folder = GOLDEN / "refine" / case
    start, final = load(folder / "start.json"), load(folder / "final.json")
    vary = [re.sub(r"::d(A[xyz]):", r"::\1:", n) for n in load(folder / "stages.json")[-1]["vary"]]
    return with_points({"schema": start["schema"], "name": case, "histogram": final["histogram"], "phases": final["phases"],
                        "cages": start["cages"], "constraints": start["constraints"],
                        "refine": [n for n in vary if not n.startswith("::")]})


def tof_fit() -> dict | None:
    start = load(GOLDEN / "tof/fit/start.json")
    return with_points({k: start[k] for k in ("schema", "name", "histogram", "phases")} | {"refine": [":0:difC", ":0:Scale", "0::A0"]})


def read(path: Path, tmp: Path) -> dict:
    out = tmp / "read.json"
    subprocess.run([str(EXE), "read", str(path), str(out)], check=True)
    return load(out)


def from_gpx(path: Path, tmp: Path) -> dict | None:
    if not path.is_file():
        print(f"skipped: {path.relative_to(ROOT)} not present")
        return None
    return read(path, tmp)


def with_one_occupancy(tmp: Path) -> dict:
    """The body with one occupancy for all its atoms and none refined, so that GSAS-II can hold it."""
    project = read(GOLDEN / "gpx/syn.gpx", tmp)
    ph = project["phases"][0]
    names = []
    for i, a in enumerate(ph["atoms"]):
        if a["label"] in ph["bodies"][0]["atoms"]:
            a["occ"] = 0.4
            names.append(f"0::Afrac:{i}")
    project["refine"] = [n for n in project["refine"] if n not in names]
    project["constraints"] = [c for c in project["constraints"] if not set(names) & set(c["vars"])]
    return project


def with_turned_body(tmp: Path) -> dict:
    """The body turned by a rotation vector."""
    project = with_one_occupancy(tmp)
    body = project["phases"][0]["bodies"][0]
    body["rotation"] = [12.0, -7.0, 33.0]
    body["xyz"] = [[v + 0.01 * i for v in x] for i, x in enumerate(body["xyz"])]
    return project


def with_plain_body(tmp: Path) -> dict:
    """The body with the identity quaternion, which GSAS-II cannot place."""
    project = with_one_occupancy(tmp)
    project["phases"][0]["bodies"][0]["orient"] = [1.0, 0.0, 0.0, 0.0]
    return project


def build(project: dict, folder: Path) -> tuple[subprocess.CompletedProcess, Path]:
    folder.mkdir()
    source = folder.with_suffix(".json")
    source.write_text(json.dumps(project), encoding="utf-8")
    subprocess.run([str(EXE), "export", str(source), str(folder)], check=True)
    with zipfile.ZipFile(folder / "bundle.zip") as z:
        if z.testzip() is not None:
            raise SystemExit("damaged bundle")
        z.extractall(folder)
    # A private home keeps personal GSAS-II settings out.
    home = folder / "home"
    home.mkdir()
    run = subprocess.run([sys.executable, str(folder / "make_gpx.py")], cwd=folder, env={**os.environ, "HOME": str(home)},
                         capture_output=True, text=True)
    return run, folder / "project.gpx"


def our_rwp(folder: Path) -> float:
    rows = np.loadtxt(folder / "fit.csv", delimiter=",", skiprows=1)
    obs, diff, sigma = rows[:, 1], rows[:, 4], rows[:, 5]
    return 100.0 * float(np.sqrt(np.sum((diff / sigma) ** 2) / np.sum((obs / sigma) ** 2)))


def gsas_rwp(path: Path) -> float:
    error = G2stIO.ReadCheckConstraints(str(path))[0]
    if error:
        raise SystemExit(f"{path.parent.name}: {error}")
    proj = G2sc.G2Project(gpxfile=str(path))
    # GSAS-II first makes the values fit the constraints; here they are compared as they are.
    for rows in proj.data["Constraints"]["data"].values():
        if isinstance(rows, list):
            rows.clear()
    proj.data["Controls"]["data"]["max cyc"] = 0
    proj.save(str(path.with_name("evaluated.gpx")))
    proj.refine()
    # A refinement of no cycles stores the calculated pattern but no agreement factors.
    h = G2sc.G2Project(gpxfile=proj.filename).histograms()[0]
    x, y, w, calc = (np.ma.getdata(a) for a in h.data["data"][1][:4])
    lo, hi = h.data["Limits"][1]
    use = (x >= lo) & (x <= hi)
    return 100.0 * float(np.sqrt(np.sum((w * (y - calc) ** 2)[use]) / np.sum((w * y**2)[use])))


def differences(want, got, at: str = "") -> list[str]:
    if isinstance(want, dict):
        return [d for k, v in want.items() for d in differences(v, (got or {}).get(k), f"{at}/{k}")]
    if isinstance(want, list):
        if not isinstance(got, list) or len(want) != len(got):
            return [f"{at}: length"]
        return [d for i, (w, g) in enumerate(zip(want, got)) for d in differences(w, g, f"{at}/{i}")]
    if isinstance(want, (int, float)) and not isinstance(want, bool) and isinstance(got, (int, float)):
        return [] if abs(want - got) <= TOL * max(1.0, abs(want)) else [f"{at}: {got} instead of {want}"]
    return [] if want == got else [f"{at}: {got!r} instead of {want!r}"]


def rebuilt(project: dict, gpx: Path, tmp: Path, notes: str) -> list[str]:
    """What the rebuilt project does not have from the exported one."""
    got = read(gpx, tmp)
    want = json.loads(json.dumps(project))
    want["histogram"].pop("data")
    for ph in want["phases"]:
        ph.pop("framework", None)
        ph["bodies"] = [b for b in ph.get("bodies", []) if f"rigid body {b['name']} left out" not in notes]
        if not ph["bodies"]:
            ph.pop("bodies")
        for a in ph["atoms"]:
            if f"{a['label']} has site multiplicity" in notes:
                a.pop("mult")
        for b in ph.get("bodies", []):
            # A rotated body is stored in another orientation; its atoms show where it is.
            for key in ("rotation", "orient", "xyz", "sym_axis"):
                b.pop(key, None)
    off = differences({k: want[k] for k in ("histogram", "phases")}, got)
    for a, b in zip(want["constraints"], got["constraints"]):
        off += differences(a, b, "/constraints")
    if len(want["constraints"]) != len(got["constraints"]):
        off.append("number of constraints")
    off += [f"refine flag of {n} lost" for n in want.get("refine", [])
            if n not in got["refine"] and "RBRrot" not in n and n not in notes]
    return off


def bad_constraints(tmp: Path) -> int:
    """A constraint on a parameter that is not there stops the driver, which names it."""
    base = read(GOLDEN / "gpx/syn.gpx", tmp)
    for k, name in enumerate(["0::Afrac:999", "7:0:Scale", ":0:difC", "0::RBRrotx:0"]):
        project = json.loads(json.dumps(base))
        project["constraints"] = [{"kind": "equiv", "vars": ["0::Afrac:0", name], "mults": [1.0, 1.0], "total": None}]
        run = build(project, tmp / f"bad{k}")[0]
        text = run.stdout + run.stderr
        if run.returncode == 0 or name not in run.stderr.strip().splitlines()[-1] or "Traceback" in text:
            print(f"BUNDLE_FAIL bad constraint on {name}: exit {run.returncode}\n{text}")
            return 1
        print(f"BUNDLE_REFUSED {run.stderr.strip().splitlines()[-1]}")
    return 0


def main() -> int:
    subprocess.run(["cargo", "build", "--release", "--example", "bundle"], cwd=ROOT, check=True, capture_output=True)
    failed = 0
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t).resolve()
        final = ROOT / "2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples/01_CH4/1D/expected/final.gpx"
        cases = {
            "syn_si_ch4": lambda: refined("syn_si_ch4"),
            "ra01_ch4": lambda: refined("ra01_ch4"),
            "tof_fit": tof_fit,
            "gpx_syn": lambda: from_gpx(GOLDEN / "gpx/syn.gpx", tmp),
            "gpx_syn_body": lambda: with_one_occupancy(tmp),
            "gpx_syn_turned_body": lambda: with_turned_body(tmp),
            "gpx_syn_plain_body": lambda: with_plain_body(tmp),
            "gpx_ra01_final": lambda: from_gpx(final, tmp),
            "tbpb_v2": lambda: refined("tbpb_v2"),
        }
        for case, make in cases.items():
            project = make()
            if project is None:
                continue
            run, gpx = build(project, tmp / case)
            if run.returncode:
                print(f"BUNDLE_FAIL {case}: make_gpx.py exit {run.returncode}\n{run.stdout}{run.stderr}")
                failed += 1
                continue
            if (tmp / case / "pseudo_atoms.json").is_file():
                add_pseudo_atoms()
            ours, gsas = our_rwp(tmp / case), gsas_rwp(gpx)
            exported = load(tmp / case / "project.json")
            off = rebuilt(exported, gpx, tmp, run.stdout)
            if abs(ours - gsas) <= RWP_PP and not off:
                print(f"BUNDLE_OK {case} drwp={ours - gsas:+.4f} (Rwp {ours:.4f}, GSAS-II {gsas:.4f})",
                      *(line for line in run.stdout.splitlines() if line.startswith("note:")), sep="\n  ")
            else:
                failed += 1
                print(f"BUNDLE_FAIL {case} drwp={ours - gsas:+.4f} (Rwp {ours:.4f}, GSAS-II {gsas:.4f})", *off[:20], sep="\n  ")
        failed += bad_constraints(tmp)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
