# clavisxrd-p2-2-rietveld-core — Work Plan

## TL;DR (For humans)

**What you'll get:** The engine learns to fit a calculated pattern to a measured one. It refines scale, background, zero shift, lattice, peak shape, atom positions, occupancy and thermal motion. It also handles cage-occupancy constraints, rigid guest molecules and several phases at once. It reports each cage's occupancy with its uncertainty, plus the hydration number. Every fit is checked against GSAS-II run on the same start model.

**Why this approach:** The answer key is our own run of standard GSAS-II 5.10.3. It starts from each Rietveld_Automation example's start file and follows one fixed list of refinement steps. Copying the patched lab runtime's dozens of steps would be fragile, so the lab's own Rwp values are compared only for reference.

**What it will NOT do:** No new screens (plan 5), no image files or .gpx reading in the app (plan 3), no MD trajectories (plan 4). Measured lab patterns are not added to the public repo.

**Effort:** XL
**Risk:** High — a least-squares engine has to agree with GSAS-II on six real data sets. The answer keys and step-by-step checks keep this under control.
**Decisions to sanity-check:**
- The lab's measured patterns stay local. Tests that need them skip on a fresh clone. Simulated-data fits are committed, so every machine still runs a real refinement.
- TBPB with virtual atoms needs image integration, so it moves to plan 3. EtOH60 needs MD, so it moves to plan 4.

Your next move: type `/litclaude:start-work plans/clavisxrd-p2-2-rietveld-core.md`. This is plan 2 of 5 for v0.1.0. Plans 3, 4 and 5 are written and follow in order.

---

> TL;DR (machine): XL, High risk. Parameter model, background, displacement, per-parameter lattice, Jacobian, GSAS-II-style LM with σ, constraints, rigid bodies, multiphase, cage occupancy ± σ, stage runner, pseudo-atom model swap, WASM fit API; goldens from upstream GSAS-II refinements of the six RA examples + TBPB v1 + synthetic data.

## Scope

Series: P2-1 done (commit `6adf561`). This is P2-2. Then P2-3 data I/O, P2-4 MD, P2-5 workspace/agent/release. v0.1.0 deploys once, after P2-5.

Owner decisions (2026-11-24, chat):
- Golden basis: "직접 GSAS-II 실행 (Recommended)". Upstream GSAS-II 5.10.3 runs from each example's start file (`initial.gpx`) through one fixed stage list. The RA `metrics.json` Rwp is a reference value only.
- Batch: "계획서 4개 + 단계마다 커밋 (Recommended)". After this plan completes, commit without asking (no push). Push only after P2-5, with a fresh yes.

### Must have
1. **Parameter model** (`src/refine/model.rs`): a serialisable `Project`, versioned project JSON `clavisxrd.project/v1`.
   - Phases: structure, phase scale, cell parameters constrained by Laue class (GSAS-II `A0..A5` reciprocal-metric form), and per-atom xyz/occ/Uiso/Uij.
   - Histogram: histogram scale, `chebyschev-1` background with N terms (GSAS-II x normalisation, `GSASIIpwd.py:1018-1025`), zero, sample displacement and instrument U,V,W,X,Y,Z,SH/L. Displacement is Bragg–Brentano `Shift` or Debye–Scherrer `DisplaceX/Y`, chosen by the instrument type as in `GSASIIstrMath.py:3570-3575`.
   - Phase/histogram terms: size and microstrain.
   - Every parameter is named in GSAS-II style (`0::A0`, `:0:Back;3`, `0::AUiso:5`, `0:0:Scale`) and carries a refine flag.
2. **Forward model with background and multiphase**: Σ_phases scale·profile + background. Golden: GSAS-II `getPowderProfile` at `max cyc = 0` for each RA `initial.gpx`, as y_calc and per-phase reflection lists.
3. **Jacobian**: analytic for scale, background, zero and displacement; central finite differences elsewhere, with a step rule per parameter kind.
4. **Least squares**: a port of `GSASIImath.HessianLSQ` (`GSASIImath.py:164-293`): λ schedule, `Amat*(1+Iλ)`, SVD pseudo-inverse that drops singular terms, and the same convergence test.
   - Weights are 1/σ². When there is no σ column, use σ² = max(I, 1) as GSAS-II does for Poisson data.
   - Report Rwp, Rp, GOF and χ² (`GSASIIstrMain.py:373-374`). Covariance = Hessian⁻¹ · GOF², σ = √diag (`:402-403`).
