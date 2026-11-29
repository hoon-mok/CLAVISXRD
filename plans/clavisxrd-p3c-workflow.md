# clavisxrd-p3c-workflow — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** Four things that turn single fits into a working day at the beamline. (1) A series: one model, many patterns (in-situ frames), refined one after another, with a status table, a plot over time and a summary CSV; a stopped series picks up where it was. (2) An instrument profile from a LaB6 pattern, saved as `.instprm`, so sample fits no longer have to guess the peak widths. (3) A structure builder: pick the framework, the guests per cage and their occupancies, and get a ready phase. (4) A site table that shows, for every atom and guest, how many sites it has and what symmetry it sits on, before and after a fit, with a plain reason when that is not what you would expect. While a fit runs you see the stage, Rwp, the time so far and a rough time left.

Three loose ends of the last plan come first: why the automatic routine ends near 5 % on EtOH60 where the hand refinement has 2.85 %; the wall check that is too strict for a guest that hydrogen-bonds (EtOH); and a guest that leaves a special position during a fit but keeps its old site count.

**Why this approach:** The lab's driver script already has a series runner and a LaB6 recipe, and the archive holds three LaB6 patterns with the profiles the lab accepted, so there are real numbers to hit. The builder and the site table reuse the guest placement of v0.1.5.

**What it will NOT do:** No machine-learning background. No change to existing reference numbers or to the staged recipe. No 12 GB in-situ archive; the eight frames already at hand are the series test. Nothing is pushed or released without your yes.

**Effort:** XL
**Risk:** Medium. The engine parts are compositions of what exists; the open risk is the EtOH60 question, which may end as a named finding instead of a fix.
**Decisions to sanity-check:**
- In a series each frame starts from the template by default; "start from the previous frame" is a switch. The first keeps frames independent (a bad frame cannot spoil the next), the second is faster on slowly changing data.
- Frame times come from the order of the files unless you paste a list of times; file names are not parsed.
- The site table gives the Wyckoff letter for the frameworks that ship with the page (sI, sII, sH and the two semiclathrates); for any other space group it gives the site count and the site symmetry without a letter.
- The name "ClathRiet" stays out of every document and screen text. In code comments, two test file names and one fixture folder it is left as it is; renaming those is offered at the end as a separate small step, since you asked about the documents only.

Your next move: answer the approval question at the end of the chat reply. This is plan C of three (A v0.1.4, B v0.1.5); the next version would be v0.1.6.

---

> TL;DR (machine): XL, Medium risk. Carry-overs (EtOH60 routine gap diagnosis, heavy-atom contact gate, multiplicity refresh after a guest stage), `irf` purpose on LaB6 with `.instprm` out, `refine::series` (template + frames, carry option, resume, summary CSV), `refine::builder`, `refine::sites` (multiplicity, Wyckoff for shipped frameworks, site symmetry, causes), progress with ETA, WASM + worker + web surfaces; GSAS-II goldens for the LaB6 profile refinement and site symmetry; lab LaB6 (three dates) and in-situ 08 as local end-to-end records.

## Scope

Series: P3-A done (v0.1.4, `d936c9d`), P3-B done (v0.1.5, `4c4200e`, tagged and pushed), P3-C (this plan). Spec: `.litclaude/deep-interview/clavisxrd-v02-spec.md` ("Phase C"). Prior plans: `plans/clavisxrd-p3a-refinement-robustness.md`, `plans/clavisxrd-p3b-guest-models.md`.

Owner decisions carried: the lab's driver script (working name ClathRiet, `REF_Notion-2026-11-28/ClathRiet_v2.zip`) may be read and ported freely. Its name does not appear in README, CHANGELOG, UI strings or release notes (2026-11-29); documents say "the lab's own GSAS-II driver script" and report results against the lab's reference refinements. No FOX/ObjCryst or other GPL code. GSAS-II-derived code keeps the NOTICE. Versions go up one patch step.

Sources (local, git-ignored, read only):
- The archive above: `app/clathriet/series.py`, `pipeline.py`, `steps.py`, `app/recipes/default_irf.json`, `examples/templates/irf_LaB6.json`, `examples/_references/{20191130,20220310,20250321}/` (LaB6 raw pattern, `structure/LaB6.gpx`, the accepted profile in `1D/expected/LaB6.gpx` or `1D/provided_irf/`), `examples/0*/1D/irf/reference.instprm`.
- In-situ example 08: the eight frames already under `.litclaude/local-data/clathriet/cr08_insitu/`.
- EtOH60: `CLAVISXRD_ETOH60` (see `tests/md_lab/mod.rs`).
- Extraction goes under the Scope root `/Users/woojin/.claude/jobs/12b35b1a/tmp/` (`cr2/`), never into the repo; patterns the tests read are copied to `.litclaude/local-data/clathriet/lab6_{2019,2022,2025}/` (git-ignored).

