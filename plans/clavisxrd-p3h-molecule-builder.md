# clavisxrd-p3h-molecule-builder — Work Plan

Scope roots: /Users/woojin/anaconda3 (read)
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD

## TL;DR (For humans)

**What you'll get:** A molecule builder in the workspace that works like Avogadro. You draw a guest molecule in a 3D view (click to add atoms, click a bond to change its order, add hydrogens, delete), type a SMILES, or open a PDB, MOL/SDF or XYZ file. "Optimize" relaxes the geometry with the UFF force field, and "Auto-optimize" keeps relaxing while you edit until you stop it. The result is saved as a guest in the project and can be placed in a cage like the built-in guests, or exported as PDB, MOL or XYZ. A colleague's Avogadro step (build, optimize, export a PDB, import it) becomes one panel.

**Why this approach:** UFF is Avogadro's default force field. It is written here in Rust from RDKit's BSD parameter table and checked number for number against RDKit 2026.03.1, the same way the patterns are checked against GSAS-II. OpenChemLib's MMFF94s was tried first and dropped: it "converged" CO2 to a 1.405 Å C=O bond and N2 to 1.460 Å, about 0.25 to 0.35 Å too long. Avogadro and Open Babel code are GPL, so neither is used.

**What it will NOT do:** No MMFF94 or GAFF. No distance, angle or dihedral constraints; frozen atoms are the one constraint. No conformer search. No change to the built-in guest library, to any fitted result or to a default. No builder on phones. No push, tag, version bump or npm publish.

**Effort:** XL
**Risk:** Medium. Reproducing RDKit's UFF exactly (atom typing and the torsion and inversion terms) is the part most likely to need iterations; the golden test shows any gap.
**Decisions to sanity-check:**
- UFF puts CO2's C=O at 1.24 Å (RDKit, and Avogadro's default too), where the experimental value is 1.16 Å. The built-in CO2 keeps its own geometry. The panel says that the force field gives approximate geometries.
- Energies show in kJ/mol, as in Avogadro; the engine and its tests work in kcal/mol, as RDKit does.
- SMILES uses our own parser for a common subset (organic atoms, brackets, charges, `-`, `=`, `#`, branches, ring closures, aromatic lowercase). If ring molecules do not reach RDKit's energy from it, the plan stops and asks whether to load OpenChemLib only to make the first 3D geometry.
- Custom guests are saved inside the project file as a new optional list; projects without one stay byte-identical.

Your next move: answer the approval question at the end of the chat reply. The next version would be v0.1.14, released only with its own yes.

---

> TL;DR (machine): XL, medium risk. RDKit UFF goldens; `src/molecule/` (structure, bond perception, PDB/MOL/XYZ/SMILES I/O, edit ops, UFF typing + energy + gradient, L-BFGS with frozen atoms); `src/wasm_molecule.rs` + worker; `Project.molecules`; `molecule_*` commands; canvas 3D editor panel (en + ko, wide only); docs + NOTICE. No new engine or runtime dependency; no push, tag, bump or publish.

## Scope

