# clavisxrd-p3i-mmff94 — Work Plan

Scope roots: /Users/woojin/anaconda3 (read)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** The molecule builder gets a force-field picker: UFF (the default, as today), MMFF94 and MMFF94s, like Avogadro. MMFF94 gives better shapes for organic guests (THF, ethanol, acetone, cyclopentane). When MMFF94 has only estimated parameters for a molecule (CO2, N2), the panel says so. When it has no parameters at all (Xe), the panel tells you to use UFF.

**Why this approach:** This is the same method that made UFF trustworthy. MMFF94 is written in Rust from RDKit's BSD-licensed parameter tables, then checked number for number against RDKit 2026.03.1 on 25 molecules: atom types, charges, every energy term, the gradient, and the minimized geometry. UFF stays the default because RDKit's own MMFF94 puts CO2's C=O at 1.405 Å and N≡N at 1.46 Å, far worse than UFF's 1.24 and 1.12. A probe on 2026-12-04 confirmed this. Avogadro and Open Babel are GPL, so no code comes from either.

**What it will NOT do:**
- No GAFF.
- No change to UFF results.
- No change to the built-in guests or any default.
- No push, tag, version bump or publish.

**Effort:** XL
**Risk:** High. MMFF94's atom typing (aromaticity, five-membered heteroaromatic rings, nitrogen types) and its fallback rules for missing parameters are the hard part. A second risk is the minimized geometries of floppy molecules (THF, propane, acetic acid): they have to land in the same conformer as RDKit's, so every comparison starts from the golden's own input geometry. The golden test shows any gap, and the plan stops rather than loosen it.

**Decisions to sanity-check:**
- UFF stays the default. MMFF94 and MMFF94s are options, as the owner chose on 2026-12-04.
- The choice lives in the builder, not in the project file. A saved guest is only coordinates, so saved projects stay byte-identical.
- "Estimated" means at least one bond, angle, stretch-bend or torsion parameter came from MMFF's fallback rules rather than its tables. The panel names the atoms involved.
- MMFF covers H, C, N, O, F, P, S, Cl, Br and I. Any other element is refused with a message that points to UFF.

Your next move: answer the approval question at the end of the chat reply.

---

> TL;DR (machine): XL, high risk. RDKit MMFF94/MMFF94s goldens (25 molecules), `src/molecule/mmff/` (parameter tables, typing, charges, 7 terms with gradients, fallback rules with an `estimated` flag), optimizer over a `force_field` option (default `uff`, UFF byte-identical), wasm/worker/command option, panel picker and notes (en + ko), docs + NOTICE. No new dependency; no push, tag, bump or publish.

## Scope

Request: after the P3-H UFF builder shipped (c96dbbc), the owner asked whether MMFF94 or GAFF were available. Their decisions on 2026-12-04:
- Add MMFF94 and MMFF94s as options, with UFF as the default.
- Show a warning when MMFF parameters are estimated.
- Show an error that points to UFF for unsupported elements.
- GAFF is not planned.

Plan-time probe (RDKit 2026.03.1, `/Users/woojin/anaconda3/bin/python`, minimized MMFF94):

| Molecule | First bond (Å) |
| --- | --- |
| CO2 | 1.405 |
| N2 | 1.460 |
| THF | 1.5072 |
| EtOH | 1.5146 |
| benzene | 1.3948 |
| H2O | 0.969 |

- Xe is reported as `MMFFHasAllMoleculeParams == False`.
- In the verbose table, CO2's C=O has types 32/4, ideal length 1.405 Å, force constant 5.129, and N≡N has types 42/42, ideal length 1.460 Å.

### Must have
1. RDKit MMFF goldens for both variants. Each golden holds the atom types, the partial charges, the parameters of every term, each term's energy (other terms switched off), the total energy and gradient at the input geometry, and the minimized geometry and energy.
2. `src/molecule/mmff/`:
   - Parameter tables for MMFF94 and the MMFF94s replacements.
   - Symbolic and numeric atom typing, including MMFF aromaticity.
   - Formal and partial charges (bond-charge increments, PBCI fallback).
   - Seven energy terms with analytic gradients: bond stretch (cubic-quartic), angle bend (with the linear case), stretch-bend, out-of-plane, torsion, buffered 14-7 vdW, and buffered Coulomb with 1-4 scaling 0.75.
   - Fallback rules for missing bond, angle, stretch-bend and torsion parameters, each marking the term `estimated`.
3. An optimizer `force_field` option (`uff` | `mmff94` | `mmff94s`, default `uff`). `Optimized` reports the force field and its `estimated` atom sets. UFF output stays numerically identical.
4. WASM, worker, engine types and `molecule_optimize` / `mol_energy` carry the force field.
5. The builder panel gets a force-field picker (UFF / MMFF94 / MMFF94s). Energy labels name the field, an estimated-parameters note appears, unsupported elements get an error that suggests UFF, and every string exists in English and Korean.
6. README, NOTICE (RDKit BSD-3 for the MMFF parameter tables, plus the Halgren citations) and a CHANGELOG "Unreleased" entry.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- GAFF, AMBER or any third force field. No conformer search, no constraints beyond frozen atoms, and no dielectric options in the UI.
- Any change to UFF code paths' numbers: `tests/uff_golden.rs`, `tests/molecule_optimize.rs` and `tests/molecule_smiles.rs` pass unchanged.
- MMFF used inside SMILES embedding or `mol_from_smiles`. Embedding stays UFF; only Optimize and Auto-optimize use the picker.
- A `force_field` field in the project JSON, or any change to the project schema.
- Edits to `fixtures/structures/guests.json`, `src/refine/**`, the existing goldens under `fixtures/golden/` (other than the new `fixtures/golden/mmff/`), or any default.
- New Cargo or npm dependencies, WebGL, and GPL code (Avogadro, Open Babel). From RDKit (BSD-3), parameter values are taken as data. Its typer and term code may be read to learn the rules and forms, as was done for UFF in P3-H, but is written anew here, never copied.
- Comparisons with the lab script, or its working name, in docs.
- Push, tag, version bump, deploy or npm publish.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD.
  - Rust integration tests `tests/mmff_golden.rs` and `tests/molecule_optimize_mmff.rs`, run with `cargo test --release`.
  - vitest beside the web sources (`cd web && npm test`).
  - `node tools/wasm_smoke.mjs` for the WASM surface.
