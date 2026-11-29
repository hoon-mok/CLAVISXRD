# clavisxrd-p3b-guest-models — Work Plan

Scope roots: /Users/woojin/.claude/jobs/12b35b1a/tmp (write)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** You choose where a guest molecule starts in its cage: at the cage centre, at the best spot a search finds (Monte Carlo with simulated annealing, our own code), or at the position your MD trajectory gives. Two guests can share one cage (R22 + N2, CO2 + EtOH), with their occupancies adding up to at most one. sH with its three cage types runs through the checked routine. The guest's orientation can be refined when you ask for it.

First, a small one you asked for on 2026-11-29: the tutorial now carries a new user all the way to a finished fit (sample pattern, phase added with one click, fit run, results), instead of telling them to add a phase themselves.

**Why this approach:** The colleagues asked for exactly these three start options, and ClathRiet 0.2.0 already has the mixed-guest and sH models on the lab's data, so its rules and its published numbers are the target. The search is written here from the published method, because FOX is GPL.

**What it will NOT do:** No batch processing of in-situ series, no LaB6 profile routine, no structure builder (plan C). No machine-learning background. Nothing is pushed or released without your yes.

**Effort:** XL
**Risk:** High. R22 and sH are the cases the colleagues called hard, and ClathRiet's own result on R22 in sI is 2.8 points of Rwp above the lab's manual fit. A miss is reported with its cause; the plan allows one named gap among the three lab examples.
**Decisions to sanity-check:**
- The search scores a pose by the Rwp of the whole pattern with only the scales fitted, 4 restarts of 300 steps by default, and stops after 60 s in the browser. It gives a ranked list; you pick or take the best.
- "From MD" takes the most typical pose in the trajectory (the one nearest to all others), per guest and cage. An average of the coordinates would collapse a rotating molecule to a point.
- Orientation refinement is off by default, as in ClathRiet; turning it on adds a check that the molecule stays inside its cage.
- Target on lab examples 03, 04, 05: Rwp at most 1.0 point above ClathRiet 0.2.0, main phase fraction within 3 points, guest occupancy within 0.10 of ClathRiet's or the lab's value.

Your next move: answer the approval question at the end of the chat reply. This is plan B of three (A done as v0.1.4, B guest models, C workflow).

---

> TL;DR (machine): XL, High risk. Guest molecule placement from PDB/library at cage centres, mixed guests per cage with Σθ ≤ 1 gate and hypotheses, sH three-cage routine, own MC/SA pose search (seeded, cancellable), MD medoid pose, optional rigid-body orientation/origin blocks with cage gates, WASM + worker + web surfaces; GSAS-II goldens for forward/constraint parts, ClathRiet 0.2.0 VALIDATION rows 03–05 and EtOH60 start-option comparison for end-to-end.

## Scope

Series: P3-A done (v0.1.4, `d936c9d`), P3-B (this plan), P3-C workflow. Spec: `.litclaude/deep-interview/clavisxrd-v02-spec.md` ("Phase B"). Prior plan: `plans/clavisxrd-p3a-refinement-robustness.md`.

Owner decisions carried: ClathRiet code may be read, merged or ported freely (2026-11-28). FOX/ObjCryst (GPL) is not ported; the MC/SA search is written here. GSAS-II-derived code keeps the NOTICE. Versions go up one patch step; the next would be v0.1.5.

