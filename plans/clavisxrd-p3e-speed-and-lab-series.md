# clavisxrd-p3e-speed-and-lab-series — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
Orchestration: single lane

## TL;DR (For humans)

**What you'll get:** Three things in one plan. First, a faster refinement: a measured picture of where the shared core spends its time, then the savings that picture supports, with every GSAS-II reference number unchanged. Second, an answer for the lab's eight in-situ patterns, which today all end "needs review" so that a series never starts from the previous pattern: each refused value is traced to either a defect of the routine (fixed) or a real limit of the data (recorded, with the number). Third, the small leftovers of the last review: plot and covariance details on the page, one measurement on EtOH60, and a readiness check of the bridge package for npm.

**Why this approach:** Speed goes first because its pass mark is unambiguous (reference numbers stay, the bench gets shorter) and because a faster core shortens every later run of the lab series. The lab rows change the routine only where a refusal is shown to be the routine's own doing; a physical limit is never widened to make a status green.

**What it will NOT do:** No widened limit for cage occupancy, Uiso or occupancy. No parallel threads (the page runs single-threaded WASM). No new refinement features, no FullProf files, no change to the staged recipe. Nothing is published to npm, pushed or released without your yes.

**Effort:** L
**Risk:** Medium. The open risk is the derivative work: an analytic derivative differs from a finite difference in the sixth digit, which can move a fit that sits on a gate. That step has its own tolerance and is undone if a fixture or lab status flips.
**Decisions to sanity-check:**
- The ban on editing `lsq.rs`, `jacobian.rs` and `forward.rs` is lifted for this plan; `recipe.rs` and the GSAS-II goldens stay untouched.
- Speed target: `structure` on the robust fixture at least 2 times faster than 58 s. If the measurement shows the target is out of reach without changing results, the plan records the factor reached and why, and goes on.
- Tolerance for a step that is not bit-identical: every refined value within 0.1 of its σ, Rwp within 0.001 points, same status and same held list on the robust fixture and on the lab cases.
- In-situ: a refusal counts as a defect only when the routine refined something it had no ground to refine (for example a phase with almost no intensity). A value the data really pushes past a physical limit stays refused and is recorded.
- The microstrain limit of 30 000 is a criterion, not a law of nature. The plan measures what a higher limit would change on the 20 and 160 min patterns and proposes; it does not change the default without your yes.

Your next move: answer the approval question at the end of the chat reply. The next version would be v0.1.10.

---

> TL;DR (machine): L, Medium risk. Bootstrap (done script, core profile), identity-preserving savings (cached forward state, per-phase recompute), derivative step under tolerance with revert branch, in-situ diagnosis table, defect fixes with RED tests, limit record, web leftovers, EtOH60 measurement, bridge pack check, docs. `recipe.rs` and goldens untouched; no publish, push, tag or bump.

## Scope

Follows P3-D (v0.1.8) and v0.1.9 (`395878c`). Input: the open items of `HANDOFF.md` and of `.litclaude/evidence/clavisxrd-p3d-familiar-workspace/f2-reviews.md` (E12, E13, W4, W8, W9, W12, W18, W19), and the held codes in `task-1.txt` of that folder.

Owner decisions carried: Apache-2.0; GSAS-II-derived code keeps NOTICE; no GPL code; nothing copied from GSAS-II's GUI or FullProf. Lab patterns, `.gpx`, trajectories never committed, only derived numbers; never write under `REF_*`. UI strings en + ko. No fit, series or builder controls on phones. Views reach the engine through commands only. Brand: Woojin Go Terminalcore kit; no gradients, blur, glow or soft shadows. Documents, UI strings and commit messages do not use the working name of the lab's script ("the lab script"). Commits local on `main` without AI attribution; push, tag, bump, publish only with the owner's yes; next version v0.1.10.

