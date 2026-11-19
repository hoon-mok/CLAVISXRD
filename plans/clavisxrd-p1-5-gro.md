# clavisxrd-p1-5-gro — Work Plan

## TL;DR (For humans)

**What you'll get:** You can drop a GROMACS `.gro` file from an MD simulation onto the CLAVISXRD page. It computes that structure's PXRD pattern in the browser and overlays it on the sI/sII/sH/Ih references and on measured data, so you can see by diffraction whether a simulated hydrate is sI, sII or something else. The pattern matches GSAS-II run on the same structure.

**Why this approach:** The MD box is treated as one big crystal unit cell (a "P1 supercell"). That reuses the engine already verified against GSAS-II and can be checked against GSAS-II again directly. Hydrogens are included by default, since they are in the MD file, and can be switched off.

**What it will NOT do:** No Debye-equation scattering for amorphous or interface systems. No averaging over trajectory frames, and no `.xtc`/`.trr` trajectories. No fitting.

**Effort:** Medium
**Risk:** Medium — calculation time grows with atoms × reflections, so large boxes need a measured limit and possibly a background worker.
**Decisions to sanity-check:**
- Hydrogens on by default, with an "O only" switch.
- No extra thermal smearing for a snapshot (Uiso 0 by default, adjustable).
- One frame at a time.

Your next move: approve with `go`, or ask for changes. Full execution detail follows below.

---

> TL;DR (machine): Medium, Medium risk — `.gro` reader (rectangular + triclinic box, element mapping, virtual sites dropped), P1-supercell Bragg pattern through the existing engine, GSAS-II golden on GenIce supercells incl. guests, internal-consistency test (CIF vs expanded supercell), WASM API, web upload with frame picker and H toggle, measured performance gate, browser QA.

Scope roots: /Users/woojin/Desktop/02_Areas/01_Codes_automation/02_CLAVISCAGE/web-app (read)
Scope roots: /Users/woojin/anaconda3/envs (read)

Interpretation note: the owner wrote "P2.5"; no P2.5 exists in HANDOFF staging. This plan is **P1.5** (`.gro` input), which the owner scheduled to start right after P1 (2026-11-19). Licence: Apache-2.0 (owner decision 2026-11-19).

## Scope
### Must have
- `src/gro.rs`: read one frame of a GROMACS `.gro` (fixed columns: resnr 0–5, resname 5–10, atom name 10–15, atom nr 15–20, x/y/z nm from col 20, 8 chars each; velocities ignored). Count frames. Box line with 3 values (rectangular) or 9 values (`v1x v2y v3z v1y v1z v2x v2z v3x v3y`), converted to Å cell vectors and `Cell::from_vectors`. Fractional coordinates from the inverse box matrix, wrapped into [0,1).
- Element mapping from atom name (and residue name as tie-break): drop virtual sites (`MW*`, `M`, `LP*`, `EP*`, `VS*`, `DUM*`, names starting `M` in water residues); first one or two letters → element among those `scatter.rs` supports (H, C, N, O, Ar, Kr, Xe); case-insensitive; `OW/OICE/O*` → O, `HW*/HICE*/H*` → H, `C*` → C, `XE`→Xe, `KR`→Kr, `AR`→Ar, `N*`→N. Unknown names are an error that lists the distinct unmapped names (no silent drop).
- Build a P1 `Structure` (op `x,y,z`, occupancy 1, Uiso from the request, default 0) and run the existing pipeline (`reflections::generate`, `sf`, `pattern::simulate`).
- Option `include_h` (default true).
- WASM API:
  - `parse_md(text) -> MdInfo{frames, atoms_per_frame, element_counts, box (a,b,c,α,β,γ), dropped_virtual}`
  - `simulate_md(text, frame, MdRequest{SimRequest fields + include_h + uiso}) -> SimResult` (same shape as references)
  - Limits: `MAX_MD_ATOMS` (measured, see todo 4) and a work bound `atoms × reflections`, with a clear error that suggests a lower 2θ max.