5. **Constraints**: equivalences with multiplicity weights (`add_EquivConstr`), linear equations (`add_EqnConstr`), holds and fixed values. Ported from `GSASIImapvars` (`GenerateConstraints` l.203, `Map2Dict` l.2017, `Dict2Map` l.2098, `Dict2Deriv` l.1988). Dependent σ follows `ComputeDepESD` (l.1492).
6. **Rigid bodies**: residue type, position plus orientation quaternion, applied as in `ApplyRBModels` (`GSASIIstrMath.py:67`) and `UpdateRBXYZ` (`GSASIImath.py:1398`). Used for guest molecules.
7. **Cage occupancy report** (`src/refine/cages.rs`):
   - θ_cage = Σ(mult·frac)/cages_per_cell, with σ propagated through the covariance. Cage counts: sI SC2/LC6, sII SC16/LC8, sH SC3/MC2/LC1 (RA `cage_models.py:5,40`), plus a TBPB/TBAB cage registry read from the structure.
   - Hydration number = waters per cell / Σ guests.
   - Guest H Uiso = 1.5× parent and host H = 1.2× O as constraints (`cage_models.py:85`, `uiso_policy.py:63`).
8. **Stage runner**: a recipe is an ordered list of stages. Each stage has a vary list, max cycles and a stop rule. `recipes::hydrate_default()` is the same list the golden script runs:
   - background (fixed after fit);
   - histogram scale → phase scales;
   - Zero → W → X → U → Y → V;
   - lattice;
   - guest occupancy (per-cage equivalence);
   - guest Uiso;
   - host O xyz/Uiso;
   - final joint cycle.
9. **Pseudo-atom model swap**: convert a full-atom guest or water to its ACELAB pseudo atom at the molecule centre: CH4 → Me, H2O → Wa (O site, H removed), CH3/CH2/CH → Xc/Xb/Xa, OH → Gb. Then fit both models and report ΔRwp and Δθ.
10. **WASM fit API**:
    - `fit_create(project_json) → handle`, `fit_run(handle, recipe_json, progress_cb?)`, `fit_result(handle)`;
    - the result holds parameters, values, σ, Rwp/GOF per stage, y_calc/y_bkg/diff, reflection ticks per phase, and the occupancy table;
    - `fit_cancel` works between cycles.
    - The existing exports keep their signatures.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No UI work (P2-5). No `.gpx` reader in Rust, TIFF, image integration or TOF (P2-3). No trajectories (P2-4).
- No measured lab data (RA `.dat`, TBPB `.dat`) committed. Goldens store GSAS-II-derived numbers only.
- No change to P1/P2-1 golden tolerances or fixtures. New fixtures go under `fixtures/golden/refine/` only.
- No writes in `../02_CLAVISCAGE/`, `2026-11-08_PXRD-GSAS-EXPANSION/`, `REF_Mok-Clathriet/`, `REF_Notion-extra/` (read only; extract zips to the session scratchpad).
- No ClathRiet code, no GPL code, no patched-runtime code (`GSASII_plugin/patches/` is read for understanding only).
- No push, tag or version bump. Commits only as in Commit strategy. No AI attribution.
- `HANDOFF.md` and `.gitignore` carry pre-existing edits. Leave them alone until the handoff todo.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD. `cargo test --release` (unit + `tests/refine_*.rs`), `tools/wasm_smoke.mjs`, vitest unchanged.
- **Golden source:**
  - GSAS-II 5.10.3 (git `e75dbcf`) in conda env `gsas2-golden`, driven by `node .litclaude/tmp/sh.mjs g2.sh <script>` (wraps `conda run -n gsas2-golden python tools/golden/<script>`).
  - A new `tools/golden/make_golden_refine.py` reuses `g2env.py` and `make_golden.py` helpers and the scriptable API: `refine` (`GSASIIscriptable.py:1631`), `add_EquivConstr`/`add_EqnConstr` (`:2360/:2430`), `get_VaryList` (`:3236`), `get_Covariance` (`:3303`), `set_refinements` (`:4112`).
