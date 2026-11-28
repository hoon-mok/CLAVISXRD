# clavisxrd-p3a-refinement-robustness — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** The fit stops running away. Every step of a refinement is checked, and a step that gives a non-physical answer is undone and reported. You can fit a pattern without a LaB6 standard, set limits on thermal motion, strain and crystallite size, and see whether the background is eating peaks. Three ready-made routines arrive, the same three ClathRiet 0.2.0 has: identify phases, measure phase fractions, refine the structure. The results page says "stable", "needs review" or "failed" with the reasons.

**Why this approach:** ClathRiet 0.2.0 already solved these problems on the lab's own data, so its rules are carried over one by one, and its published results on the lab examples are the target. The parts that GSAS-II itself computes (intensity extraction, strain and size broadening, background peaks) are checked against our own GSAS-II runs, as before.

**What it will NOT do:** No new guest models (R22/N2, sH populations, Monte Carlo start positions) and no batch processing of in-situ series; those are the next two plans. No machine-learning background. Nothing is pushed or released without your yes.

**Effort:** XL
**Risk:** High — the end-to-end target is another program's result on real data. Our engine differs from it in two known ways (no lab hydrogen-placement module, different background start), so the target is a tolerance, and a miss is reported with its cause.
**Decisions to sanity-check:**
- Target on the lab examples: Rwp within 1.0 percentage point of ClathRiet 0.2.0's value, main phase fraction within 3 points. A miss is written down with the reason; the plan does not tune past three attempts.
- The current default routine stays as it is, so every existing check keeps its answer. The new routines are added beside it.
- Lab patterns stay on this computer. The public repository gets only numbers derived from them.

Your next move: answer the approval question at the end of the chat reply. This is plan A of three (A robustness, B guest models, C workflow).

---

> TL;DR (machine): XL, High risk. Limits + stage transaction/gates, Size/Mustrain blocks, background peaks, Le Bail, Bragg-aware background + diagnostics, NNLS scale start, sample-derived profile, recipes identify/quantify/structure with held blocks and status classes, WASM + web surfaces; GSAS-II goldens for the delegated parts, ClathRiet 0.2.0 VALIDATION table for end-to-end.

## Scope

Series: P3-A (this plan), then P3-B guest models, P3-C workflow. Spec: `.litclaude/deep-interview/clavisxrd-v02-spec.md`. Transcript: `.litclaude/deep-interview/clavisxrd-v02-transcript.md`.

Owner decisions (2026-11-28, chat):
- ClathRiet code may be read, merged or ported freely ("그대로 써도 됨 애초에 같은 협업자임. 코드를 병합해도 되고 잘라써도 되고 마음대로"). This replaces "No ClathRiet code" in `HANDOFF.md:99`. FOX/ObjCryst (GPL) is still not ported. GSAS-II-derived code keeps the NOTICE.
- Order A → B → C.

Sources (local, git-ignored, read only):
- `REF_Notion-2026-11-28/ClathRiet_v2.zip` (ClathRiet 0.2.0, 2026-11-26). App sources are already extracted at `/Users/woojin/.claude/jobs/12b35b1a/tmp/crv2/ClathRiet_release/` (re-extract there if missing; never extract into the repo).
- `REF_Notion-2026-11-28/ClathRiet_Test_feedback_revised.md` (colleague requests 1, 2, 5, 6 partly, 7 belong to this plan).

### Must have
1. **Limits** (`src/refine/model.rs`, `params.rs`): optional `limits` on the project: per parameter name or per class (`guest_uiso`, `host_o_uiso`, `host_h_uiso`, `microstrain`, `size`), each with `min`, `max`, `warn`. Defaults from ClathRiet 0.2.0: guest Uiso max 0.2 / warn 0.15 Å², host Uiso warn 0.1, microstrain max 30000 / warn 10000, size min 0.0101 µm and max 9.99 µm. Values are never clipped; a limit is a gate (see 2).
2. **Stage transaction and gates** (`src/refine/gates.rs` new, `recipe.rs`): every stage of the new recipes runs as checkpoint → least squares → validate → accept or restore. Validate rejects on:
   - Rwp or any value not finite; aborted or singular call; histogram scale ≤ 0; negative phase scale or microstrain; LGmix outside [0, 1];
   - σ² ≤ 0 or γ ≤ 0 anywhere in the 2θ range (ClathRiet `physics.py:47-66`, including the analytic vertex);
   - a cell more than 5 % from the input cell;
   - a limit of Must have 1 passed in a stage that refines that parameter;
   - atom occupancy outside [0, 1]; cage θ = Σ m·f / cages_per_cell > 1 + 1e-6;
   - host O moved more than `host_shift_max` (0.5 Å, minimum image) or changed site multiplicity;
   - joint-scale correlation |r| ≥ 0.98.
   A stage is repeated up to 12 times until two consecutive stable transitions (ClathRiet `gates.py:12-13,47-127`: strict convergence and dRwp 0.002 pp, cell 5e-5 Å, occupancy/Uiso 1e-4, xyz 1e-5, microstrain 2, size 1e-4, LGmix 1e-3). A multi-block stage that is not strict is split into single blocks; a block that still fails is **held** and named in the result.
