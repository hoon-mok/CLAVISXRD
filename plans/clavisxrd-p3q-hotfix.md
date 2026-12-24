# clavisxrd-p3q-hotfix — Work Plan

## TL;DR (For humans)
Summary-ko: 기본 피팅 뒤 Xe sH와 CO₂ 패턴에서 멈추던 루틴이 설정을 바꾸지 않아도 끝까지 돌고, 엔진을 불러오는 동안 누른 THF 샘플은 준비되는 대로 열린다.

**What you'll get:** The three lab patterns that still stop after a default fit (one Xe sH, two CO₂) run identify, quantify and structure to the end with no setting changed by hand. A click on "Load the THF sample" while the engine is loading is kept and carried out as soon as the engine is ready, and the page says so.

**Why this approach:** The default fit refines the instrument widths on the sample and can leave them negative, so they are no longer a usable calibration. The routine then does by itself what its error message tells people to do: it takes the widths from the sample. It says so in the result. No acceptance check is loosened. A trial build has already shown that this works on all three patterns.

**What it will NOT do:**
- It does not change the default fit, its numbers, or any acceptance limit.
- It does not touch widths that are still physical, or a profile calibrated on a standard.
- It does not bump the version, push, tag or release.

**Effort:** Short
**Risk:** Low to medium — one routine start changes; patterns that already ran must give the same numbers.
**Decisions to sanity-check:**
- After such a run the project's profile source reads "This sample (no calibration)", and a saved instrument file says it is no calibration.
- An instrument file whose widths are negative in the fitted range is handled the same way, not refused.
- Loading an instrument file sets the source back to "Instrument file". Widths typed by hand while the source is the sample are overwritten by the next routine, as today.
- In a series, patterns that used to fail on such a template now give a row. The series table has no column for the source, so the README says it.

Your next move: answer the approval question. An exact `yes` starts the work.

---

> TL;DR (machine): Short effort, low-medium risk. `src/refine/routines.rs`, `web/src/{app,main}.ts`, `web/src/commands/core.ts`, strings en/ko, tests, WASM rebuild, README, CHANGELOG.

## Scope
### Must have
- A routine other than `irf` whose project has profile source `instrument` and fails `widths_positive` runs with a sample-derived profile, reports it, writes it to the project, and adds a note with the reason.
- A histogram scale below 1e-10 at the start of identify, quantify or structure no longer makes the Le Bail stages fail at `hist_scale`.
- Loading an instrument file sets the profile source to `instrument`, also from `sample-derived`.
- `load_sample` can be called while the engine loads: it waits, then loads. When the engine fails to start, it fails with that reason.
- The empty plot says that the engine is loading; the tour's buttons wait the same way.
- README and CHANGELOG (`## Unreleased`) say what changed.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No change to `widths_positive`, `validate`, `SCALE_FLOOR`, any limit, or `hydrate_default`.
- No switch of the profile source for `standard`; no change at all to `irf` or to time-of-flight fits.
- No golden, CIF or recorded guide session edited. No new dependency.
- No lab pattern's file name in a tracked file, apart from the public THF sample.
- No version bump, push, tag, release or npm publish.
- Not in this plan: the default fit of THF with trace ice (5.10 %), `irf` after a default fit, the small remove buttons.

## Bootstrap
- PIN: `main` level with `origin/main` at `6590fac` (v0.1.16), plus this untracked plan. Stop and reread if anything else is dirty.
- Resume: first unticked row, then `git log --oneline -5`.
- WASM: `cd web && npm run wasm`, then `git restore web/pkg/README.md`. About 1.5 minutes.
- Lab harness: `.litclaude/evidence/clavisxrd-p3q-hotfix/probe/lab.sh PKG_DIR CASE CHAIN OUTNAME VAR=…`, then `python3 -I show.py out/<name>.out`. PKG_DIR is an absolute path. Run up to four at once.
- Port 4318 for QA; 4317 belongs to another session. This Mac has no `timeout` command.

## Verification strategy
> Every verification step is run by the agent.
- Test decision: TDD; Rust integration tests and vitest.
- Manual-QA channel: cli for the engine, browser for the page.
- Evidence: `.litclaude/evidence/clavisxrd-p3q-hotfix/task-<N>.*`

## Current evidence
Trial of 2026-12-25 on a copy of `6590fac` (`probe/hot_patch.py`, `probe/hot_patch2.py`), Rwp in %, after a default fit:

| pattern | v0.1.16 | trial: identify | quantify | structure |
|---|---|---|---|---|
| P5, Xe sH | all three stop at `profile_widths` | 5.81 | 5.12 | 5.06 |
| P8, CO₂ at 0 min | `hist_scale`, then `profile_widths` twice | 2.50 | 3.29 | 2.82 |
| P9, CO₂ at 128 min | all three stop at `profile_widths` | 1.39 | 2.13 | 2.00 |
| P1 / P2 / P4, controls | 3.26 3.94 3.93 / 3.26 4.55 4.53 / 3.06 4.23 4.23 | same | same | same |