- **Oracle:** RDKit 2026.03.1 at `/Users/woojin/anaconda3/bin/python`. Run it from the repo root and without `-I`, since numpy imports only that way. Fixtures are generated once and committed; tests never call RDKit.
- **Manual-QA channel:**
  - Headless browser through agent-browser on `http://127.0.0.1:4318`, served by `cd web && npm run preview -- --port 4318` in the background with a 10-minute kill.
  - The Chrome extension cannot reach localhost, and port 4317 belongs to another session.
  - The script lives at `.litclaude/tmp/qa_p3i.mjs`, modelled on `.litclaude/tmp/qa_p3h.mjs`.
  - CLI for engine-only rows.
- **Evidence:** `.litclaude/evidence/clavisxrd-p3i-mmff94/task-<N>.txt`, plus `task-7/` for screenshots.

### Tolerances (fixed now, not tuned later)
| Quantity | Tolerance against RDKit |
| --- | --- |
| MMFF numeric atom type of every atom | equal |
| Partial charge of every atom | abs ≤ 1e-4 e |
| Each term's parameters (kb, r0, ka, θ0, kba, koop, V1–V3, R*, ε) | rel ≤ 1e-6 or abs ≤ 1e-6 |
| Each term's energy at the input geometry | abs ≤ 1e-4 kcal/mol or rel ≤ 1e-6 |
| Total energy at the input geometry | abs ≤ 1e-4 kcal/mol or rel ≤ 1e-6 |
| Gradient at the input geometry | each component abs ≤ 1e-4 kcal/mol/Å |
| Analytic vs central finite-difference gradient (h = 1e-5 Å) | each component abs ≤ 1e-4 |
| Minimized energy | abs ≤ 0.01 kcal/mol |
| Minimized bond lengths / angles | ≤ 0.002 Å / ≤ 0.3° |

## Execution strategy
### Parallel execution waves
Three lanes, by the owner's request on 2026-12-05 (herdr lanes `grok` and `agy`). The main session is the orchestrator:
- **Main session:** rows 1, 3–7, F1–F4, and every commit.
- **`grok`** (herdr pane): row 2 (the RDKit golden generator) in its own git worktree, then row 8 (docs) in the main checkout once row 7 is ticked.
- **`agy`** (herdr pane): the read-only review lane for rows 3, 4 and 7, and a third F2 verdict.

Order:
- Wave 1 is row 1.
- Wave 2 runs row 2 (`grok`) beside row 3's typing code (main). Row 3's golden tests wait for row 2's hand-back.
- Wave 3 is rows 4–7 (main), with `agy` reviewing each finished row while main works on the next.
- Wave 4 is row 8 (`grok`), then F1–F4.

### Dependency matrix
| Row | Needs first | Same lane as | Runs with | Who must act besides Claude |
| --- | --- | --- | --- | --- |
| 1 | — | main checkout | — | the owner, only if the licence check fails |
| 2 | 1 | golden worktree (`.litclaude/worktrees/p3i-goldens`) | 3 | none |
| 3 | 1 (typing code), 2 (golden tests and tick) | main checkout | 2 | the owner, only on the typing decision branch |
| 4 | 3 | main checkout | agy review of 3 | none |
| 5 | 4 | main checkout | agy review of 4 | none |
| 6 | 5 | main checkout | — | none |
| 7 | 6 | main checkout | — | none |
| 8 | 7 | main checkout | agy review of 7 | none |

## Orchestration

### Executors
| Row | Executor | Why | Fallback |
| --- | --- | --- | --- |
| 1, 3–7, F1–F4 | main session | engine math, wasm, panel and every commit stay with the orchestrator | — |
| 2 | herdr pane `grok` (`HERDR_ENV=1`; the idle grok agent already in pane `w4E:p4` of this repo, renamed `grok`) | the generator is a self-contained Python script with its own files, so it runs beside row 3 | main session |
| 8 | herdr pane `grok` (`HERDR_ENV=1`) | docs only, after the code is final | main session |
| reviews of 3, 4, 7; third F2 verdict | herdr pane `agy` (`HERDR_ENV=1`; a new pane split down from `w4E:p4`, `herdr agent start agy --kind agy`) | a second model reviews the math and the panel, read-only | the `litclaude:quality-reviewer` subagent alone |

Each delegated row gets a `TASK:` brief with `DELIVERABLE`, `SCOPE` and `VERIFY`, sent with `herdr agent prompt <name> "<brief>"`.
- **Row 2:** DELIVERABLE is the row's files in the worktree. SCOPE is `tools/golden/make_golden_mmff.py`, `fixtures/golden/mmff/**`, `tools/golden/check_fixtures.py`, `tools/golden/env.md` inside the worktree only. VERIFY is the row's acceptance lines.
- **Row 8:** DELIVERABLE is the doc edits. SCOPE is `README.md`, `NOTICE`, `CHANGELOG.md`. VERIFY is the row's grep lines.
- **Reviews:** DELIVERABLE is findings by severity with `file:line`, ending with `VERDICT: PASS` or `VERDICT: FIX`. SCOPE is `git diff <before>..<after>` of the row, read-only. VERIFY is checking each claim against the row's acceptance criteria and Must NOT have.