3. **Size and microstrain** as recipe blocks (`size`, `mustrain`, `lgmix` per phase), with the minor-phase rule: with more than one phase, a phase whose share of Le Bail Bragg intensity is below `minor_phase_share` (0.03) keeps size/microstrain/LGmix fixed and stays out of the cell stages; a phase below `min_weight_fraction` (0.10) keeps its atoms fixed.
4. **Background peaks**: pseudo-Voigt background terms (GSAS-II `peaksList`: position, intensity, σ, γ) in the model, the forward calculation, the gpx importer and the bundle exporter.
5. **Le Bail extraction** (`src/refine/lebail.rs` new): GSAS-II `DoLeBail` behaviour through `Forward::set_f_squared` (`src/refine/forward.rs:209-215`): per-reflection intensities re-partitioned each cycle, 1 and 10 cycle calls, convergence 1e-3.
6. **Background estimate and Bragg-aware update** (`src/refine/background.rs` new, ported from ClathRiet `background.py` and `steps.py:336-418`):
   - initial: asymmetric reweighted penalised least squares baseline (the iARPLS family GSAS-II `calc_autobkg(opt=1)` uses), fitted by `chebyschev-1` with up to 36 terms, relative RMSE ≤ 0.01;
   - update: residual observation − Le Bail Bragg part, weight 0.2 within 1.5·FWHM of a reflection, robust Whittaker smooth (λ = (p/2π)⁴, p = 1.2°/step, Tukey c = 2.5, ≤ 10 iterations), upper envelope clip, Chebyshev refit; adopted only when the Le Bail Rwp improves by ≥ 1 % relative and over-subtraction ≤ 0.01; two passes;
   - broad humps → background peaks (height and prominence ≥ 8× MAD noise, width between max(8× median Bragg FWHM, 3 steps) and 4°, at most 3);
   - diagnostics: over-subtraction fraction (> 0.01), under-subtraction (median residual/σ > 2), bump under a reflection (> 3σ); each becomes a warning.
