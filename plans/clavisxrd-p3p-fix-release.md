# clavisxrd-p3p-fix-release — Work Plan

## TL;DR (For humans)
Summary-ko: 틀리거나 막히던 결과 7가지를 고치고, 피팅을 약 3배 빠르게 하고, θ > 1 경고와 저장 안내를 넣는다.

**What you'll get:** The faults that make CLAVISXRD show a wrong number or stop on an ordinary path are fixed. A guest you place by hand is refined as one molecule. The checked routines run after a default fit. A fresh sH project fits. A LaB₆ standard can be calibrated. Fits run about three times faster. The page warns when a cage occupancy ends above 1 by more than its σ, and the browser asks before you leave with unsaved work.

**Why this approach:** The two halves of the "routines are blocked" fix land in a fixed order, because the new template alone turns the THF error into a wrong result (Rwp 69.5 %). The speed change is taken first: it changes no number, and it makes every later test run faster.

**What it will NOT do:**
- It puts no cap on θ. The warning changes no refined value.
- It does not bump the version, push, tag, release or publish. Those wait for a separate yes.
- It adds no new feature and does not change the number of background terms.

**Effort:** Medium
**Risk:** Medium — the acceptance gates of the checked routines change, so the golden and lab tests decide whether the change stays.
**Decisions to sanity-check:**
- The tutorial's own THF sample ends at θ 1.012 ± 0.003, which is above 1 by more than σ, so new users will see the warning there.
- A routine whose result carries such a θ is marked "needs review", no longer "stable candidate".
- The Xe sH lab pattern is expected to stay blocked after a default fit, but with a message that names the reason and the way out.

Your next move: answer the approval question below. An exact `yes` starts the work.

---

> TL;DR (machine): Medium effort, medium risk. Rust engine (profile, guests, gates, engine, routines, cages, series, builder), web commands and views, WASM rebuild, docs. Backlog items 1.1–1.7, 2.1, 4.1 and the θ > 1 warning.

## Scope
### Must have
- 2.1: per-peak constants computed once, in all three callers, with byte-identical routine JSON.
- 1.1: `place_guest` adds the equations of the guest it places, and refuses a cage whose θ would sum above 1.
- 1.2 (b): the occupancy, cage θ, cage sum and negative-Uiso gates compare with the value at the start of the run. When no Rietveld stage is accepted, the error names the most frequent reason.
- 1.2 (a) and 1.6: the phase template starts with microstrain Lorentz mix 0, in the web app and in the builder.
- 1.3: `add_phase` scales a cage whose θ lies in (1, 1.002] to exactly 1.
- 1.4: "replace" says how many atoms went, warns when it removed none while loose guest atoms remain, and starts switched on when a phase brought its own guest.
- 1.5: a routine resets the microstrain start value beside the mix and the size.
- 1.7: the θ and hydration number of a minor phase carry no σ, are labelled "not refined, start value", and stay out of the series θ.
- θ warning: a cage or cage sum above 1 by more than σ is marked in the result, shown in en and ko, returned to agents, and makes a routine's status "needs review".
- 4.1: the browser asks before the page is left with unsaved project changes.
- README and CHANGELOG (`## Unreleased`) say what changed.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No cap or bound on θ in any fit. No change to `THETA_SLACK`.
- No edit of `fixtures/structures/*.cif` or of a golden value to make a test pass.
- No `patch/sf.rs` or `patch/jacobian.rs`: they change the last digits for almost no gain.
- No change to the background term count, to `hydrate_default`'s stages, or to the recorded guide session.
- No new dependency. No file name of a lab pattern in a tracked file.
- No version bump, push, tag, release or npm publish.
- Every UI string in en and ko; kit tokens only, radius 0, no gradients.
- HANDOFF.md and `.litclaude/` are never committed.

## Bootstrap
- PIN: `git status -sb` shows `main` level with `origin/main` at `e386af8`, plus the untracked `plans/clavisxrd-p3p-backlog.md` and this plan. Stop and reread if anything else is dirty.
- Resume: the first unticked row below, then `git log --oneline -8`. A ticked row is done.
- Baseline before row 1: save the routine JSON of the current WASM with `tools/routine_bench.mjs` and the time of the full Rust suite to the evidence folder.
- WASM builds: `wasm-pack build --mode no-install` with the cached wasm-bindgen 0.2.130 on PATH, then `git checkout web/pkg/README.md`.
- Slow commands: build the test binaries once with `cargo test --release --no-run`, then run them in parallel. Start long ones in the background.
- Ports: QA uses 4318 only. 4317 belongs to another session.

