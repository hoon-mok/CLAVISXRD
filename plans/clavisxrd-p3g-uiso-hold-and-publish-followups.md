# clavisxrd-p3g-uiso-hold-and-publish-followups — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
Orchestration: single lane

## TL;DR (For humans)

**What you'll get:** What is left after v0.1.11, in one plan. First, the last cause that keeps a series from starting at the previous pattern: on six of the lab's eight in-situ patterns the Uiso of the CO2 carbon in the small cage goes negative. An option, off at first, holds such a guest Uiso at the value it had before the stage when the fit takes it below zero and zero lies within 3 σ, runs the stage again and says so in a note; the lab table is then run again to count on how many patterns the carry acts. The option gets a switch in the fit panel beside "Fix a full cage at 1". Second, the follow-ups of the bridge publish: the documents and the Agent panel start the bridge with `npx clavisxrd-bridge`. Third, the checks the last release left out: the live site at v0.1.11, a structure fit and a short series in the browser with the switches on, and two unit tests the review asked for.

**Why this approach:** The Uiso rule changes how a result is judged, so it is an option, measured before anyone turns it on, exactly as the full-cage rule was. The rest is small and independent.

**What it will NOT do:** No widened limit, no clipped value, no gate skipped. No default changes. A Uiso far below zero (more than 3 σ) stays refused, and host atoms are left alone. No push, tag, bump or npm publish; the bridge stays at 0.1.0.

