# clavisxrd-p1 — Work Plan

## TL;DR (For humans)

**What you'll get:** A free web page that opens a measured hydrate powder pattern on your own computer and lays simulated sI (methane), sII (THF), sH (xenon + neohexane) and ice Ih patterns over it, with wavelength, axis, lattice-parameter and zero-shift controls. The simulator is checked number by number against GSAS-II.

**Why this approach:** The reference structures are the lab's refined results from your own Rietveld_Automation examples (real lattice and guest occupancies) and go into both programs as the same files, so any difference is in the calculation, not the input. GSAS-II is installed in a separate local environment only to produce the answer key; it is never part of the shipped page.

**What it will NOT do:** No automatic fitting or refinement, no MD-frame input, no server, and nothing is committed or pushed without your OK.

**Effort:** Large
**Risk:** Medium-High — matching GSAS-II to 0.1% in intensity needs its anomalous-dispersion and peak-shape conventions reproduced exactly; the asymmetric peak shape is the most likely place to stall.
**Decisions to sanity-check:** the synchrotron test wavelength (0.65303 Å, the 18.986 keV of your own measurements); guest references limited to the three examples that use real guest atoms; the Vite + uPlot page stack.

Your next move: type `go` to approve and start. Full execution detail follows below.

---

> Licence note (2026-11-19): the owner switched the crate from GPL-3.0-or-later to Apache-2.0 before the first commit. GPL mentions below are the plan as written.
> TL;DR (machine): Large, Medium risk — GSAS-II golden env + fixtures, Rust/WASM PXRD crate (GPL-3.0-or-later) passing T3, static Vite page with overlay and sliders, browser QA.

Scope roots: /Users/woojin/Desktop/02_Areas/01_Codes_automation/02_CLAVISCAGE/web-app (read)
Scope roots: /Users/woojin/anaconda3/envs (write)

## Scope
Requirements source of truth: `.litclaude/deep-interview/clavisxrd-p1-spec.md` (plus the 2026-11-18 owner answers below, which amend it).