Request: a colleague asked for Avogadro-style geometry optimization in the app, because guests are made today by building a PDB in Avogadro and bringing it in (reference: https://avogadro.cc/docs/optimizing-geometry/index.html). The owner chose, on 2026-12-04: a Rust UFF (after the OpenChemLib MMFF94s probe failed on CO2 and N2), a full Avogadro-style 3D editor with SMILES and file import, and commits on `main`.

Owner decisions carried: Apache-2.0; no GPL code (Avogadro, Open Babel and xtb are out); nothing copied from GSAS-II's GUI or FullProf. UI strings en + ko. No fit, series or builder controls on phones. Views reach the engine through commands only. Brand: Woojin Go Terminalcore kit; no gradients, blur, glow or soft shadows; no fake data in empty states. No PDB, lab pattern or `.gpx` committed: molecules in fixtures are JSON. Port 4317 belongs to another session; browser QA uses 4318. Docs and UI strings do not use the working name of the lab's script. Secrets and settings are off-limits; the owner's email and personal details go into no external request.

### Must have
1. A done script and baseline (`scripts/p3h_done.sh`).
2. RDKit UFF goldens for a fixed guest set: atom types, bonds and orders perceived from coordinates, energy and gradient at a fixed geometry, minimized geometry and energy.
3. `src/molecule/`: a bonded structure, bond and bond-order perception, readers and writers for PDB (CONECT), MOL/SDF V2000 and XYZ, a SMILES subset reader, edit operations (add atom, add bonded atom at ideal geometry, delete, set element, set bond order, add and remove hydrogens).
4. UFF typing, parameters, energy and analytic gradient equal to RDKit's within tolerance.
5. A minimizer (L-BFGS) with frozen atoms and a step budget, so a page can run it in slices (Auto-optimize).
6. WASM exports and a molecule worker; the engine interface and the smoke test cover them.
7. Custom guests in the project (`Project.molecules`), usable by `place_guest`, `build_phase` and the guest search the same way as built-in guests.
8. `molecule_*` commands for the page, the palette and agents; `.pdb .mol .sdf .xyz` open in the builder.
9. The 3D editor panel: draw, select, measure (distance, angle, dihedral of the selection), freeze, Optimize, Auto-optimize and Stop, energy readout, undo and redo, Save as guest, Export; wide screens only; en + ko.
10. README section, CHANGELOG entry, NOTICE lines for the RDKit parameters.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- MMFF94, GAFF, LJ-only or any second force field; electrostatics in UFF (RDKit's default leaves them out, so does this).
- Distance, angle or dihedral constraints; conformer search; a molecular-dynamics step.
- A new Cargo dependency or a new runtime npm dependency (OpenChemLib only through the gated branch in row 4, with the owner's yes).
- Code or data copied from Avogadro, Open Babel, xtb or any GPL/LGPL source. RDKit (BSD-3) parameters only, with its notice.
- Edits to `fixtures/structures/guests.json`, `src/refine/recipe.rs`, any GSAS-II golden under `fixtures/golden/` other than the new `fixtures/golden/uff/`, or any default of a fit, a limit or an option.
- A changed result of any existing test or a changed byte of a project JSON without custom molecules.
- Renamed DOM ids, plot series ids, command ids or pinned strings; builder controls on phones.
- A PDB, SDF or XYZ file committed to the repository (inputs live as strings inside tests or as JSON goldens).
- Push, tag, version bump, npm publish, deploy.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust integration tests in `tests/molecule_*.rs` and `tests/uff_*.rs` (`cargo test --release`), unit tests inline where a pure helper is private; web tests with vitest beside the source (`web/src/**/*.test.ts`); `node tools/wasm_smoke.mjs` for the WASM surface.
- Oracle: RDKit 2026.03.1 at `/Users/woojin/anaconda3/bin/python` (it imports numpy only without `-I`; run it from the repo root on `tools/golden/make_golden_uff.py`). Fixtures are generated once and committed; tests never call RDKit.
- Manual-QA channel: browser (Claude in Chrome on `http://127.0.0.1:4318`, `npm run preview -- --port 4318` from `web/`), with `file_upload` on file inputs and no native picker. CLI for engine-only rows.
- Evidence: `.litclaude/evidence/clavisxrd-p3h-molecule-builder/task-<N>.txt` (and `task-9/` for screenshots); criteria and blockers in the litgoal ledger.

### Tolerances (fixed now, not tuned later)
| Quantity | Tolerance against RDKit |
| --- | --- |
| UFF atom type of every atom | equal |
| Perceived bonds and orders from XYZ | equal (Kekulé form for aromatic rings, bond count and order sum per atom equal) |
| Energy at the golden input geometry | abs ≤ 1e-4 kcal/mol or rel ≤ 1e-6 |
| Gradient at the input geometry | each component abs ≤ 1e-4 kcal/mol/Å |
| Analytic vs central finite-difference gradient (h = 1e-5 Å) | each component abs ≤ 1e-4 |
| Minimized energy | abs ≤ 0.01 kcal/mol |
| Minimized bond lengths / angles | ≤ 0.002 Å / ≤ 0.3° |

## Execution strategy
### Parallel execution waves
One lane, rows in order: the engine rows (2–5) come before the WASM row (6), and that comes before the project, command and view rows (7–9). Wave 1: rows 1–2. Wave 2: rows 3–5. Wave 3: rows 6–8. Wave 4: rows 9–10. Final wave F1–F4. Waves are a reading aid; the main session runs each row itself, one after another.

### Dependency matrix
| Row | Needs first | Same lane as | Runs with | Who must act besides Claude |
| --- | --- | --- | --- | --- |
| 1 | — | main checkout | — | none |
| 2 | 1 | main checkout | — | none |
| 3 | 2 | main checkout | — | none |
| 4 | 3 | main checkout | — | the owner, only on the SMILES/OpenChemLib decision branch |
| 5 | 4 | main checkout | — | none |
| 6 | 5 | main checkout | — | none |
| 7 | 6 | main checkout | — | none |
| 8 | 7 | main checkout | — | none |
| 9 | 8 | main checkout | — | none |
| 10 | 9 | main checkout | — | none |

Orchestration: single lane

### Bootstrap and PIN (every row starts here)
- PIN: `git status -sb` and `git log --oneline -3`. Expected at start: `main` level with `origin/main` at `6721bc9` (tag `v0.1.13`), only `HANDOFF.md` modified. `HANDOFF.md` is pre-existing dirty state: it is never staged by a row of this plan and its diff is the same before and after each row (`git diff --stat HANDOFF.md` recorded in `task-1.txt` and compared in F4).
- Resume: the ledger and the ticked rows say where to restart; re-run the last row's acceptance commands before going on.
- Stale state: if `HEAD` is not `6721bc9` or a row's commit, or `origin/main` moved, STOP and report.
- Worktrees: none. The run edits the main checkout only; `EnterWorktree` and `claude --worktree` are not used, because every row writes the same files in order.
- Workflow tool: not used (single lane, no opt-in word).
- Commit boundary: one local commit per row on `main` (the run charter). Push, tag, bump and publish are out of this plan.

### TDD loop per row
`PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`
- RED: write the row's tests first and record their failing output in the evidence file.
- GREEN: the smallest code that passes.
- VERIFY: the row's acceptance commands; `cargo test --release` for engine rows, `cd web && npm test` for web rows.
- SURFACE: CLI output for engine rows, the browser for rows 8–9.
- REVIEW: the row's own diff read once against Must NOT have; the reviewer gate below for rows 4, 5 and 9.
- CLEAN: stop servers and close tabs the row opened; delete scratch files; record the receipt.
- RECORD: evidence file, ledger line, row ticked, commit.

### Reviewer gate
Run a read-only `litclaude:quality-reviewer` subagent after rows 4, 5 and 9 (UFF math, minimizer, user-facing editor), and both `litclaude:quality-reviewer` and `litclaude:lit-verifier` in F2. Findings marked high are fixed before the next row. The verdicts go to `.litclaude/evidence/clavisxrd-p3h-molecule-builder/reviews.md`. A lane that returns nothing or only an acknowledgement counts as not passed.

### Stop rules
- STOP on: a malformed plan section; contradictory live state (HEAD, origin, dirty files beyond `HANDOFF.md`); any push, tag, bump, publish or deploy; a missing evidence artifact behind a claimed pass; the same failure three times with the same cause; a golden that would have to be loosened beyond the tolerance table to pass (report the gap, do not widen).
- STOP and ask the owner on: the SMILES decision branch in row 4; a need for a new dependency; a UFF type that RDKit and this code assign differently and that cannot be settled from RDKit's typer source.

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Bootstrap: done script and baseline
  What to do / Must NOT do: Action: write `scripts/p3h_done.sh` after `scripts/p3g_done.sh` (plan `plans/clavisxrd-p3h-molecule-builder.md`, log `.litclaude/evidence/clavisxrd-p3h-molecule-builder/final-check.txt`, prints `P3H_DONE`); record the PIN facts and `bash scripts/check.sh` on the untouched tree. Output: the script and `task-1.txt` with `CHECK_OK`, the HEAD hash and `git diff --stat HANDOFF.md`. Must NOT: touch `HANDOFF.md`.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2
  References (the executor has NO interview context — be exhaustive): `scripts/p3g_done.sh:1-15`, `scripts/check.sh:1-22`.
  Acceptance criteria (agent-executable): `bash scripts/check.sh` ends `CHECK_OK`; `bash scripts/p3h_done.sh` exits 1 with `open rows in plans/clavisxrd-p3h-molecule-builder.md`.
  QA scenarios (name the exact tool + invocation): cli `bash scripts/p3h_done.sh; echo $?` → `1`. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-1.txt
  Commit: Y | chore(molecule): done script of plan P3-H

- [x] 2. RDKit UFF goldens
  What to do / Must NOT do: Action: write `tools/golden/make_golden_uff.py` (RDKit 2026.03.1, run with `/Users/woojin/anaconda3/bin/python tools/golden/make_golden_uff.py`). For each molecule of the set CO2 `O=C=O`, N2 `N#N`, CH4 `C`, H2S `S`, THF `C1CCOC1`, EtOH `CCO`, R22 `FC(F)Cl`, propane `CCC`, cyclopentane `C1CCCC1`, neohexane `CC(C)(C)CC`, acetone `CC(C)=O`, acetonitrile `CC#N`, benzene `c1ccccc1`, CH3Br `CBr`: `AddHs`, `EmbedMolecule(randomSeed=7)`, then write `fixtures/golden/uff/<name>.json` with SMILES, elements, input xyz, bonds with Kekulé orders, the UFF type label of each atom (RDKit 2026.03.1 has no API that returns the label, so the script derives it from RDKit's typing rules: element, hybridization, aromaticity, bond orders), the RDKit term parameters that pin those types (`AllChem.GetUFFBondStretchParams`, `GetUFFAngleBendParams`, `GetUFFTorsionParams`, `GetUFFInversionParams`, `GetUFFVdWParams` for every bond, angle, torsion, inversion and 1-4+ pair), energy (`ff.CalcEnergy()`) and gradient (`ff.CalcGrad()`) at the input geometry, the result of `Minimize(maxIts=10000)` (xyz, energy), the force-field settings (`vdwThresh=10.0`, `ignoreInterfragInteractions=True`, no electrostatics), the RDKit version, and bonds from `rdDetermineBonds.DetermineBonds(charge=0)` on the XYZ block as the perception golden. Write `fixtures/golden/uff/manifest.json` with a `sha256` per file and add `"uff"` to the folder tuple at `tools/golden/check_fixtures.py:249`. Must NOT: commit any PDB/SDF/XYZ file.
  Parallelization: Wave 1 | Blocked by: 1 | Blocks: 3
  References (the executor has NO interview context — be exhaustive): `tools/golden/make_golden_guests.py` (generator style), `tools/golden/check_fixtures.py`, `tools/golden/env.md` (add an RDKit section; the file is GSAS-II only today); RDKit UFF params `Code/ForceField/UFF/Params.cpp` at commit `7b7a8a4e177911ad1b152718ac703cd6b3382c2d` (BSD-3). Probe at plan time: RDKit UFF minimized bond 0 = CO2 1.2375, N2 1.1200, CH4 1.1094, R22 1.3815 Å.
  Acceptance criteria (agent-executable): `python3 tools/golden/check_fixtures.py` passes with the 14 new files in `fixtures/golden/uff/manifest.json`; each JSON has every field above; regenerating twice gives byte-identical files (`git diff --exit-code fixtures/golden/uff`).
  Decision branch: if a derived type label disagrees with the term parameters RDKit returns for that atom, the parameters win: fix the label in the script and note the rule in `env.md`. Rust types are tested against these labels and parameters, never guessed.
  QA scenarios (name the exact tool + invocation): cli happy: regenerate and diff; failure: copy `fixtures/` to the scratchpad, change one number in a `uff` file and confirm `check_fixtures.py --root <copy>` fails on the hash. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-2.txt
  Commit: Y | test(molecule): RDKit UFF goldens for the guest set

- [x] 3. Bonded structure, perception, file I/O and edit operations
  What to do / Must NOT do: Action: new module `src/molecule/` (`mod.rs`, `elements.rs`, `perceive.rs`, `io.rs`, `edit.rs`), `pub mod molecule;` in `src/lib.rs`. `Structure { elements: Vec<String>, xyz: Vec<[f64;3]>, bonds: Vec<Bond{a,b,order: u8}>, charges: Vec<i8> }`. `elements.rs`: covalent radii and usual valences for H, B, C, N, O, F, Si, P, S, Cl, Br, I, He, Ne, Ar, Kr, Xe, with their source cited (Cordero et al. 2008 radii). `perceive.rs`: bonds where d < r_a + r_b + 0.45 Å (no H–H unless H2), then bond orders that satisfy valences by a small exact search (atoms ≤ 200), aromatic rings returned as Kekulé. `io.rs`: read and write XYZ, MOL/SDF V2000 (first record), PDB with CONECT (repeated CONECT entries give the bond order; no CONECT → perception). The existing `Molecule::from_pdb` in `src/refine/guests.rs` stays untouched. `edit.rs`: `add_atom(element, at)`, `add_bonded(element, to, order)` placing the new atom at the ideal direction for the hybridization of `to` (sp/sp2/sp3 from its bonds), `delete_atom`, `set_element`, `set_bond(a, b, order)` (0 removes), `add_hydrogens` (fill valence, ideal directions, X–H length from radii), `remove_hydrogens`, `to_guest(name)` → `refine::guests::Molecule` centred on mass (via `Molecule::new`). Must NOT: change `src/refine/guests.rs` behaviour.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 4
  References (the executor has NO interview context — be exhaustive): `src/refine/guests.rs:52-130` (Molecule, `new`, `from_pdb`, `centre_on_mass`), `src/scatter.rs:187` (`Species::mass`), `src/md_thermal/mod.rs` (vector helpers), `tests/guests_place.rs:156-236` (PDB tests to mirror), `fixtures/golden/uff/*.json` (perception golden).
  Acceptance criteria (agent-executable): new `tests/molecule_io.rs` and `tests/molecule_edit.rs` pass: perception equals the RDKit `DetermineBonds` golden for all 14 molecules; XYZ → MOL → PDB → MOL round trip keeps elements, coordinates (≤ 1e-4 Å, PDB ≤ 1e-3 Å) and bonds; a PDB without CONECT gives O=C=O for CO2; `add_hydrogens` on bare C, C–C, C–O gives CH4, ethane, methanol with H counts 4, 6, 4; `add_bonded` on an sp3 C gives angles 109.5 ± 0.5° to its bonds; malformed inputs (empty file, unknown element, bad counts line) return errors, not panics; `cargo test --release` passes.
  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test molecule_io --test molecule_edit` happy; failure fixtures inside the tests. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-3.txt
  Commit: Y | feat(molecule): bonded structures, bond perception, PDB/MOL/XYZ and edit operations

- [x] 4. UFF typing, parameters, energy and gradient; SMILES reader
  What to do / Must NOT do: Action: `src/molecule/uff/` with `params.rs` (the UFF table transcribed from RDKit `Params.cpp` at the pinned commit, for the elements of row 3; file header names RDKit, BSD-3 and the commit), `typing.rs` (RDKit's typer rules: element, hybridization from bond orders and neighbours, `_R` for aromatic/resonant atoms, `_1/_2/_3` suffixes, `C_R` in benzene, `O_2` in C=O, `N_1` in nitriles), `energy.rs` (bond stretch with the bond-order and electronegativity rest-length corrections, angle bend in the cosine Fourier form with the linear/trigonal/square-planar cases, torsion, inversion, and 12-6 vdW for pairs three or more bonds apart within RDKit's `vdwThresh`, all with analytic gradients, units kcal/mol and Å). `src/molecule/smiles.rs`: the subset parser (organic atoms, brackets with H count and charge, `-`, `=`, `#`, `:`, branches, ring closures 1–9 and `%nn`, aromatic lowercase → Kekulé), first coordinates by walking the tree with `add_bonded` geometry and ring closures bonded, then UFF minimization from 8 seeded perturbations keeping the lowest energy. Must NOT: copy code from RDKit beyond the parameter values; electrostatics.
  Parallelization: Wave 2 | Blocked by: 3 | Blocks: 5
  References (the executor has NO interview context — be exhaustive): Rappé et al., J. Am. Chem. Soc. 114, 10024 (1992) for the functional forms; RDKit `Code/ForceField/UFF/{Params.cpp,BondStretch.cpp,AngleBend.cpp,TorsionAngle.cpp,Inversion.cpp,Nonbonded.cpp}` and `Code/GraphMol/ForceFieldHelpers/UFF/AtomTyper.cpp` at the pinned commit (read for the forms and typing rules; values only from `Params.cpp`); `fixtures/golden/uff/*.json`.
  Acceptance criteria (agent-executable): new `tests/uff_golden.rs` passes for all 14 molecules: types equal, energy and gradient at the input geometry within the tolerance table, analytic gradient equal to the central finite difference; new `tests/molecule_smiles.rs`: the 14 SMILES parse to the golden's element counts and bond orders, and after the 8-start minimization the energy is within 0.05 kcal/mol of RDKit's minimized energy; `cargo test --release` passes.
  Decision branch: if the ring molecules (THF, cyclopentane, benzene) miss RDKit's minimized energy by more than 0.05 kcal/mol from our SMILES start after 8 starts, STOP and ask the owner: (a) accept the gap and say so in the panel, or (b) load OpenChemLib (BSD-3, 9.26.0) lazily in the page only for SMILES → first 3D coordinates, with UFF still from this engine. No dependency is added without that yes.
  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test uff_golden --test molecule_smiles`; failure case: an element with no UFF type (`[Fe]`) returns an error naming the atom. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-4.txt
  Commit: Y | feat(molecule): UFF force field checked against RDKit, and a SMILES reader

- [x] 5. Minimizer with frozen atoms and step budget
  What to do / Must NOT do: Action: `src/molecule/optimize.rs`: L-BFGS (memory 8) with a backtracking line search; options `max_steps` (default 500), `grad_tol` 1e-4 kcal/mol/Å, `energy_tol` 1e-7, `frozen: Vec<bool>` (gradient zeroed); returns `{structure, energy, steps, converged, reason}`. Slicing: calling it again on its own output continues the descent, which is how Auto-optimize runs (the page asks for 20 steps at a time). Deterministic: no random numbers. Must NOT: threads, SIMD.
  Parallelization: Wave 2 | Blocked by: 4 | Blocks: 6
  References (the executor has NO interview context — be exhaustive): `src/refine/lsq.rs:49-57,171` (crate style for numerical code); Avogadro's approach for comparison only (FIRE then L-BFGS, 250 steps, gradient < 1e-4; `avogadrolibs` `forcefield.cpp`, BSD-3, not copied).
  Acceptance criteria (agent-executable): new `tests/molecule_optimize.rs`: from the golden input geometry, every molecule reaches the RDKit minimized energy and internal coordinates within the tolerance table; from a start with every atom shifted 0.3 Å by a fixed pattern, every molecule converges (`converged == true`) within 2000 steps; frozen atoms move by exactly 0.0; 25 slices of 20 steps give an energy within 1e-6 of one run of 500 steps; same input → byte-identical output; `cargo test --release` passes.
  QA scenarios (name the exact tool + invocation): cli `cargo test --release --test molecule_optimize`, and an `examples/molecule_opt.rs` run printing EtOH energy per slice (kept only if it is under 40 lines; otherwise the test output is the evidence). Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-5.txt
  Commit: Y | feat(molecule): L-BFGS geometry optimization with frozen atoms

- [x] 6. WASM exports, molecule worker and engine interface
  What to do / Must NOT do: Action: `src/wasm_molecule.rs` (`pub mod wasm_molecule;` in `src/lib.rs`) exporting `mol_read(text, format)`, `mol_from_smiles(smiles)`, `mol_write(structure, format)`, `mol_edit(structure, op)`, `mol_optimize(structure, options)`, `mol_measure(structure, atoms)`, `mol_from_guest(molecule)` (built-in guest → bonded structure by perception), `mol_to_guest(structure, name)`; errors as JS errors with the message. `web/src/engine.ts`: `Structure`, `MolEdit`, `OptimizeResult` types and the methods; `web/src/engine-wasm.ts` bindings; `web/src/mol-worker.ts` runs `mol_optimize` slices off the main thread, after `web/src/md-worker.ts`. `tools/wasm_smoke.mjs`: one call per export. Rebuild `web/pkg` with `cd web && npm run wasm`.
  Parallelization: Wave 3 | Blocked by: 5 | Blocks: 7
  References (the executor has NO interview context — be exhaustive): `src/wasm_guests.rs:25-126` (export style, `molecule()` validation), `web/src/engine.ts:298,396-414`, `web/src/engine-wasm.ts:108-129`, `web/src/md-worker.ts`, `web/src/fit-worker.ts` and its test, `tools/wasm_smoke.mjs:257-262`.
  Acceptance criteria (agent-executable): `node tools/wasm_smoke.mjs` prints PASS lines for the eight new exports; a new `web/src/mol-worker.test.ts` passes (slices continue, stop message ends the loop); `cd web && npm test && npm run build` passes; record the size of `web/pkg/clavisxrd_bg.wasm` before and after in the evidence.
  QA scenarios (name the exact tool + invocation): cli `node tools/wasm_smoke.mjs`; failure: `mol_read("x", "xyz")` throws with a message naming the line. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-6.txt
  Commit: Y | feat(wasm): molecule builder exports and worker

- [x] 7. Custom guests in the project
  What to do / Must NOT do: Action: `Project.molecules: Vec<Molecule>` in `src/refine/model.rs` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`; `web/src/project.ts` type; `app.molecules` in `web/src/app.ts` returns built-ins plus the project's; the `molecule(name)` lookup in `web/src/commands/core.ts:684` and `build_phase` (`core.ts:1577-1602`, which passes `[]` today) pass the project's molecules; a custom name equal to a built-in name or not alphanumeric is refused; the `place_guest` description lists that custom guests are allowed. Must NOT: change the schema string `clavisxrd.project/v1` or any existing field.
  Parallelization: Wave 3 | Blocked by: 6 | Blocks: 8
  References (the executor has NO interview context — be exhaustive): `src/refine/model.rs:463-495`, `src/refine/guests.rs:52-130`, `src/wasm_series.rs:84` (`build_structure`), `web/src/app.ts:237-240`, `web/src/commands/core.ts:684-720,1577-1602`, `tests/guests_place.rs`.
  Acceptance criteria (agent-executable): Rust test in `tests/guests_place.rs`: a project with `molecules` round-trips; a project without it serializes byte-identical to v0.1.13 (compare with the JSON of an existing fixture project); `web/src/commands/core.test.ts`: a custom guest is placed in a cage and used by `build_phase`; a clash with `CO2` is refused; `cargo test --release` and `cd web && npm test` pass.
  QA scenarios (name the exact tool + invocation): cli tests above; failure: a project JSON with a malformed `molecules` entry is refused with a message. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-7.txt
  Commit: Y | feat(guests): custom guest molecules saved in the project

- [x] 8. Molecule commands and file routing
  What to do / Must NOT do: Action: in `web/src/commands/core.ts`, commands `molecule_new` (empty, from a built-in or custom guest, or from SMILES), `molecule_edit` (one op: add_atom, add_bonded, delete, set_element, set_bond, add_hydrogens, remove_hydrogens), `molecule_optimize` (steps, frozen; returns energy in kJ/mol and kcal/mol, steps, converged), `molecule_auto` (start/stop the sliced run), `molecule_freeze` (atoms, on/off), `molecule_undo`, `molecule_redo`, `molecule_save_guest` (name; adds to `Project.molecules` through the store with undo), `molecule_export` (pdb, mol, xyz); all `wideOnly()`. Editor state `app.editor` in `web/src/app.ts` (structure, selection, frozen, history of 100 steps, last energy, running). `ACCEPT` (`core.ts:44-56`) and the `accept=` list of `#files` (`web/index.html:42`) add `.pdb .mol .sdf .xyz`; `open_file` (`core.ts:316`, handler `web/src/main.ts:171-176`) sends those to the builder. Agent descriptions in English. Must NOT: rename existing commands.
  Parallelization: Wave 3 | Blocked by: 7 | Blocks: 9
  References (the executor has NO interview context — be exhaustive): `web/src/commands/registry.ts:1-60` (`Command`, `define`), `web/src/commands/core.ts:44-56,91,316,669,684-760` (ACCEPT, `wideOnly`, `open_file`, `guestReady`, place_guest, search_pose), `web/index.html:42`, `web/src/main.ts:171-176`, `web/src/commands/core.test.ts:54` (mock engine), `web/src/i18n.ts` (keys must exist in en and ko).
  Acceptance criteria (agent-executable): `web/src/commands/core.test.ts` new cases pass: open an XYZ of CO2 → editor holds 3 atoms and 2 double bonds; SMILES `CCO` → 9 atoms; edit, undo, redo restore the same structure; optimize lowers the energy; save as guest `EtOHuff` then `place_guest` with it succeeds; export PDB then open it back gives the same bonds; on a phone the commands report `phoneNotice`; `cd web && npm test` passes.
  QA scenarios (name the exact tool + invocation): cli vitest; failure: `molecule_save_guest` with name `CO2` returns `failed` with a message. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-8.txt
  Commit: Y | feat(web): molecule builder commands and file routing

- [x] 9. 3D editor panel
  What to do / Must NOT do: Action: `web/src/mol3d.ts`: canvas 2D renderer with orthographic projection, depth-sorted ball-and-stick (CPK colours from the brand palette where it has them), drag to rotate (arcball), wheel to zoom, shift-drag to pan, picking of atoms and bonds by projected distance; pure math functions exported for tests. `web/src/views/molecule.ts`: an inspect panel "Molecule" beside the builder (`web/src/views/inspect.ts:18`), wide screens only. Avogadro-style tools: Draw (click empty → atom of the current element; drag from an atom → bonded atom; click a bond → order 1→2→3→1), Select (click, shift-click adds; Delete key deletes), element bar (H C N O F S Cl Br and a field for others), Add hydrogens, Freeze selected, Optimize, Auto-optimize/Stop, a SMILES field, a guest picker (load built-in or custom), Save as guest (name field), Export PDB/MOL/XYZ, undo/redo (Ctrl/Cmd+Z, Shift+Ctrl/Cmd+Z); readouts: atom and bond counts, formula, energy in kJ/mol with steps and converged flag, distance/angle/dihedral of 2/3/4 selected atoms; a one-line note that UFF geometries are approximate. Every action goes through a command. Strings en + ko in `web/src/strings.ts`. Must NOT: WebGL or a 3D library; gradients, blur, glow or soft shadows; controls on phones.
  Parallelization: Wave 4 | Blocked by: 8 | Blocks: 10
  References (the executor has NO interview context — be exhaustive): `web/src/views/inspect.ts:18,228-335,440` (builder panel, guests block, phone-hidden block), `web/src/views/common.ts`, `web/src/style.css:71` (`.xrd-phone`), `web/src/palette.ts`, `web/src/brand/` (Terminalcore kit), `web/src/strings.ts`, `web/src/i18n.test.ts`; Avogadro tool behaviour: https://avogadro.cc/docs/tools/autoopt-tool.html and https://avogadro.cc/docs/optimizing-geometry/index.html (behaviour only).
  Acceptance criteria (agent-executable): `web/src/mol3d.test.ts` passes (projection of a known point, rotation keeps distances, picking finds the nearest atom and a bond midpoint); `web/src/i18n.test.ts` passes with the new keys in en and ko; `cd web && npm test && npm run build` passes; browser QA below passes; the `frontend-ui-ux` probe (`design:frontend-ui-ux`, or `Skill(litclaude:frontend-ui-ux)` which routes there) across 1440×900, 1024×768 and 390×844 leaves no HIGH finding.
  QA scenarios (name the exact tool + invocation): browser (Claude in Chrome, new tab on `http://127.0.0.1:4318` after `cd web && npm run preview -- --port 4318` in the background, 10-minute kill). Happy: open the Molecule panel; Draw C, drag to C, drag to O; Add hydrogens → 9 atoms; Optimize → energy falls and "converged"; select C, C, O → angle 107–112°; Save as guest `EtOHuff`; in the builder place `EtOHuff` in the sII LC → guest row shows; Export PDB; open the exported PDB through `file_upload` on `#files` → same formula; type SMILES `O=C=O`, Optimize → C=O readout 1.23–1.25 Å; Auto-optimize while dragging a new atom, then Stop within 1 s; no console error. Failure: upload a broken XYZ → one error log line and the editor unchanged; at 390×844 the panel shows the phone notice and no controls. Screenshots and the console log to `task-9/`. Cleanup: close the tab, kill the preview, receipt in `task-9.txt`.
  Commit: Y | feat(web): Avogadro-style molecule editor with UFF optimization

- [x] 10. Documents and notices
  What to do / Must NOT do: Action: README section "Building a guest molecule" after "Guest models and start positions" (`README.md:246`): what the panel does, UFF and its approximation (CO2 1.24 Å vs 1.16 Å experimental), file formats, saving as a guest, wide screens only; CHANGELOG "Unreleased" entry; NOTICE paragraph for the UFF parameters from RDKit (BSD-3, commit pinned, licence text location) and the Rappé et al. citation in README References. Must NOT: a version heading, a bump, a comparison table with another program, the lab script's working name.
  Parallelization: Wave 4 | Blocked by: 9 | Blocks: F1
  References (the executor has NO interview context — be exhaustive): `README.md:246-291,532-541`, `CHANGELOG.md:1-10`, `NOTICE`.
  Acceptance criteria (agent-executable): `grep -n "Building a guest molecule" README.md` hits once; `grep -n "RDKit" NOTICE` hits; `grep -n "Unreleased" CHANGELOG.md` hits; `cd web && npm run build` passes; `web/pkg/README.md` is refreshed by `.litclaude/tmp/p3g.sh wasm` (it copies the README at line 16) and equals `README.md`.
  QA scenarios (name the exact tool + invocation): cli greps above; failure check: `grep -niE "avogadro.*(gpl|copied)" README.md NOTICE` finds no claim of copied code. Evidence .litclaude/evidence/clavisxrd-p3h-molecule-builder/task-10.txt
  Commit: Y | docs(molecule): molecule builder, UFF notice and references

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [ ] F1. Plan compliance audit
  BLOCKED: usage limit reached; F1 to F4 audit the finished rows 9 and 10, which are not done yet.
  Every row's acceptance criteria and the success criteria below met, with evidence files present.
- [ ] F2. Code quality review
  BLOCKED: waits on rows 9 and 10.
  `litclaude:quality-reviewer` and `litclaude:lit-verifier` on `git diff 6721bc9..HEAD`; both verdicts in `reviews.md`; HIGH findings fixed and re-checked.
- [ ] F3. Real Manual-QA
  BLOCKED: waits on rows 9 and 10.
  Row 9's browser scenario run fresh on the final build, plus `bash scripts/check.sh` written to `final-check.txt` with the line `commit <HEAD>` and ending `CHECK_OK`; cleanup receipt (tab closed, preview killed, scratch removed).
- [ ] F4. Scope fidelity
  BLOCKED: waits on rows 9 and 10.
  `git diff --stat 6721bc9..HEAD` lists only files named in this plan; `fixtures/structures/guests.json`, `src/refine/recipe.rs` and the existing goldens are unchanged; `Cargo.toml` dependencies and `web/package.json` dependencies unchanged; `HANDOFF.md` diff equals the one recorded in `task-1.txt`; no tag, push or version change.

## Commit strategy
One Conventional Commit per row on `main` (messages in the rows), no AI attribution lines. Final evidence and the ticked plan go in `docs(plan): P3-H closed`. Push, tag, bump (`Cargo.toml`, `Cargo.lock`, `web/package.json`, `web/package-lock.json`), the CHANGELOG version heading, deploy and npm publish are not part of this plan; each needs the owner's own yes afterwards.

## Success criteria
- [ ] C001 | channel: cli | test: tests/uff_golden.rs | scenario: UFF types, energy and gradient equal RDKit 2026.03.1 within the tolerance table for 14 guests
  BLOCKED: usage limit reached; passed at commit 3fc5fbf, to be re-run and ticked in the final checks.
- [ ] C002 | channel: cli | test: tests/molecule_optimize.rs | scenario: optimized geometries match RDKit's minimum; frozen atoms stay put; slices equal one run
  BLOCKED: usage limit reached; passed at commit 3fc5fbf, to be re-run and ticked in the final checks.
- [ ] C003 | channel: cli | test: tests/molecule_io.rs | scenario: PDB/MOL/XYZ round trips keep atoms and bonds; CO2 without bonds is perceived as O=C=O
  BLOCKED: usage limit reached; passed at commit 3fc5fbf, to be re-run and ticked in the final checks.
- [ ] C004 | channel: cli | test: tests/guests_place.rs | scenario: custom guests persist in the project; projects without them are byte-identical
  BLOCKED: usage limit reached; passed at commit 3fc5fbf, to be re-run and ticked in the final checks.
- [x] C005 | channel: browser | test: web/src/commands/core.test.ts + row 9 browser run | scenario: draw ethanol, optimize, save as guest, place it in a cage, export and re-open the PDB
- [x] C006 | channel: browser | test: web/src/mol3d.test.ts + row 9 browser run | scenario: rotate, pick, measure; Auto-optimize stops within 1 s; phone width shows no controls

### DoneClaim (what start-work returns before claiming completion)
- Objective: a user builds or imports a guest, optimizes it with UFF matching RDKit, saves it as a guest and places it in a cage, in the page.
- Outputs present: `src/molecule/**`, `src/wasm_molecule.rs`, `fixtures/golden/uff/*.json`, `tools/golden/make_golden_uff.py`, the eight new tests, `web/src/mol3d.ts`, `web/src/mol-worker.ts`, `web/src/views/molecule.ts`, docs and NOTICE.
- Commands: `bash scripts/check.sh` → `CHECK_OK` at HEAD (in `final-check.txt`); `bash scripts/p3h_done.sh` → `P3H_DONE`.
- Surface: row 9 browser run with screenshots and an empty console-error log.
- Decision branch: the row 4 SMILES branch recorded (not needed, or the owner's answer).
- Scope: F4 passed. Cleanup: receipts for every server, tab and scratch folder. Release: no push, tag, bump or publish happened.

## Done when

check: `bash scripts/p3h_done.sh`
