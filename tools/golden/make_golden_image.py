# SPDX-License-Identifier: Apache-2.0
"""Golden data for the image readers and the 2D integration (P2-3 tasks 1 and 2).

Part 1 (``readers``) writes fixtures/golden/image/readers.json:

- ``tif``: for each RA image, the pixel sum and a few pixels from GSAS-II ``GetTifData`` (which
  truncates this detector's floats to int32) and from the library reader (float).
- ``imctrl``: the dictionary GSAS-II ``LoadControls`` builds from each .imctrl file.
- ``bmp``: the number of black (excluded) pixels of each mask.

The images, controls and masks are read from the local RA folder and stay there.

Part 2 (``integrate``) runs ``G2Image.Integrate`` and writes 2theta, I for each output azimuth:

- ``syn_tilt`` and ``syn_sectors``: a 512 x 512 image drawn here (rings at known 2theta on a tilted
  detector, Poisson noise, a mask), committed with its results in fixtures/golden/image/.
- ``ra01_ch4`` and ``ra06_ch4_mcp``: lab images. Their integrated patterns are measured data, so they go
  to .litclaude/local-data/image/ (git-ignored); cases.json keeps the controls and the pattern hash.

Usage (repo root): conda run -n gsas2-golden python tools/golden/make_golden_image.py [readers] [integrate]
"""
from __future__ import annotations

import hashlib
import json
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from g2env import G2sc, GSASIIpath  # noqa: E402

sys.path.insert(0, str(Path(GSASIIpath.__file__).parent))
from GSASII import GSASIIfiles as G2fil  # noqa: E402
from GSASII import GSASIIimage as G2img  # noqa: E402
from GSASII import GSASIIpwd as G2pwd  # noqa: E402
from GSASII.imports import G2img_1TIF  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "fixtures/golden/image"
RA = ROOT / "2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples"
LOCAL = ROOT / ".litclaude/local-data/image"
SPOTS = ((0, 0), (1440, 1440), (2336, 1441), (100, 2700), (2879, 2879))


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read_tif(path: Path) -> dict:
    """Pixels are indexed [row, column]."""
    _, _, npix, ints = G2img_1TIF.GetTifData(str(path))
    with Image.open(path) as im:
        raw = np.asarray(im)
    assert npix == raw.size and ints.shape == raw.shape
    return {
        "shape": list(raw.shape),
        "dtype": str(raw.dtype),
        "sum_getifdata": int(ints.astype(np.int64).sum()),
        "sum_library": float(raw.astype(np.float64).sum()),
        "non_integer_pixels": int(np.count_nonzero(raw != np.trunc(raw))),
        "negative_pixels": int(np.count_nonzero(raw < 0)),
        "max": float(raw.max()),
        "spots": [[r, c, int(ints[r, c]), float(raw[r, c])] for r, c in SPOTS],
    }


def read_controls(path: Path) -> dict:
    data: dict = {}
    G2fil.LoadControls(path.read_text(encoding="utf-8").splitlines(keepends=True), data)
    return data


def read_mask(path: Path) -> dict:
    with Image.open(path) as im:
        rgb = np.asarray(im.convert("RGB"))
    black = np.all(rgb == 0, axis=2)
    assert np.all(black | np.all(rgb == 255, axis=2)), path
    rows, cols = np.nonzero(black)
    return {"shape": list(black.shape), "excluded": int(black.sum()),
            "row_sum": int(rows.sum()), "column_sum": int(cols.sum())}