## Current evidence
- Ranked source with measurements: `plans/clavisxrd-p3p-backlog.md`. Reports: `.litclaude/evidence/clavisxrd-p3p-backlog/` (`review-r5-lab.md` for 1.2, 1.3 and 1.6; `review-r4-paths.md` for 1.4 and 1.5; `review-r2.md` for 1.1).
- Speed, measured in WASM: default fit 1.41 → 0.47 s, structure 11.0 → 3.9 s; routine JSON byte-identical; 425 tests passed.
- The gate change was tried on a scratch copy: the library tests and every golden and lab suite that was run passed, `series_lab` was not run. THF structure after a default fit 4.20 % with (a) and (b) together.
- With mix 0 the default THF fit keeps Rwp 6.362 %; only the instrument's Y and U move (`review-r4-paths.md:56`).

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust with `cargo test --release`, web with vitest on the rebuilt WASM.
- Manual-QA channel: browser (agent-browser on `vite build` + `vite preview --port 4318`), and the command layer on the real WASM for the lab patterns.
- Evidence: `.litclaude/evidence/clavisxrd-p3p-fix-release/task-<N>.<ext>` (git-ignored).

## Execution strategy
### Parallel execution waves
One checkout and one writer, so the rows run in order. Only test binaries and measurements run side by side.

### Dependency matrix
| Row | Needs first | Same lane as | Runs with | Who must act besides Claude |
| --- | --- | --- | --- | --- |
| 1 | none | repo checkout | none | none |
| 2 | 1 | repo checkout | none | none |
| 3 | 1 | repo checkout | none | none |
| 4 | 3 | repo checkout | none | none |
| 5 | 2, 3, 4 | repo checkout | none | none |
| 6 | 5 | repo checkout | none | none |
| 7 | 5 | repo checkout | none | none |
| 8 | 5, 6, 7 | repo checkout | none | none |
| 9 | 8 | repo checkout | none | none |

Orchestration: single lane

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Each row follows PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD.
- [x] 1. Engine: compute the constants of a peak once (2.1)
  - What to do: put the per-peak part of `pseudo_voigt` and `fcj_voigt` into two small structs, as in the scratch patch, and let `add_peak`, `unit_peak` and `peak_weights` build the peak once and evaluate it per grid point. Make the two public functions thin wrappers over the structs, so the formula stands in one place. Drop the patch's unused `sig` and `gam` fields.
  - Must NOT do: reorder a floating-point operation; touch `src/sf.rs` or `src/refine/jacobian.rs`.
  - Parallelization: Blocked by: none | Blocks: 2, 3
  - References: `src/profile.rs:24-42,90-135`; `src/pattern.rs:86,106,132`; `.litclaude/evidence/clavisxrd-p3p-backlog/patch/profile.rs` and `patch/pattern.rs` (the third caller is not converted there); `tests/golden.rs:116` and `tests/golden_tof.rs:90` use the public functions.
  - Acceptance criteria: a new test in `src/profile.rs` compares the struct with a copy of the old formula, kept in the test, bit for bit over positions below and above 45°, `gam` 0 and above, and S/L 0 and above. The full Rust suite passes. Routine JSON before and after is identical (`cmp`).
  - Failure branch: if one bit differs, find the reordered operation; do not loosen the comparison.
  - QA scenarios: `tool=cli steps=node tools/routine_bench.mjs and node tools/fit_bench.mjs on the old and the new WASM expected=identical JSON and the default fit at least 2x faster evidence=task-1.txt`
  - Commit: Y | `perf(engine): compute the constants of a peak once`

