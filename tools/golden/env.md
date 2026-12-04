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

# RDKit golden-data environment

The UFF fixtures in `fixtures/golden/uff/` come from RDKit, which the molecule builder's force
field is checked against.

- Interpreter: the base anaconda Python, `/Users/woojin/anaconda3/bin/python`.
- RDKit 2026.03.1 (conda-forge). The version is written into every fixture and the manifest.
- Generator: `tools/golden/make_golden_uff.py`. Each molecule is built from SMILES with `AddHs`
  and `EmbedMolecule(randomSeed=7)`; the force field uses `vdwThresh=10.0` and
  `ignoreInterfragInteractions=True`, with no electrostatics, as RDKit's UFF has none.
- RDKit gives no call that returns a UFF type label, so the script derives each label from
  RDKit's typing rules (element, hybridization, aromaticity, bond orders).

- Known RDKit defect: for PH3 the gradient RDKit returns is not the derivative of the energy it
  returns (84 kcal/mol/Å off by central differences at the fixture geometry; CH4, DMSO and EtOH
  agree to 1e-6), apparently in the inversion term about P. RDKit's `Minimize` therefore leaves
  PH3 where it started. The PH3 fixture is checked on types, term parameters and energy only;
  ClavisXRD's gradient is checked against finite differences of its energy for every molecule.

Check: running the generator twice leaves `git diff --exit-code fixtures/golden/uff` clean, and
`python3 tools/golden/check_fixtures.py` passes.

## MMFF94 and MMFF94s

The MMFF fixtures in `fixtures/golden/mmff/` come from the same RDKit 2026.03.1 interpreter.

- Generator: `tools/golden/make_golden_mmff.py`, with `--out DIR` (default
  `fixtures/golden/mmff`). The molecules are built and embedded as for UFF (`AddHs`,
  `EmbedMolecule(randomSeed=7)`).
- Each fixture holds both variants. The settings are RDKit's defaults: constant dielectric 1.0,
  `nonBondedThresh=100.0` and `ignoreInterfragInteractions=True`.
- Each term's energy is computed alone by switching the other six terms off (`SetMMFF*Term`).
- `estimated` marks a bond, angle, stretch-bend or torsion parameter that no table row gave, so
  one of MMFF's fallback rules did. The flag comes from RDKit's lookup order applied to the
  tables in `src/molecule/mmff/data/*.par`. For every tabulated term the generator checks that
  RDKit's values equal the row it found, and stops if one does not.
- Each variant works on its own copy of the molecule. RDKit's force field holds the conformer by
  reference, so with a shared molecule the MMFF94 minimization moved the geometry that MMFF94s
  was then evaluated at. Every variant's energies and gradient are taken at `xyz`.

Check: two runs into separate folders are byte-identical (`git diff --no-index --stat` prints
nothing), and `python3 tools/golden/check_fixtures.py` passes.