- Golden vs GSAS-II 5.10.3 (`gsas2-golden` env) for P1 supercells written from `.gro` files by `tools/golden/gro_to_cif.py`, using the same element mapping:
  - (a) GenIce sI 2×2×2 empty: ClavisCage benchmark `sI_222.gro`.
  - (b) GenIce sI 2×2×2 with CH₄ in all cages, generated with GenIce2 2.2.13.1 in a temporary venv.
  - Both at Cu Kα1, 2θ 5–60°, Uiso 0.01.
- Internal consistency: `sI-CH4` reference CIF expanded to a 2×2×2 P1 supercell (with its fractional occupancies) gives the same pattern as the symmetric calculation with the cell doubled (Rwp ≤ 1e-6 %).
- Web: an "MD structure (.gro)" file input.
  - Shows atoms, elements, box and frame count.
  - Frame picker (default 0), "include H" checkbox and a Uiso input.
  - The MD curve joins the plot as a fifth series with its own lattice slider, ticks only for reflections with I/Imax ≥ 1e-3, and the shared zero shift, wavelength and axis.
  - Errors (unknown atom names, too large) appear in the existing banner.
- Fixtures: copy into `fixtures/md/` the ClavisCage benchmark `.gro` files `sI_222`, `sII_222`, `sH_222` (triclinic) and `Ih_332`, plus `222_S1_inputH2O.gro` (TIP4P with `MW4` virtual sites), with a `PROVENANCE.md`. GenIce outputs are MIT-tool output; the MD frame is the authors' own. Add the generated `sI_CH4_222.gro`.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No Debye scattering equation, no PDF, no diffuse scattering.
- No multi-frame averaging, no `.xtc`/`.trr`/`.tpr`/`.pdb` input.
- No fitting or automatic phase ID score.
- No changes to the four bundled references or to the P1 golden fixtures. Existing tests must stay green unchanged.
- No ClavisCage code beyond what this plan names. The `.gro` column layout is a public GROMACS format, and the reader is written fresh. If any ClavisCage function is copied, it carries a provenance line, as `cell.rs` does, since the same authors relicense it.
- No writes in `02_CLAVISCAGE/` (read only) or `2026-11-08_PXRD-GSAS-EXPANSION/`.
- No server, no network code; CSP unchanged except `worker-src 'self'` if todo 4 adds a worker.
- No commit or push without the owner's OK at the end (the remote exists: `wjgoarxiv/CLAVISXRD`, private).

## Current evidence (read 2026-11-19)
- The engine already accepts any `Structure`. `reflections::generate` (src/reflections.rs:22) merges Laue equivalents from the structure's ops; for P1 only the Friedel pair, giving multiplicity 2. `sf::UnitCell::from_structure` (src/sf.rs:36) averages over op images, which is trivial for P1. `pattern::simulate` (src/pattern.rs:105) validates inputs. `cell::Cell::from_vectors` (src/cell.rs:20) builds triclinic cells.
- ClavisCage fixtures in `02_CLAVISCAGE/web-app/wasm-engine/tests/fixtures/`:
  - `benchmark/` (GenIce2 2.2.13.1, MIT, seed 1000, TIP3P, ideal crystals; `PROVENANCE.md`):
    - sI_222: 1104 atoms, a 2.4007 nm cubic
    - sII_222: 3264 atoms
    - sH_222: 9-value hexagonal box
    - Ih_332: orthorhombic
  - `crystals/222_S1_inputH2O.gro`: 1472 atoms, residue `H2O`, names `OICE1 HICE2 HICE3 MW4`, so 368 virtual sites.
  - `crystals/444_S1.gro`: 11776 atoms, a 4.812 nm. This is the large-box stress input.
  - None of these files hold guests, which is why todo 2 generates one with GenIce.