- [x] 2. Engine: a placed guest is one molecule, and a cage holds at most one (1.1, second half of 1.4)
  - What to do: in `place_guest`, after the cage group is pushed, add those rows of `hydrate_constraints` that name an atom of the new guest and are not there yet. Refuse a θ that brings the sum of the cage above 1 (rounded to 1e-9, as the builder does); the message names the guests, their θ and the way out (replace, or remove the guest first). A guest that joins a cage marked full takes the mark over, and the sum must then be 1.
  - Must NOT do: add rows for other guests or for the host. A `.gpx` that carries its own ties would then fail with "redundant constraints".
  - Parallelization: Blocked by: 1 | Blocks: 5
  - References: `src/refine/guests.rs:195-254` (`place_guest`), `:286` (template path); `src/refine/cages.rs:166-230`; `src/refine/builder.rs:200-228` (sum check, message style, row dedupe) and its test that compares `constraints` in order; `tests/guests_place.rs:197-213`.
  - Acceptance criteria: new tests in `tests/guests_place.rs` fail before and pass after: the rows of a placed THF equal those of `hydrate_constraints` for its atoms; no duplicate rows after `hypothesis` or `build`; R22 0.8 + N2 0.6 in one cage is refused and the project is unchanged; `hypothesis SC_LC` still works. All guest suites and the builder tests pass.
  - QA scenarios: `tool=cli steps=place THF with replace on the bundled sample, run hydrate_default expected=converged, θ between 1.005 and 1.02, σ below 0.01, hydration number near 16.8 evidence=task-2.txt`
  - Commit: Y | `fix(engine): a placed guest brings its hydrate equations, and a cage holds at most one molecule`

- [x] 3. Engine: gates judge what a run changed, and say why nothing was accepted (1.2 b, 1.5)
  - What to do:
    1. Give `Check` the project at the start of the run (`Option<&Project>`; `None` keeps the absolute rule). An occupancy, a cage θ or a cage sum may not exceed max(1, its own start value) + `THETA_SLACK`, per cage and not per phase. A negative Uiso may not fall below min(0, its start value).
    2. Count accepted and refused calls of `Engine::stage` that run with `structural: true` (one `rietveld_stage` makes up to four of them; the held entries are counted the same way). When quantify or structure ends with no accepted one and was not cancelled, return an error with the most frequent refusal code, its count and its message. For `profile_widths`, add that the profile source can be set to the sample. Use the same reason in place of "nothing could be refined".
    3. Set `mustrain.value` to 1000 beside `mix` and `size` in the Le Bail part.
  - Done differently (2026-12-24): step 3 as written moved a golden test (`quantify_reads_strongly_overlapped_phases`, 0.025 against a limit of 0.02), so the failure branch below applies. The value goes back to 1000 only for a project that was fitted before (`last_fit` is set), at the start of the Le Bail part, and a minor phase keeps the value it was given. An edit that drops `last_fit` (a new pattern, a removed phase, a guest put in or out) keeps the microstrain of the earlier fit, as before. Added beside the plan: `given_outside` warns of a Uiso below zero and of a host occupancy above 1 that the run was given and no stage replaced. `a_cage_filled_past_one_is_rejected_by_name` starts from a sum of 1.0 now, since a run that is given 1.1 may keep it.
  - Must NOT do: relax the width, cell, contact or host gates; change `THETA_SLACK`; cap θ.
  - Parallelization: Blocked by: 1 | Blocks: 4, 5
  - References: `src/refine/gates.rs:258-268,349-392`; `src/refine/engine.rs:88-149,295-301,439-454`; `src/refine/routines.rs:313-314,974`; `Check` literals at `tests/guests_search.rs:195`, `tests/guests_mixed.rs:132`, `tests/guests_orientation.rs:171,182` and in the unit tests of `gates.rs`; `review-r5-lab.md` "The fixes, tested" (the scratch version allowed the largest start θ of the whole phase; that is too loose).
  - Acceptance criteria: new unit tests in `gates.rs`: a start θ of 1.02 passes unchanged, 1.03 is refused, and a second cage that started at 0.9 is still refused at 1.01; a start Uiso of -0.02 passes unchanged and is refused at -0.03; without a start project the old verdicts stand. A routine test: a second `quantify` is not worse than the first by more than 0.05 percentage points, and the microstrain an earlier fit left makes no difference (corrected: it may end better, from the cell the first one found). The full suite passes, `refine_ra`, `robust_lab`, `irf_lab` and `series_lab` included.
  - Failure branch: if a golden or lab number moves because of step 3, keep the golden, reset only when the value came from an earlier routine, and record it here. If a lab number moves because of step 1, STOP and report it before going on.
  - QA scenarios: `tool=cli steps=THF sample: hydrate_default, then quantify, then structure expected=both routines end without the error, structure Rwp below 5 % evidence=task-3.txt` (run again in row 5 with the new template)
  - Commit: Y | `fix(engine): the gates of the checked routines judge what a run changed, and name the reason when nothing is accepted`

