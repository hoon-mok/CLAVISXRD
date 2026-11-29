# clavisxrd-p3d-familiar-workspace — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** Two things in one plan. First, the follow-ups left after v0.1.7: a check of the live site, a fix for `quantify` reading the major phase too high when two phases overlap strongly, a series that can really start from the previous pattern, two small log and time-left fixes, and a measured picture of where the structure routine spends its time. Second, a workspace that a GSAS-II or FullProf user can sit down at: the plot gets the views they use every day (log and square-root intensity, weighted difference, cumulative χ², hkl on hover, pan, the same keys as GSAS-II, and colour presets after both programs), the results show Rp, Rexp and χ² beside Rwp and GOF, a covariance view shows which parameters are correlated, the histogram's settings are grouped the way the GSAS-II tree groups them, and the page remembers your panel sizes and tabs.

**Why this approach:** The two programs disagree with each other (colours, flags against codewords), so the page cannot copy both. It keeps its own layout and adds the views, keys, numbers and names both communities expect, with a preset where they differ. Names of our own concepts ("held", "gate", "needs review") stay, with an explanation, because neither program has a word for them.

**What it will NOT do:** No FullProf codewords and no `.pcr` or `.prf` files. No code, icons or text copied from either program. No excluded regions inside the fit range (that needs a change to the project model; a later plan). No change to the least-squares core, to the staged recipe or to any existing GSAS-II reference number. Nothing is pushed or released without your yes.

**Effort:** L
**Risk:** Medium. The open risk is the `quantify` fix: refitting the background with the scales can let the background swallow intensity. If the lab numbers get worse, the fix ships as a switch that is off, and the limit stays documented.
**Decisions to sanity-check:**
- The plot keeps the brand colours by default; "GSAS-II colours" and "FullProf colours" are presets in Settings.
- If the `quantify` fix moves recorded numbers (README, smoke test), the new numbers are recorded.
- A pattern that ended because the loop reached its limit may start the next one in `carry: previous`; a pattern with a value refused by a gate still may not.
- No per-phase General / Atoms / Data tabs; the inspector's sections get the GSAS-II names and order instead.
- Speed: this plan measures and removes only work that leaves every result identical. A faster derivative path is a later plan.

Your next move: answer the approval question at the end of the chat reply. The next version would be v0.1.8.

---

> TL;DR (machine): L, Medium risk. Bootstrap (done script, live check, routine bench, held-code record), `quantify` overlap bias (RED at 27 wt % ice, gated background+scales stage), `carry: previous` qualification, two leftovers, speed measurement with identity gate, result surface (Rp, Rexp, χ², covariance through WASM), plot modes/keys/presets, covariance view, inspector grouping, layout persistence, docs. `lsq.rs`, `jacobian.rs`, `forward.rs`, `recipe.rs` and existing goldens untouched.

## Scope

Follows P3-C (v0.1.6) and v0.1.7 (`9901efe`, README `048a84a`). Input: the Lit Crucible packet of 2026-11-29 (three read-only lanes: UI surface, engine, GSAS-II / FullProf conventions).

Owner decisions carried: Apache-2.0; GSAS-II-derived code keeps NOTICE; no GPL code; no code, asset or text from GSAS-II's GUI or from FullProf (conventions only; FullProf's redistribution terms are unknown, treat as all rights reserved). Lab patterns, `.gpx`, trajectories never committed, only derived numbers; never write under `REF_*`. UI strings en + ko. No fit, series or builder controls on phones. Views reach the engine through commands only. Brand: Woojin Go Terminalcore kit in `web/src/brand`; no gradients, blur, glow or soft shadows, also in plot presets. Documents, UI strings and commit messages do not use the working name of the lab's script. Commits local on `main` without AI attribution; push, tag, bump only with the owner's yes for each; next version v0.1.8.