- **Local-data rule:** tests that need RA or TBPB measured data print `skipped: <path> not present` and return, the same as `expdata::tests::reads_ra_examples`. Committed synthetic goldens always run.
- **Shell guard:** start-work allows one plain command per call. Use the `.litclaude/tmp/*.sh` + `node .litclaude/tmp/sh.mjs` pattern from P2-1 (`g2.sh`, `ctest.sh`, `check.sh`, `wasm.sh`, `clippy.sh`).
- **Manual-QA channel:** `cli`. The WASM fit runs in Node through `tools/wasm_smoke.mjs` and `tools/fit_bench.mjs`.
- **Evidence:** `.litclaude/evidence/clavisxrd-p2-2-rietveld-core/task-<N>.txt`.

## Execution strategy
### Parallel execution waves
- Wave 1: Todo 1 (golden script + fixtures), Todo 2 (parameter model + forward with background/displacement/lattice).
- Wave 2 (after 1, 2): Todo 3 (Jacobian), Todo 4 (LM + σ), Todo 5 (constraints).
- Wave 3 (after 3–5): Todo 6 (rigid bodies), Todo 7 (cages + stage runner), Todo 8 (multiphase + synthetic goldens).
- Wave 4 (after 6–8): Todo 9 (RA + TBPB v1 refinement goldens), Todo 10 (pseudo-atom swap).
- Wave 5: Todo 11 (WASM fit API, bench, smoke, `web/pkg`), Todo 12 (NOTICE, README, handoff).
- Final wave F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2 (fixture format), 9 | 2 |
| 2 | — | 3,4,5,8 | 1 |
| 3 | 2 | 4 | 5 |
| 4 | 2,3 | 6,7,8 | 5 |
| 5 | 2 | 6,7 | 3,4 |
| 6 | 4,5 | 9 | 7,8 |
| 7 | 4,5 | 9,10 | 6,8 |
| 8 | 4 | 9 | 6,7 |
| 9 | 1,6,7,8 | 11 | 10 |
| 10 | 7 | 11 | 9 |
| 11 | 9,10 | F1–F4 | 12 |
| 12 | 1–10 | F1–F4 | 11 |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Refinement golden generator and fixture format
  BLOCKED: ra06_ch4_mcp diverges in upstream GSAS-II (Rwp 21.07 > 2 × 10.03); dropped, 5 of 6 RA cases remain.
  Deviations (evidence task-1.txt): ratio ties are `add_EqnConstr` equations, not multiplier equivalences (GSAS-II derivative bug); added `lattice_scan` and `cells_start` before Zero; background also refined in the final stage; the final stage repeats with the ΔRwp stop rule.
  What to do / Must NOT do:
  - Write `tools/golden/make_golden_refine.py`. For each case it writes `fixtures/golden/refine/<case>/`:
    - `start.json`: the start model in `clavisxrd.project/v1` form, with no observed intensities. Holds cell, SG, atoms, instrument, background terms, scales, refine flags, constraints, limits and the data path relative to the project root.
    - `forward.csv`: GSAS-II y_calc and y_bkg at `max cyc = 0`. For local-data cases, x and y_calc only.
    - `stages.json`: per stage, the vary list, values, σ, Rwp and GOF after the stage.
    - `final.json`: refined values with σ, covariance-derived occupancy σ, Rwp and GOF.
    - `manifest.json`: sha256 entries in the `check_fixtures.py` style.
  - Cases:
    - `ra01_ch4` … `ra06_ch4_mcp` from each example folder under `2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/examples/` (its `structure` subfolder's `initial.gpx`), with `1D/analysis.json` (2θ range, weights, λ);
    - `tbpb_v1` from `REF_Notion-extra/Semi-clathrate_Pmma_data.zip` → `TPBP_2_57 (38H2O)/v1_CuKa_all_atom/0.gpx` + `TBPB_257_100k_15S_0067.dat`, extracted to the scratchpad;
    - `syn_si_ch4` and `syn_two_phase` (sI-CH4 + Ih): simulated by GSAS-II with known parameters plus seeded Poisson noise. Their x/y_obs/σ are committed (synthetic, not lab data), and their start values are perturbed.
  - Stage list: the `hydrate_default` list from Must have 8, the same in Python and Rust. Example 06 has no IRF and uses the sample-total profile mode: refine U,V,W,X,Y directly.
  - Record the RA `1D/expected/metrics.json` Rwp next to each case as `ra_reference_rwp`. It is a reference value only and is not asserted.
  - Must NOT copy any `.dat` into `fixtures/`. Must NOT modify RA or zip files.
  - Read the gpx instrument type (Bragg–Brentano vs Debye–Scherrer) per example and store it in `start.json`.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 9
  References:
  - `tools/golden/make_golden.py:112-181`, `tools/golden/g2env.py:6-17`, `tools/golden/check_fixtures.py`.
  - RA `recipes/refinement_recipe_versions/v41_2026-11-06.md:134-268`, `runner/src/hydrate_unified/cage_models.py:5-85`, `native.py:117,211-219`, `mixed_models.py:80-82`.
  Acceptance criteria:
  - `node .litclaude/tmp/sh.mjs g2.sh make_golden_refine.py` prints one `CASE_OK <case> rwp=<x>` per case, and `python3 tools/golden/check_fixtures.py` covers `refine/`.
  - Each case's final GSAS-II Rwp is recorded. If a case diverges in GSAS-II itself (Rwp > 2 × `ra_reference_rwp`), write `BLOCKED: <case> diverges in upstream GSAS-II` under this row and drop the case. Continue with the rest; at least 4 of 6 RA cases must remain.
  QA scenarios: happy = the script run above; failure = a missing zip prints `skipped` for `tbpb_v1` and exits 0. Evidence `.litclaude/evidence/clavisxrd-p2-2-rietveld-core/task-1.txt`.
  Commit: Y (pre-approved, after the plan) | test(golden): refinement goldens from upstream GSAS-II

- [x] 2. Parameter model and full forward model
  What to do / Must NOT do:
  - Add `src/refine/{mod,model,forward}.rs`:
    - `Project` (serde) for `clavisxrd.project/v1`;
    - `ParamId` with GSAS-II-style names;
    - Laue-class cell constraints on A0..A5;
    - Chebyshev-1 background;
    - zero plus Shift (BB) or DisplaceX/Y (DS), as in `GSASIIstrMath.GetReflPos` l.3550;
    - histogram and phase scales;
    - multiphase sum.
  - `pattern::simulate` stays and is untouched in behaviour.
  - Reflection generation is per phase, using the refined cell for each evaluation. Cache the structure factors when only profile or background parameters change.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 3,4,5,8
  References: `src/pattern.rs:63-180`, `src/profile.rs:25,90,139`, `src/intensity.rs:27`, `src/sf.rs:72,106`, `src/expdata.rs:12,27`; GSAS-II `GSASIIpwd.getBackground` l.978, `GSASIIstrMath.getPowderProfile` l.3897.
  Acceptance criteria: `cargo test --release --test refine_forward`. For every case with data present, the Rust y_calc at the start values matches `forward.csv` with Rwp(rust, gsas) ≤ 0.05 % and y_bkg rel ≤ 1e-6. A negative control that drops the background makes it fail.
  QA scenarios: happy = test run with `--nocapture` printing per-case agreement; failure = negative control. Evidence task-2.txt.
  Commit: Y | feat(refine): parameter model, background, displacement and multiphase forward model

- [x] 3. Jacobian
  Deviation (evidence task-3.txt): profile terms step 1e-6 relative, not 1e-4 (the pattern is piecewise in the widths); GSAS-II `dervRefine` is approximate for Laue-tied A0, Zero and displacement, so those columns are checked against GSAS-II's own central differences.
  What to do / Must NOT do: Analytic derivatives for scales, background terms, zero and displacement; central differences for the rest, with documented steps (lattice 1e-6 relative, xyz 1e-5, occ 1e-4, U 1e-5, profile 1e-4 relative). Reuse cached structure factors for profile-only parameters.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 4
  References: GSAS-II `getPowderProfileDerv` `GSASIIstrMath.py:4248`, `getBackgroundDerv` `GSASIIpwd.py:1149`.
  Acceptance criteria: `cargo test --release refine::jacobian`. Analytic vs finite-difference columns agree to 1e-5 relative on `syn_si_ch4`. Spot columns match GSAS-II `dervRefine` values dumped by the Todo 1 script for `ra01_ch4` (when present) to 1e-3 relative.
  QA scenarios: happy test; failure = a deliberately wrong sign in a scratch copy fails. Evidence task-3.txt.
  Commit: Y | feat(refine): analytic and numeric Jacobian

- [x] 4. Levenberg–Marquardt with GSAS-II semantics and σ
  Deviation (evidence task-4.txt): GSAS-II's reported σ of the Laue-tied A0 and of Zero come from dervRefine's partial A0 derivative (0.85× / 1.25× ours); those two are compared with GSAS-II's σ recomputed with a tied A0 column (`lsq.json` `sigma_tied_a0`, agrees to 0.06 %), all other σ with GSAS-II's reported σ (≤ 0.1 %). The λ > 0 and abort paths are tested on Rosenbrock through the generic `hessian_lsq` core; a term without effect at the solution is an error, stricter than GSAS-II (σ 0). Scope: 20 profile, background, scale and cell terms from the truth structure; occupancy, Uiso and xyz recovery is left to Todos 7 and 8.
  What to do / Must NOT do: Port `HessianLSQ` (λ start 0, ×10 / ÷10 schedule, `Amat*(1+Iλ)`, SVD pseudo-inverse that drops singular values below the GSAS-II threshold, convergence on relative χ² change and max cycles). Covariance and σ as in `GSASIIstrMain.py:402-403`. Report Rwp, Rp, GOF and χ² per cycle.
  Parallelization: Wave 2 | Blocked by: 2,3 | Blocks: 6,7,8
  References: `GSASIImath.py:164-293,463`, `GSASIIstrMain.py:271-403`.
  Acceptance criteria: `cargo test --release --test refine_lsq`. On `syn_si_ch4`, recovered parameters lie within 3σ of the true values, and σ matches GSAS-II's σ on the same synthetic fit within 10 %.
  QA scenarios: happy test; failure = a singular vary list (two identical parameters) is reported, not a NaN. Evidence task-4.txt.
  Commit: Y | feat(refine): Levenberg–Marquardt least squares with covariance

- [x] 5. Constraints
  Deviation (evidence task-5.txt): added `fixtures/golden/refine/constraints.json`, GSAS-II `GSASIImapvars` on 18 constraint sets; `newvar` rows and undefined parameters are errors; equivalence derivatives multiply by the multiplier (GSAS-II divides).
  What to do / Must NOT do: Equivalences with weights, linear equations, holds and fixed values, mapped into independent and dependent parameters as in `GSASIImapvars`. Dependent σ via `ComputeDepESD`. Errors name the conflicting constraint.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 6,7
  References: `GSASIImapvars.py:203,876,1492,1988,2017,2098`; `GSASIIstrIO.py:209,280`.
  Acceptance criteria: `cargo test --release refine::constraints`. Unit tests cover:
  - an equivalence of two occupancies keeps them equal after a fit;
  - an equation `occ_SC + occ_LC = 1` holds to 1e-10;
  - dependent σ matches a hand-computed J·C·Jᵀ.
  QA scenarios: happy test; failure = a contradictory pair returns `Err` with both names. Evidence task-5.txt.
  Commit: Y | feat(refine): equivalence and equation constraints

- [x] 6. Rigid bodies
  Deviation (evidence task-6.txt): three rotation angles replace the four quaternion components; occupancy and ADPs stay with the atoms. The X-ray CH4 recovery is noise-free (with counting noise σ would be tens of degrees); a deuterated neutron case recovers the orientation with noise.
  What to do / Must NOT do: Residue rigid bodies with origin, quaternion orientation and optional torsions omitted. Position and orientation are refinable; atoms are generated from the body each evaluation. Must NOT port vector rigid bodies unless a golden case needs one.
  Parallelization: Wave 3 | Blocked by: 4,5 | Blocks: 9
  References: `GSASIIstrMath.py:67,213,376`, `GSASIImath.py:1398,1444`.
  Acceptance criteria: `cargo test --release refine::rigid`. Atom positions from a body match GSAS-II `UpdateRBXYZ` output for a THF body (dumped by the Todo 1 script) to 1e-6 Å. A synthetic fit recovers a rotated CH4 body within 1°.
  QA scenarios: happy test; failure = an unnormalised quaternion is normalised with a warning. Evidence task-6.txt.
  Commit: Y | feat(refine): residue rigid bodies

- [x] 7. Cage occupancy, hydration number and the stage runner
  Deviation (evidence task-7.txt): the runner uses `refine`, which like GSAS-II reports undetermined values instead of failing (`fit` stays strict); the cancel flag is the progress callback's return value; the semiclathrate registry holds cation cages only. Fixed on the way: free coordinates of hexagonal special positions such as (x, 2x, z).
  What to do / Must NOT do:
  - `cages.rs` holds the cage registry per framework and the θ ± σ and hydration-number report.
  - `recipe.rs` holds stages and `hydrate_default()`, the stop rule "ΔRwp < 0.002 %p twice", at most 12 global loops, and a cancel flag.
  - Uiso riding constraints for H.
  Parallelization: Wave 3 | Blocked by: 4,5 | Blocks: 9,10
  References: RA `cage_models.py:5-85`, `uiso_policy.py:63`, recipe `v41:384`.
  Acceptance criteria: `cargo test --release refine::cages refine::recipe`. θ for a hand-made sI model equals the formula. A synthetic sI fit with true θ_SC = 0.8 and θ_LC = 0.95 recovers both within 2σ.
  QA scenarios: happy test; failure = an unknown framework gives `Err`. Evidence task-7.txt.
  Commit: Y | feat(refine): cage occupancy report and stage runner

- [x] 8. Multiphase and synthetic goldens
  Note (evidence task-8.txt): compared with 2σ of GSAS-II only. Zero of the two-phase case differs by 1.64σ; our χ² is lower by 2.0 at our values. Rounding-level derivatives are zero now, so a phase held at zero scale is reported.
  What to do / Must NOT do: Two-phase refinement (`syn_two_phase`) with independent phase scales and cells. Weight fractions as in GSAS-II (`WgtFrac`).
  Parallelization: Wave 3 | Blocked by: 4 | Blocks: 9
  References: `GSASIIstrMath.py` phase-loop in `getPowderProfile`.
  Acceptance criteria: `cargo test --release --test refine_synthetic`. Both synthetic cases pass their `final.json` checks: Rwp within 0.3 pp of GSAS-II, refined values within max(2σ, tolerance), weight fraction within 0.01.
  QA scenarios: happy test; failure = a fit started with one phase's scale fixed at 0 is reported as unconverged. Evidence task-8.txt.
  Commit: Y | test(refine): synthetic single- and two-phase goldens

- [x] 9. Real-data refinement goldens (RA 1–6, TBPB v1)
  BLOCKED: ra03_r22n2_si GSAS-II golden is no reproducible minimum (aborted, water Uiso −1.45 Å², θ_SC 404); the thermal factor steps at negative U.
  BLOCKED: ra04_r22n2_sii GSAS-II golden is no reproducible minimum (aborted, water Uiso −1.03 Å², θ_LC 2.37); χ² jumps 119919 → 71890 in one 0.0005 Å² step of U.
  Deviation (evidence task-9.txt): `guest_uiso` skips molecules without isotropic heavy atoms (H had no riding tie and ran away); the tbpb_v1 golden was regenerated with GSAS-II for it after the first test run had failed. Scales now stop at GSAS-II's floor.
  What to do / Must NOT do: `tests/refine_ra.rs` runs `hydrate_default` from each `start.json`. It loads the local data file and skips when it is absent. Asserts:
  - final Rwp within 0.3 pp of GSAS-II;
  - per-cage θ within max(2σ_GSAS, 0.02);
  - lattice within 3σ;
  - stage-by-stage Rwp is printed.
  Must NOT tune tolerances per case.
  Parallelization: Wave 4 | Blocked by: 1,6,7,8 | Blocks: 11
  References: `fixtures/golden/refine/*`, `tests/common/`.
  Acceptance criteria: `cargo test --release --test refine_ra -- --nocapture` passes for every case kept in Todo 1. A failing case gets a root-cause note and a fix. If no fix is found after two investigation rounds, write `BLOCKED: <case> <reason>` under this row, keep the case `#[ignore]` with that reason, and continue. At most 2 cases may be blocked; more is a FAIL of the plan.
  QA scenarios: happy test; failure = the negative control (θ forced to 0.5 and held) breaks the θ check. Evidence task-9.txt.
  Commit: Y | test(refine): Rietveld_Automation and TBPB refinement goldens

- [x] 10. Pseudo-atom model swap and comparison
  Note (evidence task-10.txt): pseudo minus full model. syn_si_ch4 ΔRwp +0.162 pp, Δθ −0.020 (SC) and −0.040 (LC); ra01_ch4 −0.071 pp, −0.050 and −0.064. tbpb_v1 water is refused: its start model has 1.75 H per O.
  What to do / Must NOT do: `refine::pseudo::to_pseudo(project, which)` replaces guest molecules and/or water with ACELAB pseudo atoms at the molecular centre (occupancy kept, Uiso = mean of the replaced heavy atoms). Run `hydrate_default` on both models of `ra01_ch4` and `syn_si_ch4` and report ΔRwp and Δθ. Must NOT apply to `.gro` structures.
  Parallelization: Wave 4 | Blocked by: 7 | Blocks: 11
  References: `src/scatter.rs` pseudo species, `REF_Notion-extra/README_pseudo_molecule.md`.
  Acceptance criteria: `cargo test --release refine::pseudo`. The swap preserves the electron count to within 0.1 e per molecule at s = 0. Both models fit and the comparison table prints. On the synthetic case, the pseudo model's θ is within 0.05 of the full model's.
  QA scenarios: happy test; failure = swapping a molecule with no pseudo type returns `Err`. Evidence task-10.txt.
  Commit: Y | feat(refine): pseudo-atom model swap and model comparison

- [x] 11. WASM fit API, benchmark and smoke
  Note (evidence task-11.txt): the pattern travels in `histogram.data.points`, as `fit_create` takes the project only. `js-sys` is a direct dependency now (it was already in the lock file).
  What to do / Must NOT do:
  - Exports `fit_create`, `fit_run` (stage callback for progress), `fit_cancel`, `fit_result` and `list_recipes`, with handles in a bounded store.
  - `tools/fit_bench.mjs` times `syn_si_ch4` and `ra01_ch4` in release wasm.
  - Extend `tools/wasm_smoke.mjs` with a synthetic fit PASS.
  - Rebuild `web/pkg`.
  - Must NOT change existing export signatures or the web UI.
  Parallelization: Wave 5 | Blocked by: 9,10 | Blocks: F1–F4
  References: `src/wasm.rs` (structure store, LRU), `tools/wasm_smoke.mjs`, `tools/md_bench.mjs`.
  Acceptance criteria: `node tools/wasm_smoke.mjs` prints PASS for the fit check. `node tools/fit_bench.mjs` finishes `ra01_ch4` (when present) in ≤ 120 s and `syn_si_ch4` in ≤ 30 s; the times are recorded in README. `bash scripts/check.sh` passes.
  QA scenarios: happy = smoke + bench; failure = a malformed project JSON returns an error string naming the field, with no panic. Evidence task-11.txt.
  Commit: Y | feat(wasm): Rietveld fit API

- [x] 12. NOTICE, README and handoff
  What to do / Must NOT do:
  - NOTICE lines for every GSAS-II-derived routine ported here (HessianLSQ, mapvars, background, RB, GetReflPos).
  - A README section "Refinement": recipe, goldens table (case, GSAS-II Rwp, CLAVISXRD Rwp, θ), local-data skip rule.
  - Update `HANDOFF.md` to the current state, keeping its pre-existing content structure.
  Parallelization: Wave 5 | Blocked by: 1–10 | Blocks: F1–F4
  References: `NOTICE`, `README.md`, `HANDOFF.md`.
  Acceptance criteria: `rg -c "HessianLSQ|GSASIImapvars|getBackground|ApplyRBModels" NOTICE` ≥ 4, and the README golden table matches the `final.json` files.
  QA scenarios: happy = grep; failure = n/a (docs). Evidence task-12.txt.
  Commit: Y | docs: refinement notes, NOTICE and handoff

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  - Every Must-have item maps to a passing test named in the evidence files.
  - BLOCKED notes are within the limits set in Todos 1 and 9.
- [x] F2. Code quality review
  - `cargo clippy --release --all-targets -- -D warnings` is clean.
  - An independent `code-reviewer` subagent reviews `src/refine/` and approves, or its findings are fixed.
- [x] F3. Real Manual-QA
  - Fresh `bash scripts/check.sh`, `node tools/wasm_smoke.mjs` and `node tools/fit_bench.mjs`, saved to `final.txt`.
  - Scratch extractions are removed.
- [x] F4. Scope fidelity
  - `git status` shows changes only in `src/`, `tests/`, `tools/`, `fixtures/golden/refine/`, `web/pkg/`, `NOTICE`, `README.md`, `HANDOFF.md`, `plans/`, `.litclaude/`.
  - No UI, image, TOF, gpx-reader or trajectory code.
  - No lab `.dat` in git.

## Commit strategy
- **Commit:** pre-approved by the owner on 2026-11-24 ("계획서 4개 + 단계마다 커밋"). After `start-work complete`, commit grouped by meaning with Conventional Commits from the todo lines, then verify `git log`.
- **Push/tag/deploy:** never during P2-2. Pushing to `main` redeploys Vercel.
- No AI attribution or Co-Authored-By.
- **On resume:**
  - Re-read this plan.
  - Run `git status -sb` and `git log --oneline -3` (pinned start `6adf561`, with `HANDOFF.md` and `.gitignore` modified).
  - Check the golden env with `node .litclaude/tmp/sh.mjs g2.sh smoke.py`. If it fails, STOP with `BLOCKED: golden env`.

## Success criteria
- [x] C001 | channel: cli | test: tests/refine_forward.rs | scenario: forward model incl. background matches GSAS-II at start values
- [x] C002 | channel: cli | test: refine::jacobian | scenario: analytic = numeric; spot columns match GSAS-II
- [x] C003 | channel: cli | test: tests/refine_lsq.rs | scenario: LM recovers synthetic truth; σ within 10 % of GSAS-II
- [x] C004 | channel: cli | test: refine::constraints, refine::rigid | scenario: equivalences, equations, rigid body positions
- [x] C005 | channel: cli | test: tests/refine_synthetic.rs | scenario: single + two-phase synthetic goldens
- [x] C006 | channel: cli | test: tests/refine_ra.rs | scenario: RA examples and TBPB v1 within Rwp 0.3 pp and θ max(2σ, 0.02)
- [x] C007 | channel: cli | test: refine::pseudo | scenario: pseudo-atom swap fits; comparison table
- [x] C008 | channel: cli | test: tools/wasm_smoke.mjs + tools/fit_bench.mjs | scenario: WASM fit PASS within time budget

## Done when

check: `bash scripts/check.sh`

## DoneClaim
start-work may claim done only when:
- C001–C008 pass on fresh runs, with evidence saved;
- every BLOCKED case is recorded with its reason and stays within the limits;
- no lab data is committed;
- `web/pkg` is rebuilt;
- scratch extractions are removed.
