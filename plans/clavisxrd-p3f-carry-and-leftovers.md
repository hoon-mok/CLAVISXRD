# clavisxrd-p3f-carry-and-leftovers — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Scope roots: /private/var/folders/8m/hvw_nshj3gn92lm1x2m45yqw0000gn/T/litclaude-work-clavisxrd-p2-4-md-thermal-95d36904/etoh60 (read)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
Orchestration: single lane

## TL;DR (For humans)

**What you'll get:** The items P3-E left open, in one plan. First, the in-situ series: a measured answer to "what would it take for a series to start from the previous pattern", with two options built behind switches that are off at first (a stopped Lorentzian stage no longer blocks the carry; a cage that the data put at full is fixed at 1 and the pattern refitted), and a table of what each option changes on the lab's eight patterns. Second, the EtOH60 run that P3-E could not make. Third, a visible reason beside every disabled control. Fourth, the bridge package made ready for a publish that stays your step.

**Why this approach:** The series options change how a result is judged, so they are built as options, measured, and left off; you turn one on only after seeing its table. The other three items are small and independent.

**What it will NOT do:** No widened limit for cage occupancy, Uiso or occupancy; no value is clipped. No option default changes without your yes. No npm publish, push, tag or bump. The speed item is taken only if a saving of 10 % with bit-identical results is found in a short measurement.

**Effort:** M
**Risk:** Low to medium. The refit with a cage fixed at 1 moves numbers on the patterns it applies to; that is why it is an option and why the table comes first.
**Decisions to sanity-check:**
- `aborted` (a stage that stopped without an accepted step and changed nothing) is offered as a fifth code the carry tolerates, behind `SeriesOptions.carry_over_aborted`, off at first.
- A cage occupancy that a gate refused above 1 while 1 lies within 3 σ of the asked value may be fixed at 1 and the stage run again, behind `Options.full_cage_at_one`, off at first. The result names the cage and says it was fixed. A value further than 3 σ above 1 stays refused.
- The second "Scope roots" line above gives read access to the EtOH60 package of the earlier work. If the folder is gone, row 3 is recorded as not run and the plan still closes.
- Bridge: the development address `http://127.0.0.1:4317` leaves the default list of pages that may connect; `--allow-origin` adds it back for development.

Your next move: answer the approval question at the end of the chat reply. The next version would be v0.1.11.

---

> TL;DR (machine): M. Done script; two series options behind switches with RED tests and a lab table; EtOH60 measurement from the searched start; visible reasons of disabled controls; bridge LICENSE, manifest fields and origin list; optional speed probe; docs. `recipe.rs`, goldens and every default untouched; no publish, push, tag or bump.

## Scope

Follows P3-E (v0.1.10, `4422cd7`, pushed and tagged 2026-11-30). Input: `.litclaude/evidence/clavisxrd-p3e-speed-and-lab-series/task-4.txt`, `task-5.txt`, `task-7.txt`, `f2-reviews.md` (finding 2 of the last review), and "Session state (P3-E)" of `HANDOFF.md`.

Owner decisions carried: Apache-2.0; no GPL code; nothing copied from GSAS-II's GUI or FullProf. Lab patterns, `.gpx` and trajectories are never committed, only derived numbers; never write under `REF_*`. UI strings en + ko. No fit, series or builder controls on phones. Views reach the engine through commands only. Brand: Woojin Go Terminalcore kit; no gradients, blur, glow or soft shadows; no fake data in empty states. Docs, UI strings and commit messages do not use the working name of the lab's script and carry no comparison table against it. Port 4317 belongs to another session; browser QA uses 4318.