### Isolation
- Main session: the main checkout.
- `grok`, row 2: a git worktree at `.litclaude/worktrees/p3i-goldens`, created by the main session with `git worktree add --detach .litclaude/worktrees/p3i-goldens HEAD` after row 1's commit. The folder is git-ignored by `.litclaude/.gitignore`.
- `grok`, row 8: the main checkout, only after row 7 is ticked and committed, while main runs no row.
- `agy`: read-only, with no checkout writes. Scratch for each lane goes under `.litclaude/lanes/<lane>/`.

### Concurrency
At most two writers run together, each in its own checkout: main in the main checkout and `grok` in the worktree, during wave 2. `agy` only reads. Work queues on the checkout: the main checkout has one writer at a time.

### Hand-back
- `grok`, row 2: `.litclaude/lanes/grok/task-2.md`. It lists the files written, the two-run `diff -r` result and the manifest count. The main session copies the worktree files into the main checkout, re-runs row 2's acceptance commands, commits row 2, and removes the worktree (`git worktree remove .litclaude/worktrees/p3i-goldens`).
- `grok`, row 8: `.litclaude/lanes/grok/task-8.md`.
- `agy`: `.litclaude/lanes/agy/review-<row>.md`. The main session copies each verdict into `reviews.md`.

A lane replies only with its hand-back path. Chat text is not a hand-back.

### Watchdog
- A lane is stalled when it is silent for 20 minutes, read as no change to its hand-back file and `herdr agent get` not reporting `working`.
- A stalled lane gets one wake-up through `herdr agent prompt`.
- After another 10 minutes of silence, the main session takes the row over with the fallback above and writes `taken over by main` under the row.
- `agy` reviews are not blocking: a missing review falls back to the subagent review, and the next row goes on.

### Courier rows
none

### Guard notes
- Lanes never commit, push, tag, publish, bump, or print environment variables. Commits are the main session's, under the run charter.
- Lanes use plain shell commands only.
- Each lane's first step is `git -C <its checkout> log --oneline -1`, compared with the commit the brief names. On a mismatch, report and stop.
- `grok` writes nothing in the main checkout before row 8.
- Rows needing the owner's yes: the licence branch (row 1) and the typing branch (row 3).
- Cleanup:
  - remove the worktree after row 2;
  - close the `agy` pane this plan opened after F2;
  - leave the pre-existing `grok` pane and agent running, with its name cleared (`herdr agent rename grok --clear`);
  - record the receipts in `final-check.txt`.

### Bootstrap and PIN (every row starts here)
- **PIN:** run `git status -sb` and `git log --oneline -3`.
  - At the start, expect `main` level with `origin/main` at `c96dbbc`, with `HANDOFF.md` modified and `plans/clavisxrd-p3i-mmff94.md` untracked. Row 1's commit adds the plan file.
  - `HANDOFF.md` is pre-existing dirty state. No row stages it, and its diff must be the same before and after every row: record `git diff --stat HANDOFF.md` in `task-1.txt` and compare it again in F4.
- **Resume:** the ticked rows and the evidence files say where to restart. Re-run the last ticked row's acceptance commands before going on.
- **Stale state:** if `HEAD` is neither `c96dbbc` nor a commit made by a row of this plan, or `origin/main` has moved, STOP and report.
- **Worktrees:** one, for row 2 only (see Isolation below). `EnterWorktree` and `claude --worktree` are not used.
- **Workflow tool:** not used (no opt-in word). The extra lanes are herdr panes.
- **Commit boundary:** one local commit per row on `main`, under the run charter. Push, tag, bump and publish are outside this plan.

### TDD loop per row
`PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`
- **RED:** write the row's tests first and record their failing output in the evidence file.
- **GREEN:** write the smallest code that passes.
- **VERIFY:** run the row's acceptance commands: `cargo test --release` for engine rows, `cd web && npm test` for web rows.
- **SURFACE:** CLI output for engine rows, the headless browser for row 7.
- **REVIEW:** read the row's diff once against Must NOT have. Rows 3, 4 and 7 also go through the reviewer gate below.
- **CLEAN:** stop servers and browsers the row started, delete scratch files, and record the receipt.
- **RECORD:** write the evidence file, tick the row, commit.

### Reviewer gate
- After rows 3, 4 and 7 (typing and charges, the term math, the user-facing panel), run a read-only `litclaude:quality-reviewer` subagent and the `agy` review lane.
- In F2, run `litclaude:quality-reviewer`, `litclaude:lit-verifier` and `agy`.
- Fix HIGH findings before the row after next: the review runs while the next row is worked on.
- Write the verdicts to `.litclaude/evidence/clavisxrd-p3i-mmff94/reviews.md`.
- A lane that returns nothing, or only an acknowledgement, counts as not passed.

### Stop rules
- **STOP on:**
  - a malformed plan section;
  - contradictory live state (HEAD, origin, or dirty files beyond `HANDOFF.md`);
  - any push, tag, bump, publish or deploy;
  - a missing evidence artifact behind a claimed pass;
  - the same failure three times with the same cause;
  - a golden that could only pass by loosening the tolerance table (report the gap, do not widen it);
  - any UFF test that has to change.