Facts the plan stands on (from the lanes, to be re-read at each row's PIN):
- `quantify`: Le Bail part `src/refine/routines.rs:249-305`, `rietveld_init` `:322-345`, scale stages R00–R02; background fixed after Le Bail and built against the Le Bail Bragg part (`engine.rs:330-379`); the comment at `src/refine/series.rs:376-378` names it. The 27 wt % case is in no test.
- `carry: previous`: qualifies only when every held code is `unstable`, `plateau` or `not_adopted` (`series.rs:268-271`); `loop_limit` (`routines.rs:742`) blocks it; a refusal before the loop stays held after the loop settles the block (`routines.rs:704-708`). Held codes per lab pattern are recorded nowhere.
- Leftovers: `engine.rs:358` logs the trial extraction as an accepted stage, the revert at `:373-376` leaves it; `web/src/fit-worker.ts:81-88` counts every `step` event. The one-cage guest Uiso gate is already fixed (`gates.rs:281-298,364`); HANDOFF lines about it are stale.
- Speed: central differences for xyz, occ, Uiso, cell, profile (`jacobian.rs`), `Forward` rebuilt per call (`lsq.rs:476`), up to 12 calls per stage and 12 loops. `lsq`, `jacobian`, `forward` are shared with `hydrate_default`.
- Results: the engine has `rwp`, `rp`, `gof` and `covariance` (`lsq.rs:271-311,506`); Rexp = Rwp / GOF. Whether covariance reaches the WASM result is checked in todo 6.
- Web: tabs and ids `web/src/app.ts:11-13`, `views/common.ts:103-110`; sizes are CSS variables only (`main.ts:401-403`); `localStorage` holds theme, lang, motion, ticks, scene, lens, toured (`settings.ts`); plot `views/plot.ts` on uPlot with x-drag zoom; hkl stored at `plot.ts:17`, not shown; parameter table `views/fit.ts:14-45`; histogram settings `views/inspect.ts:119-146`.
- Pins: `web/src/i18n.test.ts` (en/ko parity, no em dashes), `commands/core.test.ts` (strings `stReview`, `reHeld`, `reCheck`, plot series ids `["obs","calc","bkg","diff"]` and `["obs","bkg0","bkg","obs_bkg"]`, tick labels, `phoneNotice` gating); QA scripts use `#side-panel`, `#bottom-panel`, `#side-fit`, `#view-plot`, `#bottom-results`, `#view-settings`.
- Conventions verified in the GSAS-II help: plot keys `n` log, `s` sqrt, `q` Q, `t` d, `w` (obs−calc)/σ, `X` cumulative χ², `b` background subtracted; default colours blue `+` observed, green calculated, red background, cyan difference; tree children of a histogram: Limits, Background, Instrument Parameters, Sample Parameters; Covariance as a colour matrix with value and esd on hover. FullProf school slides: red observed points, black calculated, blue difference, green ticks; factors Rp, Rwp, Rexp, χ² = (Rwp/Rexp)².
- Not verified, so not written into documents: the U V W unit difference between the programs, the F/X/U letters of the Atoms flags, the content of McCusker et al. 1999.

### Must have
1. Bootstrap: `scripts/p3d_done.sh`, live check of v0.1.7, a routine bench, held codes of the lab series.
2. `quantify` on overlapped phases: a failing test at 27 wt % ice, then a fix or a documented switch.
3. `carry: previous` acts when it should.
4. Leftovers: trial log, time left, stale notes.
5. Speed: measurement and identity-preserving savings only.
6. Result surface: Rp, Rexp, χ², covariance and correlation through WASM and commands.
7. Plot: intensity scale, weighted difference, cumulative χ², hkl on hover, cursor readout, pan, keys, colour presets.
8. Results and inspector: R-factor row, covariance view, GSAS-II grouping of histogram settings.
9. Layout persistence and reset.
10. Documents: README section for people coming from GSAS-II or FullProf, CHANGELOG, HANDOFF.

### Must NOT have
- Edits to `src/refine/lsq.rs`, `src/refine/jacobian.rs`, `src/refine/forward.rs`, `src/refine/recipe.rs`, or any file under `fixtures/golden/` made by GSAS-II.
- FullProf codewords, `.pcr` / `.prf` / `.sum` readers or writers; excluded regions; per-phase tab sets; a menu bar.
- Renamed or removed DOM ids of tabs and panels; renamed plot series ids; renamed strings `stReview`, `stStable`, `reHeld`, `reGate`, `reCheck`.
- Copied code, icons, screenshots or help text from GSAS-II or FullProf.
- Push, tag, version bump, publish.

## Verification strategy

- Engine rows: a failing Rust test first, then `bash .litclaude/tmp/p3c.sh test <filter>` for the narrow run; lab tests through `p3c.sh itest` (skip lines without local data are acceptable only for rows that do not claim lab numbers).
- Identity gate for todos 2 to 5: `tests/refine_synthetic.rs`, `tests/golden.rs`, `tests/refine_ra.rs`, `quant.rs fractions_match_the_golden_models`, `jacobian.rs spot_columns_match_gsas` pass unchanged, and `git diff --stat -- fixtures/golden src/refine/lsq.rs src/refine/jacobian.rs src/refine/forward.rs src/refine/recipe.rs` is empty.
- Web rows: vitest for commands and views first (`p3c.sh webtest`), then the browser scenario of the row on the preview at port 4318 (agent-browser session `p3d`, no JS dialogs), light and dark, 1440 and 390 px.
- Before the final wave: `bash scripts/check.sh` (about 40 minutes, run in the background, one pause at a time), its tail with `CHECK_OK` and the commit hash written to `.litclaude/evidence/clavisxrd-p3d-familiar-workspace/final-check.txt`.

## Execution strategy

**Bootstrap and PIN.** Read this plan, `HANDOFF.md` and `git status` before each row. Dirty state at plan time: untracked `.readme-studio/` only; leave it. Evidence goes under `.litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-<n>.txt`. Resume from the first unticked row; a ticked row is not redone. Commits after each row, local, on `main`. No push, tag, bump or publish.

**Loop per row:** `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.
- PIN: re-read the cited lines; if the code no longer matches the facts above, record the difference and adapt the row, not the non-goals.
- RED: the row's failing test, with its failing output saved.
- GREEN / VERIFY: the narrow test, then the identity gate where the row names it.
- SURFACE: the row's Manual-QA scenario.
- REVIEW: rows 2, 3 and 7 get a `litclaude:quality-reviewer` pass on the diff; findings answered in `f2-reviews.md`.
- CLEAN: preview stopped (TaskStop), browser session closed, `node .litclaude/tmp/portfree.mjs 4318 <qa.txt>` receipt.
- RECORD: evidence file, tick, commit.

**Order and parallelism.** Rows 1 to 5 are engine and go in order (they share `routines.rs`). Rows 6 to 9 are web and follow row 6 in order (they share `strings.ts` and `core.ts`). No Workflow fan-out and no worktree: the two tracks touch shared files and a single lane is cheaper than merging. If the owner later asks for parallel lanes, `EnterWorktree` per track with evidence under `task-<n>.txt` of each lane and removal of the worktree at the end.

**Manual-QA channel.** `node .litclaude/tmp/preview4318.mjs` in the background, agent-browser session `p3d` on `http://127.0.0.1:4318/`, fixture `fixtures/golden/robust/truth.json` + `data.csv`. PASS and FAIL observables are named per row; screenshots under the evidence folder. Port 4317 belongs to another session.

**Stop rules.** Stop and report when: the plan or a cited file contradicts live state in a way that changes a Must NOT; the identity gate fails; a lab number in `tests/robust_lab.rs`, `tests/guests_lab.rs` or `tests/irf_lab.rs` leaves its tolerance; the same failure repeats three times; a step would need a push, tag, bump, publish, a write under `REF_*`, or a secret.

## Todos

- [x] 1. Bootstrap: done script, live check, bench, held codes
  What to do / Must NOT do:
  - add `scripts/p3d_done.sh` (the pattern of `scripts/p3c_done.sh`, this plan and its evidence folder, prints `P3D_DONE`). Check `https://clavisxrd.vercel.app` read-only in the browser: version 0.1.7 shown, a `structure` run on the sample with "Refine background with the structure" on, the note of the run names the switch. Add `tools/routine_bench.mjs` (release WASM, Node; `identify`, `quantify`, `structure` on the robust fixture; prints seconds, least-squares calls and forward evaluations per stage, counted in `engine.rs` behind the existing progress events, no new timers in the engine). In `tests/series_lab.rs` print the held codes of each pattern.
  References: `scripts/p3c_done.sh`, `tools/fit_bench.mjs`, `tests/series_lab.rs`, `src/refine/engine.rs`.
  Output: the script; `task-1.txt` with the live result, the bench table and the eight lines of held codes.
  Acceptance criteria (agent-executable): `bash scripts/p3d_done.sh` exits non-zero with "open rows"; `node tools/routine_bench.mjs` prints three rows; the live check names the version it saw. If the live site is not on 0.1.7, record it and go on (a deploy needs the owner).
  QA scenarios (name the exact tool + invocation): happy = cli, `node tools/routine_bench.mjs` prints three rows; browser, the live page shows 0.1.7 and the switch note; failure = `bash scripts/p3d_done.sh` exits non-zero while rows are open. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-1.txt
  Commit: Y | chore: done check, routine bench and held codes of the lab series

- [ ] 2. `quantify` on strongly overlapped phases
  What to do / Must NOT do:
  - RED: extend the simulated ramp in `src/refine/series.rs` tests (or a new test in `tests/robust_recipes.rs`) with sI + 27 wt % ice Ih and assert the sI fraction within 0.03 of 0.73; it fails today near 0.81. GREEN: in `routines.rs`, after the scale stages of `quantify`, one transaction stage that refines the background terms with the scales, accepted only through the existing gates and background checks (above-pattern share, bulge under a reflection) and only when Rwp improves; the same mechanism as `Options.refine_background` of the structure routine. Stage named in the result.
  Failure/decision branch: if `tests/robust_lab.rs` or the in-situ numbers leave their tolerance, or the background checks reject the stage on the 27 % case, put the stage behind `Options.quantify_background` (default off), keep the README limit sentence and state what was measured; the RED test then asserts the fraction with the option on.
  References: `src/refine/routines.rs:249-345,862-869`, `src/refine/engine.rs:330-379`, `src/refine/series.rs:333-378`, `tests/robust_recipes.rs`, `tests/robust_lab.rs`, `tools/wasm_smoke.mjs:139-144`.
  Output: the stage, the test, re-recorded numbers in `tools/wasm_smoke.mjs` and the README tables that moved.
  Acceptance criteria (agent-executable): the new test passes; `quantify_gives_the_simulated_fractions` and the ramp test pass; identity gate; lab tests inside tolerance or the branch taken and recorded.
  QA scenarios (name the exact tool + invocation): happy = cli, `bash .litclaude/tmp/p3c.sh test quantify` passes with the 27 wt % case; failure = the same test on the commit before the fix reads about 0.81 and fails. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-2.txt
  Commit: Y | fix(refine): quantify refits the background with the scales on overlapped phases

- [ ] 3. `carry: previous` qualification
  What to do / Must NOT do:
  - RED: a series test where pattern 1 ends with `loop_limit` only and pattern 2 must start from it, and a routine test where a block refused before the loop and settled inside it leaves no held entry. GREEN: `loop_limit` joins the qualifying codes in `series.rs:268-271`; the loop clears a pre-loop held entry of a block it settles (`routines.rs:704-708`).
  References: `src/refine/series.rs:154-166,268-271`, `src/refine/routines.rs:704-708,742`, `tests/series_lab.rs`.
  Output: both changes, the tests, the lab table of `tests/series_lab.rs` re-read with `carry: previous` (how many patterns now qualify, from row 1's codes).
  Acceptance criteria (agent-executable): new tests pass; `series_recovers_a_known_ramp_with_both_carries` and `series_records_a_bad_frame_and_goes_on` pass; a pattern with a gate refusal still does not qualify (negative control in the same test); README "Series" paragraph updated to what the lab run shows.
  QA scenarios (name the exact tool + invocation): happy = cli, the series tests pass and the second pattern starts from the first; failure = a pattern with a gate refusal is not carried (negative control). Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-3.txt
  Commit: Y | fix(series): carry from a pattern that ended at the loop limit

- [ ] 4. Leftovers
  What to do / Must NOT do:
  - a reverted background trial is logged as not accepted (`engine.rs:358-378`; adjust `background_update_is_adopted_only_when_the_le_bail_fit_gains`, which keeps the row and asserts its flag). Time left in `web/src/fit-worker.ts:81-88` counts finished stages, not `step` events, so repeated `loop n/n` events do not shrink it. Remove the stale one-cage gate notes in `HANDOFF.md` and say what the gate still checks for every cage (occupancy, cage sum).
  References: `src/refine/engine.rs:309,358-378,537`, `web/src/fit-worker.ts:81-88`, `web/src/fit-worker.test.ts:103-142`, `HANDOFF.md`.
  Output: both fixes with tests (`fit-worker.test.ts`), the corrected notes.
  Acceptance criteria (agent-executable): the two tests fail before and pass after; identity gate.
  QA scenarios (name the exact tool + invocation): happy = cli, the background test and `p3c.sh webtest` pass; failure = both new assertions fail on the commit before. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-4.txt
  Commit: Y | fix: log of a reverted background trial and the time left

- [ ] 5. Speed: measure, keep results identical
  What to do / Must NOT do:
  - from row 1's bench, list the three largest costs of `structure`. Remove only repeated work inside `routines.rs` / `engine.rs` whose removal leaves every result identical (for example a confirming call after a call that changed nothing).
  Failure/decision branch: if no such saving of at least 10 % exists, change nothing and record the table and the named cost (numerical derivatives in the shared core) as the input for a later plan.
  References: `tools/routine_bench.mjs`, `src/refine/routines.rs:664-743`, `src/refine/engine.rs:52,244-284`.
  Output: `task-5.txt` with before and after; at most a small diff.
  Acceptance criteria (agent-executable): the result JSON of `identify`, `quantify` and `structure` on the robust fixture is byte-identical before and after (a script in the Scope root compares them); identity gate; no edit in the four core files.
  QA scenarios (name the exact tool + invocation): happy = cli, the comparison script reports identical result JSON for the three routines; failure = a deliberate one-digit change in a saved result makes the comparison fail. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-5.txt
  Commit: Y | perf(refine): drop repeated calls that change nothing (or docs only when the branch is taken)

- [ ] 6. Result surface: Rp, Rexp, χ², covariance
  What to do / Must NOT do:
  - PIN whether `fit_result` carries `rp` and the covariance with parameter names. Add what is missing in the WASM result (`src/wasm_*.rs`, result structs of the routines): `rp`, `r_exp` = Rwp / GOF, `chi2` = GOF², the correlation matrix (covariance scaled by σ) with the GSAS-II parameter names, capped at 200 parameters with the count stated when larger. Commands: `show_covariance`, `export_covariance` (CSV). No new engine mathematics.
  References: `src/refine/lsq.rs:271-311,506`, `src/wasm_fit.rs`, `web/src/engine-wasm.ts`, `web/src/commands/core.ts`, `tools/wasm_smoke.mjs`.
  Output: fields, commands, `tools/wasm_smoke.mjs` lines, vitest.
  Acceptance criteria (agent-executable): smoke PASS lines for the three numbers (χ² equals (Rwp/Rexp)² to 1e-9) and for a symmetric correlation matrix with a unit diagonal; on `syn_si_ch4` Rwp and GOF equal the golden values already pinned.
  QA scenarios (name the exact tool + invocation): happy = cli, `p3c.sh wasm` prints the new PASS lines; failure = `show_covariance` before any fit returns the message that a fit is needed. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-6.txt
  Commit: Y | feat: Rp, Rexp, chi-squared and the correlation matrix in the result

- [ ] 7. Plot: scales, difference modes, hover, keys, presets
  What to do / Must NOT do:
  - in `views/plot.ts` and commands (`set_plot_scale {linear|sqrt|log}`, `set_plot_diff {plain|weighted}`, `toggle_cumulative_chi2`, `set_plot_preset {brand|gsas|fullprof}`): intensity axis linear, square root, log; difference as obs−calc or (obs−calc)/σ; cumulative χ² as an overlay on a right axis; hkl, d and phase on hover of a tick; a cursor readout line (x, observed, calculated, difference); pan with shift-drag beside the existing x-drag zoom. Keys when the plot has focus and no input is active: `n` log, `s` sqrt, `q` Q, `t` d, `w` weighted difference, `X` cumulative χ², `b` background subtracted (the existing obs−bkg mode). Presets as flat colour and marker sets: brand (default), GSAS-II-like (blue `+`, green line, red background, cyan difference), FullProf-like (red points, black line, blue difference, green ticks), each checked for contrast in light and dark. Series ids unchanged. The figure export follows the current modes. Settings lists the keys.
  References: `web/src/views/plot.ts:17,84-107,186-265`, `web/src/main.ts:181-183,357-382`, `web/src/ui/keys.ts`, `web/src/commands/core.test.ts:458-478`, `web/src/strings.ts`.
  Output: the modes, commands with en + ko titles, tests in `commands/core.test.ts`, the shortcut list.
  Acceptance criteria (agent-executable): vitest: each command changes the plot state and the series ids stay `["obs","calc","bkg","diff"]`; keys do nothing while an input has focus. Browser: after `quantify` on the fixture, each key toggles its mode (screenshot per mode), a tick hover shows an hkl, both presets render in light and dark at 1440 px, the plot is readable at 390 px, no console error.
  QA scenarios (name the exact tool + invocation): happy = browser, agent-browser session `p3d` on 4318: fit the fixture, press n, s, q, t, w, X, b, hover a tick, switch presets, screenshots per mode; failure = with the cursor in the parameter filter the keys type text and the plot does not change. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-7.txt
  Commit: Y | feat(web): plot scales, weighted difference, cumulative chi-squared, hkl on hover, keys and presets

- [ ] 8. Results and inspector
  What to do / Must NOT do:
  - Results tab: one row Rwp, Rp, Rexp, χ², GOF with a one-line definition under each on hover or focus. A "Covariance" view (bottom tab, viewing allowed on phones) drawing the correlation matrix as a flat two-colour scale with the parameter names, value and σ on hover or focus, a table fallback for keyboard users, and "Save CSV". Inspector of the histogram: its controls grouped and titled Limits, Background, Instrument Parameters, Sample Parameters, in that order, with the existing controls moved, none removed; ids of controls kept. Short explanations for "held", "gate", "stable candidate" and "needs review" where they first appear (title and visible help text, en + ko).
  References: `web/src/views/fit.ts:162-216`, `web/src/views/inspect.ts:119-146`, `web/src/app.ts:11-13`, `web/src/main.ts:187-196`, `web/src/i18n.test.ts`.
  Output: views, strings, tests; QA scripts in `.litclaude/tmp` still find their ids.
  Acceptance criteria (agent-executable): vitest: view text holds the five factors and the four group titles; i18n parity passes. Browser: the matrix shows after a fit, an empty state without one says that a fit is needed (no fake data), hover shows a value and σ, CSV downloads, the inspector shows the four groups; 390 px shows the matrix view and no fit control.
  QA scenarios (name the exact tool + invocation): happy = browser, session `p3d`: fit, open Covariance, hover a cell, save CSV, open the histogram inspector; failure = Covariance before a fit shows the empty state, and at 390 px no fit control appears. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-8.txt
  Commit: Y | feat(web): agreement factors, covariance view and grouped histogram settings

- [ ] 9. Layout persistence
  What to do / Must NOT do:
  - `settings.ts`: store the three panel sizes and the selected view, side and bottom tabs (key versioned, values clamped to the existing ranges, try/catch around storage, phone layout unaffected). Command `reset_layout`.
  References: `web/src/settings.ts:9-18,65-67`, `web/src/main.ts:401-403`, `web/src/ui/keys.ts:47-50`, `web/src/app.ts:172-174`.
  Output: the setting, the command, tests.
  Acceptance criteria (agent-executable): vitest: stored sizes are restored and clamped, a broken stored value falls back to defaults. Browser: drag a splitter, pick tabs, reload, the layout is the same; `reset_layout` restores defaults.
  QA scenarios (name the exact tool + invocation): happy = browser, session `p3d`: drag, pick tabs, reload, same layout; failure = a broken stored value gives the default layout without an error in the console. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-9.txt
  Commit: Y | feat(web): remember panel sizes and tabs

- [ ] 10. Documents
  What to do / Must NOT do:
  - README section "Coming from GSAS-II or FullProf": a table of where things are (Limits, Background, Instrument Parameters, Controls, Covariance, Sequential refinement against Series; `.sum` factors against the Results row), the plot keys, the presets, what the page does differently (transactions, gates, held values, status) and what it does not have (codewords, excluded regions, per-phase tabs). Only verified statements; the unverified items of this plan stay out. Update "Series" and the `quantify` limit to rows 2 and 3, the feature grid if a cell changes, CHANGELOG "## Unreleased", HANDOFF. Copy `README.md` to `web/pkg/README.md`. Run the prose detector of lit-humanizer on the new text.
  References: `README.md`, `CHANGELOG.md`, `HANDOFF.md`, `web/pkg/README.md`, the lit-humanizer detector.
  Output: the documents.
  Acceptance criteria (agent-executable): every anchor and file link resolves (the check used for `048a84a`); numbers of the untouched sections are unchanged against `git show HEAD:README.md`; the working name of the lab's script is absent; detector reports no block.
  QA scenarios (name the exact tool + invocation): happy = cli, the link and anchor check reports none broken and the detector no block; failure = a deliberately wrong anchor is reported by the check. Evidence .litclaude/evidence/clavisxrd-p3d-familiar-workspace/task-10.txt
  Commit: Y | docs: coming from GSAS-II or FullProf, series and quantify notes

## Final verification wave
- [ ] F1. Plan compliance audit: each Must have against its evidence file; each Must NOT against `git diff 048a84a --stat`.
- [ ] F2. Code quality review: `litclaude:quality-reviewer` on the engine diff and on the web diff; every finding fixed or answered in `f2-reviews.md`.
- [ ] F3. Real Manual-QA: one pass through rows 7 to 9 on a fresh build, light and dark, 1440 and 390 px, with the cleanup receipt; `bash scripts/check.sh` recorded in `final-check.txt`.
- [ ] F4. Scope fidelity: no edit in the four core files or GSAS-II goldens, no lab file tracked, nothing under `REF_*`, no push, tag or bump.

## Commit strategy
One commit per row, message in English, type prefix as in the history (`feat`, `fix`, `docs`, `test`, `chore`), no AI attribution. `web/pkg/` is rebuilt and committed with any Rust change (`p3c.sh wasm`).

## Success criteria
- [ ] C001 | channel: cli | test: new 27 wt % test and tests/robust_recipes.rs | scenario: quantify gives the simulated fraction on strongly overlapped phases, or the switch and the measured limit are recorded
- [ ] C002 | channel: cli | test: src/refine/series.rs tests and tests/series_lab.rs | scenario: carry: previous starts from a pattern that ended at the loop limit and never from one with a gate refusal
- [ ] C003 | channel: cli | test: engine.rs background test and web/src/fit-worker.test.ts | scenario: a reverted trial is logged as not accepted and the time left does not shrink with repeated loop events
- [ ] C004 | channel: cli | test: tools/routine_bench.mjs and the identity comparison | scenario: routine results are byte-identical before and after row 5 and the cost table exists
- [ ] C005 | channel: cli | test: tools/wasm_smoke.mjs | scenario: Rp, Rexp, χ² and a symmetric unit-diagonal correlation matrix come out of the WASM result
- [ ] C006 | channel: browser | test: web vitest plus the row 7 scenario | scenario: a user switches intensity scale, difference mode, cumulative χ² and colour preset with the GSAS-II keys and reads hkl from a tick
- [ ] C007 | channel: browser | test: web vitest plus the row 8 and 9 scenarios | scenario: a user reads the five agreement factors and the correlation matrix, finds histogram settings under the GSAS-II group names, and gets the same layout back after a reload
- [ ] C008 | channel: cli | test: tests/refine_synthetic.rs, tests/golden.rs, tests/refine_ra.rs, bash scripts/check.sh | scenario: every existing GSAS-II reference number and the staged recipe are unchanged

## Done when

goal: native
check: `bash scripts/p3d_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3d_done.sh` prints `P3D_DONE`;
- C001–C008 pass with evidence under `.litclaude/evidence/clavisxrd-p3d-familiar-workspace/`, with the decision branches of rows 2 and 5 named as taken or not;
- both reviews of F2 are answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- `src/refine/lsq.rs`, `src/refine/jacobian.rs`, `src/refine/forward.rs`, `src/refine/recipe.rs` and the GSAS-II goldens are unchanged, nothing was written under a `REF_*` folder, no lab file is tracked, and the working name of the lab's script is absent from README, CHANGELOG and UI strings;
- no push, tag, version bump or publish happened; the final report proposes v0.1.8 and asks.