7. **Scale start by non-negative least squares** (ClathRiet `steps.py:534-583`): per-phase patterns at scale 1, weighted NNLS, phase scales normalised with a Σ = 1 constraint.
8. **Sample-derived profile** (feedback item 1): with no instrument file, seed U V W X Y from the sample (ClathRiet `gsas.py:69-77`, peak picking and least squares `physics.py`), run the 19-step schedule with the forbidden pairs (`schedule.py:17-49`), then fix the values. The result carries `profile_source: "sample-derived"` and the fixed values; the profile can be exported as `.instprm` marked as not a calibrated instrument profile. With an instrument file U V W X Y are never refined in the new recipes.
9. **Recipes** `identify`, `quantify`, `structure` (`src/refine/recipe.rs`, `list_recipes`): step order of ClathRiet `default_*.json`; structure blocks S01–S09 with guest fallback to one group at a time, Uiso recovery (tie SC = LC to the median seed, H at 1.5×; negative Ih Uiso reseeded from the host-O median), global loop (max 12, hold after 2 failed loops, stop on two stable loops or on an Rwp plateau < 0.005 pp twice). `identify` lists unexplained peaks. Result `status`: `stable_candidate`, `needs_review` (any held block, warning or non-strict last call) or `failed`.
10. **WASM and worker**: recipes and limits through `fit_create`/`fit_run`; result gains `status`, `held`, `warnings`, `profile_source`, `fixed`, `background_check` (observed, initial and final background, observed − background, flags); progress events carry stage group, attempt, elapsed and an ETA from completed stage times.
11. **Web**: routine choice in the fit panel; limits editor (guest, host O, host H Uiso; microstrain; size; fixed or refined) in the inspector; background check plot; status, held blocks and warnings in results; unexplained peaks marked on the plot for `identify`; all through commands, strings in en and ko.
12. **End-to-end record**: ClathRiet examples 01 CH4, 02 THF, 07 TBPB and eight frames of 08 in-situ run locally with the new `structure` recipe; table of ours against ClathRiet 0.2.0 in the evidence folder and, as derived numbers only, in the README.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No change to `hydrate_default` or to any existing golden; `tests/refine_synthetic.rs` and `tests/refine_ra.rs` keep passing untouched.
- No `mixed_rigid_body`, `cage_population`, orientation search, MC/SA or MD start positions (P3-B). No `series` batch command, LaB6 `irf` purpose, initial-structure builder or site-symmetry diagnostics (P3-C).
- No ML background. No FOX/ObjCryst code. No pybaselines or SciPy source copied (the algorithms are written from their published descriptions and ClathRiet's own Python).
- Lab patterns, `.gpx` files and PDBs never enter the repository; only derived numbers do. Nothing is extracted into the repo tree.
- No clipping of refined values to make a gate pass. No tolerance widened after seeing a result without a recorded reason.
- No gradients, blur, glow or soft shadows; no fake data in empty states; agent panel stays hidden on phones.
- No push, tag, version bump or npm publish.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust `cargo test --release` (unit tests beside the modules, integration tests in `tests/`), vitest in `web/`.
- Goldens: upstream GSAS-II 5.10.3 through `tools/golden/g2env.py` (environment `gsas2-golden`, `tools/golden/env.md`) for Le Bail, size/microstrain refinement and background peaks. ClathRiet's own unit tests (`tests/test_background.py`, `test_core.py`) are ported as Rust tests for the logic ClathRiet owns.
- Local lab data: environment variable `CLAVISXRD_CLATHRIET` names the extracted `ClathRiet_release` folder; tests that need it skip with a printed reason when it is unset (pattern of `CLAVISXRD_ETOH60`, `tools/golden/make_golden_md_thermal.py`).
- Manual-QA channel per criterion: browser (agent-browser, own session, port 4318; port 4317 belongs to another session) for web criteria; `cli` (cargo test output) for engine criteria.
- Evidence: `.litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-<N>.<ext>`.

## Execution strategy

Bootstrap and PIN (reread before the first todo and on every resume):
- `HANDOFF.md`, this plan, `.litclaude/deep-interview/clavisxrd-v02-spec.md`.
- `git status --short` must show only ` M .gitignore` (REF folder entries) and this untracked plan file and `scripts/p3a_done.sh` before todo 1; both are committed with todo 1. Any other dirty file: stop and report.
- Last release is v0.1.3 (`8015101`). No version bump in this plan; `CHANGELOG.md` gets an "Unreleased" section.
- ClathRiet folder: `/Users/woojin/.claude/jobs/12b35b1a/tmp/crv2/ClathRiet_release/` currently holds the app, docs, tests and example 08 only. Before todo 1, extract from `REF_Notion-2026-11-28/ClathRiet_v2.zip` into that same folder the entries under `ClathRiet_release/app`, `docs`, `tests` and `examples` (all of `examples`, about 60 MB: raw patterns, `structure/`, `irf/`, `_references/`, `expected/`), then `export CLAVISXRD_CLATHRIET=` that folder for every command that needs lab data. If the job folder is gone, use the start-work temp folder instead. ClathRiet `gsas.py` means `app/clathriet/backend/gsas.py` everywhere in this plan.
- Preview for browser QA: `node .litclaude/tmp/preview4318.mjs` (vite preview of `web/dist` on 127.0.0.1:4318) as a background task, stopped after use.
- TDD loop per todo: `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.

### Parallel execution waves
- Wave 1: 1.
- Wave 2: 2, 3, 4, 5 (2 first if run serially; 3 uses the gates of 2 only in its recipe wiring, which lands in 9).
- Wave 3: 6, 7, 8.
- Wave 4: 9.
- Wave 5: 10, then 11.
- Wave 6: 12.
The work is done serially in one session by default; all engine todos touch `src/refine/` and share `model.rs`. Use the `Workflow` tool or worktrees only if the owner asks for parallel lanes; then 4 and 5 are the independent pair (`EnterWorktree`, one lane each, evidence in the same folder, merge before Wave 3).

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2–12 | — |
| 2 | 1 | 9 | 4, 5 |
| 3 | 1 | 8, 9 | 4, 5 |
| 4 | 1 | 6 | 5 |
| 5 | 1 | 6, 8, 9 | 4 |
| 6 | 4, 5 | 9 | 7 |
| 7 | 1 | 9 | 6, 8 |
| 8 | 3, 5 | 9 | 7 |
| 9 | 2, 3, 6, 7, 8 | 10, 12 | — |
| 10 | 9 | 11 | — |
| 11 | 10 | 12 | — |
| 12 | 9, 11 | F1–F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Goldens, local cases and the rule change
  What to do / Must NOT do:
  - `tools/golden/make_golden_robust.py` (GSAS-II 5.10.3 via `g2env`): on the synthetic sI + Ih case of `make_golden_refine.py`, write goldens to `fixtures/golden/robust/`: (a) Le Bail: `DoLeBail` after 1 and after 10 cycles, per-reflection intensities and y_calc; (b) a refinement of isotropic `Size`, `Mustrain` and LGmix from offset start values, per-stage values and σ; (c) a forward pattern with two `peaksList` background peaks.
  - `tools/clathriet_cases.py`: from `$CLAVISXRD_CLATHRIET`, for examples 01, 02, 07 and 08, read the example's `analysis.json`, the raw `.dat`, the `.instprm` or `instrument_values`, and convert `structure/initial.gpx` to a `clavisxrd.project/v1` JSON with the existing importer logic; output to the start-work temp folder, never the repo.
  - Extend `tools/golden/check_fixtures.py` with `check_robust` and `check_clathriet` (files present, hashes in each folder's `manifest.json`, no measured data committed), following `check_refine` (`check_fixtures.py:54-88`).
  - `fixtures/golden/clathriet/validation.json`: the numbers of ClathRiet `docs/VALIDATION.md:10-38` (Rwp, GOF, fractions, θ, per-frame values of 08) with the source line of each.
  - Replace `HANDOFF.md:99` and the spec line with the owner's decision of 2026-11-28; commit the `.gitignore` entries.
  - Must NOT commit any lab pattern, `.gpx` or PDB.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2–12
  References: `tools/golden/make_golden_refine.py:41-105`, `tools/golden/g2env.py`, `tools/golden/env.md`, `tools/golden/make_golden_md_thermal.py` (env-var pattern), `tools/golden/check_fixtures.py`, `src/io/gpx.rs:216-253,479-494`, ClathRiet `docs/VALIDATION.md`, `docs/ANALYSIS_JSON.md`, the `analysis.json` of each example.
  Acceptance criteria (agent-executable): `python3 tools/golden/check_fixtures.py` passes and fails when a file of `fixtures/golden/robust/` is removed (checked once, then restored); with `CLAVISXRD_CLATHRIET` set, `python3 -I tools/clathriet_cases.py --list` prints four cases with phases, wavelength and 2θ range; `git status --short` shows no file under `REF_*`.
  Failure/decision branch: if GSAS-II cannot open a ClathRiet `initial.gpx` because it needs the lab plugin, record which keys fail, read the phase and histogram data with `src/io/gpx.rs`'s pickle reader path instead (it does not import GSAS-II), and continue; if a case still cannot be converted, mark it BLOCKED in `validation.json` with the reason and continue with the others.
  QA scenarios (name the exact tool + invocation): happy = cli, the two commands above; failure = `CLAVISXRD_CLATHRIET` unset → the script exits 2 with "set CLAVISXRD_CLATHRIET". Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-1.txt
  Commit: Y | test(golden): robustness goldens, ClathRiet validation numbers, licence note

- [x] 2. Limits, gates and the stage transaction
  What to do / Must NOT do:
  - Must have 1 and 2: `limits` in `Project` with serde defaults (old projects load unchanged), TS mirror in `web/src/project.ts`; `src/refine/gates.rs` with one function per gate returning a named reason; `recipe.rs` gains a transactional runner used only by recipes that ask for it (`Recipe.transactional`), with checkpoint/restore of the project, the repeat-until-two-stable rule, block splitting and `held` blocks.
  - Port ClathRiet's stability tracker and gate tests (`tests/test_core.py`: convergence classes, two-consecutive-stability, scale correlation) as Rust unit tests.
  - Must NOT clip values; must NOT change the non-transactional path that `hydrate_default` uses.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 9
  References: `src/refine/recipe.rs:25-51,135-219,272-317`, `src/refine/lsq.rs:169-259,427-466`, `src/refine/params.rs:95-125,219-272`, `src/refine/cages.rs:17-21,120-170`, `src/refine/model.rs:17,56-81,333`, `web/src/project.ts:15-54,93,208-213`; ClathRiet `engine.py:130-312`, `gates.py`, `physics.py:13-15,47-66,125-143`.
  Acceptance criteria (agent-executable): `cargo test --release gates && cargo test --release transaction` pass; a test drives a stage that pushes guest Uiso past 0.2 and asserts the project is restored bit-for-bit and the block is held with reason `guest_uiso_max`; `cargo test --release --test refine_synthetic --test refine_ra` unchanged.
  QA scenarios (name the exact tool + invocation): happy = cli `cargo test --release gates` then `cargo test --release transaction`; failure = the restore test above. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-2.txt
  Commit: Y | feat(refine): limits, physical gates and transactional stages

- [x] 3. Size, microstrain and the minor-phase rule
  What to do / Must NOT do:
  - Blocks `size`, `mustrain`, `lgmix` (per phase) in `vary_list`; web `params.ts` gives them their block; the size-boundary rule as a recipe-level recovery after the gate: when a gate rejects a stage with reason `size_min` or `size_max`, the recipe resets that phase's size to 1.0 µm and fixes it, replacing the checkpoint-restored value (ClathRiet `steps.py:471-475`); `minor_phase_share` from Le Bail Bragg intensity share is a function here and is wired in todo 9.
  - Must NOT add anisotropic models.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 8, 9
  References: `src/refine/recipe.rs:86-123`, `src/refine/model.rs:221-227,260-261`, `src/refine/forward.rs:117-129`, `web/src/params.ts:67-94`, `src/io/make_gpx.py:166`; ClathRiet `steps.py:421-429,464-478`, `gsas.py:421-434`.
  Acceptance criteria (agent-executable): `cargo test --release --test robust_sample` reproduces golden (b): final Size, Mustrain and LGmix within 2σ of GSAS-II and Rwp within 0.3 pp.
  Failure/decision branch: if Size and LGmix are too correlated on the synthetic case for GSAS-II itself to converge, regenerate the golden with a wider 2θ range once; if still singular, golden (b) covers Mustrain only and the README says so.
  QA scenarios (name the exact tool + invocation): happy = cli the test above; failure = a recipe naming block `size` for a phase index that does not exist returns a structured error. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-3.txt
  Commit: Y | feat(refine): size and microstrain blocks

- [x] 4. Background peaks
  What to do / Must NOT do:
  - Must have 4: `background.peaks` in the model (serde default empty), evaluation in `forward.rs` with analytic derivatives for intensity and finite differences for position and widths, parameter names `:0:BkPkpos;n` / `BkPkint` / `BkPksig` / `BkPkgam` as GSAS-II, importer reads them instead of warning, exporter writes them.
  - Must NOT add Debye terms.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 6
  References: `src/refine/model.rs:160-166,336`, `src/refine/forward.rs:57-66`, `src/io/gpx.rs:230-253`, `src/io/export.rs`, `src/io/make_gpx.py`, `src/profile.rs:25-42`; GSAS-II `GSASIIpwd.py` getBackground peaks section in `tools/golden/.gsas2-src/`.
  Acceptance criteria (agent-executable): `cargo test --release --test robust_bkgpeaks`: y_calc of golden (c) within the tolerance `tests/refine_synthetic.rs` uses for forward patterns; project JSON round-trip keeps the peaks.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = a peak with γ < 0 is rejected at load with its index in the message. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-4.txt
  Commit: Y | feat(refine): pseudo-Voigt background peaks

- [x] 5. Le Bail extraction
  What to do / Must NOT do:
  - Must have 5: `src/refine/lebail.rs`: per-phase extracted intensities, the GSAS-II re-partition step per cycle, used as a fit mode (`mode: "lebail"`) where structure parameters are not refinable; phases without atoms are allowed in this mode.
  - Read the algorithm from GSAS-II `DoLeBail` and `getPowderProfile` LeBail branch in `tools/golden/.gsas2-src/`; keep the GSAS-II NOTICE comment on ported parts.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 6, 8, 9
  References: `src/refine/forward.rs:32-55,160-163,195-215,230-274,309`, `src/refine/lsq.rs`, `NOTICE`; GSAS-II `GSASIIstrMain.py` DoLeBail, `GSASIIstrMath.py` getPowderProfile.
  Acceptance criteria (agent-executable): `cargo test --release --test robust_lebail`: after 1 and after 10 cycles, extracted intensities of non-overlapped reflections within 1 % and y_calc Rwp within 0.3 pp of golden (a).
  Failure/decision branch: if overlapped-group intensities differ from GSAS-II while the group sums and Rwp agree, accept on group sums and record the partition difference; if Rwp differs by more than 0.3 pp after two diagnosis rounds, STOP and report with the residual plot.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = `mode: "lebail"` with a structure block in the vary list returns a structured error. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-5.txt
  Commit: Y | feat(refine): Le Bail intensity extraction

- [x] 6. Background estimate, Bragg-aware update and checks
  What to do / Must NOT do:
  - Must have 6 in `src/refine/background.rs`: Whittaker smoother (banded solve), asymmetric reweighted baseline, Chebyshev fit of fixed points, residual update with reflection masking, envelope clip, hump finder, the three diagnostics, the adopt rule.
  - Port `tests/test_background.py` (synthetic silica-like halo with a cell hump and dense reflections; diagnostics) as Rust tests with the same thresholds.
  - Must NOT let the background absorb Bragg intensity: the over-subtraction check is part of the adopt rule.
  Parallelization: Wave 3 | Blocked by: 4, 5 | Blocks: 9
  References: ClathRiet `background.py:5-170`, `steps.py:336-418`, `gsas.py:314-380,404-419`, `tests/test_background.py`; `src/refine/forward.rs:57-66`.
  Acceptance criteria (agent-executable): `cargo test --release background`: on the synthetic halo the recovered background is within the bound ClathRiet's test asserts; a pattern where the update raises the Le Bail Rwp is restored unchanged; each diagnostic fires on its constructed case and stays quiet on a clean one.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = fewer than 54 usable points returns an error naming the count. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-6.txt
  Commit: Y | feat(refine): Bragg-aware background with checks

- [x] 7. Scale start by non-negative least squares
  What to do / Must NOT do:
  - Must have 7: Lawson–Hanson NNLS (small dense, own implementation), per-phase unit patterns from `Forward`, normalised phase scales, Σ = 1 equation through the existing constraint machinery, the R00/R01/R02 stage sequence with the hist = 1000 retry.
  Parallelization: Wave 3 | Blocked by: 1 | Blocks: 9
  References: ClathRiet `steps.py:515-583`, `gsas.py:382-402`; `src/refine/constraints.rs:366-458`, `src/refine/quant.rs:29-53`, `src/refine/forward.rs:230-274`.
  Acceptance criteria (agent-executable): `cargo test --release nnls`: a two-phase synthetic pattern with a 95:5 mix and start scales off by 100× recovers both scales within 5 % before any least-squares cycle; a phase absent from the pattern gets the 1e-6 floor.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = all-zero observation returns an error. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-7.txt
  Commit: Y | feat(refine): non-negative least-squares scale start

- [x] 8. Sample-derived profile
  What to do / Must NOT do:
  - Must have 8: profile-source resolution (instrument file > given values > sample-derived), seed values, peak picking with the usability filters and the 3·MAD subset, least-squares U V W X Y, the 19-step schedule with six repeats and the forbidden pairs enforced in `vary_list` for transactional recipes, fixing afterwards, `.instprm` export with the "not a calibrated instrument profile" comment.
  - Port the schedule and UVWXY tests of `tests/test_core.py`.
  - Must NOT refine U V W X Y when an instrument file is present.
  Parallelization: Wave 3 | Blocked by: 3, 5 | Blocks: 9
  References: ClathRiet `inputs.py:178-201`, `steps.py:82-108,262-308,432-491`, `schedule.py`, `physics.py:35-123`, `gsas.py:69-77,227`; `src/refine/model.rs:49-82`, `src/io/export.rs`.
  Acceptance criteria (agent-executable): `cargo test --release profile_source`: a synthetic pattern generated with known U V W X Y and fitted from the seed ends with FWHM(2θ) within 5 % of the truth over the range; a vary list holding U and V together is rejected by name; with an instrument file the profile values are bit-identical before and after.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = the forbidden-pair rejection. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-8.txt
  Commit: Y | feat(refine): sample-derived profile

- [x] 9. Recipes identify, quantify and structure
  What to do / Must NOT do:
  - Must have 9 on top of 2–8: the three recipes in `list_recipes`, step order from ClathRiet `default_identify.json`, `default_quantify.json`, `default_structure.json`; the IRF path of `profile.sample_lebail` (`steps.py:432-484`); structure blocks and the global loop (`steps.py:664-940`); status classes and warnings (`pipeline.py:22-171`); unexplained-peak list for `identify`.
  - Hydrogen update (S03, S06, S08): ClathRiet calls the lab GSAS-II plugin. Here the existing riding ties (host H Uiso 1.2× O, guest H 1.5×) stay and H positions follow their O by the shift of the O (rigid translation of each water's H). The O–H pairing is built once from the start structure: each host H goes to its nearest host O within 1.3 Å (minimum image), and is kept beside the atom roles across stages; an H with no O in range stays fixed and is named in a warning. This difference is recorded in the result as a note.
  - Port the remaining recipe tests (`tests/test_recipe_inputs.py`: parameter ranges, version warnings).
  - Must NOT include `mixed_rigid_body` or `cage_population` model types; a project that needs them gets a structured "not supported yet" error.
  Parallelization: Wave 4 | Blocked by: 2, 3, 6, 7, 8 | Blocks: 10, 12
  References: ClathRiet `registry.py`, `recipe.py`, `steps.py`, `engine.py:231-312`, `pipeline.py`, `app/recipes/*.json`; `src/refine/recipe.rs:51-83,275-317`, `src/refine/cages.rs`, `src/refine/session.rs:89-239`.
  Acceptance criteria (agent-executable): `cargo test --release --test robust_recipes`: on the committed synthetic sI + Ih data `structure` ends `stable_candidate` with θ within max(2σ, 0.02) of the truth and Rwp within 0.3 pp of `hydrate_default`'s; a synthetic pattern with an added 4 % third phase that is not in the model makes `identify` list its three strongest peaks; a case built to blow up guest Uiso ends `needs_review` with the block held and no value past its limit.
  Failure/decision branch: if `structure` is worse than `hydrate_default` on the synthetic case by more than 0.3 pp, diagnose per stage against the stage log (two rounds); if it remains, STOP and report the stage where they part.
  QA scenarios (name the exact tool + invocation): happy = cli the test; failure = the held-block case. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-9.txt
  Commit: Y | feat(refine): identify, quantify and structure recipes

- [x] 10. WASM API and fit worker
  What to do / Must NOT do:
  - Must have 10: result and progress types in `src/wasm.rs`, `src/refine/session.rs`, `web/src/engine.ts`, `web/src/fit-worker.ts`; ETA = mean time of finished stage groups × groups left; rebuild `web/pkg`; extend `tools/wasm_smoke.mjs` to run `quantify` on the synthetic case.
  Parallelization: Wave 5 | Blocked by: 9 | Blocks: 11
  References: `src/wasm.rs:608-638`, `src/refine/session.rs:133-137`, `web/src/engine.ts:69-117`, `web/src/fit-worker.ts:33-58`, `web/src/engine-wasm.ts:12,62-66`, `tools/wasm_smoke.mjs`.
  Acceptance criteria (agent-executable): `wasm-pack build --target web --release --out-dir web/pkg && node tools/wasm_smoke.mjs` prints a `quantify` result with `status` and two weight fractions; `cd web && npx vitest run` passes with a new worker test that sees `held` and `warnings`.
  QA scenarios (name the exact tool + invocation): happy = cli the two commands; failure = cancel during the global loop returns the last accepted state (vitest). Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-10.txt
  Commit: Y | feat(wasm): robustness results, limits and progress

- [x] 11. Web: routines, limits, background check, status
  What to do / Must NOT do:
  - Load `Skill(design:frontend-ui-ux)`, brownfield lane, Terminalcore kit kept, no new style lock.
  - Must have 11: commands `set_limit`, `set_profile_source`, `export_instprm`, and the extended `set_recipe`; fit panel routine choice with a one-line description each; inspector limits table; results: status line, held blocks, warnings, profile source and fixed parameters; background check as a second plot mode (observed, initial and final background, observed − background); unexplained peaks as markers.
  - Strings in `appEn` and `appKo`. Must NOT bypass the command registry; must NOT show the fit controls on phones.
  Parallelization: Wave 5 | Blocked by: 10 | Blocks: 12
  References: `web/src/views/fit.ts:12-125`, `web/src/views/inspect.ts:11`, `web/src/views/plot.ts`, `web/src/commands/core.ts:88-100,715-801`, `web/src/commands/schema.ts`, `web/src/strings.ts:4,430`, `web/src/commands/core.test.ts:451-500`.
  Acceptance criteria (agent-executable): `cd web && npx tsc --noEmit && npx vitest run && npm run build`; the interface probe `node /Users/woojin/.claude/plugins/cache/wjgoarxiv-skills/design/0.1.1/skills/frontend-ui-ux/scripts/interface-probe.mjs http://127.0.0.1:4318/ --out .litclaude/evidence/clavisxrd-p3a-refinement-robustness/probe` exits 0 with no HIGH finding.
  QA scenarios (name the exact tool + invocation): tool=agent-browser session `p3a`, preview on 4318: happy = load `fixtures/golden/refine/syn_si_ch4/data.csv` + `instrument_cu1.instprm`, add the sI CH4 phase, choose `structure`, run; expected = status line shows a class, the background check plot has four curves, screenshot saved; failure = set guest Uiso max to 0.001 and run; expected = `needs_review`, the held block named, the value in the table not above 0.001. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-11/ (png + qa.txt). Cleanup: close the session, stop the preview, `lsof -nP -iTCP:4318 -sTCP:LISTEN` empty, receipt in qa.txt.
  Commit: Y | feat(web): routines, limits, background check and fit status

- [x] 12. Lab examples and documents
  What to do / Must NOT do:
  - `tests/robust_clathriet.rs` (skips without `CLAVISXRD_CLATHRIET`): run `structure` on examples 01, 02, 07 and on the eight 08 frames named in `validation.json`; print ours against ClathRiet 0.2.0.
  - Target: Rwp ≤ ClathRiet + 1.0 pp, main-phase weight fraction within 3 points, no gate-violating value, 08 frames 128 and 134 min both above 90 % sI. The 20 min frame of 08 is recorded only (ClathRiet marks it unresolved).
  - README: a "Refinement routines and checks" section with the derived table and the known differences (hydrogen placement, guest orientation fixed); `CHANGELOG.md` Unreleased; `HANDOFF.md`; copy README to `web/pkg/README.md`.
  - Must NOT tune limits per example; one set of defaults for all.
  Parallelization: Wave 6 | Blocked by: 9, 11 | Blocks: F1–F4
  References: `fixtures/golden/clathriet/validation.json`, `tests/refine_ra.rs:89-123`, `README.md:92-106`, ClathRiet `docs/VALIDATION.md`.
  Acceptance criteria (agent-executable): `CLAVISXRD_CLATHRIET=<path> cargo test --release --test robust_clathriet -- --nocapture` passes and its table is saved as evidence; `bash scripts/check.sh` ends with `CHECK_OK`.
  Failure/decision branch: a case outside the target gets up to three diagnosis rounds (stage log against ClathRiet's `expected/result.json` where it exists). Still outside: the test records it as `KNOWN_GAP` with the measured values and the suspected cause, the README table shows the real numbers, and the todo completes with that gap named in the final report. A case whose input files are absent from the zip is recorded as `BLOCKED` with the missing file and does not count as a gap. If more than two of the eleven runs are gaps, STOP before the documents and report.
  QA scenarios (name the exact tool + invocation): happy = cli the test with the variable set; failure = variable unset → the test prints "skipped: set CLAVISXRD_CLATHRIET" and passes. Evidence .litclaude/evidence/clavisxrd-p3a-refinement-robustness/task-12.txt
  Commit: Y | docs: refinement routines, checks and lab comparison

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [ ] F1. Plan compliance audit
- [ ] F2. Code quality review
- [ ] F3. Real Manual-QA
- [ ] F4. Scope fidelity

F1: every Must have maps to a passing test or evidence file; `f1-checklist.md`. F2: `litclaude:quality-reviewer` and `security-reviewer` on the diff since `8015101` (new parsers of gpx fields, worker messages); findings fixed test-first or answered in `f2-reviews.md`. F3: the todo 11 browser scenarios and the todo 12 table rerun on the final build; ports free afterwards. After F1–F4 and the last commit: `{ echo "commit $(git rev-parse HEAD)"; bash scripts/check.sh; } > .litclaude/evidence/clavisxrd-p3a-refinement-robustness/final-check.txt 2>&1` (the full check, several minutes); `bash scripts/p3a_done.sh` then prints `P3A_DONE`. `scripts/p3a_done.sh` exists already (written with the plan, committed with todo 1) and passes only when every row is ticked, that log ends in `CHECK_OK` for the current commit and nothing tracked is uncommitted. F4: `git diff --stat 8015101` shows no file outside `src/`, `tests/`, `tools/`, `fixtures/golden/{robust,clathriet}`, `web/`, docs and `.gitignore`; `hydrate_default` goldens byte-identical; no tag, no push.

## Commit strategy
One Conventional Commit per todo on `main`, as listed, after that todo's checks pass. No AI attribution lines. No push, tag, version bump or publish in this plan; after F1–F4 the report proposes a version and waits for the owner's yes.

Stop rules: stop and reread state on resume or after an interruption; stop on a dirty worktree that this plan did not create, a missing source folder, a golden environment that cannot start GSAS-II, the same failure three times in a row, or any step that would need a push or a write under a `REF_*` folder.

## Success criteria
- [ ] C001 | channel: cli | test: tests/robust_lebail.rs | scenario: Le Bail intensities and Rwp agree with GSAS-II after 1 and 10 cycles
- [ ] C002 | channel: cli | test: tests/robust_sample.rs | scenario: size and microstrain refine to GSAS-II's values within 2σ
- [ ] C003 | channel: cli | test: tests/robust_bkgpeaks.rs | scenario: a pattern with background peaks matches GSAS-II
- [ ] C004 | channel: cli | test: src/refine/gates.rs::tests | scenario: a stage that passes a limit is undone and its block is held
- [ ] C005 | channel: cli | test: src/refine/background.rs::tests | scenario: the background update is kept only when the Le Bail fit improves and never eats peaks
- [ ] C006 | channel: cli | test: tests/robust_recipes.rs | scenario: structure, quantify and identify give the right answer and status on synthetic data
- [ ] C007 | channel: browser | test: web/src/commands/core.test.ts (vitest) plus the todo 11 agent-browser scenarios | scenario: a user picks a routine, sets a limit, sees status, held blocks and the background check
- [ ] C008 | channel: cli | test: tests/robust_clathriet.rs | scenario: lab examples 01, 02, 07 and eight in-situ frames land within the target of ClathRiet 0.2.0, gaps named
- [ ] C009 | channel: cli | test: tests/refine_synthetic.rs | scenario: the existing default routine and its goldens are unchanged

## Done when

goal: native
check: `bash scripts/p3a_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3a_done.sh` prints `P3A_DONE`;
- C001–C009 pass with evidence under `.litclaude/evidence/clavisxrd-p3a-refinement-robustness/`, or C008 carries named `KNOWN_GAP` rows within the allowed two;
- both reviews of F2 are answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- nothing was written under a `REF_*` folder and no lab file is tracked by git;
- no push, tag, version bump or publish happened; the final report proposes the next version and asks.