- **STOP and ask the owner on:**
  - the licence branch in row 1;
  - the typing branch in row 3;
  - a need for a new dependency.

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Bootstrap: licence check, done script and baseline
  What to do / Must NOT do:
  - **Action:**
    1. Record the PIN state and `git diff --stat HANDOFF.md`.
    2. Read RDKit's MMFF sources at commit `7b7a8a4e177911ad1b152718ac703cd6b3382c2d`, the commit pinned in P3-H. Read them with WebFetch on `raw.githubusercontent.com/rdkit/rdkit/<commit>/...` or with `gh api`:
       - the parameter tables: `Code/ForceField/MMFF/Params.cpp` and `Params.h`, plus the data they embed (MMFFPROP, MMFFSYMB, MMFFDEF, MMFFAROM, MMFFBOND, MMFFBNDK, MMFFANG, MMFFSTBN, MMFFDFSB, MMFFOOP, MMFFTOR, MMFFVDW, MMFFCHG, MMFFPBCI, and the MMFF94s OOP and TOR tables);
       - the typing rules: `Code/GraphMol/ForceFieldHelpers/MMFF/AtomTyper.cpp` and `AtomTyper.h`, read for the rules only.
    3. Record each file's licence header and the repository `license.txt` (BSD-3) in `task-1.txt`.
    4. Extract the tables, values only, into `src/molecule/mmff/data/*.par` (one file per table). Each file starts with a header naming RDKit, BSD-3 and the commit. Rows 2 and 3 use these files.
    5. Write `scripts/p3i_done.sh`. Copy `scripts/p3h_done.sh`, with two differences: the plan is `plans/clavisxrd-p3i-mmff94.md` with log `.litclaude/evidence/clavisxrd-p3i-mmff94/final-check.txt`, and the dirty-tree check ignores `HANDOFF.md`. It prints `P3I_DONE`.
    6. Run `bash scripts/check.sh` once as the baseline and expect `CHECK_OK`.
  - **Must NOT:** download RDKit into the repo, or copy any RDKit C++ code.
  - **Decision branch:** if a header restricts redistribution, or the tables carry a licence other than RDKit's BSD-3 with no clear permission, STOP and ask the owner. Their choices are to drop the work, or to take the parameters from the MMFF94 CCL distribution after its terms are confirmed.

  Decision (2026-12-05): the licence branch fired: every MMFF table carries "Copyright (c) Merck and Co., Inc. … All Rights Reserved", and the CCL pages give no explicit grant. The owner chose to proceed the way RDKit does. The Merck notice stays verbatim in each data file and in NOTICE, and the CCL requests are followed: the force field is called "MMFF94", "Merck" is never used in product naming, and the docs say whether the implementation is complete or partial.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2

  References (the executor has NO interview context — be exhaustive):
  - `scripts/p3h_done.sh`
  - `scripts/check.sh`
  - `NOTICE` (the RDKit UFF paragraph, to mirror)
  - `plans/clavisxrd-p3h-molecule-builder.md` (pinned commit, golden method)

  Acceptance criteria (agent-executable):
  - `task-1.txt` holds the licence lines, the PIN state and the baseline line `CHECK_OK`.
  - `src/molecule/mmff/data/` holds one `.par` file per table, each with the RDKit header.
  - `bash scripts/p3i_done.sh` exits 1 with `open rows`.

  QA scenarios (name the exact tool + invocation): cli `bash scripts/p3i_done.sh; echo $?` → `1`. Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-1.txt

  Commit: Y | chore(plan): P3-I plan, done script and MMFF parameter tables

- [x] 2. RDKit MMFF94 / MMFF94s goldens
  What to do / Must NOT do:
  - **Action:** write `tools/golden/make_golden_mmff.py`, modelled on `tools/golden/make_golden_uff.py`, and run it with `/Users/woojin/anaconda3/bin/python tools/golden/make_golden_mmff.py` from the repo root.
  - **Molecule set:**
    - the 13 MMFF-typable UFF guests: CO2 `O=C=O`, N2 `N#N`, CH4 `C`, H2S `S`, THF `C1CCOC1`, EtOH `CCO`, R22 `FC(F)Cl`, propane `CCC`, cyclopentane `C1CCCC1`, neohexane `CC(C)(C)CC`, acetone `CC(C)=O`, acetonitrile `CC#N`, benzene `c1ccccc1`;
    - CH3Br `CBr`, PH3 `P`, CH3I `CI`, H2O `O`, NH3 `N`, pyridine `c1ccncc1`, DMSO `CS(C)=O`;
    - furan `c1ccoc1`, formamide `NC=O`, aniline `Nc1ccccc1`, acetic acid `CC(=O)O` and methylamine `CN`. These cover five-membered heteroaromatics and the planar-N cases where MMFF94s differs.
  - **Per molecule:** `AddHs`, then `EmbedMolecule(randomSeed=7)`. Write `fixtures/golden/mmff/<name>.json` holding:
    - SMILES, elements, input xyz, and bonds with Kekulé orders;
    - for each variant (`MMFF94`, `MMFF94s`):
      - `GetMMFFAtomType` and `GetMMFFFormalCharge` per atom, and `GetMMFFPartialCharge` per atom;
      - parameters from `GetMMFFBondStretchParams` for every bond, `GetMMFFAngleBendParams` and `GetMMFFStretchBendParams` for every angle, `GetMMFFTorsionParams` for every torsion, `GetMMFFOopBendParams` for every out-of-plane quadruple, and `GetMMFFVdWParams` for every non-bonded pair;
      - each term's energy at the input geometry, computed by switching the other six terms off with `SetMMFF{Bond,Angle,StretchBend,Oop,Torsion,VdW,Ele}Term`;
      - total `CalcEnergy` and `CalcGrad`;
      - `Minimize(maxIts=10000)` xyz and energy;
      - the settings (dielectric 1.0, constant model, `nonBondedThresh=100.0`, `ignoreInterfragInteractions=True`).
    - For each bond, angle, stretch-bend and torsion, a boolean `estimated`: true when its type key is missing from MMFFBOND, MMFFANG, MMFFSTBN or MMFFTOR (or MMFF94s TOR) in the `.par` files from row 1, so the value came from a fallback rule. Cross-check the bond and angle flags against RDKit's verbose table (`SetMMFFVerbosity(2)`) for CO2 and N2.
    - The RDKit version.
  - Write `fixtures/golden/mmff/manifest.json` with a `sha256` per file, and add `"mmff"` to the folder tuple in `tools/golden/check_fixtures.py`. Add an MMFF section to `tools/golden/env.md`.
  - **Must NOT:** commit any SDF, PDB or XYZ file.

  Taken over by main: the start-work guard parked `herdr agent prompt` to `grok` and `git worktree add`. The main session wrote the generator in the main checkout. Rows 3 and 4 run in a `litclaude:lit-executor` subagent, one at a time, and the main session verifies each.
  Parallelization: Wave 1 | Blocked by: 1 | Blocks: 3

  References (the executor has NO interview context — be exhaustive):
  - `tools/golden/make_golden_uff.py`
  - `tools/golden/check_fixtures.py`
  - `tools/golden/env.md`
  - `fixtures/golden/uff/manifest.json`
  - RDKit Python `rdkit.Chem.rdForceFieldHelpers` / `AllChem.MMFF*` API (2026.03.1)

  Acceptance criteria (agent-executable):
  - `python3 tools/golden/check_fixtures.py` passes, and `python3 -c "import json;print(len(json.load(open('fixtures/golden/mmff/manifest.json'))['sha256']))"` prints `25`.
  - Generating twice into two scratch folders gives byte-identical files (`diff -r` of the two runs is empty).
  - The CO2 and N2 goldens mark their bonds `estimated: true`; EtOH marks none.

  QA scenarios (name the exact tool + invocation):
  - Happy (cli): generate twice and diff the two runs.
  - Failure: copy `fixtures/` to the scratchpad, change one number in an `mmff` file, and confirm `check_fixtures.py --root <copy>` fails on the hash.

  Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-2.txt

  Commit: Y | test(molecule): RDKit MMFF94 and MMFF94s goldens