- The ClavisCage `.gro` box rule is documented in `parser.rs:11-20,153-161`: 9 values in order `[v1x, v2y, v3z, v1y, v1z, v2x, v2z, v3x, v3y]`.
- Size estimate (to be measured in todo 4):
  - sI_222 at Cu 5–60°: about 7k reflections × 1104 atoms ≈ 8e6 terms.
  - 444_S1 at 5–80°: about 130k × 8832 atoms ≈ 1.2e9 terms, likely seconds in WASM.
- Toolchain: cargo 1.96, wasm-pack 0.15, node 22, `gsas2-golden` env (GSAS-II 5.10.3), `uv` for the temporary GenIce venv.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Rust `cargo test` (unit + `tests/golden_md.rs`); Vitest for page helpers.
- Manual-QA channel: browser (Claude in Chrome on this Mac) for the page; cli for engine and fixtures.
- Evidence: `.litclaude/evidence/clavisxrd-p1-5-gro/task-<N>.<ext>`, ledger `.litclaude/evidence/clavisxrd-p1-5-gro/ledger.md` (one line per finished todo: id, command, result, artifact).

## Bootstrap and PIN
- PIN on start and on every resume:
  - `git status --short` (clean at 1cf54b3 or later)
  - `git log --oneline -1`
  - `conda env list | grep gsas2-golden`
  - `cargo test` green before any change, as the baseline
  - the evidence ledger
- Native goal tools are not exposed; the start-work Stop continuation and the ledger carry the run.
- Commit/push boundary: none during the run. Suggested messages are listed per todo, and the owner is asked at the end.
- TDD loop per todo: `PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.

## Execution strategy
### Parallel execution waves
- Wave 1: todo 1 (reader) and todo 2 (fixtures + GSAS-II golden) in parallel. They share only the element-mapping table, which is fixed in this plan.
- Wave 2: todo 3 (engine path + golden + consistency), then todo 4 (performance gate + WASM API).
- Wave 3: todo 5 (web), then todo 6 (docs).
- Final: F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 3 | 2 |
| 2 | — | 3 | 1 |
| 3 | 1, 2 | 4 | — |
| 4 | 3 | 5 | — |
| 5 | 4 | 6 | — |
| 6 | 5 | F1–F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. `.gro` reader with box, frames and element mapping
  What to do / Must NOT do: Add `src/gro.rs` with:
  - `count_frames(text)`.
  - `read_frame(text, idx) -> Result<MdFrame{atoms: Vec<(Element, [f64;3] frac)>, cell: Cell, dropped_virtual: usize, names: BTreeMap<name, element>}>`.
  - `element_for(atom_name, residue_name) -> Result<Option<&'static str>, String>`: `None` means a virtual site.
  - nm → Å (×10). Fractional coordinates via the inverse of the box matrix, wrapped with `rem_euclid(1.0)`.

  Errors (each `Err`, never a panic):
  - truncated file, bad atom count, unparsable coordinate or box
  - box with 1, 2 or 4–8 values
  - non-positive box length
  - frame index out of range
  - unknown atom names; the error message lists them

  Copy fixtures into `fixtures/md/` with `PROVENANCE.md` (source path, GenIce command, licence note): `sI_222.gro`, `sII_222.gro`, `sH_222.gro`, `Ih_332.gro`, `222_S1_inputH2O.gro`. Leave `444_S1.gro` in ClavisCage; todo 4 reads it from there for the stress test only. Must NOT add element types that `scatter.rs` lacks.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 3
  References (the executor has NO interview context — be exhaustive): GROMACS `.gro` format (fixed columns, as above); ClavisCage `web-app/wasm-engine/src/parser.rs:11-20,153-161,182-290` (box order, frame splitting) and `tests/fixtures/benchmark/PROVENANCE.md`; CLAVISXRD `src/cell.rs:20` (`from_vectors`), `src/scatter.rs` (supported elements), `src/cif.rs:11-30` (`Site`/`Structure`).
  Acceptance criteria (agent-executable): `cargo test gro::` passes, covering:
  - sI_222: 1104 atoms, O 368 and H 736, a = b = c = 24.0070 Å, α = β = γ = 90°
  - sH_222: γ = 120° ± 1e-6, with the 9-value box read
  - 222_S1_inputH2O: 1104 atoms kept, `dropped_virtual` = 368
  - a two-frame synthetic text: `count_frames` = 2, frame 1 read
  - an unknown name `QQ1` fails with an error naming `QQ1`
  - a truncated file and a 5-value box both return `Err`

  `cargo clippy --all-targets -- -D warnings` is clean.
  QA scenarios (name the exact tool + invocation): cli `cargo test gro:: -- --nocapture` prints the per-fixture element counts and cell. Evidence `.litclaude/evidence/clavisxrd-p1-5-gro/task-1.txt`.
  Commit: N | feat(md): GROMACS .gro reader with triclinic boxes and element mapping