**Effort:** M
**Risk:** Low to medium. Holding a Uiso moves the occupancy that is correlated with it; the table shows by how much before the option is recommended.
**Decisions to sanity-check:**
- The held value is the one the atom had before the refused stage (the project's value or the last accepted one), not a new constant. If you prefer a set number (for example 0.05 Å²), say so at approval.
- The rule covers guest atoms only. The host oxygen that goes negative at 160 min stays refused.
- `.readme-studio/` (one facts file of the README work) goes into `.gitignore`.
- `carry_over_aborted` gets no control in the page: it changes nothing on the lab data.

Your next move: answer the approval question at the end of the chat reply. The next version would be v0.1.12.

---

> TL;DR (machine): M. Done script; two missing unit tests of the full-cage retry; `Options.hold_guest_uiso` behind a switch with RED tests, the lab table and the EtOH60 line; fit-panel switch and browser run of a fit and a series with the switches on; `npx clavisxrd-bridge` in documents and the Agent panel; live check of v0.1.11; docs. `recipe.rs`, goldens and every default untouched; no publish, push, tag or bump.

## Scope

Follows P3-F (v0.1.11, `a4a7eb3`, pushed and tagged 2026-11-30; `clavisxrd-bridge` 0.1.0 on npm, 9 files, checked 2026-12-01). Input: `.litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-2.txt`, `task-2-table.txt`, `task-3.txt`, `f2-reviews.md`, and "Session state (P3-F)" of `HANDOFF.md`.

Owner decisions carried: Apache-2.0; no GPL code; nothing copied from GSAS-II's GUI or FullProf. Lab patterns, `.gpx` and trajectories are never committed, only derived numbers; never write under `REF_*`. UI strings en + ko. No fit, series or builder controls on phones. Views reach the engine through commands only. Brand: Woojin Go Terminalcore kit; no gradients, blur, glow or soft shadows; no fake data in empty states. Docs, UI strings and commit messages do not use the working name of the lab's script and carry no comparison table against it. Port 4317 belongs to another session; browser QA uses 4318. Secrets and settings are off-limits; the owner's email and personal details go into no external request.

Facts the plan stands on (re-read at each row's PIN):
- Gate: `src/refine/gates.rs:356` rejects with `uiso_negative` when an isotropic Uiso is below 0 or not finite, for every atom.
- Full-cage rule to mirror: `src/refine/engine.rs` (`cages_near_full`, `fix_at_one`, the stage loop with `unfixed`), option `Options.full_cage_at_one` in `src/refine/routines.rs`, test `a_full_cage_is_fixed_at_one_only_within_its_sigma`.
- Lab table with the full-cage option on (`task-2-table.txt`): 52 held entries; `uiso_negative` is left on six patterns (20 to 134 min: the CO2 carbon of the small cage; 160 min: also the host O1), `microstrain_max` and `profile` on three, `aborted` on four; the carry acts once (152 to 160 min).
- EtOH60 from the searched start (`task-3.txt`): 5.05 % and 2.60 %, both "needs review" for `uiso_negative` of the CO2 carbon. The package is extracted under the scope root (`etoh60/collaboration`); `.litclaude/tmp/etoh_f.sh` runs the test.
- Review gaps (`f2-reviews.md`): no unit test for a retry that is refused again, none for the path where the fix leaves nothing to refine.
- Page: switch pattern `set_full_cage_at_one` (`web/src/commands/core.ts`, `web/src/views/fit.ts`, `app.fullCageAtOne`, `SeriesRun.atOne`); bridge start text in `web/src/views/agent.ts:62`, `README.md:127-128`, `bridge/README.md:7`.
- `HANDOFF.md:7` still says "npm publish not yet"; its header names plan P3-C as in progress.
- Dirty state at plan time: untracked `.readme-studio/readme-facts.json` only.

### Must have
1. Bootstrap: `scripts/p3g_done.sh`, the v0.1.11 identity reference.
2. The two unit tests of the full-cage retry.
3. `Options.hold_guest_uiso`, off at first, with its tests, the lab table and the EtOH60 line.
4. Its switch in the fit panel (en + ko), and a browser run of a structure fit and a short series with the switches on.
5. `npx clavisxrd-bridge` in the documents and the Agent panel; stale handoff lines corrected; `.readme-studio/` ignored.
6. Live check of v0.1.11.
7. Documents of the new option.

### Must NOT have
- Edits to `src/refine/recipe.rs` or to a GSAS-II golden under `fixtures/golden/`.
- A widened default of a physical gate, a clipped value, or a gate skipped to reach "stable candidate".
- A changed default of a limit or an option; the new option is off unless the owner says yes.
- A changed result with the new option off: the three routine results on the robust fixture stay byte-identical to v0.1.11.
- Threads, SIMD intrinsics or a new engine dependency.
- Renamed DOM ids, plot series ids or pinned strings; fit controls on phones.
- `npm publish`, `npm login`, push, tag, version bump; a write to the live site or any form submitted there.

## Verification strategy

- Identity gate (rows 2 and 3): `bash .litclaude/tmp/p3g.sh bench <json>` against the v0.1.11 output with `same`; byte-identical with the option off. Reference tests through `bash .litclaude/tmp/p3g.sh refs`.
- Lab gate (row 3): `tests/series_lab.rs` with local data; a skip line is not a pass for a row that claims a lab number.
- Web rows: vitest, then the browser script on the preview at port 4318, light and dark at 1440 px and the phone at 390 px.
- Before the final wave: `bash scripts/check.sh`, its `CHECK_OK` and `commit <hash>` in `.litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/final-check.txt`.

## Execution strategy

**Bootstrap and PIN.** Read this plan, `HANDOFF.md` and `git status` before each row. Evidence under `.litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-<n>.txt`. Resume from the first unticked row; a ticked row is not redone. One local commit per row on `main`; no push, tag, bump or publish in this run.

**Loop per row:** `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.
- RED: the row's failing test or failing measurement, output saved.
- GREEN / VERIFY: the narrow test, then the gates the row names.
- SURFACE: engine rows = the bench on a fresh `wasm-pack` build; web rows = the browser scenario.
- REVIEW: rows 3 and 4 get a `litclaude:quality-reviewer` pass on the diff (read-only); findings answered in `f2-reviews.md` of this plan's evidence folder.
- CLEAN: preview stopped, browser session closed, `node .litclaude/tmp/portfree.mjs 4318 <qa.txt>` receipt.
- RECORD: evidence file, tick, commit.

**Order.** Row 1, then 6 (reads the live site, changes nothing), 2, 3 (engine), 4 (web, needs 3), 5, 7. No Workflow fan-out and no worktree: the rows are short and share the full check. If the owner asks for parallel lanes later: `EnterWorktree` per lane, or `claude --worktree <name> --tmux`, each lane with its own evidence file and removed after merge.

**Manual-QA channel.** `node .litclaude/tmp/preview4318.mjs` in the background, agent-browser session `p3d` on `http://localhost:4318/`, fixture `fixtures/golden/robust/truth.json` + `data.csv`, script `.litclaude/tmp/qa_p3f.mjs` extended by a generator `mk_qa_p3g.mjs`. Live check: the same session on `https://clavisxrd.vercel.app/`, reads and clicks inside the page only.

**Stop rules.** Stop and report when: a cited file contradicts live state in a way that changes a Must NOT; a GSAS-II reference test fails; the robust fixture differs with the option off; the same failure repeats three times; a step would need a push, tag, bump, publish, a write under `REF_*`, or a secret.

## Todos

- [x] 1. Bootstrap: done script and helper
  What to do / Must NOT do:
  - add `scripts/p3g_done.sh` (pattern of `scripts/p3f_done.sh`, this plan and its evidence folder, prints `P3G_DONE`) and `.litclaude/tmp/p3g.sh` (the modes of `p3f.sh` with this plan's evidence folder; not committed). Save the v0.1.11 bench output as the identity reference.
  References: `scripts/p3f_done.sh`, `.litclaude/tmp/p3f.sh`, `tools/routine_bench.mjs`.
  Output: the script, the helper, `task-1.txt`.
  Acceptance criteria (agent-executable): `bash scripts/p3g_done.sh` exits non-zero with "open rows".
  QA scenarios (name the exact tool + invocation): happy = cli, `bash .litclaude/tmp/p3g.sh bench .litclaude/tmp/bench_g0.json` writes the reference; failure = `bash scripts/p3g_done.sh` exits non-zero while rows are open. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-1.txt
  Commit: Y | chore: done check of the Uiso and follow-ups plan

- [x] 2. The two unit tests of the full-cage retry
  What to do / Must NOT do:
  - in `src/refine/engine.rs` tests: (a) a stage whose retry is refused again leaves the project, the cage's `full` flag and the notes as they were before the stage; (b) a stage that varies only the occupancy of the cage that is fixed ends with the cage at 1, its note, and no held entry, and a stopped run returns the project with the fix. Build the second refusal from the fixture by a limit of the project that the retried fit cannot meet (for example a guest Uiso limit with `guest_uiso` in the stage), not by a test hook in the engine. If no such input exists after three tries, record that with the tries and close the row with test (b) alone. Must NOT change engine behaviour; a defect a test finds is fixed in its own commit and named in `task-2.txt`.
  References: `src/refine/engine.rs` (stage loop, `large_cage_at`, `occupancy_stages`), `f2-reviews.md` of P3-F.
  Output: the tests, `task-2.txt`.
  Acceptance criteria (agent-executable): `cargo test --release --lib a_full_cage` runs the new cases and passes; the identity gate holds.
  QA scenarios (name the exact tool + invocation): happy = cli, the two tests pass; failure = with the restore of `unfixed` commented out locally, test (a) fails (shown once, then restored). Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-2.txt
  Commit: Y | test(refine): a refused retry undoes the cage fix; a stage left with nothing to refine keeps it

- [x] 3. A guest Uiso held when the fit takes it below zero
  What to do / Must NOT do:
  - `Options.hold_guest_uiso: bool` (serde skipped when false, off at first). In `Engine::stage`, when a stage is refused with `uiso_negative`, the option is on, and every negative Uiso of the fit belongs to a guest atom with 0 within 3 σ of the fitted value: undo the stage as before, hold those Uiso at the value they had before the stage for the rest of the routine (out of every later vary list, by the mechanism the full cage uses or a hold of the atom's Uiso flag, whichever needs no change in `recipe.rs`), push the note "Uiso of <atom> in <phase> held at <value>: the fit asked for <fitted> ± <σ>", run the stage again. A retry that is refused again undoes the hold and the note. A Uiso further than 3 σ below zero, a non-finite one, or a host atom leaves the fit refused as a whole. A guest Uiso tied across cages (`tie_guest_uiso`) is held as the tie. Must NOT clip a value, widen `guest_uiso` limits, or touch `recipe.rs`.
  - RED first: a unit test on a simulated pattern in which a guest carbon's Uiso is fitted slightly below zero (option off: held `uiso_negative`; on: nothing held, the note, the Uiso equal to its value before the stage); a second case far below zero that stays refused with the option on.
  - Lab table: extend `series_lab_carry_options` with the ways "full cage" and "full cage + hold Uiso" under `carry: template` and `carry: previous`; print per pattern Rwp, sI fraction, θ of both cages, held, gate codes left, whether it is a start for the next, and the notes. Run the EtOH60 test from the searched start with the option on and off (`.litclaude/tmp/etoh_f.sh`, extended).
  - `task-3.txt` states: on how many of the 8 patterns the carry acts, how far θ, the sI fraction and Rwp move against the run without the option, and a recommendation (on, off, or switch only).
  References: `src/refine/engine.rs`, `src/refine/routines.rs` (`Options`, `tie_guest_uiso`), `src/refine/gates.rs:356`, `tests/series_lab.rs`, `tests/guests_etoh60.rs`.
  Output: the option, tests, the table, rebuilt `web/pkg`, `task-3.txt`, `task-3-table.txt`.
  Acceptance criteria (agent-executable): the two unit cases pass; the identity gate prints "byte-identical" against `bench_g0.json` with the option off; `refs` passes; `task-3-table.txt` holds the four ways for the eight patterns; the EtOH60 lines are in `task-3.txt` or "not run" with the reason.
  QA scenarios (name the exact tool + invocation): happy = cli, `bash .litclaude/tmp/p3g.sh evid task-3-table.txt series_lab series_lab_carry_options` prints the table; failure = a Uiso simulated far below zero stays refused with the option on. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-3.txt
  Commit: Y | feat(refine): an option, off at first, holds a guest Uiso the fit takes below zero within its sigma

- [x] 4. The switch in the fit panel, and a fit and a series in the browser with the switches on
  What to do / Must NOT do:
  - `app.holdGuestUiso`, command `set_hold_guest_uiso` (group `gFit`, `wideOnly`, palette entries on/off), a switch under "Fix a full cage at 1" for the structure routine, passed to `run_fit` and to a series with the structure routine (a change starts the series anew, as `atOne`). Strings en + ko. Must NOT show the switch on phones or for other routines.
  - vitest: the option reaches the structure routine only; unavailable on a phone; the panel shows label and hint.
  - Browser (generator `mk_qa_p3g.mjs` on top of `qa_p3f.mjs`): the 55 earlier checks; with both switches on, a structure fit on the fixture finishes and the result view shows its status; a series of three copies of the fixture pattern with the structure routine finishes with three rows; with the switches off again the option fields are absent from the next run (read through the page's command result). Screenshots light and dark at 1440 px; at 390 px no switch.
  References: `web/src/commands/core.ts` (`set_full_cage_at_one`, `series_run`), `web/src/views/fit.ts`, `web/src/app.ts`, `web/src/strings.ts`, `web/src/commands/core.test.ts`, `.litclaude/tmp/mk_qa_p3f.mjs`.
  Output: the change, tests, `qa.txt`, screenshots, `task-4.txt`.
  Acceptance criteria (agent-executable): web tests pass; the browser script ends "ALL PASS" with the new checks; the cleanup receipt is in `qa.txt`.
  QA scenarios (name the exact tool + invocation): happy = browser, session `p3d` on port 4318: both switches on, a fit and a three-pattern series finish; failure = at 390 px `.xrd-switch` is absent and `set_hold_guest_uiso` answers with the phone notice. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-4.txt
  Commit: Y | feat(web): a switch in the fit panel holds a guest Uiso the fit takes below zero, off at first

- [x] 5. After the bridge publish: how to start it, stale lines, the facts folder
  What to do / Must NOT do:
  - `README.md` (agent table), `bridge/README.md` and the Agent panel (`web/src/views/agent.ts`) start the bridge with `npx clavisxrd-bridge` (and `npx clavisxrd-bridge --agent codex`); the repository path stays as the alternative in `bridge/README.md`. `HANDOFF.md`: the header names this plan, "npm publish not yet" becomes "0.1.0 on npm since 2026-11-30". `.gitignore` gains `.readme-studio/`. Must NOT change the bridge's code or version, and must not publish.
  - Check from a clean temp folder under the scope root: `npx --yes clavisxrd-bridge@0.1.0 --version` prints `0.1.0` and `--help` lists one default page. This downloads the owner's own package from npm; if the network refuses, record it and keep the text change.
  References: `README.md:127-128`, `bridge/README.md`, `web/src/views/agent.ts:62`, `HANDOFF.md:6-7`, `.gitignore`.
  Output: the edits, `task-5.txt` with the two command outputs.
  Acceptance criteria (agent-executable): `grep -c "npx clavisxrd-bridge" README.md bridge/README.md web/src/views/agent.ts` is at least 1 for each; web tests and `node --test` in `bridge/` pass; `git status` no longer lists `.readme-studio/`.
  QA scenarios (name the exact tool + invocation): happy = cli, `npx --yes clavisxrd-bridge@0.1.0 --version` prints 0.1.0; failure = `npm view clavisxrd-bridge version` answering anything but 0.1.0 stops the row with the answer recorded. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-5.txt
  Commit: Y | docs: start the bridge with npx; stale handoff lines; ignore the README facts folder

- [x] 6. Live check of v0.1.11
  What to do / Must NOT do:
  - on `https://clavisxrd.vercel.app/` in the browser session: the page loads without console errors; with nothing loaded the toolbar shows the reason of "Run fit" (1440 px); after loading the fixture and choosing the structure routine the fit panel shows "Fix a full cage at 1", off; `#whys` is hidden; at 390 px no fit control. Must NOT submit a form, change a setting that leaves the browser, or enter a key. If the deploy is older than v0.1.11, record what it shows and tell the owner; do not redeploy.
  References: `.litclaude/tmp/qa_switch.sh`, `task-4.txt` of P3-F.
  Output: `task-6.txt`, two screenshots.
  Acceptance criteria (agent-executable): `task-6.txt` holds the five observations with PASS or FAIL each and the session's close receipt.
  QA scenarios (name the exact tool + invocation): happy = browser, the five observations pass on the live site; failure = a missing switch is recorded as "deploy behind" with the page's own version line, and the row closes with that finding. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-6.txt
  Commit: N

- [ ] 7. Documents
  What to do / Must NOT do:
  - `CHANGELOG.md` "## Unreleased"; README "Series": the new option with the table's outcome in words and its switch; the EtOH60 sentence if the option changes it; `HANDOFF.md` "Session state (P3-G)"; `web/pkg/README.md` copied. No comparison table against the lab's script, its working name nowhere.
  References: `CHANGELOG.md`, `README.md`, `HANDOFF.md`, `.litclaude/tmp/doccheck_f.mjs`.
  Output: the documents, `task-7.txt`.
  Acceptance criteria (agent-executable): the document check (base v0.1.11, touched sections named) passes; every number in the new text is in an evidence file of this plan.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/doccheck_g.mjs` prints no finding; failure = a grep for the working name of the lab's script in README, CHANGELOG and `web/src/strings.ts` finds nothing. Evidence .litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/task-7.txt
  Commit: Y | docs: the guest Uiso option and its lab table

## Final verification wave
- [ ] F1. Plan compliance audit: each Must have against its evidence file; each Must NOT against `git diff a4a7eb3 --stat`.
- [ ] F2. Code quality review: `litclaude:quality-reviewer` on the engine diff and on the web diff; every finding fixed or answered in `f2-reviews.md`.
- [ ] F3. Real Manual-QA: one pass through row 4 on a fresh build, light and dark, 1440 and 390 px, with the cleanup receipt; `bash scripts/check.sh` recorded in `final-check.txt`.
- [ ] F4. Scope fidelity: no edit in `recipe.rs` or GSAS-II goldens, no lab file tracked, nothing under `REF_*`, no default changed, no push, tag, bump or publish.

## Commit strategy
One commit per row, message in English, type prefix as in the history, no AI attribution. `web/pkg/` is rebuilt and committed with any Rust change.

## Success criteria
- [ ] C001 | channel: cli | test: tools/routine_bench.mjs with .litclaude/tmp/same_results.mjs | scenario: with the new option off the three routine results are byte-identical to v0.1.11
- [ ] C002 | channel: cli | test: unit tests of engine.rs | scenario: a refused retry leaves no cage fix behind, and a guest Uiso within 3 σ of zero is held with a note while one further below stays refused
- [ ] C003 | channel: cli | test: tests/series_lab.rs | scenario: the eight in-situ patterns are run with and without the option and the table says on how many the carry acts
- [ ] C004 | channel: browser | test: web vitest plus the row 4 scenario | scenario: a user turns both switches on, runs a structure fit and a three-pattern series, and sees no switch on a phone
- [ ] C005 | channel: cli | test: npx clavisxrd-bridge@0.1.0 --version and the greps of row 5 | scenario: the documents and the Agent panel start the published bridge, and the package answers with its version
- [ ] C006 | channel: browser | test: the row 6 observations | scenario: the live site shows v0.1.11's switch and reason lines, or the finding that the deploy is behind

## Done when

goal: native
check: `bash scripts/p3g_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3g_done.sh` prints `P3G_DONE`;
- C001–C006 pass with evidence under `.litclaude/evidence/clavisxrd-p3g-uiso-hold-and-publish-followups/`, with the branches of rows 2, 5 and 6 named as taken or not;
- the review of F2 is answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- `src/refine/recipe.rs` and the GSAS-II goldens are unchanged, nothing was written under a `REF_*` folder, no lab file is tracked, no default changed, and the working name of the lab's script is absent from README, CHANGELOG and UI strings;
- no push, tag, version bump or publish happened; the final report proposes v0.1.12, gives the lab table with a recommendation on the option, and asks.