- [x] 3. MMFF parameter tables, atom typing and charges
  What to do / Must NOT do:
  - **Action:** create `src/molecule/mmff/` with `mod.rs`, `params.rs`, `typing.rs` and `charges.rs`.
    - **`params.rs`** reads the row 1 tables (`src/molecule/mmff/data/*.par`) with `include_str!` and parses them once in a `OnceLock`. Both the MMFF94 and the MMFF94s OOP and TOR sets are included.
    - **`typing.rs`:**
      - MMFF aromaticity: rings of 5 and 6 with the MMFF rules, as in Halgren J. Comput. Chem. 17, 490 (1996), and the MMFFAROM table.
      - Symbolic types from the MMFFSYMB rules by element, connectivity, bond orders, ring membership, and aromatic ring position (alpha/beta in 5-rings).
      - Numeric types from MMFFDEF.
      - Hydrogens typed by their parent.
      - An error naming the atom and element for anything outside H, C, N, O, F, P, S, Cl, Br, I, or for an environment the rules do not cover. The error text says `MMFF94 has no type for atom <n> (<el>); use UFF`.
    - **`charges.rs`:** formal charges from MMFFCHG / the typing rules, then partial charges from the bond-charge increments, with the PBCI fallback for pairs missing from MMFFCHG.
    - Expose `pub fn type_atoms(s: &Structure) -> Result<MmffTyped, String>` with numeric types, formal charges and partial charges.
  - **Must NOT:** copy RDKit's typer code, or touch `src/molecule/uff/`.
  - **Decision branch:** if an atom in the golden set is typed differently from RDKit and neither RDKit's typer source nor MMFFSYMB settles it, STOP and ask the owner. Their choices are to drop that chemistry from the supported set (an error, not a wrong type) or to keep working on it. A dropped molecule becomes an error-case test, and the molecule count in rows 2–5 and C001 drops with it.

  Typing branch: not needed — every atom of the 40 goldens (and 43 more checked in scratch) is typed like RDKit; environments no rule covers are refused with the use-UFF error (8856e46).
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 4

  References (the executor has NO interview context — be exhaustive):
  - `src/molecule/uff/typing.rs` (shape of a typer, `Typed`, error style)
  - `src/molecule/perceive.rs` (rings, bond orders)
  - `src/molecule/mod.rs:26-130` (`Structure`, `Bond`, `neighbours`, `valence`)
  - Halgren, J. Comput. Chem. 17, 490–519 (1996) (MMFF94 I: forms and typing), and 17, 520–552, 553–586, 587–615, 616–641 (II–V)
  - Halgren, J. Comput. Chem. 20, 720–729 (1999) (MMFF94s)
  - `fixtures/golden/mmff/*.json`

  Acceptance criteria (agent-executable):
  - The type and charge cases of the new `tests/mmff_golden.rs` pass for all 25 molecules and both variants: types equal; partial charges within 1e-4 e. The term cases are added to this file in row 4.
  - `[Xe]` and a bare `[Fe]` return the `use UFF` error.
  - `cargo test --release --test mmff_golden` passes; `cargo test --release` passes.

  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test mmff_golden -- types charges`; failure: `[Xe]` returns the error naming atom 0. Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-3.txt

  Commit: Y | feat(molecule): MMFF94 atom typing and charges checked against RDKit

- [x] 4. MMFF energy terms, gradient and fallback rules
  What to do / Must NOT do:
  - **Action:** `src/molecule/mmff/mod.rs` gets `pub struct ForceField` with `new(s, variant)` and `energy_and_gradient(xyz, grad)`, the same signature as `uff::ForceField`. The terms:
    - **Bond stretch**, cubic-quartic with cs = −2 Å⁻¹.
    - **Angle bend**, cubic with cb = −0.007 deg⁻¹ and the linear form for linear angles.
    - **Stretch-bend** from MMFFSTBN, falling back to MMFFDFSB.
    - **Out-of-plane** using the Wilson angle (the MMFF94s table for that variant).
    - **Torsion**, three-term (the MMFF94s table for that variant).
    - **Buffered 14-7 vdW**, with MMFFVDW combination rules and the donor/acceptor scaling.
    - **Buffered Coulomb**, with δ = 0.05, dielectric 1, and 1-4 pairs scaled by 0.75. 1-2 and 1-3 pairs are excluded.
  - **Fallback rules:**
    - Bond: Badger's rule / MMFFBNDK with covalent radii and electronegativity correction.
    - Angle: the empirical rule with the Z and C parameters from MMFFPROP.
    - Stretch-bend: MMFFDFSB by periodic row.
    - Torsion: the empirical rule of MMFF94 V.
    - Each fallback marks the term `estimated` and records its atoms.
  - Cutoffs: `nonBondedThresh` 100 Å, as in the goldens.
  - **Must NOT:** add electrostatics or any change to UFF; add options beyond `variant`.

  Parallelization: Wave 2 | Blocked by: 3 | Blocks: 5

  References (the executor has NO interview context — be exhaustive):
  - `src/molecule/uff/mod.rs:26-480` (term structs, the shape of `energy_and_gradient`, gradient helpers)
  - Halgren 1996 papers I and V (forms, fallback rules)
  - `fixtures/golden/mmff/*.json`
  - `tests/uff_golden.rs` (test layout, finite-difference helper)

  Acceptance criteria (agent-executable):
  - The term cases of `tests/mmff_golden.rs` pass for all 25 molecules × 2 variants: every term's parameters, every term's energy, the total energy and the gradient are within the tolerance table, and the analytic gradient matches the central finite difference.
  - `estimated` atom sets equal the goldens' flags: CO2 and N2 are flagged, EtOH is not.
  - `cargo test --release` passes.

  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test mmff_golden`; failure: the test prints the molecule, term and atoms of the first mismatch (check it once by perturbing a constant locally, then revert). Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-4.txt

  Commit: Y | feat(molecule): MMFF94 and MMFF94s energy and gradient checked against RDKit

- [x] 5. Optimizer over the chosen force field
  What to do / Must NOT do:
  - **Action:** in `src/molecule/optimize.rs`:
    - Replace the `ff: ForceField` field of `Descent` with a private enum `Field { Uff(uff::ForceField), Mmff(mmff::ForceField) }` that has one `energy_and_gradient`.
    - `Options` gains `force_field: String`, with serde default `"uff"` and accepted values `uff`, `mmff94` and `mmff94s`. Anything else is an error that names the value.
    - `Optimized` gains `force_field: String` and `estimated: Vec<Vec<usize>>`, which is empty for UFF and for fully tabulated MMFF molecules. Update the `Optimized { … }` literal in `src/molecule/smiles.rs:429` with `"uff"` and an empty `estimated`.
    - The error text "the UFF energy of this geometry is not finite" names the chosen field.
    - Add `pub fn energy(s, force_field)` to `src/molecule/mod.rs`. Today the UFF energy is computed inline in `mol_energy` (`src/wasm_molecule.rs:125-128`); row 6 switches `mol_energy` to call the new function.
  - **Must NOT:** change UFF numbers or step behaviour; change the defaults of `max_steps`, `grad_tol` or `energy_tol`.

  Parallelization: Wave 2 | Blocked by: 4 | Blocks: 6

  References (the executor has NO interview context — be exhaustive):
  - `src/molecule/optimize.rs:1-251` (`Options`, `Optimized`, `Descent`, `eval`, `run`)
  - `src/molecule/smiles.rs:429` (an `Optimized` literal)
  - `tests/molecule_optimize.rs` (incl. `a_descent_stepped_in_slices_is_one_run`)

  Acceptance criteria (agent-executable): a new `tests/molecule_optimize_mmff.rs` passes:
  - From the golden's own input geometry, every molecule × variant reaches RDKit's minimized energy and internal coordinates within the tolerance table.
  - THF in 5-step slices equals one run exactly.
  - Frozen atoms move by 0.0.
  - `force_field: "gaff"` returns an error.
  - `Options` JSON without `force_field` gives UFF.

  `tests/molecule_optimize.rs`, `tests/uff_golden.rs` and `tests/molecule_smiles.rs` pass with no edits (`git diff --exit-code tests/molecule_optimize.rs tests/uff_golden.rs tests/molecule_smiles.rs`). `cargo test --release` passes.

  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test molecule_optimize_mmff --test molecule_optimize`; failure: unknown force field → error text names it. Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-5.txt

  Commit: Y | feat(molecule): optimizer takes UFF, MMFF94 or MMFF94s

- [x] 6. WASM, worker, engine types and commands
  What to do / Must NOT do:
  - **Action:**
    - **WASM** (`src/wasm_molecule.rs`): `mol_optimize` and `MolDescent::new` pass `force_field` through `Options`. `mol_energy(structure, force_field: Option<String>)` calls `molecule::energy`. A missing argument means UFF, so the existing one-argument callers (`web/src/engine-wasm.ts:139`, `web/src/mol-worker.test.ts:38`, `web/src/commands/core.test.ts:108`) keep working unchanged.
    - **Engine** (`web/src/engine-wasm.ts`): `molEnergy` takes an optional force field.
    - **Rebuild:** `cd web && npm run wasm`.
    - **Engine types** (`web/src/engine.ts`): `OptimizeOptions.force_field?: "uff" | "mmff94" | "mmff94s"`, and `OptimizeResult` gets `force_field` and `estimated`.
    - **Editor:** `MolEditor` (`web/src/molecule.ts`) gets `forceField`, default `"uff"`. Changing it clears `energyTrail` and recomputes the energy.
    - **Commands** (`web/src/commands/core.ts`):
      - `molecule_optimize` gains an optional `force_field` argument and passes the editor's field to the worker. Auto-optimize uses it too.
      - A new command `molecule_force_field {force_field}` sets the editor's field.
      - The command descriptions and keywords say UFF, MMFF94 or MMFF94s.
  - **Must NOT:**
    - touch the project schema or `Project.molecules`;
    - change the SMILES path (`mol_embed_smiles` / `molecule_new` stay UFF);
    - change the tour.

  Parallelization: Wave 3 | Blocked by: 5 | Blocks: 7

  References (the executor has NO interview context — be exhaustive):
  - `src/wasm_molecule.rs:86-130`
  - `web/src/mol-worker.ts:29-47`
  - `web/src/engine-wasm.ts:139` (`mol_energy` caller)
  - `web/src/engine.ts:383-395, 488`
  - `web/src/molecule.ts` (`MolEditor`)
  - `web/src/commands/core.ts:940-960` (`molecule_optimize`), `optimizeMol`
  - `web/src/mol-worker.test.ts`
  - `web/src/commands/core.test.ts`
  - `tools/wasm_smoke.mjs`

  Acceptance criteria (agent-executable):
  - New vitest cases pass:
    - the worker optimizes THF with `force_field: "mmff94"` to the golden MMFF energy within 0.01 kcal/mol;
    - `molecule_force_field` then `molecule_optimize` reports `force_field: "mmff94"`;
    - CO2 with MMFF94 returns a non-empty `estimated`;
    - `[Xe]`-containing editor + MMFF94 → command error containing `use UFF`;
    - the existing tests pass unchanged.
  - `cd web && npm test` and `node tools/wasm_smoke.mjs` pass.

  QA scenarios (name the exact tool + invocation): cli `cd web && npx vitest run src/mol-worker.test.ts src/commands/core.test.ts`; failure: an unknown field through the command → error naming it. Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-6.txt

  Commit: Y | feat(web): force-field option for the molecule commands and worker

- [x] 7. Force-field picker in the builder panel
  What to do / Must NOT do:
  - **Action:** in `web/src/views/molecule.ts`:
    - Add a segmented control "Force field: UFF | MMFF94 | MMFF94s" above Optimize, dispatching `molecule_force_field`.
    - The energy readout and sparkline labels name the field: replace `moEnergy` and `moEnergyLive` / `moEnergyTrace` with templates that take `{ff}`.
    - The note `moUffNote` becomes field-aware. UFF keeps the current text. MMFF says its geometries suit organic guests and that small inorganic molecules (CO2, N2) are better with UFF.
    - When `estimated` is non-empty, a warning line lists the atoms, e.g. "Estimated MMFF parameters for C1–O2, C1–O3: geometry may be off; UFF is safer for this molecule."
    - An unsupported-element error from Optimize shows in the panel's existing error slot.
    - All strings go in `web/src/strings.ts`, in English and Korean.
  - **Must NOT:** add controls on phones; use gradients, glow or soft shadows; change the tour's molecule step.
  - **Interface check:** the `frontend-ui-ux` interface probe across the wide responsive matrix (1440×900, 1280×800, 1024×768) leaves no HIGH finding. On a phone (390×844) the builder still shows only its notice.

  Parallelization: Wave 3 | Blocked by: 6 | Blocks: 8

  References (the executor has NO interview context — be exhaustive):
  - `web/src/views/molecule.ts:250-300` (buttons, notes, energy readout, `energySpark`)
  - `web/src/strings.ts:595, 640-651, 1417, 1462-1473`
  - `web/src/views/molecule.test.ts`, if present
  - `.litclaude/tmp/qa_p3h.mjs` (agent-browser QA pattern)

  Acceptance criteria (agent-executable):
  - A new `web/src/views/molecule.test.ts` covers:
    - the picker renders three options with UFF selected by default;
    - selecting MMFF94 dispatches `molecule_force_field`;
    - the estimated warning renders for a result with `estimated`;
    - Korean strings exist for every new key (the i18n completeness test passes).
  - `cd web && npm test` passes.

  QA scenarios (name the exact tool + invocation): agent-browser via `node .litclaude/tmp/qa_p3i.mjs` against `npm run preview -- --port 4318` (background, 10-minute kill).
  - **Happy path:**
    1. Open the builder, SMILES `C1CCOC1`, Build, pick MMFF94, Optimize. The readout says MMFF94 with "converged", and at least 20 distinct canvas frames are seen. `qa_p3i.mjs` counts them by sampling `canvas.toDataURL()` every 60 ms during the run and counting distinct values, as in `.litclaude/tmp/qa_tour.mjs`. The panel's energy, in kJ/mol, is within 0.05 kJ/mol of `mol_optimize` run in Node on the same embedded THF with `force_field: "mmff94"`. Agreement with RDKit is already proven in row 5; this check proves the panel shows the engine's result.
    2. Switch to UFF, Optimize again. "UFF" with the P3-H value (38.13 kJ/mol ± 0.01).
    3. SMILES `O=C=O`, MMFF94, Optimize. The estimated warning is visible.
  - **Failure path:**
    - `[Xe]` from the guest picker with MMFF94 → the error says to use UFF, and the console has no uncaught error.
    - At 390×844, no picker is shown.

  Screenshots and the console log go to `task-7/`. Cleanup: kill the preview and agent-browser, and record the receipt in `task-7.txt`.

  Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-7.txt

  Commit: Y | feat(web): UFF, MMFF94 and MMFF94s picker in the molecule builder

- [x] 8. Documents and notices
  What to do / Must NOT do:
  - **Action:**
    - **README:** in the "Building a guest molecule" section, add the force-field choice. Cover when MMFF94 or MMFF94s helps (organic guests), why UFF stays the default (CO2 1.405 Å and N2 1.46 Å under MMFF94, vs UFF 1.24 / 1.12 and experiment 1.16 / 1.10), the estimated-parameters warning, and the supported elements.
    - **README References:** add Halgren 1996 (I–V) and Halgren 1999 (MMFF94s).
    - **NOTICE:** add a paragraph for the MMFF94/MMFF94s parameter tables taken from RDKit (BSD-3, pinned commit, where the licence text is), using the licence lines recorded in row 1.
    - **CHANGELOG:** add an "Unreleased" entry.
  - **Must NOT:** add a version heading or a bump; add a comparison table with another program; mention the lab script's working name.

  Taken over by main: the herdr lanes were parked by the start-work guard; the main session wrote the documents.
  Parallelization: Wave 3 | Blocked by: 7 | Blocks: F1

  References (the executor has NO interview context — be exhaustive):
  - `README.md` ("Building a guest molecule", References)
  - `NOTICE` (UFF/RDKit paragraph)
  - `CHANGELOG.md` (Unreleased)
  - `task-1.txt` (licence lines)

  Acceptance criteria (agent-executable):
  - `grep -n "MMFF94" README.md NOTICE CHANGELOG.md` shows the new text in each file.
  - `grep -ci "clathriet" README.md CHANGELOG.md NOTICE` returns 0 for each file.
  - `bash scripts/check.sh` ends `CHECK_OK`.

  QA scenarios (name the exact tool + invocation): cli grep as above; failure: `grep -n "^## 0\." CHANGELOG.md | head -1` still shows `## 0.1.13` (no new heading). Evidence .litclaude/evidence/clavisxrd-p3i-mmff94/task-8.txt

  Commit: Y | docs(molecule): MMFF94 and MMFF94s option, notice and references

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [ ] F1. Plan compliance audit
  Every row's acceptance criteria and the success criteria below are met, and the evidence files are present.
- [ ] F2. Code quality review
  Run `litclaude:quality-reviewer` and `litclaude:lit-verifier` on `git diff c96dbbc..HEAD`. Both verdicts go in `reviews.md`; HIGH findings are fixed and re-checked.
- [ ] F3. Real Manual-QA
  - Run row 7's agent-browser scenario fresh on the final build.
  - Run `bash scripts/check.sh` and write its output to `final-check.txt`, with the line `commit <HEAD>` and ending `CHECK_OK`.
  - Record the cleanup receipt (preview killed, browser closed, scratch removed).
- [ ] F4. Scope fidelity
  - `git diff --stat c96dbbc..HEAD` lists only files named in this plan.
  - These are unchanged: `fixtures/structures/guests.json`, `src/refine/**`, `src/molecule/uff/**`, the existing goldens, and the UFF tests.
  - `Cargo.toml` and `web/package.json` dependencies are unchanged.
  - The `HANDOFF.md` diff equals the one recorded in `task-1.txt`.
  - No tag, push or version change happened.

## Commit strategy
- One Conventional Commit per row on `main`, with the messages given in the rows and no AI attribution lines.
- The final evidence and the ticked plan go in `docs(plan): P3-I closed`.
- Not part of this plan; each needs the owner's own yes afterwards:
  - push;
  - tag;
  - a version bump (`Cargo.toml`, `Cargo.lock`, `web/package.json`, `web/package-lock.json`);
  - a CHANGELOG version heading;
  - deploy and npm publish.

## Success criteria
- [ ] C001 | channel: cli | test: tests/mmff_golden.rs | scenario: MMFF94 and MMFF94s types, charges, term parameters, term energies, total energy and gradient equal RDKit 2026.03.1 within the tolerance table for 25 molecules
- [ ] C002 | channel: cli | test: tests/molecule_optimize_mmff.rs | scenario: MMFF minimized geometries match RDKit; slices equal one run; UFF tests pass unedited
- [ ] C003 | channel: cli | test: tests/mmff_golden.rs | scenario: CO2 and N2 are flagged estimated, EtOH is not; Xe and Fe return the "use UFF" error
- [ ] C004 | channel: browser | test: web/src/commands/core.test.ts + row 7 agent-browser run | scenario: THF optimized with MMFF94 in the panel equals the engine's result within 0.05 kJ/mol; switching back to UFF gives 38.13 kJ/mol; CO2 shows the estimated warning
- [ ] C005 | channel: browser | test: row 7 agent-browser run | scenario: Xe with MMFF94 shows the "use UFF" error with no uncaught console error; the phone width shows no picker

### DoneClaim (what start-work returns before claiming completion)
- **Objective:** a user picks UFF, MMFF94 or MMFF94s in the builder and optimizes a guest. MMFF results match RDKit, and estimated or unsupported cases are announced.
- **Outputs present:**
  - `src/molecule/mmff/**`
  - `fixtures/golden/mmff/*.json`
  - `tools/golden/make_golden_mmff.py`
  - `tests/mmff_golden.rs`
  - `tests/molecule_optimize_mmff.rs`
  - the changed optimizer, WASM, worker, commands and panel
  - docs and NOTICE
  - `scripts/p3i_done.sh`
- **Commands:**
  - `bash scripts/check.sh` → `CHECK_OK` at HEAD, recorded in `final-check.txt`;
  - `bash scripts/p3i_done.sh` → `P3I_DONE`.
- **Surface:** the row 7 agent-browser run, with screenshots and an empty console-error log.
- **Decision branches:** the row 1 licence branch and the row 3 typing branch are recorded, either as not needed or with the owner's answer.
- **Scope:** F4 passed.
- **Cleanup:** receipts exist for every server, browser and scratch folder.
- **Release:** no push, tag, bump or publish happened.

## Done when

check: `bash scripts/p3i_done.sh`