- [x] 2. GenIce CH₄ supercell and GSAS-II golden for P1 supercells
  What to do / Must NOT do: Generate the guest-bearing fixture.
  - Create a temporary venv in the scratchpad: `uv venv`, then `uv pip install genice2==2.2.13.1`.
  - Run `genice2 CS1 --rep 2 2 2 --seed 1000 --format gromacs --water tip3p -g 12=me -g 14=me`, using GenIce's united-atom or all-atom methane option; if `me` is united-atom, use the all-atom variant so C and H appear. Write `fixtures/md/sI_CH4_222.gro`.
  - Record the command and version in `fixtures/md/PROVENANCE.md`, then delete the venv.

  Write `tools/golden/gro_to_cif.py`. It reads a `.gro` frame with the same column rules and element table as todo 1, and writes a P1 CIF with all sites at occupancy 1 and Uiso given.

  Extend `tools/golden/make_golden.py`, or add `make_golden_md.py`, to build GSAS-II projects for:
  - `md-sI_222` (empty)
  - `md-sI_CH4_222` (guests)

  Settings: Cu Kα1 `instrument_cu1.instprm`, 2θ 5–60° step 0.01°, Uiso 0.01 on every atom, scale 1, zero background. This matches the P1 golden settings except the range.

  Outputs:
  - `fixtures/golden/md-<case>_refl.csv`, keeping only reflections with I/Imax ≥ 1e-4 so the files stay small
  - `fixtures/golden/md-<case>_pattern.csv`
  - an `md_cases` section in `manifest.json` (sha256 of `.gro` and CIF, atom counts per element)

  `check_fixtures.py` must accept the new cases. Must NOT change the 9 P1 golden files: verify their sha256 before and after.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 3
  References (the executor has NO interview context — be exhaustive): `tools/golden/make_golden.py` (P1 golden builder; reuse its project setup and CSV writers), `tools/golden/check_fixtures.py`, `tools/golden/env.md`, `.litclaude/tmp/g2py.sh` pattern for running in `gsas2-golden`; GenIce2 docs (`genice2 --help`, guest option `-g CAGE=GUEST`); ClavisCage `benchmark/PROVENANCE.md` (same version and seed).
  Acceptance criteria (agent-executable):
  - `python3 tools/golden/check_fixtures.py` prints `FIXTURES_OK 11`.
  - Running the md golden twice gives byte-identical CSVs.
  - The 9 P1 fixtures' sha256 are unchanged.
  - `sI_CH4_222.gro` has C 46 and H 736 + 184 (water H plus methane H, all-atom), or the counts the united-atom fallback documents.
  QA scenarios (name the exact tool + invocation): cli `.litclaude/tmp/g2py.sh make_golden_md.py && python3 tools/golden/check_fixtures.py`. Negative check: delete one md CSV in a scratch copy and confirm the checker exits non-zero. Evidence `task-2.txt`.
  Commit: N | test(golden): GSAS-II golden for GenIce sI supercells with and without CH4

