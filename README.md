# CLAVISXRD

CLAVISXRD shows simulated powder X-ray diffraction (PXRD) patterns of clathrate hydrates in the browser, overlaid on your own measured pattern. It is the PXRD companion to ClavisCage.

You load a `.xy`, `.xye` or `.dat` file and switch on the sI-CH4, sII-THF, sH-Xe+neohexane or ice Ih reference patterns. You can then adjust each reference's lattice parameter and a global zero shift to see whether, and where, the phases are present. The page does no fitting. Each reference is scaled to your pattern's maximum for display only.

Other details of the page:
- The x axis switches between 2θ and Q. For Kα1+Kα2, Q and the tick marks use Kα1.
- A σ band is drawn when the file has a third column.
- For hexagonal references, the lattice slider scales a and c together.
- Plain `.txt` and `.csv` files with the same columns are also accepted.

**Privacy:** the page runs entirely in your browser. Your file is read with the File API and is never uploaded. The page's Content-Security-Policy allows no third-party requests.

## How the patterns are calculated

A Rust crate (`src/`, compiled to WebAssembly) builds each pattern in these steps:

- **Reflections:** from the reference CIF's cell and symmetry operators.
- **Structure factors:** Cromer–Mann form factors plus f′/f″ by the Cromer–Liberman method, at the chosen wavelength.
- **Intensity corrections:** multiplicity, Lorentz and polarisation.
- **Peak shape:** a Thompson–Cox–Hastings pseudo-Voigt with Finger–Cox–Jephcoat axial-divergence asymmetry, with Cu Kα1 or Kα1+Kα2 or any custom wavelength.

All of these follow the conventions of GSAS-II 5.10.3, so the numbers match GSAS-II. They are tested against it rather than just resembling it.

**Reference structures (guests included):** these are the refined models from the Rietveld_Automation examples (`1D/expected/final.gpx`), exported to CIF by `tools/golden/make_golden.py`:

- sI: CH4 in the small and large cages
- sII: THF in the large cage
- sH: Xe plus neohexane
- ice Ih

The instrument profile is a fixed synthetic one (U, V, W = 2, −2, 5; X, Y, Z = 0, 8, 0; SH/L = 0.002; polarisation 0.99). Sample broadening uses the GSAS-II defaults (1 µm size, 1000 microstrain).

## Agreement with GSAS-II (T3)

`tools/golden/make_golden.py` runs GSAS-II 5.10.3 (git e75dbcf) in a conda environment and writes the answer key in `fixtures/golden/`. `cargo test` compares against it:

- the hkl set and multiplicities: identical in every case
- d-spacing: within 1e-5 relative error (actual ≤ 4.5e-10)
- |F|² and Icorr: within 1e-3 relative error for every reflection with I/Imax ≥ 1e-4 (actual ≤ 4.6e-10)
- the full pattern: Rwp ≤ 1 % at the same absolute scale

| case | Rwp vs GSAS-II (%) |
|---|---|
| sI-CH4, Cu Kα1 | 0.0049 |
| sI-CH4, 0.65303 Å | 0.0106 |
| sI-CH4, Cu Kα1+Kα2 | 0.0045 |
| Ih, Cu Kα1 | 0.0032 |
| Ih, 0.65303 Å | 0.0101 |
| sII-THF, Cu Kα1 | 0.0067 |
| sII-THF, 0.65303 Å | 0.0248 |
| sH-Xe-NH, Cu Kα1 | 0.0076 |
| sH-Xe-NH, 0.65303 Å | 0.0147 |

Removing the CH4 guests from sI makes the |F|² comparison fail by a factor of about 20, so the guests really are part of the check. Single FCJ peaks agree with GSAS-II's Fortran routine to about 1e-4 of peak height. The remaining difference comes from GSAS-II's single-precision quadrature.

## Build and run

You need Rust with the `wasm32-unknown-unknown` target, wasm-pack and Node.js 20 or later.

```sh
cargo test                                   # engine + golden tests
wasm-pack build --target web --release --out-dir web/pkg
node tools/wasm_smoke.mjs                    # prints "OK 4 references"
cd web && npm ci && npm test && npm run build
npx vite preview --host 127.0.0.1 --port 4317
```

There is no `npm run dev`. The page's Content-Security-Policy blocks the `<style>` tags that Vite's dev server injects, so use the built page.

`expdata::tests::reads_ra_examples` reads three measured patterns from the local Rietveld_Automation examples in the git-ignored `2026-11-08_PXRD-GSAS-EXPANSION/` folder, so on a fresh clone that one test fails until the folder is present.

The golden fixtures are checked in. To regenerate them, you need a GSAS-II 5.10.3 build (see `tools/golden/env.md`) and these commands:

```sh
python tools/golden/make_golden.py
python tools/golden/make_fcj_fixture.py
python tools/golden/gen_scatter_data.py
python3 tools/golden/check_fixtures.py
```

## References

- B. H. Toby & R. B. Von Dreele (2013), GSAS-II: the genesis of a modern open-source all purpose crystallography software package, *J. Appl. Cryst.* 46, 544–549. doi:10.1107/S0021889813003531
- D. T. Cromer & D. Liberman (1981), Anomalous dispersion calculations near to and on the long-wavelength side of an absorption edge, *Acta Cryst.* A37, 267–268. doi:10.1107/S0567739481000600
- P. Thompson, D. E. Cox & J. B. Hastings (1987), Rietveld refinement of Debye–Scherrer synchrotron X-ray data from Al2O3, *J. Appl. Cryst.* 20, 79–83. doi:10.1107/S0021889887087090
- L. W. Finger, D. E. Cox & A. P. Jephcoat (1994), A correction for powder diffraction peak asymmetry due to axial divergence, *J. Appl. Cryst.* 27, 892–900. doi:10.1107/S0021889894004218
- *International Tables for Crystallography* Vol. C, Table 6.1.1.4: X-ray form-factor coefficients, as tabulated in GSAS-II.

## Licence

Apache-2.0 (see `LICENSE`). Ported GSAS-II code and generated GSAS-II data carry the GSAS-II notice. That notice and the provenance of each file are in `NOTICE`.