- [x] 4. Engine: mark a θ above 1, and an occupancy that was not refined (1.7, θ warning)
  - What to do:
    1. Add `above_one: bool` to `CageRow` and `CageSum`, written only when true: θ - 1 is larger than σ, or larger than 0.002 when there is no σ (three-digit occupancies of a reference round to 1.0008).
    2. A routine with a marked cage or sum ends as `needs_review`: add that condition to the `StableCandidate` test at `src/refine/routines.rs:1042` (the occupancy is ready at `:1037`).
    3. For phases in `minor_structure`, drop σ from their θ, sums and hydration number, and leave their θ out of the series row, so that the CSV cell is empty and the chart has a gap. `quantities` in `web/src/workflow.ts:21` lists θ from the first finished row only; take the θ names from all rows, or a phase that is minor in the first pattern could never be charted.
  - Must NOT do: add an English sentence to `warnings` for this; the page writes it in the user's language. Change a refined value.
  - Parallelization: Blocked by: 3 | Blocks: 5
  - References: `src/refine/cages.rs:232-357`; `src/refine/routines.rs:935-953,1009-1046`; `src/refine/series.rs:70-88,276,290-316`; `tests/series_lab.rs:96-105`; `web/src/engine.ts:127,164-166`.
  - Acceptance criteria: unit tests: 1.012 ± 0.003 is marked, 1.007 ± 0.008 is not, 1.0008 without σ is not, 1.05 without σ is; a result without a marked row serialises exactly as before; a two-phase structure run with a phase under 10 wt% reports it without σ and leaves it out of `Row.theta`; a vitest case with a first row that lacks a θ still offers it in the chart. The full suite passes.
  - QA scenarios: `tool=cli steps=print the occupancy JSON of the THF default fit expected="above_one": true on the LC row evidence=task-4.txt`
  - Commit: Y | `feat(engine): mark a cage occupancy above 1, and one that was not refined`

- [x] 5. Template, reference start and WASM rebuild (1.2 a, 1.3, 1.6)
  - What to do: set the microstrain mix of a new phase to 0 in `add_phase` and in `build` (there the closure at `builder.rs:178` gives size and microstrain the same mix, so the mix becomes its second argument). In `add_phase`, after a cage group is pushed, divide the occupancies of a group with θ in (1, 1.002] by θ. Rebuild `web/pkg` from rows 1 to 5.
  - Must NOT do: land before row 3; change the size mix, the microstrain value or a CIF file.
  - Parallelization: Blocked by: 2, 3, 4 | Blocks: 6, 7, 8
  - References: `web/src/commands/core.ts:481-512`; `src/refine/builder.rs:178-187`; `web/src/commands/core.test.ts:733-796` (tour tests; the θ bound 0.7 to 1.4 at `:775` can be tightened now); `.litclaude/evidence/clavisxrd-p3p-backlog/bad.test.ts` (θ harness).
  - Acceptance criteria: vitest cases on the rebuilt WASM: after `add_phase` every cage θ of sI-CH4, sII-THF and sH-Xe-NH is at most 1; the tour's search step ends converged with θ below 1.05; the default THF fit keeps Rwp 6.36 ± 0.01 %; default fit then `quantify` and `structure` end without an error, structure below 5 %; `irf` on the golden standard still passes. `npx vitest run` passes.
  - Failure branch: if the default THF Rwp moves by more than 0.01, STOP: the guide's recorded session would no longer match the page.
  - QA scenarios: `tool=cli steps=vitest harness on web/pkg expected=the values above evidence=task-5.txt`
  - Commit: Y | `fix: a new phase starts with a Gaussian microstrain and no cage above 1` (with `web/pkg`)