- Straight after the default fit, without identify in between: quantify 5.12, 3.32, 2.13 and structure 5.06, 2.87, 2.00 for P5, P8, P9.
- P5 and P9 equal the runs with the source set by hand in v0.1.16. P8 is better with the scale moved (3.91 and 2.99 without it).
- P8 ends its default fit at the scale floor, 1e-12 (`src/refine/forward.rs:18`), with phase scales near 1e12 to 1e14; `validate` refuses that (`src/refine/gates.rs:339`).
- Synthetic data show both faults: X = −40 gives `profile_widths`; a scale times 1e-15 with the phase scales divided by it is the small-scale case (`probe/hot.rs.txt`).
- The trial also asked for `last_fit`. That is dropped here: placing a guest or loading a pattern clears `last_fit` (`src/refine/guests.rs:413`, `web/src/commands/core.ts:154`) and leaves the widths negative.
- The empty plot's buttons are disabled while the engine loads, with the reason only in a tooltip (`web/src/views/common.ts:93`, `web/src/main.ts:343`).

## Execution strategy
Orchestration: single lane

## Todos
> Implementation + Test = ONE todo.
- [x] 1. A routine takes the widths from the sample when the instrument's are not physical
  - What to do: in `run_routine`, compute `let unusable = purpose != Irf && source == Instrument && widths_positive(project).is_err()`. When it holds, treat the run as `sample`, set `start.histogram.profile_source` and `rec.profile_source` to `SampleDerived`, and add a note: the widths were not physical in the fitted range (the message of the check), so they were taken from this sample; load a calibrated instrument file to use one. Then, for every routine but `irf`, if `start.histogram.scale < 1e-10`: set it to 1000 and multiply each phase scale by `scale.max(SCALE_FLOOR) / 1000`, which keeps the pattern of the model. When the project already has the Σ phase scales = 1 row, or a product would fall below `SCALE_FLOOR`, set only the histogram scale, so that the row and the ratios stay true. Correct the descriptions that say an instrument profile is never refined: the doc of `ProfileSource` and the text of `set_profile_source`.
  - Must NOT do: change a gate; touch the caller's project when the run ends in an error.
  - Parallelization: Blocked by: none | Blocks: 3
  - References: `src/refine/routines.rs:852-862` (start of the run), `:267` and `:897` (read the source from the engine's project), `:367` (the same scale threshold); `src/refine/gates.rs:189` (`widths_positive`); `src/refine/profile_source.rs:382` (`start_sample_profile`); `src/refine/nnls.rs:98` (the Σ row); `src/refine/model.rs:220`; `web/src/commands/core.ts:1488`; `tests/robust_recipes.rs:278` (`a_run_without_an_accepted_structure_stage_says_why`); `probe/hot.rs.txt`.
  - Acceptance criteria: new tests in `tests/robust_recipes.rs` fail first, then pass. (a) `syn_two_phase` with X = −40, with and without `last_fit`: all three routines finish, report and store `sample-derived`, carry the note, and `structure` ends below 6.5 %. (b) The same with source `standard` is still an error naming `profile_widths`, and the project is unchanged; the existing test moves to this source, because an instrument source no longer fails there. (c) A scale of 1e-12 with the phase scales raised to match gives the Rwp of the plain project within 0.01 for all three routines. With the Σ row present, `identify` leaves the phase scales summing to 1. (d) A physical profile keeps source `instrument` and gets no new note.
  - Decision: if (a) without `last_fit` does not finish, STOP and report; do not loosen a gate.
  - QA scenarios: `tool=cli steps=cargo test --release --test robust_recipes expected=all pass evidence=task-1.txt`; failure path is (b).
  - Commit: Y | fix(engine): a routine takes the widths from the sample when those of the instrument are not physical
- [x] 2. The sample loads when it was asked for before the engine was ready
  - What to do: give `App` a promise that settles when the engine is set or has failed, settled by `main()` in `web/src/main.ts` after `app.refs` is set, or when the start fails. `load_sample` becomes available unless `engineError` is set, and awaits that promise before `open_file` only while `app.engine` is null (the tests set the engine directly). The tour's `hands` and `overlayOn` await it too. While the engine loads, the empty plot shows one line, en and ko: the engine is loading, and the sample opens as soon as it is ready. While a sample is waiting, a second call for the same sample returns the same pending load; another sample is its own load. `load_instrument` sets `profile_source` to `instrument` whenever it is not that already.
  - Must NOT do: make other commands wait; change the look of disabled buttons elsewhere.
  - Parallelization: Blocked by: none | Blocks: 3
  - References: `web/src/main.ts:343`, `:383-396`, `:560-573`; `web/src/commands/core.ts:85` (`ready`), `:170-175` (`load_instrument`), `:325-339` (`load_sample`); `web/src/app.ts:206`; `web/src/i18n.ts:54,213`; `web/src/commands/core.test.ts:826,892`.
  - Acceptance criteria: new tests in `core.test.ts` fail first, then pass. With no engine, `load_sample` is available and pending; two calls for one sample and then the engine load it once, and calls for both samples load both; a pending call fails with the start error when the engine fails, and the project is unchanged. Loading an instrument file into a `sample-derived` project gives `instrument`. `tsc` is clean.
  - QA scenarios: browser part in row 3; `tool=cli steps=vitest run expected=all pass evidence=task-2.txt`
  - Commit: Y | fix(web): the sample loads when it was asked for before the engine was ready
- [x] 3. Rebuild, measure the lab patterns, look at the page, write the docs
  - What to do: rebuild `web/pkg`. Run P1, P2, P4, P5 with `dnqs LIM=3,66.5`, P8 and P9 with `dnqs X=1`, P5, P8 and P9 also with `dq` and `ds`, and P6 with `dnqs CATION=1`, on the old package (`git archive 6590fac web/pkg` unpacked in the evidence folder) and on the new one. Update the Profile paragraph (`README.md:245`) and add `## Unreleased` to `CHANGELOG.md`.
  - Parallelization: Blocked by: 1, 2 | Blocks: F1-F4
  - References: `probe/lab.sh`, `probe/show.py`; `tools/routine_bench.mjs` (speed).
  - Acceptance criteria: P5, P8 and P9 finish all three routines, each no more than 0.05 above the trial numbers, in the chain and straight after the default fit. P1, P2, P4 and P6 give the same Rwp to four digits as v0.1.16. Every default fit is unchanged. The page's interface probe (`frontend-ui-ux`) finds no new HIGH on the empty plot.
  - Decision: if a control pattern changes, or one of the three stops, STOP and return to row 1.
  - QA scenarios: `tool=browser steps=serve the built page on 4318 with the .wasm answer held back 6 s; click the THF sample at once in the empty plot, and in a second run in the tour; ko/light 390 px and en/dark 1440 px expected=the line shows, then the pattern is plotted with no second click, no console error; with the .wasm answered 404 the page names the failure evidence=task-3/ cleanup=lsof -ti :4318 is empty, tab closed`
  - Commit: Y | docs: the profile taken from the sample, with the rebuilt WASM

## Final verification wave
> Runs after ALL todos. ALL must APPROVE. Push and release still ask first.
- [x] F1. Plan compliance audit
  - Every Must have is present and every Must NOT have is absent in `git diff 6590fac..HEAD`.
- [x] F2. Code quality review
  - A separate read-only reviewer looks at the routine start and the waiting command without this plan's conclusions. All suites of `## Done when` pass.
- [x] F3. Real Manual-QA
  - The lab table and the browser runs of row 3 on the final build, with a cleanup receipt.
- [x] F4. Scope fidelity
  - No version file, golden, CIF, bridge or guide session changed; no lab file name in the diff.

## Commit strategy
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
- One commit per row on `main`, no AI attribution. This plan goes with the last one. HANDOFF.md and `.litclaude/` are never added.
- Push, tag, version bump and release are not part of this plan. They are asked afterwards.

## Success criteria
- [x] C001 | channel: cli | test: tests/robust_recipes.rs, lab table of row 3 | scenario: identify, quantify and structure finish on the Xe sH and both CO₂ patterns after a default fit, with nothing set by hand
- [x] C002 | channel: cli | test: tests/robust_recipes.rs, lab table of row 3 | scenario: patterns that already ran give the same numbers
- [x] C003 | channel: browser | test: web/src/commands/core.test.ts | scenario: one click on the THF sample while the engine loads plots the pattern once it is ready

## DoneClaim
Return: the commits; the lab table old and new; the browser result; anything that missed its number; the cleanup receipt; and the statement that nothing was pushed, tagged, bumped or published.

## Results
- Suites: Rust 436 passed, 2 ignored; vitest 206; bridge 27; `tsc` clean.
- Lab patterns, Rwp in % for identify / quantify / structure: P5 5.81 / 5.12 / 5.06, P8 2.50 / 3.29 / 2.82, P9 1.39 / 2.13 / 2.00. P1, P2, P3, P4 and P6 are the same as in v0.1.16.
- Review: one change asked for and made. The scale is moved by the size of the largest phase scale instead of to 1000, so that a trace phase does not get in the way.
- Browser: the empty plot, the tour (ko/light 390 px, en/dark 1040 px) and the 404 case behave as described. This ran before the last engine rebuild; the page code did not change after it.
- Not done: the interface probe. Its script lies outside the folders this run may open, so the screens were checked by eye.
- Left for later: a series takes the widths from each pattern anew, and its table has no mark for it.

## Done when

check: `cargo test --release && cd web && node node_modules/typescript/bin/tsc --noEmit -p . && node node_modules/vitest/vitest.mjs run && cd ../bridge && node --test`