- [x] 3. MD path through the engine, golden and consistency tests
  What to do / Must NOT do: Add `md::structure_from_frame(frame, include_h, uiso) -> Structure`: P1 op, one `Site` per atom, occupancy 1, label `<El><n>`. Simulate through the unchanged `pattern::simulate`.

  Add `tests/golden_md.rs`, comparing against the todo 2 fixtures:
  - hkl/mult/d identical for reflections in the golden list (I/Imax ≥ 1e-4); every engine reflection above that floor is present in the golden list
  - |F|² relative error ≤ 1e-3
  - Rwp ≤ 1 %

  Internal-consistency test: expand `fixtures/structures/sI-CH4.cif` through its ops into a 2×2×2 P1 supercell, keeping occupancies and Uiso. The supercell pattern must equal the symmetric pattern with lattice scale 2, at Rwp ≤ 1e-6 % over 5–60°, Cu Kα1. This shows the P1 path loses nothing.

  `include_h = false` must remove every H site and change the pattern; assert Rwp between the two > 0.1 %.
  Must NOT change `sf.rs`/`pattern.rs` behaviour for the bundled references: P1 golden tests stay green unchanged.
  Parallelization: Wave 2 | Blocked by: 1, 2 | Blocks: 4
  References (the executor has NO interview context — be exhaustive): `src/pattern.rs:105` (`simulate`), `src/reflections.rs:22`, `src/sf.rs:36,63`, `tests/golden.rs` (P1 golden test helpers `rwp`, `sf_errors`, `refl_hkl_mult_d`), `tests/common/mod.rs`.
  Acceptance criteria (agent-executable): `cargo test` passes: all P1 tests plus `golden_md` (2 cases) and `md::` unit tests. Print max |F|² error and Rwp per case.
  QA scenarios (name the exact tool + invocation): cli `cargo test --test golden_md -- --nocapture`. Failure branch: if the hkl sets differ, check whether GSAS-II lists Friedel pairs separately in P1, and compare after merging. Record which rule applied. Evidence `task-3.txt`.
  Commit: N | feat(md): P1-supercell Bragg pattern from MD frames, matched to GSAS-II

- [x] 4. Performance gate and WASM API
  What to do / Must NOT do: Measure the release WASM in Node (`tools/md_bench.mjs`): `simulate_md` time for `sI_222`, `sII_222`, `sH_222` and ClavisCage `444_S1.gro` (read in place), at Cu 5–60° and 5–80°, with a 10-step lattice-slider sweep. Record the times.

  Decision branch:
  - **Slider step ≤ 150 ms for sII_222 at 5–80°:** keep the plain path.
  - **Slider step above 150 ms:** add a cache inside `md.rs`. Precompute per element the geometric sum S_e(hkl) = Σ exp(2πi h·x) once per (frame, include_h). A lattice-scale, λ or Uiso change then only re-weights by f_e(s)·T(s). Keep the P1 golden and `golden_md` green.

  Separately, if one full `simulate_md` call on 444_S1 at 5–80° exceeds 1 s, run MD simulation in a Web Worker (todo 5) and add `worker-src 'self'` to the CSP.

  Set `MAX_MD_ATOMS` and the work bound so the measured worst allowed case stays under 5 s. Return `Err` with a "lower 2θ max" hint above it.

  Exports:
  - `parse_md(text) -> MdInfo`
  - `simulate_md(text, frame, request) -> SimResult`

  The request carries `include_h` (default true) and `uiso` (default 0, range 0–0.1 Å²) plus the existing fields. Extend `tools/wasm_smoke.mjs` with a `parse_md`/`simulate_md` happy path and one `Err` (unknown atom name).
  Parallelization: Wave 2 | Blocked by: 3 | Blocks: 5
  References (the executor has NO interview context — be exhaustive): `src/wasm.rs:39-190` (`SimRequest`, limits, exports), `tools/wasm_smoke.mjs`, `web/src/main.ts` (`simulateCached`).
  Acceptance criteria (agent-executable):
  - `wasm-pack build --target web --release --out-dir web/pkg` exits 0.
  - `node tools/wasm_smoke.mjs` prints `OK 4 references` and `OK md`.
  - `node tools/md_bench.mjs` writes the timing table to evidence.
  - `cargo test wasm::` covers `MdRequest` defaults and limits.
  QA scenarios (name the exact tool + invocation): cli `node tools/md_bench.mjs | tee .litclaude/evidence/clavisxrd-p1-5-gro/task-4-bench.txt`. Negative check: an over-limit request returns an Err that mentions 2θ max. Evidence `task-4.txt`.
  Commit: N | feat(wasm): parse_md and simulate_md with measured size limits