def readers() -> int:
    if not RA.is_dir():
        print(f"skipped: {RA} not present")
        return 1
    rel = lambda p: str(p.relative_to(ROOT))  # noqa: E731
    out = {
        "generator": "tools/golden/make_golden_image.py",
        "gsas2": {"version": GSASIIpath.GetVersionNumber()},
        "tif": {rel(p): read_tif(p) for p in sorted(RA.glob("**/*.tif"))},
        "imctrl": {rel(p): read_controls(p) for p in sorted(RA.glob("**/*.imctrl"))},
        "bmp": {rel(p): read_mask(p) for p in sorted(RA.glob("**/*.bmp"))},
    }
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "readers.json").write_text(json.dumps(out, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for p, t in out["tif"].items():
        print(Path(p).name, t["dtype"], t["sum_getifdata"], t["sum_library"], "non-integer", t["non_integer_pixels"],
              "negative", t["negative_pixels"], "max", t["max"])
    print(f"READERS_WRITTEN tif {len(out['tif'])} imctrl {len(out['imctrl'])} bmp {len(out['bmp'])}")
    return 0


def integrate_image(tif: Path, controls: dict, mask: np.ndarray, tmp: Path) -> list:
    """2theta (lower bin edges) and one intensity array per output azimuth, from G2Image.Integrate."""
    proj = G2sc.G2Project(newgpx=str(tmp / "image.gpx"))
    image = proj.add_image(str(tif), fmthint="Standard TIF")[0]
    rows, cols = mask.shape
    image.setControls({**controls, "size": [cols, rows]})
    image.getMasks()["SpotMask"]["spotMask"] = mask.copy()  # the integration ORs thresholds into it
    hists = image.Integrate()
    return [np.asarray(hists[0].getdata("x"))] + [np.asarray(h.getdata("yobs")) for h in hists]


def write_pattern(path: Path, cols: list) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    head = "two_theta," + ",".join(f"i{k}" for k in range(len(cols) - 1))
    rows = [",".join(f"{v:.9g}" for v in r) for r in zip(*cols)]
    path.write_text("\n".join([head] + rows) + "\n", encoding="utf-8")


RINGS = ((6.0, 400.0), (9.5, 900.0), (14.2, 250.0), (18.0, 600.0), (23.7, 350.0))
SYN = {"type": "PWDR", "wavelength": 0.65, "distance": 150.0, "center": [49.3, 55.7], "tilt": 4.0, "rotation": -37.0,
       "azmthOff": 5.0, "DetDepth": 0.02, "det2theta": 0.0, "PolaVal": [0.95, False], "Oblique": [0.5, True],
       "SampleAbs": [0.0, False], "Flat Bkg": 2.0, "IOtth": [3.0, 26.0], "outChannels": 2302, "LRazimuth": [0.0, 360.0],
       "outAzimuths": 1, "fullIntegrate": True, "binType": "2-theta", "pixelSize": [200.0, 200.0]}
SECTORS = {"det2theta": 8.0, "LRazimuth": [30.0, 390.0], "outAzimuths": 3, "fullIntegrate": False, "outChannels": 800,
           "Oblique": [0.5, False], "Flat Bkg": 0.0}


def synthetic() -> tuple[np.ndarray, np.ndarray]:
    n = 512
    ta = G2img.Make2ThetaAzimuthMap({**SYN, "size": [n, n]}, (0, n), (0, n))
    y = np.full((n, n), 25.0)
    for centre, height in RINGS:
        y += height * np.exp(-0.5 * ((ta[0] - centre) / 0.06) ** 2)
    obliq = G2pwd.Oblique(SYN["Oblique"][0], ta[0])
    y = y * ta[3] / (ta[2] / 0.0225) * obliq + SYN["Flat Bkg"]
    image = np.random.default_rng(20261125).poisson(y).astype("<u2")
    mask = np.zeros((n, n), bool)
    rows, cols = np.mgrid[0:n, 0:n]
    mask[(rows - 278) ** 2 + (cols - 246) ** 2 < 60 ** 2] = True
    mask[300:512, 100:112] = True
    return image, mask


def integrate() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    cases = {}
    image, mask = synthetic()
    Image.fromarray(image).save(OUT / "syn.tif")
    Image.fromarray(~mask).save(OUT / "syn_mask.bmp")
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        for name, extra in (("syn_tilt", {}), ("syn_sectors", SECTORS)):
            controls = {**SYN, **extra}
            cols = integrate_image(OUT / "syn.tif", controls, mask, tmp)
            write_pattern(OUT / f"{name}.csv", cols)
            cases[name] = {"image": "fixtures/golden/image/syn.tif", "mask": "fixtures/golden/image/syn_mask.bmp",
                           "controls": controls, "pattern": f"fixtures/golden/image/{name}.csv", "rings": RINGS}
        for name, folder, ctrl, bmp in (
            ("ra01_ch4", "01_CH4", "_references/20250321/calibration/20250321.imctrl",
             "_references/20250321/calibration/user_provided_mask.bmp"),
            ("ra06_ch4_mcp", "06_CH4_MCP_noIRF", "06_CH4_MCP_noIRF/calibration/from_setupinfo.imctrl",
             "06_CH4_MCP_noIRF/calibration/mask.bmp"),
        ):
            spec_path = RA / folder / "2D/analysis.json"
            if not spec_path.is_file():
                print(f"skipped: {spec_path} not present")
                continue
            spec = json.loads(spec_path.read_text(encoding="utf-8"))["input"]
            tif = (spec_path.parent / spec["path"]).resolve()
            # LoadControls keeps the quotes of 06's type:'PWDR', which Integrate cannot use
            extra = {"type": "PWDR", "IOtth": [float(v) for v in spec["two_theta"]], "outChannels": spec["bins"], "outAzimuths": 1,
                     "LRazimuth": [0.0, 360.0], "fullIntegrate": True, "pixelSize": spec["pixel_size_um"],
                     "det2theta": 0.0}
            controls = {**read_controls(RA / ctrl), **extra}
            with Image.open(RA / bmp) as im:
                black = np.all(np.asarray(im.convert("RGB")) == 0, axis=2)
            cols = integrate_image(tif, controls, black, tmp)
            path = LOCAL / f"{name}.csv"
            write_pattern(path, cols)
            rel = lambda p: str(p.relative_to(ROOT))  # noqa: E731
            cases[name] = {"image": rel(tif), "mask": rel(RA / bmp), "imctrl": rel(RA / ctrl), "extra": extra,
                           "pattern": rel(path), "local_only": True, "points": len(cols[0]), "pattern_sha256": sha256(path)}
            npz = np.load(spec_path.parent / "expected/pattern.npz", allow_pickle=False)
            print(name, "RA pattern.npz (normalised, dynamic mask; reference only):", {k: npz[k].shape for k in npz.files})
    out = {"generator": "tools/golden/make_golden_image.py", "gsas2": {"version": GSASIIpath.GetVersionNumber()},
           "cases": cases,
           "sha256": {str(p.relative_to(ROOT)): sha256(p) for p in sorted(OUT.glob("syn*"))}}
    (OUT / "cases.json").write_text(json.dumps(out, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    print("INTEGRATE_WRITTEN", *cases)
    return 0


def main() -> int:
    parts = sys.argv[1:] or ["readers", "integrate"]
    return max({"readers": readers, "integrate": integrate}[p]() for p in parts)


if __name__ == "__main__":
    raise SystemExit(main())
