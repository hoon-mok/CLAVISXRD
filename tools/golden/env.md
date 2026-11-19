# GSAS-II golden-data environment

Golden fixtures in `fixtures/golden/` are produced with upstream GSAS-II, never with the
patched runtime bundled in Rietveld_Automation.

- Conda env: `gsas2-golden` (`/Users/woojin/anaconda3/envs/gsas2-golden`), conda-forge only.
- Python 3.12, numpy 2.5.5, scipy 1.18.1, conda-forge gfortran 15.3.0 and clang (`compilers`).
- GSAS-II: version 5.10.3, git `e75dbcf7c631478ae7af11efe6d15904e2606db7`, tag 5848, built from
  `GSAS-II-main.zip` (in `2026-11-08_PXRD-GSAS-EXPANSION/02_Reference-source-code/02_gsas-ii-scripts/`)
  unpacked into `tools/golden/.gsas2-src/` (git-ignored).
- Build route: source build with meson-python (`pip install . --no-build-isolation --no-deps`),
  with `FC`/`CC` pointed at the env's `arm64-apple-darwin20.0.0-gfortran` / `-clang` and `SDKROOT`
  from `xcrun --show-sdk-path`. Without those exports meson picks a Homebrew gfortran and fails.
- Import through `tools/golden/g2env.py`, which stubs GSAS-II's personal config loading.
- First import creates an empty `~/.GSASII/` directory (GSAS-II default behaviour).

Check: `conda run -n gsas2-golden python tools/golden/smoke.py` simulates the PbSO4 test input
shipped with the source and prints a nonzero `max_ycalc`.