Facts the plan stands on (re-read at each row's PIN):
- Carry rule: `src/refine/series.rs:270` starts from the previous pattern only when every held code is `unstable`, `plateau`, `not_adopted` or `loop_limit`; test `carry_takes_a_loop_limit_and_no_gate_refusal` (`:428`).
- Cage gate: `src/refine/gates.rs:386` rejects with `cage_theta` when θ of a cage exceeds 1.
- Lab series after P3-E (`task-5-table.txt`): 116 held entries on eight patterns; gate codes per pattern include `cage_theta` (39 entries, 20 to 152 min, θ 1.00 to 1.04), `uiso_negative` (13), `occupancy` (6), `aborted` (5), `profile` (4), `microstrain_max` (3), `guest_uiso_max`. Most patterns hold more than one gate code, so one option alone may free no pattern; the plan measures that and does not promise it.
- EtOH60 (`tests/guests_etoh60.rs:71,194`): searched start 5.05 % with the background fixed; from the cage centre 5.30 % fixed and 3.01 % refined; the lab's hand refinement 2.85 %. The run from the searched start with the background refined is missing.
- Disabled controls: `web/src/views/common.ts:49` (`btn`) and `segmented` (`:75`) put the reason in `title` only.
- Bridge: `bridge/package.json` has no `repository` or `homepage`; `bridge/` has no LICENSE; `bridge/src/server.mjs:10` lists `http://127.0.0.1:4317` among the default pages. The name `clavisxrd-bridge` was free on npm on 2026-11-30.
- Speed after P3-E (`task-2.txt`): structure 3.9 s native on the robust fixture, profiles 64 % of it.

### Must have
1. Bootstrap: `scripts/p3f_done.sh`.
2. Series options, off at first, with the lab table of what each changes.
3. EtOH60 from the searched start with the background fixed and refined, or its recorded "not run".
4. A visible reason for every disabled control, en + ko.
5. Bridge package ready for the owner's publish.
6. Speed probe with its recorded outcome.
7. Documents.

### Must NOT have
- Edits to `src/refine/recipe.rs` or to a GSAS-II golden under `fixtures/golden/`.
- A widened default of a physical gate, a clipped value, or a gate skipped to reach "stable candidate".
- A changed default of a limit or an option; both new options are off unless the owner says yes.
- A changed result with both options off: the three routine results on the robust fixture stay byte-identical to v0.1.10.
- Threads, SIMD intrinsics or a new engine dependency.
- Renamed DOM ids, plot series ids or pinned strings; fit controls on phones.
- `npm publish`, `npm login`, push, tag, version bump.

## Verification strategy

- Identity gate (rows 2 and 6): `node tools/routine_bench.mjs --json <file>` against the v0.1.10 output with `.litclaude/tmp/same_results.mjs`; byte-identical with the options off. Reference tests through `node .litclaude/tmp/sh.mjs p3f.sh refs`.
- Lab gate (row 2): `tests/series_lab.rs` with local data; a skip line is not a pass for a row that claims a lab number.
- Web row: vitest, then the browser script on the preview at port 4318, light and dark at 1440 px and the phone at 390 px.
- Before the final wave: `bash scripts/check.sh`, its `CHECK_OK` and `commit <hash>` in `.litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/final-check.txt`.

## Execution strategy

**Bootstrap and PIN.** Read this plan, `HANDOFF.md` and `git status` before each row. Dirty state at plan time: untracked `.readme-studio/` only; leave it. Evidence under `.litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-<n>.txt`. Resume from the first unticked row; a ticked row is not redone. One local commit per row on `main`; no push, tag, bump or publish in this run.

**Loop per row:** `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.
- RED: the row's failing test or failing measurement, output saved.
- GREEN / VERIFY: the narrow test, then the gates the row names.
- SURFACE: engine rows = the bench and the WASM smoke test on a fresh `wasm-pack` build; web rows = the browser scenario.
- REVIEW: rows 2 and 4 get a `litclaude:quality-reviewer` pass on the diff (read-only); findings answered in `f2-reviews.md` of this plan's evidence folder.
- CLEAN: preview stopped, browser session closed, `node .litclaude/tmp/portfree.mjs 4318 <qa.txt>` receipt.
- RECORD: evidence file, tick, commit.

**Order.** Row 1, then 2 (engine), 3 (measurement only), 4 (web), 5 (bridge), 6 (probe), 7 (documents). Rows 3 to 5 do not depend on row 2. No Workflow fan-out and no worktree: the rows are short and the full check is shared. If the owner asks for parallel lanes later: `EnterWorktree` per lane, or `claude --worktree <name> --tmux`, each lane with its own evidence file and removed after merge.

**Manual-QA channel.** `node .litclaude/tmp/preview4318.mjs` in the background, agent-browser session `p3d` on `http://127.0.0.1:4318/`, fixture `fixtures/golden/robust/truth.json` + `data.csv`, script `.litclaude/tmp/qa_p3e.mjs` extended.

**Stop rules.** Stop and report when: a cited file contradicts live state in a way that changes a Must NOT; a GSAS-II reference test fails; the robust fixture differs with the options off; the same failure repeats three times; a step would need a push, tag, bump, publish, a write under `REF_*`, or a secret.

## Todos

- [x] 1. Bootstrap: done script and helper
  What to do / Must NOT do:
  - add `scripts/p3f_done.sh` (pattern of `scripts/p3e_done.sh`, this plan and its evidence folder, prints `P3F_DONE`) and `.litclaude/tmp/p3f.sh` (the modes of `p3e.sh` with this plan's evidence folder; not committed). Save the v0.1.10 bench output as the identity reference.
  References: `scripts/p3e_done.sh`, `.litclaude/tmp/p3e.sh`, `tools/routine_bench.mjs`.
  Output: the script, the helper, `task-1.txt`.
  Acceptance criteria (agent-executable): `bash scripts/p3f_done.sh` exits non-zero with "open rows".
  QA scenarios (name the exact tool + invocation): happy = cli, `node tools/routine_bench.mjs --json` writes the reference; failure = `bash scripts/p3f_done.sh` exits non-zero while rows are open. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-1.txt
  Commit: Y | chore: done check of the carry plan

- [x] 2. Series options and their lab table
  What to do / Must NOT do:
  - (a) `SeriesOptions.carry_over_aborted` (off): with it, `aborted` counts among the codes the carry tolerates (`src/refine/series.rs:270`). (b) `Options.full_cage_at_one` (off): when a stage is refused with `cage_theta` and 1 lies within 3 σ of the asked θ, the cage's occupancy is fixed at 1, the stage runs again without that value, and the result carries the note "θ of <cage> in <phase> fixed at 1: the fit asked for <value> ± <σ>"; the held entry of that stage is then what the second run leaves. Further than 3 σ above 1: refused as today. Both reach the WASM surface and the series worker as plain option fields; no switch on the page in this plan. Run the eight in-situ patterns four ways (neither, a, b, both) under `carry: previous` and under single runs, and record per pattern: held codes left, status, whether the carry acted, sI fraction and Rwp. Must NOT change a default, a gate limit or `recipe.rs`.
  References: `src/refine/series.rs:270,428`, `src/refine/gates.rs:386`, `src/refine/routines.rs`, `src/wasm_series.rs`, `tests/series_lab.rs`, `tests/robust_recipes.rs`, `task-5.txt` of P3-E.
  Output: the two options, unit tests, `task-2.txt` with the four-way table and one paragraph that says what the owner would gain from each option and what it costs.
  Acceptance criteria (agent-executable): RED first: a series test in which the previous pattern holds only `aborted` fails to carry with the option on before the change; a synthetic pattern with a cage truly at 1.0 is refused with `cage_theta` before and ends with the note and no `cage_theta` after, θ of the other cage within its σ of the truth. With both options off the bench output is byte-identical to the reference of row 1 and every reference test passes. The table has 8 × 4 rows from a run, not a skip.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/sh.mjs p3f.sh itest series_lab` prints the four-way table; failure = a cage asked for 1.2 ± 0.01 stays refused with `cage_theta` with the option on. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-2.txt
  Commit: Y | feat(refine): two options for a series, off at first: carry over a stopped stage, a full cage fixed at 1

- [x] 3. EtOH60 from the searched start
  What to do / Must NOT do:
  - extend the second test of `tests/guests_etoh60.rs` with the routine from the searched start, background fixed and refined; print Rwp, θ, held and the background terms beside the lab's 2.85 %. Run with `CLAVISXRD_ETOH60` pointing into the scope root (through a script, as `.litclaude/tmp/etoh.mjs`). Update the README paragraph "Why the routine ends near 5 % on EtOH60" with the two numbers. Record only; no engine change. If the folder is absent: write "not run" with the reason in `task-3.txt`, leave the README, tick the row.
  References: `tests/guests_etoh60.rs:71,194`, `.litclaude/tmp/etoh.mjs`, `README.md` ("Guest models and start positions").
  Output: the test lines, `task-3.txt`, the README sentence.
  Acceptance criteria (agent-executable): `task-3.txt` holds both runs with Rwp and θ, or the line "not run" with the missing path; without the variable the test prints its skip line and passes.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/etoh.mjs guests_etoh60` prints the table with the two new rows; failure = without `CLAVISXRD_ETOH60` the test prints `skipped`. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-3.txt
  Commit: Y | test: EtOH60 from the searched start with the background fixed and refined

- [ ] 4. A visible reason beside a disabled control
  What to do / Must NOT do:
  - `btn` and `segmented` (`web/src/views/common.ts`) give a disabled control an `aria-describedby` that points to a reason line; the line is shown once per group of controls (toolbar, plot tools, fit panel), in `.ui-meta`, for the control that has the focus or the pointer and, on touch, for the last one tapped. `title` stays. No new strings unless a reason is missing in ko. Must NOT rename ids, add a control on phones, or shift the layout when no reason is shown (the line keeps its height).
  References: `web/src/views/common.ts:49,75`, `web/src/main.ts` (`plotTools`), `web/src/style.css` (`.xrd-set-row`), `web/src/strings.ts`, `.litclaude/tmp/mk_qa_p3e.mjs`.
  Output: the change, vitest cases, browser checks, `task-4.txt` with screenshots.
  Acceptance criteria (agent-executable): vitest: a disabled `btn` and a disabled `segmented` carry `aria-describedby` whose target holds the reason text; the browser script passes its 51 checks and new ones: before a fit, focus on "Run fit" shows its reason as text in the page; in the background view the scale control's reason is visible; no layout shift between a shown and an empty reason (same `getBoundingClientRect().top` of the plot).
  QA scenarios (name the exact tool + invocation): happy = browser, session `p3d` on port 4318, light and dark at 1440 px and 390 px: the reason of a disabled control is readable without hovering; failure = an enabled control has no `aria-describedby` and shows no reason. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-4.txt
  Commit: Y | fix(web): a disabled control says why in the page, not only in its tooltip

- [x] 5. Bridge package ready for a publish
  What to do / Must NOT do:
  - `bridge/LICENSE` (the Apache-2.0 text of the repository's `LICENSE`), `repository` (with `directory: bridge`), `homepage` and `bugs` in `bridge/package.json`, `LICENSE` in `files`. Take `http://127.0.0.1:4317` out of the default `ORIGINS`; the README of the bridge and its `--help` name `--allow-origin http://127.0.0.1:4317` for development; the page's own development setup keeps working with that flag. Must NOT run `npm publish` or `npm login`, or change the bridge version.
  References: `bridge/package.json`, `bridge/src/server.mjs:10`, `bridge/bin/clavisxrd-bridge.mjs`, `bridge/README.md`, `bridge/test/`, `.litclaude/tmp/bridge_ready.mjs`, `README.md` (bridge section).
  Output: the files, updated tests, `task-5.txt` with the pack listing and the publish command.
  Acceptance criteria (agent-executable): `node .litclaude/tmp/bridge_ready.mjs` lists 9 files, all under `bin`, `src` or `README.md`, `LICENSE`, `package.json`; `node --test` in `bridge/` passes with a case that refuses the origin `http://127.0.0.1:4317` by default and accepts it with the flag; `npm view clavisxrd-bridge` is still E404.
  QA scenarios (name the exact tool + invocation): happy = cli, `node bridge/bin/clavisxrd-bridge.mjs --help` lists one default page; failure = a pairing request with `Origin: http://127.0.0.1:4317` and no flag gets 403. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-5.txt
  Commit: Y | chore(bridge): licence text, repository fields, one default page

- [ ] 6. Speed probe
  What to do / Must NOT do:
  - one measurement with `examples/core_profile.rs` of where the profile time goes after P3-E (first fill of a least-squares call; values that move every profile). Take a saving only if it is bit-identical and worth 10 % of the structure routine on the robust fixture; else record "not taken" with the numbers. Must NOT change a result.
  References: `src/refine/forward.rs`, `src/pattern.rs`, `examples/core_profile.rs`, `task-2.txt` of P3-E.
  Output: `task-6.txt`; a commit only if a saving is taken.
  Acceptance criteria (agent-executable): `task-6.txt` names the branch taken; if taken, the bench output is byte-identical to the reference and the reference tests pass.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/sh.mjs p3f.sh profile` prints the split; failure = a trial that changes one byte of the bench output is reverted and recorded. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-6.txt
  Commit: N unless taken | perf(refine): <what is kept>

- [ ] 7. Documents
  What to do / Must NOT do:
  - `CHANGELOG.md` "## Unreleased"; README: the two series options with the four-way table's outcome in words, the EtOH60 sentence, the bridge section; `HANDOFF.md` session state; `web/pkg/README.md` copied. No comparison table against the lab's script, its working name nowhere.
  References: `CHANGELOG.md`, `README.md`, `HANDOFF.md`, `.litclaude/tmp/doccheck.mjs`.
  Output: the documents, `task-7.txt`.
  Acceptance criteria (agent-executable): `node .litclaude/tmp/doccheck.mjs` passes; every number in the new text is in an evidence file of this plan.
  QA scenarios (name the exact tool + invocation): happy = cli, `node .litclaude/tmp/doccheck.mjs` prints no finding; failure = a grep for the working name of the lab's script in README, CHANGELOG and `web/src/strings.ts` finds nothing. Evidence .litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/task-7.txt
  Commit: Y | docs: the series options, EtOH60 from the searched start, the bridge package

## Final verification wave
- [ ] F1. Plan compliance audit: each Must have against its evidence file; each Must NOT against `git diff 4422cd7 --stat`.
- [ ] F2. Code quality review: `litclaude:quality-reviewer` on the engine diff and on the web diff; every finding fixed or answered in `f2-reviews.md`.
- [ ] F3. Real Manual-QA: one pass through row 4 on a fresh build, light and dark, 1440 and 390 px, with the cleanup receipt; `bash scripts/check.sh` recorded in `final-check.txt`.
- [ ] F4. Scope fidelity: no edit in `recipe.rs` or GSAS-II goldens, no lab file tracked, nothing under `REF_*`, no default changed, no push, tag, bump or publish.

## Commit strategy
One commit per row, message in English, type prefix as in the history, no AI attribution. `web/pkg/` is rebuilt and committed with any Rust change.

## Success criteria
- [ ] C001 | channel: cli | test: tools/routine_bench.mjs with .litclaude/tmp/same_results.mjs | scenario: with both new options off the three routine results are byte-identical to v0.1.10
- [ ] C002 | channel: cli | test: tests/series_lab.rs | scenario: the eight in-situ patterns are run four ways and the table says on how many the carry acts under each
- [ ] C003 | channel: cli | test: unit tests of series.rs and routines.rs | scenario: a cage within 3 σ of full is fixed at 1 with a note, one further above stays refused
- [ ] C004 | channel: cli | test: tests/guests_etoh60.rs | scenario: EtOH60 from the searched start is measured with the background fixed and refined, or recorded as not run
- [ ] C005 | channel: browser | test: web vitest plus the row 4 scenario | scenario: a user reads why a control is disabled without hovering, in light and dark and on a phone
- [ ] C006 | channel: cli | test: bridge node --test and the pack listing | scenario: the tarball holds its licence and only its own files, and the development page connects only with the flag

## Done when

goal: native
check: `bash scripts/p3f_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3f_done.sh` prints `P3F_DONE`;
- C001–C006 pass with evidence under `.litclaude/evidence/clavisxrd-p3f-carry-and-leftovers/`, with the branches of rows 3 and 6 named as taken or not;
- the review of F2 is answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- `src/refine/recipe.rs` and the GSAS-II goldens are unchanged, nothing was written under a `REF_*` folder, no lab file is tracked, no default changed, and the working name of the lab's script is absent from README, CHANGELOG and UI strings;
- no push, tag, version bump or publish happened; the final report proposes v0.1.11, gives the four-way table with a recommendation on each option, and the bridge publish command, and asks.