- [x] 6. Web: replace says what it did, θ warning, unrefined label (1.4, 1.7, θ warning)
  - What to do:
    1. `place_guest` returns `removed` and logs it. With `replace` on, 0 removed and non-water atoms in no cage group left in the phase, log a warning that names their number and says to undo, add them to a cage and place the guest again (corrected: the page has no command that deletes atoms).
    2. The replace checkbox starts checked when the phase has a cage group without a guest name.
    3. Results show one warning per marked cage or sum, in en and ko: the θ ± σ, that one cage holds at most one molecule, and what to check (background, atom positions, scale). The value itself stays as refined.
    4. The θ and hydration number of a phase in `minor_structure` read "not refined, start value" in both places where Results print them.
    5. Types in `engine.ts`; `get_results` already passes `occupancy` through; the tool texts of `place_guest` and `get_results` mention the new fields.
  - Must NOT do: turn `replace` on by itself for an agent call that left it out; the sum check of row 2 answers that call with a clear error.
  - Parallelization: Blocked by: 5 | Blocks: 8
  - References: `web/src/commands/core.ts:374-385,1123-1172`; `web/src/views/inspect.ts:313-330`; `web/src/views/fit.ts:177-239`; `web/src/strings.ts:116,141,1013,1038`; `web/src/engine.ts:127,164-166`; `web/src/commands/core.test.ts:578-600,867-895`.
  - Acceptance criteria: vitest: placing THF on a CIF-imported sII-THF with replace logs the warning and returns `removed: 0`; on the built-in reference it returns the number removed; the results view holds the θ warning in both languages for a marked row and none for an unmarked one; the minor label shows. `tsc --noEmit` and the i18n test pass.
  - QA scenarios: `tool=browser steps=tour to the fit, open Results in en/dark and ko/light at 1440 and 390 px expected=the warning is readable, nothing overflows, no console error evidence=task-6/*.png`
  - Commit: Y | `feat(web): say what replace removed, warn when a cage ends above 1, and label values that were not refined`

- [x] 7. Web: ask before leaving with unsaved work (4.1)
  - What to do: keep the project of the last save in `ProjectStore` (`kept`, with a getter `unsaved`; the project itself and not its revision, so that an undo back to the saved state counts as saved). `export_project`, `open_project`, `load_gpx` and `reset` set it. `main.ts` adds one `beforeunload` listener that calls `preventDefault()` when `unsaved` is true and the project holds a pattern or a phase.
  - Must NOT do: store the project in the browser (autosave is an open owner decision); show a dialog of our own; ask on an empty page.
  - Parallelization: Blocked by: 5 | Blocks: 8
  - References: `web/src/project.ts:176-251`; `web/src/commands/core.ts:236-262,1828,2280`; `web/src/main.ts:490-545`.
  - Acceptance criteria: vitest on the store: unsaved after an edit, a fit and an undo; not after a save, an open or a reset.
  - QA scenarios: `tool=browser steps=1) empty page, reload; 2) load the sample, click in the page, reload; 3) save the project, reload expected=a leave dialog only in step 2 evidence=task-7.txt` (accept the dialog through the driver; it blocks other calls while open)
  - Commit: Y | `feat(web): ask before the page is left with unsaved changes`

- [x] 8. Lab patterns before and after, then README and CHANGELOG
  - What to do: run the nine lab hydrate patterns and the three LaB₆ patterns through the command layer on the old and the new WASM: a default fit, then identify, quantify and structure (`irf` for LaB₆). Write a table with Rwp, θ, status and the first reason to the evidence folder, with numbers in place of file names. Then update the README (gates at `:235`, status and θ, minor phases at `:247`, the times of the routines, placing a guest, leaving the page) and add `## Unreleased` to the CHANGELOG. Add the backlog and this plan to the commit.
  - Must NOT do: write a lab file name in a tracked file; quote a number that was not measured in this row.
  - Parallelization: Blocked by: 5, 6, 7 | Blocks: 9
  - References: `.litclaude/evidence/clavisxrd-p3p-backlog/labdata-r5.md` (patterns and old numbers), `bad.test.ts` (harness); `README.md:212,226-252,340`; `CHANGELOG.md:1-15`.
  - Acceptance criteria: of the six patterns that ended with "nothing could be refined", at least five now finish; any that does not shows a named reason. No default-fit Rwp is worse by more than 0.05 percentage points. The LaB₆ patterns end at 8.1, 5.0 and 7.1 % or better.
  - Result (2026-12-24), two criteria not met as written: after a default fit three of the six finish (P1, P2, P3); P5, P8 and P9 stop at the width gate with the reason and the way out, and with the profile source set to the sample their `quantify` and `structure` finish too. The default fit of P2 (THF with 0.4 wt % ice) went from 4.87 to 5.10 %, from the Gaussian start of the microstrain. LaB₆ ends at 8.07, 5.12 and 7.09 % (25.5, 7.17 and 49.5 before).
  - Failure branch: a pattern that gets worse is listed in the final report with its numbers. If a routine now ends at an Rwp far above its Le Bail fit without a warning, STOP and report it.
  - QA scenarios: `tool=cli steps=the harness over all patterns, in parallel expected=the criteria above evidence=task-8.md`
  - Commit: Y | `docs: what the fix release changes, with the backlog and plan`