Sources (local, git-ignored, read only):
- `REF_Notion-2026-11-28/ClathRiet_v2.zip` (ClathRiet 0.2.0). `app/clathriet/guests.py` (placement, hypotheses, R22 seeds, cage sums, registry), `steps.py`, `docs/VALIDATION.md`, examples `03_R22_N2_sI`, `04_R22_N2_sII`, `05_Xe_NH_sH`.
- `REF_Notion-extra/MD+XRD.zip` (the lab's EtOH60 package, CO2 + EtOH in sI, with MD trajectories; `CLAVISXRD_ETOH60` names its extracted `collaboration` folder, as in `tests/md_lab/mod.rs`).
- Both are extracted under the Scope root `/Users/woojin/.claude/jobs/12b35b1a/tmp/` (`cr2/ClathRiet_release/`, `etoh60/`), never into the repo. Lab patterns the tests read are copied to `.litclaude/local-data/clathriet/cr0{3,4,5}_*/` (git-ignored), as P3-A did for 07 and 08.

### Must have
1. **Guest molecules and placement** (`src/refine/guests.rs` new, port of ClathRiet `guests.py:36-112`): a molecule from PDB text (ATOM/HETATM, mass-centred; elements without a mass are an error) or from the built-in list (CH4, CO2, N2, THF, R22, EtOH, Xe, neohexane; coordinates from the committed references and ClathRiet's PDBs as derived numbers). `place_guest(project, phase, cage, molecule, theta, pose)` adds the atoms and one residue rigid body (`src/refine/rigid.rs`) with origin at the cage centre and the given orientation, a `CageGroup`, and occupancies θ·cages/m; an occupancy outside 0..1 is an error that names the atom and its multiplicity. Cage centres: sI SC (½,½,½), LC (1,¼,½); sII SC (½,¾,¼), LC (⅜,⅜,⅜) (ClathRiet `CENTERS`); sH SC, MC, LC from the centroids of the cage's host oxygens in `fixtures` reference sH, written as constants with the test that derives them. Placeholder atoms at cage centres (ClathRiet's input convention) are removed by `place_guest` when asked.
2. **Mixed guests in one cage**: the refusal in `routines.rs:359` goes. Several groups may name one cage; θ is reported per guest and cage and as the cage sum. Gate: Σθ of a cage > 1 + 1e-6 is rejected (extends the θ gate of `gates.rs`). Hypotheses as named templates (`SC_only`, `SC_LC`, `pure`) that build the groups and, for a shared cage, the equation Σ m·f = cages (ClathRiet `cage_sum_constraints`); the user may leave the sum free, then only the gate applies. The guest stages of `structure` run per group (`guest_occ@p/CAGE/GUEST`), with the existing fallback order; the tie recovery of guest Uiso ties groups of the same species only.
3. **Per-group limit gate** (carry-over Q10 of `f2-reviews.md`): a stage of one cage or group is judged with the guest atoms of that cage or group; a start value outside its limit elsewhere stays a warning.
4. **sH, three cages** (`cage_population`, example 05): atomic guests in SC and MC and a rigid body in LC run through `structure`; MC takes part in the per-cage stages, the Uiso tie and the report (θ SC, MC, LC, hydration number with 34 H2O). A cage registry of the ClathRiet form (`cage_registry.json`: phase, guest, cage, kind, cages_per_cell) is read by the case tool into `CageGroup`s.
5. **Pose search, Monte Carlo with simulated annealing** (`src/refine/search.rs` new, own code):
   - state per searched group: origin offset from the cage centre (within `radius`, default 0.8 Å; 0 keeps the centre) and orientation (unit quaternion, uniform); moves: Gaussian origin step and rotation about a random axis, both shrinking with temperature;
   - cost: Rwp over the pattern with profile, background and cells fixed and the scales solved linearly (NNLS of `nnls.rs`) at every pose;
   - schedule: geometric cooling from an acceptance rate near 0.5 measured on 20 trial moves, `steps` per restart (300), `restarts` (4), fixed `seed` (own xoshiro256**, no new crate) so a run repeats exactly; `orientations: [[..],..]` evaluates a given list instead (ClathRiet's three R22 seeds are the `r22` preset);
   - result: poses ranked by cost, symmetry-equivalent ones merged (same atoms within 0.05 Å after the site's operations), each with Rwp, origin, quaternion and how many restarts reached it; the project is unchanged until a pose is applied;
   - progress event per 10 steps with best Rwp; cancel keeps the best so far; a pose that puts a guest atom closer than 2.0 Å to a host oxygen is never accepted.
6. **Pose from MD** (`src/md_thermal/pose.rs` new): from a trajectory and topology (P2-4 readers and the host mapping of `average_f.rs`), every guest molecule of every frame is mapped into its cage's frame of the crystal (cage type by its host mapping, site operations to the reference cage); the medoid by heavy-atom RMSD over a sample of at most 2000 poses is the start pose per guest species and cage type, with the spread (median RMSD to the medoid) and the fraction of poses within 0.5 Å of it. Output is the same pose type the search gives.
7. **Orientation and origin blocks**: `guest_rot@p/CAGE/GUEST` and `guest_origin@…` refine the rigid body's rotation vector and origin (parameters exist: `ParamId::RbRot`, `RbOrigin`). In `structure` they run only with `options.refine_orientation` (default false), after the occupancy and Uiso stages, each as a transaction. New gates: origin more than `guest_shift_max` (default 1.0 Å, in `limits`) from the cage centre; a guest atom closer than 2.0 Å to a host oxygen; both reject. The result notes say whether orientation was refined or kept.
8. **WASM and worker**: `guest_molecules()`, `place_guest`, `guest_search_create/run/cancel/result` (same shape as the fit session: events `step`, `best`, a result with ranked poses), `apply_pose`, `md_pose` (fed like `md_uiso`). Search and MD pose run in workers with progress and cancel.
9. **Web**: in the inspector of a phase with a framework, a "Guests" block: per cage the guests with θ, a button to add a guest (molecule, cage, θ, hypothesis template), and per guest "Start position": Cage centre | Search | From MD. Search shows steps, best Rwp and a stop button, then the ranked table (Rwp, shift from the centre, reached by n restarts) with "Use this pose" and a preview in the 3D view; From MD takes the trajectory already loaded in the MD view and shows the spread. Fit panel: "Refine guest orientation" switch for `structure`. All through commands (`place_guest`, `remove_guest`, `search_pose`, `apply_pose`, `pose_from_md`, `set_refine_orientation`); strings in en and ko; nothing of it on phones.
10. **End-to-end record**: lab examples 03, 04, 05 with `structure` against ClathRiet 0.2.0 (`VALIDATION.md:12-14`), and EtOH60 with the three start options (Rwp, θ, seconds); tables in the evidence folder and, as derived numbers, in the README.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No change to `hydrate_default`, to the results of the P3-A routines on single-guest cases, or to any existing golden: `tests/refine_synthetic.rs`, `refine_ra.rs`, `robust_recipes.rs`, `robust_clathriet.rs` keep passing with their numbers; a moved number is a stop.
- No series batch, LaB6 `irf` purpose, structure builder or site-symmetry diagnostics (P3-C). No ML background.
- No FOX/ObjCryst code or structure; no SciPy source copied (rotations are written from the quaternion formulas already in `rigid.rs`).
- Lab patterns, `.gpx` files, PDBs and trajectories never enter the repository; only derived numbers do. Nothing is written under a `REF_*` folder or extracted into the repo tree.
- No clipping of values to pass a gate; no tolerance widened after seeing a result without a recorded reason; no search settings tuned per example.
- No new crate; no nondeterministic search (every run names its seed).
- No gradients, blur, glow or soft shadows; no fake data in empty states; agent panel stays hidden on phones; no fit, search or guest controls on phones.
- No push, tag, version bump or npm publish.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust `cargo test --release` (unit tests beside the modules, integration tests in `tests/`), vitest in `web/`.
- Goldens: GSAS-II 5.10.3 through `tools/golden/g2env.py` for what GSAS-II computes (forward pattern of a placed rigid molecule, two guests in one cage with the sum equation, a refinement of rigid-body origin and rotation). The search and the MD pose are ours: tested on synthetic truth (a pattern simulated from a known pose; a synthetic trajectory with a known preferred pose).
- Local lab data: `.litclaude/local-data/clathriet/` for 03–05 and `CLAVISXRD_ETOH60` for EtOH60; a test whose files are absent prints `skipped: <path> not present`.
- Manual-QA channel per criterion: browser (agent-browser, own session `p3b`, preview on port 4318; 4317 belongs to another session) for web criteria; `cli` for engine criteria.
- Evidence: `.litclaude/evidence/clavisxrd-p3b-guest-models/task-<N>.<ext>`.

## Execution strategy

Bootstrap and PIN (reread before the first todo and on every resume):
- `HANDOFF.md`, this plan, the spec, `.litclaude/evidence/clavisxrd-p3a-refinement-robustness/f2-reviews.md` (open items).
- `git status --short` must show only this plan and `scripts/p3b_done.sh` as untracked before todo 0; both are committed with todo 0. Any other dirty file: stop and report.
- Last release is v0.1.4 (`d936c9d`, tagged and pushed). `CHANGELOG.md` gets an "Unreleased" section.
- Helper scripts of P3-A in `.litclaude/tmp/` (`sh.mjs`, `p3a.sh`, `preview4318.mjs`, `qa11.mjs`, `probe.mjs`, `portfree.mjs`) are reused; `p3b.sh` is a copy of `p3a.sh` with `done` pointing at `scripts/p3b_done.sh`. The start-work guard takes one plain command per call; scripts run as `node .litclaude/tmp/sh.mjs <script>.sh`.
- Extract (once, before todo 1) from the two zips into the Scope root: ClathRiet `app`, `docs`, `examples/0[345]*`; the whole EtOH60 `collaboration` folder. If the job folder is gone, use the start-work temp folder and say so in task-1.txt.
- TDD loop per todo: `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.

### Parallel execution waves
- Wave 1: 0 (web only, independent), then 1.
- Wave 2: 2, then 3 and 4.
- Wave 3: 5, 6, 7 (5 and 6 are independent of each other).
- Wave 4: 8, then 9.
- Wave 5: 10.
Serial in one session by default (all engine todos share `model.rs`, `routines.rs`, `gates.rs`). Use the `Workflow` tool or worktrees only if the owner asks for parallel lanes; then 5 (`src/refine/search.rs`) and 6 (`src/md_thermal/pose.rs`) are the independent pair (`EnterWorktree`, one lane each, evidence in the same folder, merged before Wave 4).

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 0 | — | — | — |
| 1 | — | 2–10 | — |
| 2 | 1 | 3–9 | — |
| 3 | 2 | 4, 10 | — |
| 4 | 3 | 10 | 5, 6 |
| 5 | 2 | 8 | 6, 7 |
| 6 | 2 | 8 | 5, 7 |
| 7 | 3 | 8, 10 | 5, 6 |
| 8 | 5, 6, 7 | 9 | — |
| 9 | 8 | 10 | — |
| 10 | 4, 9 | F1–F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 0. The tour goes all the way to a fit
  What to do / Must NOT do:
  - Owner's request (2026-11-29): the tutorial must let a new user try everything up to a finished fit. Today the fit step only shows the panel, and the run button answers "Add a phase first: load a .cif or choose a reference." (`whyNoPhase`), so the user is sent away to add a phase by hand.
  - `web/src/main.ts` (tour steps, around lines 300–316), `web/src/strings.ts` (en + ko): the reference step (`t2`) gains a primary action "Add sII THF as a phase" (the existing add-phase command on the reference; the overlay action stays second). The fit step (`t5`) gains a primary action "Run the fit" that runs through `run_fit` on the sample pattern and ends with a status line holding Rwp; while it runs the card shows the working line and the stage log is visible behind the hole. The results step (`t6`) follows with the numbers of that fit. An action whose earlier step was skipped does that step's work first (sample pattern, then phase), so "Run the fit" always works from any state of the tour.
  - Which recipe the tour runs is measured, not guessed: the staged recipe if it ends within 30 s on the sample in the browser, otherwise `quantify`; the choice and the seconds go into task-0.txt. No instrument file comes with the sample; if the fit needs one, the tour loads the page's Cu Kα default and says so in the step text.
  - Must NOT change `whyNoPhase` behaviour outside the tour, start a fit without a click, or show the fit actions on phones (the tour there keeps its current steps).
  Parallelization: Wave 1 | Blocked by: — | Blocks: — (independent of todos 1–10)
  References: `web/src/tour.ts` (`StepAction`), `web/src/main.ts:295-320`, `web/src/commands/core.ts` (`load_sample`, add-phase command, `run_fit`), `web/src/strings.ts:81,577` and the `t0`–`t8` keys, `.litclaude/tmp/qa11.mjs` (browser pattern).
  Acceptance criteria (agent-executable): `tsc --noEmit`, vitest and `npm run build` pass; a vitest case builds the tour steps and runs the three actions in order against the real engine, ending with a fit result; `node .litclaude/tmp/qa0.mjs task-0` ALL PASS; interface probe 0 HIGH.
  Failure/decision branch: if no recipe finishes on the measured sample within 60 s in the browser, the tour's first step loads the synthetic sI CH4 pattern with its instrument file instead (`fixtures/golden/refine/syn_si_ch4`, shipped as a third sample) and the texts name it; recorded in task-0.txt.
  QA scenarios (name the exact tool + invocation): happy = browser, agent-browser session `p3b` on 4318, fresh storage: start the tour, click only the primary action of each step and Next; the fit step ends with "✓ … Rwp" and the results step shows Rwp and the stage table, in en and in ko; failure = open the fit step first with Back/Next and no earlier action clicked, press "Run the fit" → it loads what is missing and still ends with a fit; stop with Esc during the fit → the tour closes and the page is usable. Screenshots looked at. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-0/ (qa.txt, screenshots). Cleanup: session closed, preview stopped, port 4318 free.
  Commit: Y | feat(web): the tour runs a fit on the sample

- [x] 1. Goldens and local cases
  What to do / Must NOT do:
  - `tools/golden/make_golden_guests.py` (GSAS-II via `g2env`), output `fixtures/golden/guests/` with a `manifest.json`: (a) sI with a rigid R22-like molecule (C, F, F, Cl, H; coordinates in the script) in LC at a known origin offset and orientation and N2 in SC: project JSON, forward pattern, truth pose; (b) the same with N2 also in LC and the equation Σ m·f = 6: forward pattern and a GSAS-II refinement of the two LC occupancies from offset starts (values and σ); (c) a GSAS-II refinement of the rigid body's origin and orientation from a start 0.2 Å and 10° away: per-cycle Rwp and final atom positions; (d) sH with Xe in SC and MC and a rigid neohexane in LC: forward pattern.
  - Extend `tools/golden/make_golden_robust.py clathriet` to examples 03, 04, 05: `fixtures/golden/clathriet/cr0{3,4,5}_*/start.json` (framework, placeholders as given, instrument values; for 05 the complete model and the registry as cage groups), patterns copied to `.litclaude/local-data/clathriet/`; `validation.json` gains the three rows of `VALIDATION.md:12-14` (Rwp, GOF, calls, reference Rwp, fraction, θ, with source lines) and the molecule coordinates of `R22.pdb` and `N2.pdb` as derived numbers.
  - `tools/golden/check_fixtures.py`: `check_guests`, and the three new cases in `check_clathriet`.
  - Must NOT commit a lab pattern, `.gpx`, PDB file or trajectory.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2–10
  References: `tools/golden/make_golden_robust.py`, `make_golden_refine.py:41-105`, `g2env.py`, `env.md`, `check_fixtures.py`, `fixtures/golden/clathriet/manifest.json`, ClathRiet `guests.py`, `examples/0[345]*/1D/analysis.json`, `examples/05_Xe_NH_sH/structure/cage_registry.json`.
  Acceptance criteria (agent-executable): `python3 tools/golden/check_fixtures.py` passes and fails when a file of `fixtures/golden/guests/` is removed (checked once, restored); `git status --short` shows no file under `REF_*` and no `.dat`, `.gpx` or `.pdb`.
  Failure/decision branch: if GSAS-II cannot refine the rigid body of (c) (singular or diverging), keep (c) as a forward-only golden at the truth and at the offset pose, and todo 7 is then checked on recovery of the truth alone; record it in task-1.txt. If an example's `initial.gpx` cannot be converted, mark the case BLOCKED in `validation.json` with the reason and go on.
  QA scenarios (name the exact tool + invocation): happy = cli, `python3 tools/golden/check_fixtures.py`; failure = the removed-file run above exits non-zero and names the file. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-1.txt
  Commit: Y | test(golden): guest-model goldens and ClathRiet cases 03 to 05

- [x] 2. Guest molecules and placement
  What to do / Must NOT do:
  - `src/refine/guests.rs`: `Molecule {name, elements, xyz}`, `from_pdb(text)`, `library()`, `centre(framework, cage)`, `Pose {offset, quaternion}`, `place_guest`, `remove_guest`, `apply_pose` (rewrites the body's origin and orientation, occupancies kept). Hydrogens get Uiso 0.045, others 0.03 (ClathRiet `place`).
  - sH centres derived in a test from the reference sH framework (centroid of each cage's oxygens) and compared with the constants.
  - Must NOT change how existing projects without rigid bodies are read or fitted.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 3–9
  References: ClathRiet `guests.py:36-112`, `src/refine/rigid.rs`, `src/refine/cages.rs:17-45`, `src/refine/model.rs` (`CageGroup`, `Phase.bodies`), `fixtures/golden/guests/`.
  Acceptance criteria (agent-executable): `cargo test --release --test guests_place` passes: golden (a) is rebuilt with `place_guest` from the framework alone and its forward pattern matches GSAS-II within the tolerance of `tests/refine_synthetic.rs`; ClathRiet's occupancy rule gives θ·cages/m for every atom; the three sH centroids match the constants to 1e-3.
  Failure/decision branch: none; the parts are deterministic.
  QA scenarios (name the exact tool + invocation): happy = cli, the test above; failure = a PDB with one atom, an element without a mass and θ = 1.2 each return an error naming the cause, project unchanged. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-2.txt
  Commit: Y | feat(refine): guest molecules and placement at cage centres

- [x] 3. Mixed guests in one cage and the per-group gate
  What to do / Must NOT do:
  - `cages.rs`: groups carry an optional `guest` name; `occupancy` reports rows per guest and cage plus the cage sum with σ; `hydrate_constraints` writes Σ m·f = cages for a cage a hypothesis marks as full.
  - `guests.rs`: `hypothesis(project, phase, name, molecules)` for `SC_only`, `SC_LC`, `pure`.
  - `gates.rs`: cage-sum gate; `Check::refined` and the guest Uiso limit look at the atoms of the block's cage and group only (Q10).
  - `routines.rs`: refusal removed; guest stages per group; Uiso tie across cages for one species.
  - Must NOT change the stage labels or results of single-guest projects.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 4, 10
  References: `src/refine/routines.rs:350-480`, `src/refine/gates.rs:225-320`, `src/refine/cages.rs:141-260`, ClathRiet `guests.py:20-22,163-185`, golden (b), `f2-reviews.md` Q10.
  Acceptance criteria (agent-executable): `cargo test --release --test guests_mixed` passes: on golden (b) the two LC occupancies come back within 2σ of GSAS-II and of the truth, their sum is 1 with the equation and ≤ 1 without it; a start with Σθ = 1.1 is rejected by name; with one cage's guest Uiso outside its limit as given, the other cage's stage is accepted (the Q10 case); `robust_recipes` and `refine_synthetic` pass unchanged.
  Failure/decision branch: if the two LC occupancies are too correlated to refine freely on the synthetic pattern (|r| ≥ 0.98, the P3-A gate), the routine holds the block and the test asserts the held block and the equation path only; the README says a free sum needs a second observation.
  QA scenarios (name the exact tool + invocation): happy = cli, the test above; failure = the Σθ = 1.1 case prints `cage_sum` with the cage and both guests. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-3.txt
  Commit: Y | feat(refine): mixed guests in one cage, cage-sum gate, per-group limits

- [x] 4. sH with three cages
  What to do / Must NOT do:
  - `routines.rs`, `cages.rs`: MC in the per-cage stages, tie and report; hydration number for 34 H2O; a rigid LC guest at θ fixed 1 when the hypothesis says so.
  - `tests/guests_sh.rs` on golden (d) with noise added as in `make_golden_refine.py`.
  Parallelization: Wave 2 | Blocked by: 3 | Blocks: 10
  References: `src/refine/cages.rs:17-45`, golden (d), ClathRiet `guests.py:188-204`, `VALIDATION.md:14`.
  Acceptance criteria (agent-executable): `cargo test --release --test guests_sh` passes: θ SC and θ MC within 2σ of the truth, LC kept at 1, status and held blocks printed.
  Failure/decision branch: none beyond the P3-A hold rules.
  QA scenarios (name the exact tool + invocation): happy = cli, the test above; failure = a registry naming a cage sH lacks ("XC") is refused with the phase and cage. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-4.txt
  Commit: Y | feat(refine): sH with small, medium and large cages

- [x] 5. Pose search by Monte Carlo and simulated annealing
  What to do / Must NOT do:
  - `src/refine/search.rs` as in Must have 5: `Search::new(project, obs, targets, options)`, `step()` (one move, for the worker loop), `run(progress)`, `Ranked`. PRNG xoshiro256** seeded by SplitMix64 from `options.seed`. Symmetry merge with the phase's operations.
  - Cost through `Forward` with only the searched bodies' structure factors recomputed.
  - Must NOT read FOX or ObjCryst sources; must NOT add a crate.
  Parallelization: Wave 3 | Blocked by: 2 | Blocks: 8
  References: `src/refine/forward.rs`, `src/refine/nnls.rs`, `src/refine/rigid.rs`, golden (a); method: Kirkpatrick et al. 1983 (annealing), GSAS-II MC/SA user description (what is searched and scored), ClathRiet `guests.py:25,128-150` (R22 seeds, reorient).
  Acceptance criteria (agent-executable): `cargo test --release --test guests_search` passes: on golden (a) with noise, from the cage centre and a random orientation, the top pose's atoms lie within 0.15 Å RMSD of the truth (after symmetry) in at least 4 of 5 seeds, and its Rwp is within 0.05 pp of the truth's; two runs with one seed give identical lists; a run cancelled after 50 steps returns its best so far; no accepted pose has a guest atom within 2.0 Å of a host oxygen; N2 (linear) reports its symmetric twin merged.
  Failure/decision branch: fewer than 4 of 5 seeds: up to three rounds on the schedule (start temperature, step sizes, steps), then record the reached rate as the stated capability, keep the test at that rate with the reason, and name it in the final report. Settings are never tuned on a lab example.
  QA scenarios (name the exact tool + invocation): happy = cli, the test above with `--nocapture` (table of seeds, RMSD, Rwp, seconds); failure = a target group without a rigid body is refused by name. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-5.txt
  Commit: Y | feat(refine): Monte Carlo and simulated-annealing pose search

- [x] 6. Pose from an MD trajectory
  What to do / Must NOT do:
  - `src/md_thermal/pose.rs`: `Poses::new(project, phase, reference, guests)`, `add_frame`, `finish() -> Vec<MdPose {guest, cage, pose, spread, share, n}>`; mapping reused from `average_f.rs` (`add_pose` path), medoid over a deterministic sample.
  - `tests/md_pose.rs`: synthetic multi-frame GRO (from `tools/golden/make_golden_md.py` extended with a guest that prefers a known off-centre pose with thermal scatter) recovers the pose within 0.1 Å; with `CLAVISXRD_ETOH60`, the EtOH and CO2 poses per cage are printed with spread and share.
  Parallelization: Wave 3 | Blocked by: 2 | Blocks: 8
  References: `src/md_thermal/average_f.rs:163-340`, `src/md_thermal/uiso.rs`, `tests/md_lab/mod.rs`, `tests/md_average_f.rs`, `plans/clavisxrd-p2-4-md-thermal.md:80-81`.
  Acceptance criteria (agent-executable): `cargo test --release --test md_pose` passes on the synthetic case; the lab part passes or prints `skipped: CLAVISXRD_ETOH60 not set`.
  Failure/decision branch: a guest whose poses have no preferred one (share within 0.5 Å below 0.2) is returned with a warning "rotates freely; the cage centre is as good a start"; the page shows that line.
  QA scenarios (name the exact tool + invocation): happy = cli, the test above; failure = a trajectory whose host does not map to the phase is refused with the existing mapping error. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-6.txt
  Commit: Y | feat(md): typical guest pose per cage from a trajectory

- [x] 7. Orientation and origin in the structure routine
  What to do / Must NOT do:
  - Blocks `guest_rot`, `guest_origin` (per group) in `engine.rs` vary lists; `Options.refine_orientation`; stages `S07b_<phase>_<guest>_orientation` after the guest stages and once per loop; gates `guest_shift_max` (limits, default 1.0 Å) and guest–host contact 2.0 Å in `gates.rs`; result note.
  - Must NOT run these stages when the option is off; results of P3-A cases unchanged.
  Parallelization: Wave 3 | Blocked by: 3 | Blocks: 8, 10
  References: `src/refine/params.rs:127-129,260-337`, `src/refine/routines.rs`, `src/refine/gates.rs`, golden (c).
  Acceptance criteria (agent-executable): `cargo test --release --test guests_orientation` passes: from 0.2 Å and 10° away the routine with the option on returns the atoms of golden (c) within 0.03 Å (GSAS-II's own result, or the truth when (c) is forward-only); a start 1.5 Å off is rejected by `guest_shift_max` and the block held; with the option off no `orientation` stage appears; `robust_recipes` passes unchanged.
  Failure/decision branch: an orientation stage that never settles on the synthetic case is held, as any block; the test then asserts the hold and the README states that orientation refinement needs a good start (search or MD).
  QA scenarios (name the exact tool + invocation): happy = cli, the test above; failure = the 1.5 Å case prints the gate name and distance. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-7.txt
  Commit: Y | feat(refine): optional guest orientation and origin stages with cage gates

- [x] 8. WASM and workers
  What to do / Must NOT do:
  - `src/wasm.rs` / `src/wasm_md.rs`: functions of Must have 8; search session in `src/refine/session.rs` style (handle, `running`, cancel flag, events `step {done, of, restart, best_rwp}` and `best {pose, rwp}`); `web/src/engine.ts` types; `web/src/search-worker.ts` (create, run in chunks of 10 steps so a stop is seen within one chunk, cancel, result); `traj-worker.ts` gains `pose`.
  - `tools/wasm_smoke.mjs`: place, search (seeded, 40 steps), apply, md_pose lines.
  Parallelization: Wave 4 | Blocked by: 5, 6, 7 | Blocks: 9
  References: `src/refine/session.rs`, `src/wasm.rs` (`fit_*`), `web/src/fit-worker.ts`, `web/src/traj-worker.ts`, `web/src/fit-worker.test.ts`.
  Acceptance criteria (agent-executable): `wasm-pack build` and `node tools/wasm_smoke.mjs` all PASS; `web/src/search-worker.test.ts`: a seeded search gives the native ranked list, posts progress, and stops within one chunk when cancelled, keeping its best pose.
  Failure/decision branch: none.
  QA scenarios (name the exact tool + invocation): happy = cli, smoke and vitest; failure = `guest_search_run` on a handle already running returns "already running". Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-8.txt
  Commit: Y | feat(wasm): guest placement, pose search and MD pose

- [x] 9. Web: guests, start position, orientation switch
  What to do / Must NOT do:
  - Commands of Must have 9 in `web/src/commands/core.ts` (phone notice as for the fit commands); `web/src/views/inspect.ts` "Guests" block; search progress and ranked table (in the bottom panel, tab "Poses"); pose preview through the existing 3D view; `web/src/views/fit.ts` switch; `strings.ts` en + ko; `style.css` with existing tokens only.
  - Run the `design:frontend-ui-ux` skill in brownfield lane (existing brand kit, no new style lock) and its interface probe.
  - Must NOT let a view call the engine except through commands.
  Parallelization: Wave 4 | Blocked by: 8 | Blocks: 10
  References: `web/src/commands/core.ts` (`set_limit`, `run_fit`), `web/src/views/inspect.ts`, `web/src/views/fit.ts`, `web/src/strings.ts`, `.litclaude/tmp/qa11.mjs` (pattern for `qa9.mjs`), P3-A `task-11.txt`.
  Acceptance criteria (agent-executable): `tsc --noEmit`, vitest and `npm run build` pass; `core.test.ts` covers place, remove, search (seeded), apply, pose_from_md refusal without a trajectory, and the phone notice; `node .litclaude/tmp/qa9.mjs task-9` ALL PASS; interface probe 0 HIGH.
  Failure/decision branch: a probe HIGH or MEDIUM on a new control is fixed and the probe rerun, three rounds at most, then listed.
  QA scenarios (name the exact tool + invocation): happy = browser, agent-browser session `p3b` on 4318: load golden (a)'s pattern and framework, add R22 to LC and N2 to SC with `SC_only`, run Search (seed shown), see progress and at least one ranked pose, use it, run `structure`, see θ per guest and status; Korean strings; failure = add a guest with θ 1.2 → the error line names the atom; stop a search → the best pose so far is listed; phone 390 px → no Guests block, no search. Screenshots looked at. Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-9/ (qa.txt, screenshots). Cleanup: session closed, preview stopped, `node .litclaude/tmp/portfree.mjs 4318 <qa.txt>`.
  Commit: Y | feat(web): guests per cage, start position and orientation switch

- [x] 10. Lab examples and documents
  What to do / Must NOT do:
  - `tests/guests_clathriet.rs`: 03 and 04 built from the framework with `hypothesis SC_only` and the `r22` orientation preset (best of three by Rwp, as ClathRiet), then `structure`; 05 from its complete model; table ours against ClathRiet 0.2.0. Also for each: the search start (default settings, seed 1) and, printed only, orientation refinement on.
  - Target: Rwp ≤ ClathRiet + 1.0 pp, main phase fraction within 3 points, θ (N2 SC; Xe SC and MC) within 0.10 of ClathRiet's or the lab reference's value, no gate-violating value.
  - `tests/guests_etoh60.rs` (needs `CLAVISXRD_ETOH60`): the lab's EtOH60 model with the guests started at the cage centre, by search, and from MD; Rwp, θ and seconds for each, printed as a table; no pass target beyond "runs, gates hold, table printed" (the comparison is the deliverable the colleagues asked for).
  - README: section "Guest models and start positions" with both tables as derived numbers and the stated capability of the search; CHANGELOG Unreleased; HANDOFF.
  Parallelization: Wave 5 | Blocked by: 4, 9 | Blocks: F1–F4
  References: `tests/robust_clathriet.rs` (judge, `KNOWN_GAPS`), `fixtures/golden/clathriet/validation.json`, ClathRiet `VALIDATION.md:12-18`, `tests/md_fixed_uiso.rs`.
  Acceptance criteria (agent-executable): `cargo test --release --test guests_clathriet -- --nocapture` passes and its table is saved; `guests_etoh60` passes or prints its skip line; `bash scripts/check.sh` ends with `CHECK_OK`.
  Failure/decision branch: a case outside the target gets up to three diagnosis rounds (stage log against ClathRiet's `expected/metrics.json`). Still outside: `KNOWN_GAP` with measured values and suspected cause, real numbers in the README. One gap of the three is allowed; with two, STOP before the documents and report. A case whose files are absent is `BLOCKED` with the missing file and is no gap.
  QA scenarios (name the exact tool + invocation): happy = cli, the two tests; failure = a recorded gap that comes inside fails the test until it is taken off the list (as in P3-A). Evidence .litclaude/evidence/clavisxrd-p3b-guest-models/task-10.txt
  Commit: Y | docs: guest models, start positions and lab comparison

## Final verification wave
- [x] F1. Plan compliance audit
- [x] F2. Code quality review
- [x] F3. Real Manual-QA
- [x] F4. Scope fidelity

F1: every Must have maps to a passing test or evidence file; `f1-checklist.md`. F2: `litclaude:quality-reviewer` and `security-reviewer` on the diff since `d936c9d` (PDB parser, worker messages, search session); findings fixed test-first or answered in `f2-reviews.md`. F3: the todo 9 browser scenarios and the todo 10 tables rerun on the final build; port 4318 free afterwards. F4: `git diff --stat d936c9d` shows no file outside `src/`, `tests/`, `tools/`, `fixtures/golden/{guests,clathriet}`, `web/`, `scripts/p3b_done.sh`, this plan, docs; P3-A goldens and `hydrate_default` goldens byte-identical; no tag, no push. After F1–F4 and the last commit: `{ echo "commit $(git rev-parse HEAD)"; bash scripts/check.sh; } > .litclaude/evidence/clavisxrd-p3b-guest-models/final-check.txt 2>&1`, then `bash scripts/p3b_done.sh` prints `P3B_DONE` (every row ticked, that log ends in `CHECK_OK` for the current commit, nothing tracked uncommitted).

## Commit strategy
One Conventional Commit per todo on `main`, as listed, after that todo's checks pass. No AI attribution lines. No push, tag, version bump or publish in this plan; after F1–F4 the report proposes v0.1.5 and waits for the owner's yes.

Stop rules: stop and reread state on resume or after an interruption; stop on a dirty worktree that this plan did not create, a missing source zip, a golden environment that cannot start GSAS-II, a moved number in a P3-A test, the same failure three times in a row, two lab gaps, or any step that would need a push or a write under a `REF_*` folder.

## Success criteria
- [x] C000 | channel: browser | test: web vitest tour case plus the todo 0 agent-browser scenarios | scenario: a new user follows the tour and ends with a finished fit without adding anything by hand
- [x] C001 | channel: cli | test: tests/guests_place.rs | scenario: a molecule placed at a cage centre gives GSAS-II's pattern
- [x] C002 | channel: cli | test: tests/guests_mixed.rs | scenario: two guests share a cage, their occupancies refine and never sum past one
- [x] C003 | channel: cli | test: tests/guests_sh.rs | scenario: sH with three cages runs through the checked routine
- [x] C004 | channel: cli | test: tests/guests_search.rs | scenario: the search finds a known pose from the cage centre, repeats with its seed and stops on request
- [x] C005 | channel: cli | test: tests/md_pose.rs | scenario: the typical pose of a guest comes out of a trajectory
- [x] C006 | channel: cli | test: tests/guests_orientation.rs | scenario: orientation refines when asked and is held when the molecule would leave its cage
- [x] C007 | channel: browser | test: web/src/commands/core.test.ts (vitest) plus the todo 9 agent-browser scenarios | scenario: a user adds guests, picks a start position, runs the search, uses a pose and fits
- [x] C008 | channel: cli | test: tests/guests_clathriet.rs and tests/guests_etoh60.rs | scenario: lab examples 03, 04, 05 against ClathRiet 0.2.0 and EtOH60 across the three start options, gaps named
- [x] C009 | channel: cli | test: tests/robust_recipes.rs, tests/robust_clathriet.rs, tests/refine_synthetic.rs | scenario: single-guest results and existing goldens are unchanged

## Done when

goal: native
check: `bash scripts/p3b_done.sh`

## DoneClaim
start-work may claim done only when:
- `bash scripts/p3b_done.sh` prints `P3B_DONE`;
- C001–C009 pass with evidence under `.litclaude/evidence/clavisxrd-p3b-guest-models/`, or C008 carries one named `KNOWN_GAP`;
- both reviews of F2 are answered;
- the preview on 4318 is stopped and the browser session closed, with the receipt recorded;
- nothing was written under a `REF_*` folder and no lab file is tracked by git;
- no push, tag, version bump or publish happened; the final report proposes v0.1.5 and asks.