### Must have
1. **Carry-overs of P3-B.**
   - EtOH60 gap: the `structure` routine ends near Rwp 5.1 to 5.3 % on the lab's EtOH60 pattern; the lab's hand refinement has 2.85 % and the pose search, on the lab's profile and background, 2.89 %. Find which stage loses it (background rebuild, profile path, cell, host stages) by running the routine with one part at a time taken from the lab's model, and fix it if the cause is a defect; if it is a difference of model (the lab's 36-term background fitted by hand), record it with numbers.
   - Contact gate: `guest_contact` and the search count guest hydrogens against the 2.0 Å limit. Heavy atoms keep 2.0 Å; guest H gets 1.5 Å (an O–H···O contact is about 1.8 Å). One constant per kind in one module (`gates.rs` owns them; `search.rs` imports).
   - Multiplicity: after an accepted `guest_origin` or `guest_rot` stage, and at the end of a routine, the site multiplicity of every guest atom is recomputed, occupancy rescaled so θ stays, and the tie rows rewritten (the code of `guests::apply_pose`, shared). GSAS-II golden: a refinement that starts on a special position and ends off it.
2. **Instrument profile from a standard (`irf`)** (`src/refine/irf.rs` new; `Purpose::Irf`): the phase is a standard with fixed structure (LaB6 SRM 660 as a built-in reference; any single phase the user marks as the standard). Stages after the lab's recipe: background, scale, zero (or displacement by geometry), then W, then U V W, then X Y, then SH/L when asymmetry shows, all as transactions with the gates of P3-A plus: FWHM² positive over the range, widths monotonic where the Caglioti form says so. Cell fixed at the certified value unless the user frees the wavelength instead (one or the other, never both). Output: the instrument parameters with a "calibrated on <standard>, <date>" note, exported by the existing `.instprm` writer; `set_profile_source` gains the value `standard`.
3. **Series** (`src/refine/series.rs` new): a template project, a list of patterns (name, points, optional time), a routine (`quantify` or `structure`) and `carry` (`template` | `previous`: start values of scales, cells, θ and Uiso from the last frame whose status passed the gates). Per frame: the routine's result plus a summary row (index, name, time, Rwp, GOF, status, held count, weight fraction per phase, θ per cage and guest, cell per phase, seconds). State is plain data (`SeriesState`: template hash, options, rows, per-frame project when asked), so a series can stop after any frame and resume; a resumed series refuses a changed template or pattern list by name. Summary as CSV (existing CSV writer conventions). A frame that errors is recorded with its message and the series goes on.
4. **Structure builder** (`src/refine/builder.rs` new): `build(framework, cell?, guests: [{molecule, cage, theta}], hypothesis?)` gives a phase with host from the shipped reference of that framework (sI, sII, sH), guests placed by `guests::place_guest`, cage groups, `full` flags and tie rows, ready for `structure`. Semiclathrates (TBAB, TBPB): the reference phase as it is; a guest request names why it is refused (the cation is part of the framework). Refused by name: a cage the framework lacks, Σθ of a cage above 1, a molecule whose atoms cannot keep the contact limits at any of 200 seeded orientations at the centre (too large for the cage).
5. **Site diagnostics** (`src/refine/sites.rs` new): per atom: multiplicity, site symmetry (point-group symbol from the stabilizer's operations), Wyckoff letter for the space groups of the shipped frameworks (table in `fixtures/structures/wyckoff.json`, each entry checked by a test against multiplicity and a representative point), nearest cage centre with distance for guests. A report compares two projects (before and after a fit). Causes, each a fixed sentence with numbers: an atom within 0.05 Å of a higher-symmetry site but counted general ("0.03 Å off 6c: counted 48 times, occupancy scaled"); a molecule on a cage centre whose own symmetry is lower than the site's (orientational disorder implied); a multiplicity stored in the project that differs from the computed one (the P2-3 `ra01` case).
6. **Progress**: fit and series events carry stage name, stage index of an estimated total, cycles, Rwp, GOF, elapsed seconds and ETA (elapsed × remaining stages ÷ finished stages, shown as "about N s" and only after three stages). No new timers in the engine: the worker stamps the events.
7. **WASM and workers**: `irf` through the existing fit session (`fit_create` with the routine name), `series_create/run/cancel/state/csv` (one frame per `run` call so a stop lands between frames, and inside a frame through the routine's own cancel), `build_structure`, `site_report`. The series runs in the fit worker pool with progress per frame and per stage.
8. **Web**:
   - Fit panel: routine "Instrument profile (standard)" with the standard chosen from the phases, the result's width curve over 2θ and "Save .instprm"; progress line with stage, Rwp, GOF, elapsed and time left.
   - Bottom tab "Series": add patterns (several files at once), paste times, choose routine and carry, Run / Stop / Resume; a status table per pattern (queued, running, done with status, failed with reason), a plot of a chosen quantity over time (weight fraction, θ, cell, Rwp) with the brand's plot tokens, "Save CSV". Selecting a row shows that frame's fit in the plot.
   - Tree: "New hydrate phase" opens the builder form (framework, cell, guest rows with cage and θ, model template); errors on the line they belong to.
   - Inspector of a phase: "Sites" table (label, element, sites, Wyckoff, site symmetry, cage) with the causes as notes; after a fit a "changed" mark on rows that differ from before.
   - All through commands (`run_irf` via `run_fit`, `series_add`, `series_run`, `series_stop`, `series_csv`, `build_phase`, `site_report`); strings in en and ko; none of the fit, series or builder controls on phones.
9. **Records and documents**: LaB6 of the three dates through `irf` against the lab's accepted profiles; in-situ 08 as a series against the single-frame numbers of P3-A; the EtOH60 finding. README sections "Instrument profile from a standard", "Series", "Building a phase", "Sites"; CHANGELOG Unreleased; HANDOFF.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No change to `hydrate_default`, to existing goldens, or to the numbers of `tests/refine_synthetic.rs`, `refine_ra.rs`, `robust_recipes.rs`, `robust_clathriet.rs`, `guests_*.rs`; a moved number is a stop. The contact change of Must have 1 may move `guests_search` or `guests_orientation` numbers only where a hydrogen was the nearest atom; such a move is listed with its cause in the task file before the test is updated.
- No ML background, no FOX/ObjCryst or SciPy source, no new crate, no nondeterministic step.
- Lab patterns, `.gpx`, PDB and trajectory files never enter the repository; only derived numbers do. Nothing is written under a `REF_*` folder or extracted into the repo tree.
- No clipping of values to pass a gate; no tolerance widened after seeing a result without a recorded reason; no settings tuned per example.
- The working name of the lab's script appears in no document, UI string or commit message of this plan. Existing code comments, `tests/*_clathriet.rs` and `fixtures/golden/clathriet/` are not renamed here.
- No gradients, blur, glow or soft shadows; no fake data in empty states; agent panel hidden on phones; no fit, series, builder or guest controls on phones.
- No push, tag, version bump or npm publish.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust `cargo test --release` (unit tests beside the modules, integration tests in `tests/`), vitest in `web/`.
- Goldens: GSAS-II 5.10.3 through `tools/golden/g2env.py` for what GSAS-II computes: a synthetic LaB6 pattern with known U V W X Y SH/L and its profile refinement (`fixtures/golden/irf/`), site symmetry and multiplicity strings for a list of points in the shipped space groups (`fixtures/golden/sites/`), a rigid body refined off a special position. Series, builder and causes are ours: tested on synthetic truth (frames simulated with a known fraction ramp; a built phase equal to golden `a_truth` of P3-B).
- Local lab data: `.litclaude/local-data/clathriet/` and `CLAVISXRD_ETOH60`; a test whose files are absent prints `skipped: <path> not present`.
- Manual-QA channel per criterion: browser (agent-browser, own session `p3c`, preview on port 4318; 4317 belongs to another session) for web criteria; `cli` for engine criteria.
- Evidence: `.litclaude/evidence/clavisxrd-p3c-workflow/task-<N>.<ext>`.

## Execution strategy

Bootstrap and PIN (reread before the first todo and on every resume):
- `HANDOFF.md`, this plan, the spec, `.litclaude/evidence/clavisxrd-p3b-guest-models/f2-reviews.md` (open items Q7, Q9 and the multiplicity note).
- `git status --short` must show only this plan and `scripts/p3c_done.sh` as untracked before todo 1; both are committed with todo 1. Any other dirty file: stop and report.
- Last release is v0.1.5 (`4c4200e`). `CHANGELOG.md` gets an "Unreleased" section.
- Helper scripts in `.litclaude/tmp/` are reused (`sh.mjs`, `p3b.sh`, `etoh.mjs`, `preview4318.mjs`, `qa9.mjs` as the browser pattern, `probe.mjs`, `portfree.mjs`, `tsc.mjs`, `vb.mjs`); `p3c.sh` is a copy of `p3b.sh` with `done` pointing at `scripts/p3c_done.sh`, written with the Write tool. The start-work guard takes one plain command per call; scripts run as `node .litclaude/tmp/sh.mjs <script>.sh`; file edits go through Edit and Write.
- Extract (once, in todo 1) from the archive into the Scope root: `app`, `examples/_references`, `examples/templates`, `examples/0*/1D/irf`. If the job folder is gone, use the start-work temp folder and say so in task-1.txt.
- The full `scripts/check.sh` takes 15 to 20 minutes; run it in the background and do not edit Rust sources while it runs.
- TDD loop per todo: `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.

### Parallel execution waves
- Wave 1: 1, then 2.
- Wave 2: 3, 4, 5, 6 (4 and 6 are independent of each other and of 3).
- Wave 3: 7, then 8.
- Wave 4: 9.
Serial in one session by default (the engine todos share `routines.rs`, `gates.rs`, `model.rs`). Use the `Workflow` tool or worktrees only if the owner asks for parallel lanes; then 4 (`src/refine/series.rs`) and 6 (`src/refine/sites.rs`) are the independent pair (`EnterWorktree`, one lane each, evidence in the same folder, merged before Wave 3).

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2–9 | — |
| 2 | 1 | 5, 9 | — |
| 3 | 1 | 7, 9 | 4, 6 |
| 4 | 1 | 7, 9 | 3, 6 |
| 5 | 2 | 7 | 6 |
| 6 | 1 | 7 | 3, 4 |
| 7 | 3, 4, 5, 6 | 8 | — |
| 8 | 7 | 9 | — |
| 9 | 3, 4, 8 | F1–F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Sources and goldens
  What to do / Must NOT do:
  - Extract the listed parts of the archive into the Scope root; copy the three LaB6 patterns to `.litclaude/local-data/clathriet/lab6_{2019,2022,2025}/`. Read the accepted profile of each date from its `.gpx` with the project's own reader and write the derived numbers (wavelength, Zero, U, V, W, X, Y, SH/L, Rwp, range) to `fixtures/golden/irf/lab_profiles.json`.
  - `tools/golden/make_golden_irf.py`: a synthetic LaB6 pattern (Pm-3m, a = 4.15689 Å, SRM 660 atoms) with known profile values and noise, and GSAS-II's refinement of U V W X Y from a wrong start; `make_golden_sites.py`: site symmetry and multiplicity of about 40 points (special and general) in Pm-3n, Fd-3m, P6/mmm and the two semiclathrate groups; one rigid body (CO2 in the sI small cage) refined from the centre to an off-centre truth with its final multiplicities. Manifests with hashes as in `fixtures/golden/guests/`.
  - `scripts/p3c_done.sh` and this plan are committed here.
  - Must NOT commit a lab pattern or `.gpx`; must NOT touch existing fixtures.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2–9
  References: `tools/golden/make_golden_guests.py`, `tools/golden/g2env.py`, `tools/golden/check_fixtures.py`, `src/io/gpx.rs`, `fixtures/golden/guests/manifest.json`.
  Acceptance criteria (agent-executable): `python tools/golden/check_fixtures.py` (through the helper) passes with the new manifests; `git status --short` shows only the new fixtures, tools, script and plan; task-1.txt lists what was extracted where.
  Failure/decision branch: if GSAS-II cannot be started in the golden environment, stop and report (a stop rule). If a LaB6 `.gpx` of one date cannot be read, that date is `BLOCKED` with the reader's message and the other two go on.
  QA scenarios (name the exact tool + invocation): happy = cli, the fixture check; failure = a manifest hash changed by hand fails the check. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-1.txt
  Commit: Y | test(golden): LaB6 profile, site symmetry and off-centre body goldens

- [x] 2. Carry-overs: contact limits, multiplicity after a guest stage, EtOH60 diagnosis
  What to do / Must NOT do:
  - RED first: a test where EtOH with its hydroxyl H 1.8 Å from a host oxygen is refused today and accepted with the split limits (heavy 2.0 Å, H 1.5 Å); a test on the off-centre golden of todo 1 where the final multiplicities and tie rows equal GSAS-II's and θ is unchanged by the recount.
  - `gates.rs` owns `CONTACT_HEAVY` and `CONTACT_H`; `search.rs` uses them. The recount is one function in `guests.rs` used by `apply_pose`, by accepted guest stages and at the end of `run_routine`.
  - EtOH60 (`tests/guests_etoh60.rs` extended, lab data needed): run `structure` four more times from the lab's model with, in turn, the lab's background kept, the lab's profile kept, the lab's cell kept, the host stages off; print Rwp for each. The part whose keeping brings Rwp to within 0.3 points of 2.85 % is the cause. A defect is fixed test-first; a model difference is recorded.
  - Must NOT change the result of any P3-A or P3-B test except as the guardrail on contact allows.
  Parallelization: Wave 1 | Blocked by: 1 | Blocks: 5, 9
  References: `src/refine/gates.rs` (guest_contact), `src/refine/search.rs:397-406`, `src/refine/guests.rs` (`apply_pose`), `src/refine/routines.rs` (guest stages, background rebuild), `tests/guests_etoh60.rs`, `tests/md_fixed_uiso.rs` (the lab's model reaches 2.845 %).
  Acceptance criteria (agent-executable): the new tests pass; `guests_search`, `guests_orientation`, `guests_mixed`, `guests_sh`, `guests_clathriet`, `robust_recipes`, `refine_synthetic` pass with unchanged numbers or with the listed contact moves; the EtOH60 table is in task-2.txt, or the skip line with the reason.
  Failure/decision branch: if no single part explains the gap, record the table and the two largest contributions and move on (no open-ended search). If `CLAVISXRD_ETOH60` is unreachable in the run, the diagnosis is `BLOCKED: lab package not reachable` and the two engine fixes still land.
  QA scenarios (name the exact tool + invocation): happy = cli, `cargo test --release --test guests_orientation --test guests_search`; failure = a heavy atom at 1.9 Å is still refused. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-2.txt
  Commit: Y | fix(guests): contact limits by atom kind, multiplicity after a guest stage

- [x] 3. Instrument profile from a standard
  What to do / Must NOT do:
  - `src/refine/irf.rs`, `Purpose::Irf` (`"irf"`), LaB6 as a shipped reference (`fixtures/structures/`, SRM 660 values with their source in the file), stages and gates of Must have 2, the calibrated note on the result and in the exported `.instprm`.
  - Tests: the synthetic golden recovers U V W X Y within GSAS-II's σ and ends at GSAS-II's Rwp within 0.02 points; a sample phase marked as standard without a fixed cell is refused by name; freeing cell and wavelength together is refused.
  - Lab (`tests/irf_lab.rs`, local data): the three LaB6 dates; compare the FWHM curve over the fitted range with the lab's accepted profile (largest relative difference) and the Rwp. Target: FWHM within 10 % everywhere, Rwp at most 1.0 point above the lab's.
  - Must NOT refine U V W X Y in `quantify` or `structure` when a calibrated profile is present (existing rule, covered by a test here).
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 7, 9
  References: the lab recipe `default_irf.json` and `steps.py` (profile stages), `src/refine/profile_source.rs`, `src/refine/routines.rs` (`Purpose`, transactions), `src/io/export.rs` (`.instprm`), `src/profile.rs` (Caglioti, FWHM).
  Acceptance criteria (agent-executable): `cargo test --release irf` and `--test irf_lab` pass (or the lab test prints its skip line); the table of the three dates is in task-3.txt.
  Failure/decision branch: a date outside the target gets two diagnosis rounds (stage log against the lab's values), then `KNOWN_GAP` with numbers and suspected cause; one gap of three is allowed, with two stop before todo 9 and report.
  QA scenarios (name the exact tool + invocation): happy = cli, the two tests; failure = a pattern with too few peaks (range cut to one reflection) ends `needs_review` with the profile held, no crash. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-3.txt
  Commit: Y | feat(refine): instrument profile from a standard

- [ ] 4. Series
  What to do / Must NOT do:
  - `src/refine/series.rs` per Must have 3: `Series::new(template, frames, options)`, `advance(progress) -> Option<Row>` (one frame), `state()`, `resume(state, template, frames)`, `csv()`.
  - Tests: a synthetic series of five frames with a known sI fraction ramp recovers the ramp within 0.02 with both carry modes; `carry: template` gives for each frame exactly the result of a single run; stop after frame 2, serialize, resume: rows 3 to 5 equal an uninterrupted run; a resume with a changed template or frame list is refused by name; a frame of garbage points is recorded as failed and the series continues; the CSV has one row per frame and the columns in a fixed order.
  - Lab (`tests/series_lab.rs`, local): the eight frames of example 08 with `carry: template` equal the numbers of `tests/robust_clathriet.rs` (same Rwp and fraction to the printed digits); with `carry: previous` print Rwp, fraction and seconds per frame beside them.
  - Must NOT hold all frame projects in memory unless asked (`keep_projects`); must NOT carry values from a frame whose status failed a gate.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 7, 9
  References: the lab's `series.py` (template, resume, summary), `src/refine/routines.rs` (`run_routine`), `tests/robust_clathriet.rs` (in-situ frames), `src/io/export.rs` (CSV).
  Acceptance criteria (agent-executable): `cargo test --release series` and `--test series_lab` pass (or skip line); task-4.txt holds the two lab tables.
  Failure/decision branch: if `carry: previous` is worse than `template` on more than two lab frames (Rwp higher by 0.2 points), it stays an option, the default stays `template` and the README says when not to use it.
  QA scenarios (name the exact tool + invocation): happy = cli, the tests; failure = resume with a changed frame list names the first differing frame. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-4.txt
  Commit: Y | feat(refine): series of patterns on one template, with resume and summary

- [ ] 5. Structure builder
  What to do / Must NOT do:
  - `src/refine/builder.rs` per Must have 4, on `guests::place_guest`, `hypothesis` and the recount of todo 2.
  - Tests: sI + R22 (LC 0.9) + N2 (SC 0.6) built from nothing equals golden `a_truth`'s phase of P3-B in atoms, bodies, groups and rows (pose given); sH + Xe (SC, MC) + neohexane (LC, full) runs through `structure` on golden `d`; refusals by name: cage `MC` in sI, Σθ 1.2, TBPB with a guest, neohexane in an sI small cage ("no orientation of 200 keeps 2.0 Å").
  - Must NOT invent host coordinates: hosts come from the shipped references, the cell may be rescaled.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 7
  References: `src/refine/guests.rs`, `src/reference.rs` (shipped structures), `tests/guests_place.rs`, `tests/guests_sh.rs`.
  Acceptance criteria (agent-executable): `cargo test --release builder` passes; task-5.txt lists the refusal messages.
  Failure/decision branch: none (composition of tested parts); an unexpected mismatch with `a_truth` is diagnosed, not tolerated.
  QA scenarios (name the exact tool + invocation): happy = cli, the test; failure = the four refusals. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-5.txt
  Commit: Y | feat(refine): build a hydrate phase from framework, guests and occupancies

- [ ] 6. Site diagnostics
  What to do / Must NOT do:
  - `src/refine/sites.rs` per Must have 5; `fixtures/structures/wyckoff.json` for Pm-3n, Fd-3m (origin choice 2), P6/mmm and the two semiclathrate groups, written from the International Tables' multiplicities and representative points, with the test that checks each entry against `expand_site`.
  - Tests: multiplicity and site symmetry equal the GSAS-II golden for all points; the Wyckoff letters of the host and cage-centre sites of sI (6c, 16i, 24k; 2a, 6d), sII and sH; the three causes each on a constructed case; before/after report on the off-centre golden (2 → 48 sites, the sentence names the distance).
  - Must NOT claim a letter for a space group outside the table (the field is absent).
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 7
  References: `src/symmetry.rs` (`expand_site`, `full_ops`), `src/refine/guests.rs` (cage centres), HANDOFF "P2-3 open points" (ra01 multiplicity 8 against 6).
  Acceptance criteria (agent-executable): `cargo test --release sites` passes.
  Failure/decision branch: if GSAS-II's site-symmetry symbol differs in setting notation only (for example `mm2(x)` against `2mm`), compare by point-group order and element types and say so in task-6.txt.
  QA scenarios (name the exact tool + invocation): happy = cli, the test; failure = the stored-multiplicity case reports 8 against 6 with its sentence. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-6.txt
  Commit: Y | feat(refine): site table with multiplicity, Wyckoff letter and site symmetry

- [ ] 7. WASM, workers and progress
  What to do / Must NOT do:
  - `src/wasm_series.rs` and additions per Must have 7; progress fields per Must have 6 in the fit and series events; `web/src/engine.ts`, `engine-wasm.ts`, the fit worker (series messages, cancel between frames and inside one), `tools/wasm_smoke.mjs`.
  - Tests: smoke cases for `irf`, a three-frame series with stop and resume, `build_structure`, `site_report`, malformed input named; worker vitest: the series through the worker equals the native rows, a cancel lands within one stage, ETA appears after the third stage and never goes negative.
  - Must NOT block the page thread; must NOT keep more than four series or search sessions.
  Parallelization: Wave 3 | Blocked by: 3, 4, 5, 6 | Blocks: 8
  References: `src/wasm_guests.rs`, `src/refine/search_session.rs`, `web/src/fit-worker.ts`, `web/src/search-worker.ts`, `web/src/fit-worker.test.ts`.
  Acceptance criteria (agent-executable): wasm build and smoke all PASS; `tsc --noEmit` clean; worker vitest cases pass.
  Failure/decision branch: if a series in the fit worker starves a single fit started meanwhile, the page refuses the second with a named reason (one heavy job at a time).
  QA scenarios (name the exact tool + invocation): happy = cli, `node tools/wasm_smoke.mjs`; failure = unknown series handle named. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-7.txt
  Commit: Y | feat(wasm): standard profile, series session, builder and site report

- [ ] 8. Web: series tab, standard profile, builder, sites, progress
  What to do / Must NOT do:
  - Per Must have 8, with `Skill(frontend-ui-ux)` in the brownfield lane (existing tokens and kit, no new style lock) and its interface probe.
  - Tests (vitest, real engine): the commands of Must have 8 each with a happy and a refusal case; the series view lists rows as they finish; a view emits commands only; en and ko keys in step.
  - Must NOT show any of it on phones; must NOT draw the time plot with new colours outside the plot tokens.
  Parallelization: Wave 3 | Blocked by: 7 | Blocks: 9
  References: `web/src/views/{fit,data,inspect,plot}.ts`, `web/src/commands/core.ts`, `web/src/strings.ts`, `web/src/figure.ts`, `.litclaude/tmp/qa9.mjs`.
  Acceptance criteria (agent-executable): `tsc`, vitest and build pass; `node .litclaude/tmp/qa8c.mjs task-8` ALL PASS; interface probe 0 HIGH.
  Failure/decision branch: if the time plot cannot share the plot view cleanly, it is its own small SVG in the series tab (recorded).
  QA scenarios (name the exact tool + invocation): happy = browser, agent-browser session `p3c` on 4318: load the synthetic series (five patterns), run, watch rows fill, stop after two, resume, plot the fraction, save the CSV; run the standard profile on the synthetic LaB6 pattern and save `.instprm`; build sI + CO2 from the form and fit it; open the sites table before and after; en and ko; phone viewport shows none of the controls and no sideways scroll; failure = a second fit started during a series is refused with its reason; a builder form with Σθ 1.2 shows the error on its line. Screenshots looked at. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-8/ (qa.txt, screenshots, probe). Cleanup: session closed, preview stopped, port 4318 free (`node .litclaude/tmp/portfree.mjs 4318 <qa.txt>`).
  Commit: Y | feat(web): series, standard profile, phase builder and site table

- [ ] 9. Lab records and documents
  What to do / Must NOT do:
  - Rerun `irf_lab`, `series_lab` and the EtOH60 diagnosis on the final build; tables into task-9.txt.
  - README sections "Instrument profile from a standard", "Series", "Building a phase", "Sites", each with what it does, its limits and the derived lab numbers; the EtOH60 finding in "Guest models and start positions"; CHANGELOG Unreleased; HANDOFF.
  - Must NOT name the lab's script by its working name in any of them (a grep of README, CHANGELOG and `web/src/strings.ts` for it is part of the check).
  Parallelization: Wave 4 | Blocked by: 3, 4, 8 | Blocks: F1–F4
  References: README sections of P3-A and P3-B, task-3.txt, task-4.txt, task-2.txt.
  Acceptance criteria (agent-executable): the lab tests pass or print their skip lines; the name grep is empty for the three files; `bash scripts/check.sh` ends with `CHECK_OK`.
  Failure/decision branch: a lab table that cannot be produced in the run (data unreachable) is `BLOCKED` with the missing path and is said so in the README sentence instead of a number.
  QA scenarios (name the exact tool + invocation): happy = cli, the tests and the grep; failure = none beyond the gaps already named. Evidence .litclaude/evidence/clavisxrd-p3c-workflow/task-9.txt
  Commit: Y | docs: standard profile, series, builder and sites

## Final verification wave
- [ ] F1. Plan compliance audit
- [ ] F2. Code quality review
- [ ] F3. Real Manual-QA
- [ ] F4. Scope fidelity

F1: every Must have maps to a passing test or evidence file; `f1-checklist.md`. F2: `litclaude:quality-reviewer` and `security-reviewer` on the diff since `4c4200e` (series state, worker messages, builder input, file lists); findings fixed test-first or answered in `f2-reviews.md`; any table a fixed defect could have produced is rerun. F3: the todo 8 browser scenarios and the todo 9 tables rerun on the final build; port 4318 free afterwards. F4: `git diff --stat 4c4200e` shows no file outside `src/`, `tests/`, `tools/`, `fixtures/golden/{irf,sites}`, `fixtures/structures/`, `web/`, `scripts/p3c_done.sh`, this plan, docs; existing goldens byte-identical; no tag, no push. After F1–F4 and the last commit: the full check is recorded as `final-check.txt` with `commit <hash>` on its first line, then `bash scripts/p3c_done.sh` prints `P3C_DONE`.

## Commit strategy
One Conventional Commit per todo on `main`, as listed, after that todo's checks pass. No AI attribution lines. No push, tag, version bump or publish in this plan; after F1–F4 the report proposes v0.1.6, offers the rename of the remaining code-level names as a separate step, and waits for the owner's yes.

Stop rules: stop and reread state on resume or after an interruption; stop on a dirty worktree that this plan did not create, a missing archive, a golden environment that cannot start GSAS-II, a moved number in an existing test outside the contact guardrail, the same failure three times in a row, two lab gaps in todo 3, or any step that would need a push or a write under a `REF_*` folder.

## Success criteria
- [ ] C001 | channel: cli | test: tests/guests_orientation.rs and tests/guests_search.rs | scenario: a hydrogen-bonded guest pose is accepted, a heavy atom against the wall is refused, and a guest refined off a special position has its new site count
- [ ] C002 | channel: cli | test: src/refine/irf.rs tests and tests/irf_lab.rs | scenario: a standard pattern gives the instrument profile GSAS-II gives, and the lab's three LaB6 patterns give the profiles the lab accepted, gaps named
- [ ] C003 | channel: cli | test: src/refine/series.rs tests and tests/series_lab.rs | scenario: a series recovers a known ramp, resumes after a stop with the same rows, and the eight in-situ frames keep their single-run numbers
- [ ] C004 | channel: cli | test: src/refine/builder.rs tests | scenario: a phase built from framework, guests and occupancies equals the reference model and impossible requests are refused by name
- [ ] C005 | channel: cli | test: src/refine/sites.rs tests | scenario: site counts, Wyckoff letters and site symmetries match GSAS-II and the tables, and unexpected symmetry comes with its cause
- [ ] C006 | channel: browser | test: web vitest (commands, workers) plus the todo 8 agent-browser scenarios | scenario: a user runs a series with stop and resume, saves the CSV, makes an instrument profile, builds a phase and reads the site table, with progress and time left shown
- [ ] C007 | channel: cli | test: tests/guests_etoh60.rs | scenario: the EtOH60 difference between the routine and the hand refinement is traced to a named cause or recorded with its contributions
- [ ] C008 | channel: cli | test: tests/robust_recipes.rs, tests/robust_clathriet.rs, tests/refine_synthetic.rs, tests/guests_clathriet.rs | scenario: results and reference numbers of v0.1.4 and v0.1.5 are unchanged

## Done when

goal: native
check: `bash scripts/p3c_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3c_done.sh` prints `P3C_DONE`;
- C001–C008 pass with evidence under `.litclaude/evidence/clavisxrd-p3c-workflow/`, with at most one named `KNOWN_GAP` among the three LaB6 dates and C007 either traced or recorded;
- both reviews of F2 are answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- nothing was written under a `REF_*` folder, no lab file is tracked by git, and the working name of the lab's script is absent from README, CHANGELOG and UI strings;
- no push, tag, version bump or publish happened; the final report proposes v0.1.6 and asks.