- [x] 9. Full check in the browser
  - What to do: build the web app, serve it on 4318, and go through the tour to the end, then default fit → quantify → structure on the THF sample, then a hand-placed guest in the Inspector. Repeat the result pages in ko/light and en/dark.
  - Must NOT do: use port 4317; leave a server or browser session behind.
  - Parallelization: Blocked by: 8 | Blocks: F1-F4
  - References: `.litclaude/evidence/clavisxrd-p3o-tour/driver.log` and `.litclaude/tmp/` (agent-browser patterns); `web/src/tour-actions.ts`.
  - Acceptance criteria: tour step 7 shows a converged θ of about 1.01 with a small σ; both routines finish; the interface probe of `frontend-ui-ux` on Results and Inspector has no HIGH finding; the browser reports no error.
  - Result: the tour and the routines pass. The probe has no HIGH in Results; in the Inspector it marks two older remove buttons at 1440 px (36 px high, 44 wanted), which this plan does not change.
  - QA scenarios: `tool=browser steps=as above expected=all criteria evidence=task-9/ (screenshots, log) cleanup=lsof -ti :4318 is empty, browser session closed`
  - Commit: N (evidence only)

## Final verification wave
> Runs after ALL todos. ALL must APPROVE. Surface the results, then complete the work; push and release still ask first.
- [x] F1. Plan compliance audit
  - Every Must have is present and every Must NOT have is absent, read from `git diff e386af8..HEAD`.
  - Result: all present. Row 8 misses two of its numbers and one LaB₆ value by 0.1; they are written there.
- [x] F2. Code quality review
  - A separate reviewer reads the gate change (row 3) and the row filter (row 2) without this plan's conclusions. `tsc`, the Rust suite, vitest and the bridge tests pass.
  - Result: approved, no defect found. The reviewer only read the code, so three `structure` runs in a row were measured on four lab patterns: a θ above 1 stays the same to four digits.
- [x] F3. Real Manual-QA
  - Rows 6, 7 and 9 on the final build, with evidence and a cleanup receipt.
- [x] F4. Scope fidelity
  - No version file, golden, CIF or guide session changed. No lab file name in the diff. `git status` is clean apart from ignored files.

## Commit strategy
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
- One commit per row 1–8 on `main`, with no AI attribution. HANDOFF.md is never added.
- Push, tag, version bump and release are not part of this plan. They are asked afterwards.

## Success criteria
- [x] C001 | channel: cli | test: tests/guests_place.rs | scenario: a THF placed by hand fits as one molecule, θ about 1.01 with a σ below 0.01, converged
- [x] C002 | channel: cli | test: src/refine/gates.rs | scenario: quantify and structure finish after a default fit on the THF sample, structure below 5 %
  - Below 5 % holds with ice as a second phase from 3 to 66.5° (4.20 %). Over the full range it is 5.46 % with ice and 5.72 % without.
- [x] C003 | channel: cli | test: web/src/commands/core.test.ts | scenario: a fresh reference phase has no cage above 1
- [x] C004 | channel: cli | test: src/profile.rs | scenario: fits at least 2x faster with byte-identical routine results
- [x] C005 | channel: browser | test: web/src/commands/core.test.ts | scenario: a θ above 1 by more than σ shows a warning in Korean and in English
- [x] C006 | channel: browser | test: web/src/workspace.test.ts | scenario: the browser asks before unsaved work is left, and only then

## DoneClaim
Return: the commits of rows 1 to 8; the before and after table of the lab patterns; the measured speed; the state of every open point, the Xe sH pattern included; the cleanup receipt; and the statement that nothing was pushed, tagged, bumped or published.

## Done when

check: `cargo test --release && cd web && node node_modules/typescript/bin/tsc --noEmit -p . && node node_modules/vitest/vitest.mjs run && cd ../bridge && node --test`