Facts the plan stands on (re-read at each row's PIN):
- Derivatives: `src/refine/jacobian.rs:50-84` is analytic for scales, background and peak-position terms; every other value goes through `numeric` (`:90-102`), a central difference of two full `fwd.calc` calls on a cloned project. The Jacobian is built per cycle at `src/refine/lsq.rs:399`.
- `Forward` is built anew per least-squares call (`lsq.rs:476`), in `engine.rs:131` for an Rwp, and in `lebail.rs:34`. `forward.rs:225` caches F² per phase behind `structural_key` (`:177`).
- Bench at v0.1.8 (`tools/routine_bench.mjs`, robust fixture, WASM in Node): identify 15.0 s, quantify 17.6 s, structure 57.6 s (50 least-squares calls, 78 cycles, 150 values × cycles). TBPB natively about 9 min. Where the time goes inside one `calc` is not measured.
- Pinned derivative tests: `jacobian.rs` `analytic_columns_match_finite_differences` (1e-5), `spot_columns_match_gsas`; goldens in `tests/golden*.rs`, `tests/refine_synthetic.rs`, `tests/refine_ra.rs`, `tests/refine_lsq.rs`.
- In-situ held codes (structure routine, carry template): 20 min: microstrain_max, profile, aborted, cage_theta, uiso_negative, guest_uiso_max; 30 and 48 min: aborted, cage_theta, uiso_negative, guest_uiso_max; 128 min: cage_theta, uiso_negative, occupancy; 134 min: cage_theta, uiso_negative, guest_uiso_max; 152 min: cage_theta, occupancy; 160 min: microstrain_max, profile ×2, cage_theta, uiso_negative ×4. Gates in `src/refine/gates.rs:310-386`. The carry rule accepts only `unstable`, `plateau`, `not_adopted`, `loop_limit` (`src/refine/series.rs`). At 160 min the sI microstrain was refused at 217 996 against the limit 30 000.
- EtOH60 (`tests/guests_etoh60.rs`, data through `CLAVISXRD_ETOH60`): searched start 5.05 %, MD start 5.26 %, centre 5.30 %, lab's hand refinement 2.85 %; about 2.1 points are ascribed to the background.
- Web: `web/src/views/plot.ts` (uPlot; keys, pan), `web/src/correlation.ts` and the Covariance tab, `web/src/prefs.ts` (kept layout), engine cut `CORRELATION_MAX = 200` (`src/refine/session.rs:333`). Browser QA script of P3-D: `.litclaude/tmp/qa_p3d.mjs` (25 checks).
- Bridge: `bridge/package.json` `clavisxrd-bridge` 0.1.0, Node built-ins only, never published.

### Must have
1. Bootstrap: `scripts/p3e_done.sh`, a profile of the core on the robust fixture and on TBPB.
2. Savings that leave every result bit-identical.
3. Derivative work under the stated tolerance, or its recorded refusal.
4. In-situ diagnosis: one table, every held entry classified.
5. Fixes for the entries classified as defects; the limits recorded.
6. Web leftovers.
7. EtOH60 measurement and the bridge pack check.
8. Documents.

### Must NOT have
- Edits to `src/refine/recipe.rs` or any file under `fixtures/golden/` made by GSAS-II.
- A widened default of a physical gate (θ ≤ 1, Uiso ≥ 0, occupancy 0 to 1), a clipped value, or a gate skipped to reach "stable candidate".
- Threads, SIMD intrinsics or a new dependency in the engine.
- A changed default of `limits.microstrain` or of any option without the owner's yes.
- Renamed DOM ids, plot series ids or pinned strings; fit controls on phones.
- `npm publish`, push, tag, version bump.

## Verification strategy

- Identity gate (rows 2, 3, 5): `node tools/routine_bench.mjs --json <file>` before and after, compared with `.litclaude/tmp/same_results.mjs`; rows 2 must be byte-identical, row 3 inside the tolerance of the TL;DR. Reference tests `tests/golden.rs`, `tests/refine_synthetic.rs`, `tests/refine_ra.rs`, `tests/refine_lsq.rs`, `jacobian.rs` unit tests pass unchanged; `git diff --stat -- fixtures/golden src/refine/recipe.rs` is empty.
- Lab gate (rows 3 to 5): `tests/series_lab.rs`, `tests/robust_lab.rs`, `tests/guests_lab.rs`, `tests/irf_lab.rs` with local data; a skip line is not a pass for a row that claims a lab number.
- Web rows: vitest first, then the browser scenario on the preview at port 4318 (session `p3d`, no JS dialogs), light and dark, 1440 and 390 px.
- Before the final wave: `bash scripts/check.sh` in the background, its tail with `CHECK_OK` and the commit hash in `.litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/final-check.txt`.

## Execution strategy

**Bootstrap and PIN.** Read this plan, `HANDOFF.md` and `git status` before each row. Dirty state at plan time: untracked `.readme-studio/` only; leave it. Evidence under `.litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-<n>.txt`. Resume from the first unticked row; a ticked row is not redone. One local commit per row on `main`. No push, tag, bump or publish.

**Loop per row:** `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.
- PIN: re-read the cited lines; if they no longer match, record the difference and adapt the row, not the non-goals.
- RED: the row's failing test or failing measurement, output saved.
- GREEN / VERIFY: the narrow test, then the identity and lab gates the row names.
- SURFACE: engine rows = the bench and the WASM smoke test on a fresh `wasm-pack` build; web rows = the browser scenario.
- REVIEW: rows 2, 3 and 5 get a `litclaude:quality-reviewer` pass on the diff (unnamed agent, read-only); findings answered in `f2-reviews.md` of this plan's evidence folder.
- CLEAN: preview stopped, browser session closed, `node .litclaude/tmp/portfree.mjs 4318 <qa.txt>` receipt.
- RECORD: evidence file, tick, commit.

**Order.** Rows 1 to 5 in order (they share the core and `routines.rs`); row 4 needs the faster core of rows 2 and 3 only for its run time, so it may start if row 3 takes its revert branch. Rows 6 and 7 are independent of the engine and follow. No Workflow fan-out and no worktree: engine rows touch the same files, and a parallel lane would need a second 40-minute check. If the owner asks for parallel lanes later: `EnterWorktree` for the web row, evidence in its own `task-6.txt`, worktree removed at the end.

**Manual-QA channel.** `node .litclaude/tmp/preview4318.mjs` in the background, agent-browser session `p3d` on `http://127.0.0.1:4318/`, fixture `fixtures/golden/robust/truth.json` + `data.csv`. Port 4317 belongs to another session.

**Stop rules.** Stop and report when: a cited file contradicts live state in a way that changes a Must NOT; a GSAS-II reference test fails; a lab number leaves its tolerance and the row has no branch for it; the same failure repeats three times; a step would need a push, tag, bump, publish, a write under `REF_*`, or a secret.

## Todos

- [x] 1. Bootstrap: done script and a profile of the core
  What to do / Must NOT do:
  - add `scripts/p3e_done.sh` (pattern of `scripts/p3d_done.sh`, this plan and its evidence folder, prints `P3E_DONE`). Add a native bench (`tests/` or `examples/`, release build) that runs `structure` on the robust fixture and, when the lab data is present, TBPB, and reports per kind of value (position, occupancy, Uiso, cell, profile, sample broadening): number of `calc` calls from `numeric`, and the share of time in F² (`forward.rs:225`), peak placement (`:430`), background, and the normal equations of `lsq.rs`. Counters and timers live in the bench or behind `#[cfg(test)]` / a bench-only feature; none in the shipped engine. Cross-check the shares once with macOS `sample` on the bench binary.
  References: `tools/routine_bench.mjs`, `src/refine/jacobian.rs:50-102`, `src/refine/forward.rs:177-260,430`, `src/refine/lsq.rs:399,476`.
  Output: the script, the bench, `task-1.txt` with the table and a ranked list of at most five savings with the expected gain of each.
  Acceptance criteria (agent-executable): `bash scripts/p3e_done.sh` exits non-zero with "open rows"; the bench prints the table and its shares sum to within 5 % of the wall time; `node tools/routine_bench.mjs` output is byte-identical to the v0.1.9 one.
  QA scenarios (name the exact tool + invocation): happy = cli, the bench prints the per-kind table; failure = `bash scripts/p3e_done.sh` exits non-zero while rows are open. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-1.txt
  Commit: Y | chore: done check and a profile of the refinement core

- [x] 2. Savings that leave every result bit-identical
  What to do / Must NOT do:
  - take the ranked list of row 1 from the top and keep only steps whose arithmetic is the same operations in the same order. Candidates named by the code today: one `Forward` kept across the calls of a stage instead of `lsq.rs:476` building it anew; in `numeric`, recompute only the phase the value belongs to and reuse the stored patterns of the other phases and the background; for a value that changes F² only (position, occupancy, Uiso), reuse the placed peak shapes and recompute the intensities; no project clone per difference. Each step is its own commit with the bench before and after. A step that changes a single byte of the bench results is not part of this row: move it to row 3 or drop it.
  References: `src/refine/jacobian.rs`, `src/refine/forward.rs`, `src/refine/lsq.rs`, `tools/routine_bench.mjs`, `.litclaude/tmp/same_results.mjs`.
  Output: the changes, `task-2.txt` with seconds per routine before and after each step.
  Acceptance criteria (agent-executable): bench results byte-identical to row 1's; reference tests pass unchanged; `tools/wasm_smoke.mjs` all PASS; the table of seconds exists.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/same_results.mjs <before> <after>` prints "byte-identical" and the bench shows fewer seconds; failure = a deliberately reordered sum in a scratch build makes the same comparison report a difference (run once, not committed). Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-2.txt
  Commit: Y | perf(refine): reuse of the forward state between differences

- [x] 3. Derivatives under tolerance
  What to do / Must NOT do:
  - only if row 1 shows that the differences of position, occupancy and Uiso still dominate after row 2: analytic dF²/dp for these three kinds, written from the structure-factor expression already in the repository (GSAS-II convention, NOTICE kept), with the peak shapes reused. RED: extend `analytic_columns_match_finite_differences` to the new columns at 1e-5 before the code exists. Cell and profile terms stay numeric. Must NOT touch the step sizes in `jacobian.rs:26`.
  Failure/decision branch: if any fixture or lab case changes status or held list, or a refined value moves by more than 0.1 σ, or Rwp by more than 0.001 points, revert the step, keep the test as `#[ignore]` with the measured deviation in its doc comment, and record the refusal in `task-3.txt`. If row 1 shows these kinds are not the cost, record "not needed" with the numbers and tick the row.
  References: `src/refine/jacobian.rs:6-50,156-190,227-270`, `src/refine/forward.rs:225-250`, `NOTICE`.
  Output: the derivative columns or the recorded refusal; `task-3.txt` with the tolerance table (value, σ, shift) and the bench.
  Acceptance criteria (agent-executable): the extended unit test passes; reference tests pass unchanged; the tolerance table holds on the robust fixture and the lab cases; `structure` on the robust fixture is at least 2 times faster than 57.6 s in the WASM bench, or `task-3.txt` states the factor reached and what the remaining time is spent on.
  QA scenarios (name the exact tool + invocation): happy = cli, `cargo test --release --lib jacobian` passes with the new columns and the bench table is in the evidence; failure = `wrong_sign_fails` still fails a flipped column. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-3.txt
  Commit: Y | perf(refine): analytic derivatives of the structure factor for position, occupancy and Uiso

- [x] 4. In-situ series: every held entry classified
  What to do / Must NOT do:
  - in `tests/series_lab.rs` (lab data present), for each of the eight patterns and each held entry record: stage, block, code, the refused value and its limit, the phase's share of the Bragg intensity, the Rwp before and after the refused trial, and what the same stage does when the phase is fixed. For `microstrain_max` at 20 and 160 min also record the result with the limit at 100 000 and 300 000 through `Project.limits` in the test only. Classify each entry: (a) defect, the routine refined a block it had no ground to refine (phase under the minor share, a cage with no guest density, a stage repeated after a refusal); (b) limit of the data, the value really leaves the physical range; (c) criterion, a limit that is a choice. No engine change in this row.
  References: `tests/series_lab.rs`, `src/refine/gates.rs:310-386`, `src/refine/routines.rs` (S-stages, `minor`, `small`), `src/refine/series.rs` (carry rule), `.litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-1.txt:26-34`.
  Output: `task-4.txt` with the table (derived numbers only, no pattern data) and the class of every entry.
  Acceptance criteria (agent-executable): the table has a row for every held entry of the eight patterns and no entry without a class; the test prints it with `--nocapture`.
  QA scenarios (name the exact tool + invocation): happy = cli, `cargo test --release --test series_lab -- --nocapture` prints eight blocks of entries; failure = without the lab data the test prints its skip line and the row is not ticked. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-4.txt
  Commit: Y | test: held entries of the lab series with the refused value, its limit and the phase share

- [x] 5. In-situ series: defects fixed, limits recorded
  What to do / Must NOT do:
  - for each class (a) entry: a failing test on simulated data first (extend `tests/robust_recipes.rs` or the simulated ramp in `src/refine/series.rs`), then the fix in `routines.rs` in the manner of the R03 change of v0.1.9 (skip with a note, never a silent skip). Class (b) entries stay held; the README section on the in-situ series gains one sentence per code saying what the data does. Class (c): write the proposal (limit, what changes, on which patterns) into `task-5.txt` and the final report; change no default. Then rerun the series with `carry: previous` and record on which patterns the carry acts.
  Failure/decision branch: if no entry is class (a), no engine change is made; the row is ticked with the record and the proposal.
  References: `src/refine/routines.rs`, `src/refine/gates.rs`, `src/refine/series.rs`, `tests/series_lab.rs`, `README.md` (in-situ table).
  Output: the fixes and tests, or the record; `task-5.txt` with the held codes before and after per pattern and the carry result.
  Acceptance criteria (agent-executable): each new test fails on the commit before its fix and passes after; no refined value of the robust fixture changes (identity gate, row 3 tolerance if a status changes); lab tests inside tolerance; every pattern's remaining gate codes are class (b) or (c) in `task-5.txt`.
  QA scenarios (name the exact tool + invocation): happy = cli, `cargo test --release --test series_lab -- --nocapture` prints fewer class (a) entries than row 4 and names the patterns the carry acted on; failure = a pattern with a `cage_theta` refusal is still not carried from. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-5.txt
  Commit: Y | fix(refine): stages the lab series had no ground to refine are skipped with a note

- [x] 6. Web leftovers
  What to do / Must NOT do:
  - plot (`web/src/views/plot.ts`): on a log axis the tick labels stay out of the difference band and the cumulative axis shows no negative share (W8); `b`, `w`, `X` are ignored until a fit exists and the scale control is disabled in the background view (W9, W19); the pan is clamped to the data range and ends on a lost mouse-up (W12, W19). Covariance: the matrix draws at most 60 values, says how many are left out and points to the CSV, which keeps all (W18). Layout: nothing is stored under 768 px, so a phone visit followed by a rotation cannot store phone tabs; `aria-valuenow` of the splitters follows `reset_layout` (W12, W19). New strings en + ko. Add the shift-drag pan and the items above to the browser script as scripted checks.
  References: `web/src/views/plot.ts`, `web/src/correlation.ts`, `web/src/prefs.ts`, `web/src/strings.ts`, `web/src/commands/core.test.ts`, `.litclaude/tmp/qa_p3d.mjs`.
  Output: the changes, vitest cases, `task-6.txt` with the browser checks and screenshots.
  Acceptance criteria (agent-executable): vitest passes with a case for the 60-value cut and for the layout not stored under 768 px; the browser script passes its earlier 25 checks and the new ones in light and dark at 1440 px, and the phone checks at 390 px.
  QA scenarios (name the exact tool + invocation): happy = browser, agent-browser session `p3d` on port 4318: shift-drag moves the x range and stops at the data edge, `w` before a fit changes nothing; failure = a stored layout written at 390 px is absent from `localStorage` after a reload. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-6.txt
  Commit: Y | fix(web): log ticks, a capped covariance matrix, keys and pan before a fit, no layout kept from a phone

- [x] 7. EtOH60 measurement and the bridge pack check
  Closed without the EtOH60 run (2026-11-30): the package lies outside the folders this work may read, and the owner, shown the choice of granting it or leaving it, moved on. The bridge half is done; the measurement stays open in HANDOFF.md. See task-7.txt.
  What to do / Must NOT do:
  - EtOH60 (`tests/guests_etoh60.rs`, data present): run the routine from the searched start with "Refine background with the structure" on and off and record Rwp and the background terms beside the lab's 2.85 %; say in one paragraph how much of the gap the background and the guest positions each explain now. Record only; no engine change. Bridge: `npm pack --dry-run` in `bridge/` (no network write), list the files, check that the tarball has no test fixture, lab file or secret, that `bin` runs with `node bin/clavisxrd-bridge.mjs --help`, and that the name is free with `npm view clavisxrd-bridge` (read-only). Write the readiness note. Must NOT run `npm publish` or `npm login`.
  References: `tests/guests_etoh60.rs:71,194`, `README.md` ("Guest models and start positions"), `bridge/package.json`, `bridge/README.md`.
  Output: `task-7.txt` with the EtOH60 table and the bridge note; README sentence on EtOH60 updated if the numbers moved.
  Acceptance criteria (agent-executable): the table has both runs; the pack listing is in the evidence and names no fixture; the note ends with the exact command the owner would run to publish.
  QA scenarios (name the exact tool + invocation): happy = cli, `npm pack --dry-run` in `bridge/` lists `bin`, `src`, `README.md`, `package.json` only; failure = without `CLAVISXRD_ETOH60` the test skips and the EtOH60 half is recorded as not run. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-7.txt
  Commit: Y | docs: EtOH60 with the background refined, readiness of the bridge package

- [x] 8. Documents
  What to do / Must NOT do:
  - `CHANGELOG.md` "## Unreleased" with what a user sees (speed with the measured seconds, the series, the page); README: the timing sentences and the in-situ section; `HANDOFF.md` session state; `web/pkg/README.md` copied from README. No comparison table against the lab script, its working name nowhere.
  References: `CHANGELOG.md`, `README.md`, `HANDOFF.md`, `.litclaude/tmp/doccheck.mjs`.
  Output: the three documents.
  Acceptance criteria (agent-executable): `node .litclaude/tmp/doccheck.mjs` passes; every number in the new text is in an evidence file of this plan.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/doccheck.mjs` prints no finding; failure = a grep for the working name of the lab script in README, CHANGELOG and `web/src/strings.ts` finds nothing. Evidence .litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-8.txt
  Commit: Y | docs: the changelog of the unreleased work, timings and the in-situ series

## Final verification wave
- [x] F1. Plan compliance audit: each Must have against its evidence file; each Must NOT against `git diff 395878c --stat`.
- [x] F2. Code quality review: `litclaude:quality-reviewer` on the engine diff and on the web diff; every finding fixed or answered in `f2-reviews.md`.
- [x] F3. Real Manual-QA: one pass through row 6 on a fresh build, light and dark, 1440 and 390 px, with the cleanup receipt; `bash scripts/check.sh` recorded in `final-check.txt`.
- [x] F4. Scope fidelity: no edit in `recipe.rs` or GSAS-II goldens, no lab file tracked, nothing under `REF_*`, no default limit changed, no push, tag, bump or publish.

## Commit strategy
One commit per row (row 2: one per step), message in English, type prefix as in the history, no AI attribution. `web/pkg/` is rebuilt and committed with any Rust change.

## Success criteria
- [x] C001 | channel: cli | test: the core bench of row 1 | scenario: the time of a structure run is split by kind of value and by part of the calculation
- [x] C002 | channel: cli | test: tools/routine_bench.mjs with .litclaude/tmp/same_results.mjs | scenario: after row 2 the three routine results are byte-identical and the run is shorter
- [x] C003 | channel: cli | test: jacobian.rs unit tests and the tolerance table | scenario: structure on the robust fixture is at least 2 times faster within the tolerance, or the factor reached and the reason are recorded
- [x] C004 | channel: cli | test: tests/golden.rs, tests/refine_synthetic.rs, tests/refine_ra.rs, tests/refine_lsq.rs | scenario: every GSAS-II reference number is unchanged
- [x] C005 | channel: cli | test: tests/series_lab.rs | scenario: every held entry of the eight in-situ patterns has a class, defects are fixed, and the patterns the carry acts on are named
- [x] C006 | channel: browser | test: web vitest plus the row 6 scenario | scenario: a user pans with shift-drag inside the data range, reads a capped covariance matrix, and a phone visit leaves no stored layout
- [x] C007 | channel: cli | test: tests/guests_etoh60.rs and npm pack --dry-run | scenario: the EtOH60 gap is split with the background refined and the bridge tarball holds only its own files
  Bridge half passes. EtOH60 half not measured, as row 7; not claimed as a pass.

## Done when

goal: native
check: `bash scripts/p3e_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3e_done.sh` prints `P3E_DONE`;
- C001–C007 pass with evidence under `.litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/`, with the branches of rows 3 and 5 named as taken or not;
- both reviews of F2 are answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- `src/refine/recipe.rs` and the GSAS-II goldens are unchanged, nothing was written under a `REF_*` folder, no lab file is tracked, no default limit changed, and the working name of the lab's script is absent from README, CHANGELOG and UI strings;
- no push, tag, version bump or publish happened; the final report proposes v0.1.10, gives the microstrain proposal and the bridge publish command, and asks.