Owner answers at the plan gate (2026-11-18):
- Q1: install upstream GSAS-II in a new local conda env `gsas2-golden` on this Mac (network download approved for this purpose only).
- Q2: reference structures are exported from the Rietveld_Automation (RA) example `.gpx` files to CIF; the same CIF feeds both GSAS-II and CLAVISXRD. No COD.
- Q3: **guests are included** in the hydrate references (this overrides the spec's "framework only" default).

Reference review of `REF_Mok-Clathriet/ClathRiet.zip` (2026-11-18, ClathRiet 0.1.0, J. Mok): a GSAS-II refinement orchestrator (A/B-stage scope, Windows, local 127.0.0.1 GUI). Nothing from it is compiled into CLAVISXRD; three of its GSAS-II handling patterns are adopted in todo 2 and its σ rule in todo 7, by re-implementation (it declares no licence). It is recorded as the stage-B candidate in todo 9.

### Must have
- Bundled references: `sI-CH4` (RA example 01), `sII-THF` (RA example 02), `sH-Xe-NH` (RA example 05), `Ih` (RA example 01 Ih phase), taken from the lab-refined `examples/<ex>/1D/expected/final.gpx` (refined lattice, guest occupancies and Uiso), not the `structure/initial.gpx` templates (guest occupancy 1.0 and placeholder Uiso). Guests included as plain atoms.
- Rust crate `clavisxrd` (GPL-3.0-or-later): CIF reader with symmetry expansion, cell + reciprocal metric, X-ray form factors (Cromer–Mann) with f′/f″, structure factor with occupancy and Uiso, multiplicity via Laue-equivalent merging, Lorentz–polarisation as in GSAS-II CW, TCH pseudo-Voigt + FCJ asymmetry profile, Kα1/Kα2 doublet.
- T3 golden tests (9 cases: 4 phases × {Cu Kα1 1.540598 Å, synchrotron 0.65303 Å} + sI-CH4 with Cu Kα1+Kα2): hkl and multiplicity identical; d rel err ≤ 1e-5; |F|² rel err ≤ 1e-3 for reflections with I/Imax ≥ 1e-4; profile Rwp ≤ 1% at identical absolute scale.
- Experimental reader for whitespace/comma column files (`.xy`, `.xye`, `.dat`: 2θ, I, optional σ).
- Static page: file load (local only), reference toggles, wavelength preset (Cu Kα1, Cu Kα1+Kα2, custom λ), 2θ/Q axis, one isotropic lattice-scale slider per reference (scales a, b, c together; no separate c/a control in P1) and a global zero-shift slider, reflection tick marks.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No automatic fitting of any parameter (A stage). No MD `.gro` input (P1.5). No phase fractions. No server code, analytics, CDN fetch of user data, or upload.
- No change to anything in `02_CLAVISCAGE/` (read-only source of `geometry.rs`). No PXRD text in the SoftwareX paper.
- No change to `2026-11-08_PXRD-GSAS-EXPANSION/` (read-only input; git-ignored).
- No commit, push, `gh repo create`, tag or publish. No edits to `HANDOFF.md` except the final RECORD step (todo 9).
- No fitted scale factor to make Rwp pass (see todo 6 branch). No pseudo-atom or rigid-body constructs in fixtures.
- No ClathRiet source copied into this repo (no licence declared); no ClathRiet output (`outputs/final_*`, status "검토 필요") used as a reference.
- RA examples 03, 04, 06 are not used as references (they model R22/N2 and CH4/MCP guests with Xe/Kr proxy atoms).

## Bootstrap and PIN
- PIN on start and on every resume: `git status --short` (expected clean except files this plan creates), `git log --oneline -1` (8323afd or a later local commit made by the owner), `conda env list` (does `gsas2-golden` already exist?), `cargo --version` (1.96), `wasm-pack --version` (0.15), `node --version` (22).
- Resume ledger: `.litclaude/evidence/clavisxrd-p1/ledger.md` — append one line per finished todo (todo id, verification command, result, artifact path). On resume, read it and continue at the first todo without a PASS line.
- Native goal: model-facing goal tools are not exposed in this session; do not write or send `/goal`. The start-work Stop continuation and the ledger carry the run.
- Workflow / worktree: single serial lane in this repo; no `Workflow` call and no `EnterWorktree` (the work is one dependency chain, and the owner has not opted into multi-agent orchestration). Read-only Explore subagents may be used for GSAS-II source lookups.
- Commit/push boundary: none approved. Publish boundary: none approved.
- Cleanup rule: every spawned server (`vite preview`), browser tab and temp dir is closed/removed in the same todo, with a receipt line in the ledger.

## Current evidence
- ClavisCage `geometry.rs` is std-only and copyable: `02_CLAVISCAGE/web-app/wasm-engine/src/geometry.rs:12-16` (`Cell`), `:41` (`from_vectors`), `:178,183` (private `cart_to_frac`/`frac_to_cart`); no reciprocal lattice. SPDX header style `geometry.rs:1-2`. Golden-test template `src/tetra.rs:97-129`. Build `wasm-pack build --target web --release` (`frontend/package.json:8`). Crate deps `Cargo.toml` (wasm-bindgen 0.2.100, serde 1, serde-wasm-bindgen 0.6).
- RA runner is Windows-only (`tools/launcher.py:11-16`), uses a patched GSAS-II v5.8.0 (`GSASII_plugin/runtime/GSASII/git_verinfo.py:6-10`); upstream source zip v5.10.3 git e75dbcf at `2026-11-08_PXRD-GSAS-EXPANSION/02_Reference-source-code/02_gsas-ii-scripts/GSAS-II-main.zip`.
- GSAS-II conventions (bundled runtime line numbers; confirm in 5.10.3): form factors `atmdata.py:39` (Cromer–Waber 4-Gaussian + c), evaluation `GSASIIElem.py:446-456`; Lorentz `GSASIIstrMath.py:4069`; intensity corr `GSASIIstrMath.py:3194-3200`; polarisation `GSASIIpwd.py:224-241`; widths `GSASIIstrMath.py:3909-3922`; FCJ `sources/powsubs/psvfcjo.for` (Finger, Cox & Jephcoat 1994, doi:10.1107/S0021889894004218), TCH `psvoigt.for:41-84` (Thompson, Cox & Hastings 1987, doi:10.1107/S0021889887087090); Uiso `GSASIIstrMath.py:1271-1299`; simulation API `GSASIIscriptable.py:1196` (`add_simulated_powder_histogram`), reflection rows h,k,l,mult,d,2θ,σ,γ,Fo²,Fc²,…  (`exports/G2export_csv.py:366`).
- Example GPX phases (read 2026-11-18 by unpickling): ex01 sI Pm-3n a=11.886, atoms O3 H14 C2, 2 residue RBs; Ih P63/mmc a=4.5031 c=7.3346; ex02 sII Fd-3m a=17.17, O4 H14 C4, 1 RB; ex05 sH P6/mmm a=12.2 c=10.1, O4 H24 Xe2 C6, 1 RB. Guests are plain elements (no pseudo-atoms).
- Experimental overlay inputs: `RA/examples/02_THF/raw_1D_Cuka/pure_THF_0026.dat`, `RA/examples/05_Xe_NH_sH/raw_1D_Cuka/Xe_NH_LP_100s_0018.dat`, `RA/examples/06_CH4_MCP_noIRF/raw_1D_Cuka/local_XY_original_sigma.xye` (RA = `2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation`).
- ClathRiet (`REF_Mok-Clathriet/ClathRiet.zip`, read with `unzip -p`; paths below are inside the zip under `ClathRiet/`): isolated GSAS-II import `clathriet/backend/gsas.py:36-51` (`GSASIIpath.configDict`/`LoadConfig` stubbed); zero-cycle evaluation `gsas.py:299-309` (`max cyc`=0 then `GSASIIstrMain.Refine`); rigid-body member atoms are ordinary entries of `ph.atoms()` addressed by `RBModels['Residue'][*]['Ids']` (`gsas.py:459-495`); width positivity check incl. the analytic vertex `clathriet/physics.py:47-66`; host water balance N_H = 2·N_O `physics.py` `host_water_balance`; column/σ rules `clathriet/inputs.py:70-111` (σ column must be all > 0; Poisson weights only when declared). `docs/VALIDATION.md` reports its own outputs as "검토 필요" (THF without RB-orientation refinement, Rwp 7.57 vs lab 5.68 %).
- Lab-refined GPX values (read 2026-11-18): ex01 sI a=11.88567, SMC C occ 0.9455, LMC C occ 0.7325, Uiso 0.022–0.088; Ih a=4.50266; ex02 sII a=17.17724, THF atoms occ 1/24 (orientational disorder); ex05 sH a=12.24725, Xe SC 0.902, MC 0.922, NH atoms 1/24. All occupancies in [0,1], all Uiso > 0. RA `analysis.json` column maps: ex01/02 `[1,2]` poisson, ex05 `[1,2,3]` sigma.
- Toolchain present: cargo/rustc 1.96, targets wasm32-unknown-unknown, wasm-pack 0.15, node 22, npm 10, conda 26.1; GSAS-II not installed.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust `cargo test` (golden tests read fixtures via `env!("CARGO_MANIFEST_DIR")`, pattern of ClavisCage `tetra.rs:97-129`); page logic with Vitest.
- TDD loop per todo: `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`. RED = the golden/unit test is written first and fails for the right reason (recorded in ledger); GREEN = minimal code to pass; VERIFY = full `cargo test`; SURFACE = the todo's QA scenario; REVIEW = self-review against Must NOT; CLEAN = servers/tabs/temp removed; RECORD = ledger line.
- Manual-QA channel per criterion: `cli` for fixtures and crate; `browser` (claude-in-chrome against `vite preview` on 127.0.0.1) for the page.
- Evidence: `.litclaude/evidence/clavisxrd-p1/task-<N>.<ext>`; criteria and blockers in the ledger.
- Reviewer gate: after todo 6 (numerics complete) and after todo 8 (page), run `litclaude:quality-reviewer` on the changed files; evidence `.litclaude/evidence/clavisxrd-p1/review-6.md`, `review-8.md` with a verdict line. A HIGH finding blocks the next todo.

## Execution strategy
### Parallel execution waves
> Target 5-8 todos per wave. Fewer than 3 (except the final wave) means you under-split.

This plan is one dependency chain; waves are serial by design. Only todo 3 may start while todo 2 is running (it needs no fixtures until its test step).
- Wave 1: 1 → 2 (golden env, fixtures); 3 in parallel with 2
- Wave 2: 4 → 5 → 6 (numerics)
- Wave 3: 7 → 8 → 9 (WASM, page, record)

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2 | 3 |
| 2 | 1 | 4,5,6 | 3 |
| 3 | — (fixture tests: 2) | 4 | 1,2 |
| 4 | 2,3 | 5 | — |
| 5 | 4 | 6 | — |
| 6 | 5 | 7 | — |
| 7 | 6 | 8 | — |
| 8 | 7 | 9 | — |
| 9 | 8 | F1-F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Install upstream GSAS-II in conda env `gsas2-golden`
  What to do / Must NOT do: Action: create `/Users/woojin/anaconda3/envs/gsas2-golden` (python 3.12, numpy, scipy, matplotlib, pycifrw, gfortran/meson only if building). Install GSAS-II 5.10.3 by the first route that works: (a) unzip the local `GSAS-II-main.zip` into the scratchpad or `tools/golden/.gsas2-src/` (git-ignored) and use its own installer/binary download for macOS arm64; (b) build `pypowder`/`pyspg` from that source with meson + conda-forge gfortran. Must NOT touch the RA bundled runtime, the base env, or other envs. Write `tools/golden/env.md` recording route, versions and GSAS-II git hash. Failure branch: if both routes fail after one retry each → STOP, mark todo 2 as "Windows fallback": todo 2 still writes the generator, and the owner runs it on the Windows runner (ask them); todo 3 code may continue, but the fixture-based acceptance of todos 3-6 is blocked until the owner returns fixtures. Line numbers cited in this plan are from the bundled 5.8.0 runtime; 5.10.3 differs by a few lines (e.g. `add_simulated_powder_histogram` is at :1201) — locate by name.
  Parallelization: Wave 1 | Blocked by: none | Blocks: 2
  References (the executor has NO interview context — be exhaustive): Current evidence bullets 2-3; zip path `2026-11-08_PXRD-GSAS-EXPANSION/02_Reference-source-code/02_gsas-ii-scripts/GSAS-II-main.zip`; GSAS-II install docs https://advancedphotonsource.github.io/GSAS-II-tutorials/install.html
  Acceptance criteria (agent-executable): `conda run -n gsas2-golden python -c "from GSASII import GSASIIscriptable as G2sc, GSASIIpwd as pwd; print(hasattr(pwd,'pyd'))"` prints `True` (pypowder loaded; GSAS-II only prints a warning when it is missing); and `conda run -n gsas2-golden python tools/golden/smoke.py` simulates the zip's PbSO4 test (`tests/testinp/PBSO4.XRA` + `INST_XRY.PRM` with a CIF from the same zip) and prints a nonzero max ycalc.
  QA scenarios (name the exact tool + invocation): cli `conda run -n gsas2-golden python tools/golden/smoke.py` → exit 0 and `max_ycalc>0`; failure probe: `conda run -n base python -c "import GSASII"` still fails (base untouched). Evidence .litclaude/evidence/clavisxrd-p1/task-1.txt
  Commit: N | build(golden): GSAS-II reference environment notes

- [x] 2. Export reference CIFs and generate GSAS-II golden fixtures
  What to do / Must NOT do: Action: write `tools/golden/make_golden.py` (runs in `gsas2-golden`). Step A: open RA `examples/01_CH4/1D/expected/final.gpx` (sI, Ih), `02_THF/1D/expected/final.gpx` (sII), `05_Xe_NH_sH/1D/expected/final.gpx` (sH) read-only via a copy in a temp dir, importing GSAS-II isolated from personal config as ClathRiet `gsas.py:36-51` does; run one zero-cycle evaluation (`max cyc`=0, ClathRiet `gsas.py:299-309`) so rigid-body member atoms (`RBModels['Residue'][*]['Ids']`) carry current coordinates, then delete RB models and histograms so every atom is plain; set every atom's element to its plain type; export each phase to `fixtures/structures/{sI-CH4,sII-THF,sH-Xe-NH,Ih}.cif` with `_space_group_symop_operation_xyz`, cell, sites, occupancy, Uiso. Step B: build a fresh GSAS-II project from those CIFs only (round-trip), one phase per histogram, phase scale 1, hist scale 1, background function with all coefficients 0 and no refinement flags, `Polariz.` 0.99, synthetic profile `U=2 V=-2 W=5 X=0 Y=8 Z=0 SH/L=0.002 Zero=0` (stored as `fixtures/golden/instrument_{cu1,cu12,sync}.instprm`; cu12 = Lam1 1.540598, Lam2 1.544426, I(L2)/I(L1) 0.5; sync = 0.65303 Å); 2θ range 5–80° step 0.01° (cu), 2–35° step 0.005° (sync). Write per case `fixtures/golden/<phase>_<inst>_refl.csv` (h,k,l,mult,d,two_theta,fcalc_sq,icorr), `<phase>_<inst>_pattern.csv` (two_theta,ycalc), and `fixtures/golden/manifest.json` (GSAS-II version+git hash, sha256 of each CIF/instprm/RA input, per-element f0 at sinθ/λ ∈ {0,0.2,0.5,1.0} and f′/f″ at each λ as GSAS-II used them, expanded atom count per unit cell). Must NOT write inside `2026-11-08_PXRD-GSAS-EXPANSION/`. Rigid bodies: locate the RB→atom coordinate update in 5.10.3 by name (`ApplyRBModels` in `GSASIIstrMath.py`, `UpdateRBXYZ` in `GSASIIlattice.py`/`GSASIIrigid`; grep the unzipped source) and call it before deleting the RB models. Sanity gate per phase before export: all occupancies in [0,1], all Uiso > 0, host water N_H = 2·N_O; on failure use that example's `structure/initial.gpx` for the phase and record the fallback. Check σ² > 0 and γ > 0 over each 2θ range for every synthetic instprm (ClathRiet `physics.py:47-66` logic, including the vertex of the tan θ quadratic). Occupancy: record every site's occupancy and Uiso in `manifest.json` after RB application; disordered water H sites are expected at 0.5 — if any H site reads 1.0 where the RB/constraint halved it, use the effective value GSAS-II used in the structure factor and note it. Decision branch: if the RB application changes any atom by >0.01 Å versus the stored atom list, record it in the manifest and use the RB-applied coordinates. Windows fallback (from todo 1): hand the owner the exact command; wait for fixtures.
  Parallelization: Wave 1 | Blocked by: 1 | Blocks: 4,5,6
  References (the executor has NO interview context — be exhaustive): Current evidence bullets 3-4; `GSASIIscriptable.py` `add_simulated_powder_histogram` (bundled :1196), `G2PwdrData.reflections()` (:3954), `getdata` (:3895), `G2export_csv.py:282,355,366`
  Acceptance criteria (agent-executable): `python3 tools/golden/check_fixtures.py` exits 0, asserting 4 CIFs, 9 `_refl.csv` and 9 `_pattern.csv` files, non-empty lists, each guest-bearing CIF contains C or Xe sites, manifest hashes match files, manifest per-site occupancies equal the CIF occupancies; running `make_golden.py` twice produces byte-identical CSVs (`shasum` compared).
  QA scenarios (name the exact tool + invocation): cli `conda run -n gsas2-golden python tools/golden/make_golden.py && python3 tools/golden/check_fixtures.py` → `FIXTURES_OK 9`; negative: `python3 tools/golden/check_fixtures.py --root <scratchpad>/fixtures-copy` with one CSV deleted exits non-zero. Evidence .litclaude/evidence/clavisxrd-p1/task-2.txt
  Commit: N | test(golden): GSAS-II reference structures and golden fixtures

- [x] 3. Scaffold crate, CIF reader, symmetry expansion and cell metric
  What to do / Must NOT do: Action: create `Cargo.toml` (package `clavisxrd`, edition 2021, licence GPL-3.0-or-later, crate-type cdylib+rlib, deps wasm-bindgen 0.2.100, serde, serde-wasm-bindgen 0.6, console_error_panic_hook optional; release profile as ClavisCage), `LICENSE` (GPL-3 text), `src/lib.rs`, `src/cell.rs` (copy of ClavisCage `geometry.rs` `Cell` with its SPDX header and a provenance line "Copied from ClavisCage clavis-wasm 0.3.18 geometry.rs", plus `from_parameters(a,b,c,α,β,γ)`, reciprocal metric G*, `d_spacing(h,k,l)`), `src/cif.rs` (minimal CIF: cell, symops in `_space_group_symop_operation_xyz` or `_symmetry_equiv_pos_as_xyz`, atom_site loop with label, type_symbol, fract xyz, occupancy, U_iso), `src/symmetry.rs` (parse x,y,z ops; expand sites with duplicate removal at 1e-4 frac; Laue group rotations for hkl merging). Add `target/`, `pkg/`, `node_modules/`, `web/dist/`, `tools/golden/.gsas2-src/`, `REF_Mok-Clathriet/` (945 MB reference zips) to `.gitignore`. Must NOT copy any other ClavisCage module.
  Parallelization: Wave 1 | Blocked by: none for code and the fixture-free tests (symop parsing, cell/d-spacing against hand-computed cubic and hexagonal values, malformed-input errors); the fixture-based acceptance below waits for todo 2 | Blocks: 4
  References (the executor has NO interview context — be exhaustive): `02_CLAVISCAGE/web-app/wasm-engine/src/geometry.rs:1-2,12-16,41-66,178-240`; `Cargo.toml` of the same crate; IUCr CIF dictionary core names
  Acceptance criteria (agent-executable): `cargo test cif:: symmetry:: cell::` passes, including: unit-cell atom count of each fixture CIF equals manifest value; for every row of every `_refl.csv`, `d` rel err ≤ 1e-5; generated unique-hkl set within each 2θ range equals the golden hkl set and merged multiplicities are identical (allowing GSAS-II's absence of zero-intensity reflections: compare only reflections that GSAS-II lists, and assert no listed one is missing).
  QA scenarios (name the exact tool + invocation): cli `cargo test 2>&1 | tee .litclaude/evidence/clavisxrd-p1/task-3.txt` → `test result: ok`; negative: a test feeding a CIF with a malformed symop returns `Err` (not panic).
  Commit: N | feat(core): CIF reader, symmetry expansion and cell metric

- [x] 4. Form factors and anomalous dispersion
  What to do / Must NOT do: Action: `src/scatter.rs` with Cromer–Mann coefficients for at least H, C, O, Kr, Xe (data table from International Tables Vol. C / Cromer & Waber 1974, the same numbers GSAS-II `atmdata.py:39` carries) and f′/f″ computed the way GSAS-II computes them for an arbitrary λ (locate `FPcalc`/Cromer–Liberman routine in GSAS-II 5.10.3 `GSASIIElem.py`; port with citation Cromer & Liberman 1981, doi:10.1107/S0567739481000600). Record any code-level port of GSAS-II in `NOTICE` with GSAS-II's copyright, disclaimer and DOE acknowledgement. Decision branch: if a faithful f′ port exceeds ~400 lines or needs large orbital tables, instead store GSAS-II-computed f′/f″ on a dense λ grid (0.5–2.3 Å, step 0.001 Å) as generated data in `src/data/fprime.rs` with interpolation, record that choice in NOTICE, and require the same tolerance.
  Parallelization: Wave 2 | Blocked by: 2,3 | Blocks: 5
  References (the executor has NO interview context — be exhaustive): bundled `GSASIIElem.py:30,446-456`, `atmdata.py:14-16,39-56`; `fixtures/golden/manifest.json` f0/f′/f″ entries
  Acceptance criteria (agent-executable): `cargo test scatter::` passes: f0 abs err ≤ 1e-6 and f′,f″ abs err ≤ 1e-4 against every manifest entry.
  QA scenarios (name the exact tool + invocation): cli `cargo test scatter:: 2>&1 | tee .litclaude/evidence/clavisxrd-p1/task-4.txt` → ok; negative: unknown element symbol returns `Err`.
  Commit: N | feat(core): X-ray form factors with anomalous dispersion

- [x] 5. Structure factors, multiplicity and Lorentz–polarisation
  What to do / Must NOT do: Action: `src/sf.rs`: F(hkl) = Σ over expanded sites of occ·(f0+f′+if″)·exp(−8π²U sin²θ/λ²)·exp(2πi h·x) using GSAS-II's sinθ/λ definition (SQ = 1/(2d)²); `src/intensity.rs`: Icorr = mult · Lorentz(1/(2 sin²θ cosθ)) · polarisation (GSAS-II `Polarization` with Azimuth 0) · any volume/scale factor GSAS-II applies (`Vst`), so Fc²·Icorr reproduces GSAS-II.
  Parallelization: Wave 2 | Blocked by: 4 | Blocks: 6
  References (the executor has NO interview context — be exhaustive): bundled `GSASIIstrMath.py:1181-1314` (StructureFactor2), `:3194-3200` (GetIntensityCorr), `:4069-4077`; `GSASIIpwd.py:224-241`
  Acceptance criteria (agent-executable): `cargo test sf:: intensity::` passes for all 9 cases: fcalc_sq rel err ≤ 1e-3 and icorr rel err ≤ 1e-6 for every golden reflection with I/Imax ≥ 1e-4.
  QA scenarios (name the exact tool + invocation): cli `cargo test sf:: intensity:: 2>&1 | tee .litclaude/evidence/clavisxrd-p1/task-5.txt` → ok, plus the worst rel err per case printed in the test output; negative control: dropping guest atoms from sI-CH4 makes the test fail (proves guests are in the comparison).
  Commit: N | feat(core): structure factors and intensity corrections

- [x] 6. Peak profile, Kα doublet and pattern sum (T3 complete)
  What to do / Must NOT do: Action: `src/profile.rs`: GSAS-II CW widths σ²=U tan²θ+V tanθ+W (floor 0.001, centideg²), γ=X/cosθ+Y tanθ+Z; TCH pseudo-Voigt (Thompson, Cox & Hastings 1987) with FCJ asymmetry (S/L=H/L=SH/L/2, Finger, Cox & Jephcoat 1994) reproducing `psvfcjo.for`, same peak cutoff/window as GSAS-II; `src/pattern.rs`: sum Fc²·Icorr·profile over reflections and over Kα1/Kα2 with intensity ratio, zero shift, optional isotropic lattice scale. Then run `litclaude:quality-reviewer` on `src/`. Highest-risk subtask: the FCJ asymmetry. Port `psvfcjo.for` line by line (Gauss–Legendre nodes and weights included), and test it in isolation against GSAS-II single-peak values (`GSASIIpwd.getFCJVoigt3` evaluated in `gsas2-golden` and saved as an extra fixture) before the full pattern. Peak window: locate how GSAS-II limits each peak's 2θ range (search `GSASIIstrMath.py` near :4103 and `GSASIIpwd.getWidthsCW`/`getFWHM` for the FWHM multiple and cap) and use the same rule. Decision branch: if Rwp fails only by a constant factor (ratio std/mean < 1e-3), STOP fitting attempts and locate the missing normalisation in GSAS-II; never add a fitted scale.
  Parallelization: Wave 2 | Blocked by: 5 | Blocks: 7
  References (the executor has NO interview context — be exhaustive): bundled `GSASIIstrMath.py:3909-3922,4103`; `GSASIIpwd.py:811,915,966,1316-1335,1392`; `RA/GSASII_plugin/runtime/sources/pypowder.for:126-150`, `sources/powsubs/psvfcjo.for`, `psvoigt.for:41-84`
  Acceptance criteria (agent-executable): `cargo test pattern::` passes: for all 9 cases Rwp(CLAVISXRD vs GSAS-II ycalc, weights 1/max(ycalc,1e-6·max)) ≤ 1%; full `cargo test` green; `cargo clippy -- -D warnings` clean.
  QA scenarios (name the exact tool + invocation): cli `cargo test 2>&1 | tee .litclaude/evidence/clavisxrd-p1/task-6.txt` → ok with a printed table case→Rwp; review artifact `.litclaude/evidence/clavisxrd-p1/review-6.md` with no HIGH finding.
  Commit: N | feat(core): TCH+FCJ profile and simulated pattern

- [x] 7. WASM API, experimental reader and build
  What to do / Must NOT do: Action: `src/expdata.rs` (parse whitespace/comma columns, skip comment/header lines, 2 or 3+ columns → 2θ, I, σ; σ is used only when the third column is finite and > 0 on every row, otherwise σ is absent and never derived from √I — same rule as ClathRiet `inputs.py:70-111`; reject non-monotonic 2θ with a clear error); `src/wasm.rs` exports via wasm-bindgen + serde-wasm-bindgen: `list_references()`, `simulate(ref_id, {wavelengths:[(λ,ratio)], two_theta_min, two_theta_max, step, lattice_scale, zero_shift})` → {two_theta[], y[], ticks[{hkl,two_theta,d,i}]}, `parse_experimental(text)`, `version()`. Embed the 4 CIFs and the synthetic instrument profile via `include_str!`. Build with `wasm-pack build --target web --release --out-dir web/pkg`.
  Parallelization: Wave 3 | Blocked by: 6 | Blocks: 8
  References (the executor has NO interview context — be exhaustive): ClavisCage `frontend/package.json:8` build line, `src/lib.rs:38-42,199-204` export style
  Acceptance criteria (agent-executable): `cargo test expdata:: wasm::` passes, including: parsing the three RA example files gives the expected row counts (`Xe_NH_LP_100s_0018.dat` → 2571 rows, 6 columns, columns 1-3 used as 2θ, I, σ; `pure_THF_0026.dat` → 2560 rows, 2 columns, no σ; `local_XY_original_sigma.xye` → 2667 rows, 3 columns); lattice_scale 1.01 moves every tick so that d_new/d_old = 1.01 ± 1e-9; zero_shift shifts ticks by exactly the value. `wasm-pack build ...` exits 0 and `node tools/wasm_smoke.mjs` loads `web/pkg` and prints `OK 4 references`.
  QA scenarios (name the exact tool + invocation): cli `wasm-pack build --target web --release --out-dir web/pkg && node tools/wasm_smoke.mjs` → `OK 4 references`; negative: `parse_experimental("a b c")` returns an error, not a panic. Evidence .litclaude/evidence/clavisxrd-p1/task-7.txt
  Commit: N | feat(wasm): browser API and experimental data reader

- [x] 8. Static web page with overlay and controls
  What to do / Must NOT do: Action: `web/` with Vite + TypeScript + uPlot (pinned exact versions in `web/package.json`, `npm ci`-able lockfile). UI: drop/choose file (FileReader only), reference checkboxes (sI-CH4, sII-THF, sH-Xe-NH, Ih) each with a lattice-scale slider (0.97–1.03, step 0.0001, numeric readout of the resulting a), global zero-shift slider (±0.5°), wavelength preset (Cu Kα1, Cu Kα1+Kα2, custom λ input), axis toggle 2θ/Q (Q = 4π sinθ/λ), tick marks per reference, experimental σ shown if present, normalisation of reference to experimental max for display only (documented as display scaling, not a fit). Strict CSP meta: `default-src 'self'; connect-src 'self'` and no third-party requests at runtime. Vitest for 2θ↔Q conversion and slider→API parameter mapping. Run the `design:frontend-ui-ux` interface probe and `litclaude:quality-reviewer`.
  Parallelization: Wave 3 | Blocked by: 7 | Blocks: 9
  References (the executor has NO interview context — be exhaustive): spec "Desired outcome" 1-4 and acceptance 5-6; RA example data paths in Current evidence
  Acceptance criteria (agent-executable): `cd web && npm ci && npm test && npm run build` exit 0; `design:frontend-ui-ux` probe across its responsive matrix reports no HIGH finding; review artifact `review-8.md` has no HIGH finding.
  QA scenarios (name the exact tool + invocation): browser — `cd web && npx vite preview --host 127.0.0.1 --port 4317 --strictPort` (background, 10 min timeout); claude-in-chrome new tab → open http://127.0.0.1:4317 → upload `RA/examples/02_THF/raw_1D_Cuka/pure_THF_0026.dat` → enable sII-THF and Ih → screenshot; expected PASS: experimental curve and both references with ticks visible, after setting the sII lattice slider, each of the 3 most intense sII-THF ticks lies within 0.1° of the observed local maximum found within ±0.3° of that tick (checked with `javascript_tool` reading the plotted arrays); move zero-shift → ticks move; switch to Q axis → x label "Q (Å⁻¹)". Network check: `read_network_requests` lists only 127.0.0.1 static assets and no request body contains file data. Failure probe: upload `.litclaude/evidence/clavisxrd-p1/bad.txt` ("a b c") → visible error message, page still usable. Evidence `.litclaude/evidence/clavisxrd-p1/task-8-*.png` and `task-8-network.txt`. Cleanup: close the tab, kill the preview process, record `CLEANUP port 4317 free` (`lsof -i :4317` empty) in the ledger.
  Commit: N | feat(web): PXRD overlay page

- [x] 9. README, NOTICE and handoff record
  What to do / Must NOT do: Action: `README.md` (what it does, local-only privacy statement, how to build/run, references with DOIs, T3 table pasted from todo 6 output, statement that guests in references come from RA example models), `NOTICE` (GPL-3.0-or-later for this crate; ClavisCage provenance for `cell.rs`; GSAS-II acknowledgement and BSD notice for any ported code or generated data; RA example structures owned by the authors). Update `HANDOFF.md` status section only: P1 built locally, uncommitted, next = owner review / commit decision / P1.5; add one Open-questions line: ClathRiet 0.1.0 (`REF_Mok-Clathriet/`, J. Mok, no licence declared) is the stage-B candidate (local GSAS-II refinement behind a 127.0.0.1 GUI) — licence and bridge to be agreed with its author. Must NOT commit.
  Parallelization: Wave 3 | Blocked by: 8 | Blocks: F1-F4
  References (the executor has NO interview context — be exhaustive): `HANDOFF.md` Status and Open questions; todo 6 Rwp table; todo 4 NOTICE decision
  Acceptance criteria (agent-executable): `grep -c "doi" README.md` ≥ 3; `grep -q "GSAS-II" NOTICE`; `git status --short` lists only: `plans/`, `Cargo.toml`, `Cargo.lock`, `LICENSE`, `NOTICE`, `README.md`, `src/`, `fixtures/`, `tools/`, `web/` (no `dist/`, `pkg/` or `node_modules/` content), ` M .gitignore`, ` M HANDOFF.md`; nothing under `2026-11-08_PXRD-GSAS-EXPANSION/` (`.litclaude/` is self-ignored).
  QA scenarios (name the exact tool + invocation): cli `git status --short > .litclaude/evidence/clavisxrd-p1/task-9.txt` and compare with the expected file list; negative: `git diff --stat -- 2026-11-08_PXRD-GSAS-EXPANSION` empty.
  Commit: N | docs: README, NOTICE and handoff status for P1

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  `litclaude:lit-verifier` checks every todo's acceptance criterion against ledger evidence and the spec acceptance criteria 1-6. Artifact `.litclaude/evidence/clavisxrd-p1/F1.md` ending `VERDICT: APPROVE|REJECT`.
- [x] F2. Code quality review
  `cargo clippy -- -D warnings`, `cargo test`, `cd web && npm test && npm run build` fresh; `litclaude:quality-reviewer` on all new files. Artifact `F2.md`.
- [x] F3. Real Manual-QA
  Re-run todo 8 browser scenario fresh, plus the sH example (`Xe_NH_LP_100s_0018.dat` with sH-Xe-NH + Ih); screenshots, network log, cleanup receipt. Artifact `F3.md`.
- [x] F4. Scope fidelity
  Confirm no fitting code, no `.gro` input, no server/network code, nothing changed in `02_CLAVISCAGE/` or the GSAS-II assets folder, no commit/push. Artifact `F4.md`.

## Commit strategy
No commit or push is approved. Each todo lists a suggested Conventional Commit message for the owner. At the end, show `git status --short` and the suggested messages, and ask the owner whether to commit; never create the GitHub remote (public/private is undecided).

## Success criteria
- [x] C001 | channel: cli | test: tests/golden.rs::refl_hkl_mult_d | scenario: all 9 cases have identical hkl/multiplicity and d rel err ≤ 1e-5
- [x] C002 | channel: cli | test: tests/golden.rs::fcalc_sq | scenario: |F|² rel err ≤ 1e-3 for reflections with I/Imax ≥ 1e-4, guests included
- [x] C003 | channel: cli | test: tests/golden.rs::profile_rwp | scenario: Rwp ≤ 1% at identical absolute scale for all 9 cases
- [x] C004 | channel: cli | test: src/wasm.rs::lattice_and_zero_sliders | scenario: lattice scale and zero shift move ticks exactly per Bragg's law
  (Test names as built: `sf::fcalc_sq_and_icorr_match_gsas`, `pattern::pattern_rwp_against_gsas`, `wasm::tests::{lattice_scale_scales_every_tick_d, zero_shift_moves_ticks_exactly}`; evidence `criteria.txt`.)
- [x] C005 | channel: browser | test: web/src/physics.test.ts (+ F3 browser run) | scenario: THF example overlaid on sII-THF + Ih, sliders and Q axis work, error on malformed file
- [x] C006 | channel: browser | test: F3 network log | scenario: no network request carries user file data; only local static assets load

### Stop rules
- Stop and reread state on resume, repeated interruption, or `git status` showing changes this plan did not make.
- Stop before any commit, push, repo creation or publish.
- Stop if a golden case fails the same way after two fix attempts; write the diagnosis to the ledger and ask the owner.
- Stop if fixtures, ledger entries or evidence files claimed by a todo are missing.
- Stop if GSAS-II install needs anything beyond the new `gsas2-golden` env (system packages, sudo, Homebrew changes).

### DoneClaim
`/start-work` may claim completion only with: (1) `cargo test` and `cargo clippy -- -D warnings` green and the 9-case T3 table (max d err, max |F|² err, Rwp) recorded; (2) `web` tests and build green; (3) F3 screenshots for THF and sH examples, network log with no user-data requests, cleanup receipt (port 4317 free, tab closed); (4) F1-F4 verdicts APPROVE; (5) `git status --short` matching the planned file list, nothing in `02_CLAVISCAGE/` or `2026-11-08_PXRD-GSAS-EXPANSION/` changed; (6) explicit statement that no commit/push/remote was made; (7) `gsas2-golden` env location and GSAS-II version reported; (8) any decision branch taken (Windows fallback, f′ table route, RB coordinate differences) stated.