- [x] 5. Web: MD upload, frame picker, H toggle, overlay
  What to do / Must NOT do: Add a "MD structure (.gro)" section with:
  - a file input with drag and drop, read with FileReader only
  - an info line: atoms, element counts, box, frames, dropped virtual sites
  - a frame `<select>`, an "include H" checkbox (default on), a Uiso number input (0–0.1, default 0) and a lattice slider (0.97–1.03)

  The MD curve is a fifth series with a dashed style and its own colour (contrast ≥ 3:1 on both themes). It is scaled for display like the references. Its ticks are drawn only for reflections with I/Imax ≥ 1e-3.

  Behaviour:
  - Results are cached per (text hash, frame, include_h, uiso, scale, zero, λ, range).
  - Use the Web Worker if todo 4 decided so, with the UI showing "computing…".
  - Errors go to the existing banner.
  - Clearing or replacing the file removes the series.

  Add Vitest tests for:
  - MD request mapping (defaults, include_h, uiso clamp)
  - the tick filter

  Must NOT change reference behaviour or the experimental reader.
  Parallelization: Wave 3 | Blocked by: 4 | Blocks: 6
  References (the executor has NO interview context — be exhaustive): `web/src/main.ts` (render, `simulateCached`, tick band, `__clavisxrd` debug hook), `web/src/physics.ts`, `web/index.html` (CSP, sections), `web/src/style.css`, `.litclaude/evidence/clavisxrd-p1/design-probe-8.md` (probe method).
  Acceptance criteria (agent-executable): `cd web && npm ci && npm test && npm run build` exits 0. The new Vitest cases pass. The design probe has no HIGH: 390, 768 and 1280 px with an MD file loaded, dark and light, contrast measured, keyboard reaches the new controls.
  QA scenarios (name the exact tool + invocation): browser (Claude in Chrome on this Mac; `vite preview --host 127.0.0.1 --port 4317 --strictPort`):
  1. Load `fixtures/md/sII_222.gro` and enable the sII-THF reference. Set the MD lattice slider to (reference a / MD a); the slider shows the ratio. Check via `javascript_tool` that the top 5 MD ticks coincide with sII reference ticks within 0.02°.
  2. Load `sI_CH4_222.gro` with the experimental CH₄ example `06_CH4_MCP_noIRF/raw_1D_Cuka/local_XY_original_sigma.xye`. Screenshot the overlay.
  3. Toggle "include H" and confirm the curve changes.
  4. Load `222_S1_inputH2O.gro` and confirm the info line shows "368 virtual sites dropped".
  5. Load a `.gro` with an unknown name and confirm the banner names it.
  6. Read the network log: 127.0.0.1 only.

  Cleanup: close the tab, stop preview, record `CLEANUP port 4317 free`. Evidence `task-5-*.jpg`, `task-5-network.txt`, `design-probe-5.md`.
  Commit: N | feat(web): MD .gro overlay with frame picker and hydrogen toggle

- [x] 6. README, NOTICE, HANDOFF
  What to do / Must NOT do:
  - README: an "MD structures" section covering the P1 supercell method, the H default and toggle, the Uiso default and why (a snapshot already holds displacements), limits, the golden table for the 2 MD cases and the consistency result, and fixture provenance.
  - NOTICE: GenIce2 (MIT) as the generator of fixture structures; ClavisCage fixtures by the same authors.
  - HANDOFF: status P1.5 done locally; Debye, frame averaging and trajectories stay open.

  `git status` shows only the paths this plan creates or changes. Must NOT commit.
  Parallelization: Wave 3 | Blocked by: 5 | Blocks: F1–F4
  References (the executor has NO interview context — be exhaustive): `README.md`, `NOTICE`, `HANDOFF.md`, todo 3 and 4 evidence.
  Acceptance criteria (agent-executable): README has the MD section and a table with both Rwp values. `grep -c GenIce NOTICE` ≥ 1. HANDOFF status updated. `git status --short` lists only expected paths.
  QA scenarios (name the exact tool + invocation): cli `git status --short` and `git diff --stat`. Evidence `task-6.txt`.
  Commit: N | docs: MD (.gro) input in README, NOTICE and handoff

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  `litclaude:lit-verifier` checks every todo's acceptance criteria and C001–C005 against the evidence. Artifact `F1.md`, ending `VERDICT: APPROVE|REJECT`.
- [x] F2. Code quality review
  Run fresh: `cargo clippy --all-targets -- -D warnings`, `cargo test`, wasm build and smoke, `cd web && npm test && npm run build`. Then run `litclaude:quality-reviewer` on all new and changed files. Artifact `F2.md`, with no open HIGH.
- [x] F3. Real Manual-QA
  Re-run todo 5's browser scenarios fresh, plus the P1 THF scenario as a regression check. Artifact `F3.md`, with screenshots, network log and cleanup receipt.
- [x] F4. Scope fidelity
  Confirm: no Debye/PDF code, no trajectory formats, no fitting, P1 golden files unchanged (sha256), nothing written in `02_CLAVISCAGE/` or the GSAS-II assets folder, no commit. Artifact `F4.md`.

## Commit strategy
No commit or push is approved for this run. Each todo lists a suggested Conventional Commit message. At the end, show `git status --short` and the messages and ask the owner. The remote `origin` (`wjgoarxiv/CLAVISXRD`, private) exists; push only after the owner's OK. No AI attribution in messages.

## Success criteria
- [x] C001 | channel: cli | test: src/gro.rs tests | scenario: rectangular, triclinic and TIP4P (virtual-site) `.gro` files read with correct cell and element counts; malformed input → Err
- [x] C002 | channel: cli | test: tests/golden_md.rs | scenario: GenIce sI 2×2×2 with and without CH₄ match GSAS-II (hkl/mult/d identical above floor, |F|² ≤ 1e-3, Rwp ≤ 1 %)
- [x] C003 | channel: cli | test: tests/golden_md.rs consistency | scenario: sI-CH4 CIF expanded to a P1 supercell equals the symmetric pattern (Rwp ≤ 1e-6 %)
- [x] C004 | channel: cli | test: tools/md_bench.mjs | scenario: measured times recorded; limits enforce ≤ 5 s worst case with a clear Err beyond
- [x] C005 | channel: browser | test: F3 | scenario: sII_222 MD ticks coincide with sII reference ticks after lattice ratio; H toggle changes curve; virtual sites reported; unknown name error; network 127.0.0.1 only

## Done when
- All todos and F1–F4 are ticked, with evidence in `.litclaude/evidence/clavisxrd-p1-5-gro/`.
- C001–C005 pass, and the P1 tests and golden files are unchanged.
- The owner has been shown the suggested commit messages and asked about commit and push.

check: `cargo test && cd web && npm test && npm run build`
