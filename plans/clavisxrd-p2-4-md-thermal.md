# clavisxrd-p2-4-md-thermal — Work Plan

Scope roots: /Users/woojin/Desktop/02_Areas/01_Codes_automation/02_CLAVISCAGE (read)

## TL;DR (For humans)

**What you'll get:**
- The app reads GROMACS trajectories (.trr, .xtc and multi-frame .gro) straight from large files, a few frames at a time, so 300 MB files work.
- From the trajectory it works out how much each atom site vibrates, a thermal parameter per site, using the lab's method. That table can be held fixed in a fit.
- It also builds a diffraction pattern averaged over the MD frames and compares it with the measured pattern.

All of this is checked against the lab's EtOH60 results.

**Why this approach:** The file readers come from your own ClavisCage code, plus the open-source Mol* reader for .xtc. The analysis (drift removal, site tracking, cage assignment) is new, because ClavisCage has none. The lab's averaged-pattern score blends MD guests into a fixed host model, so the plan supports that mode as well as a whole-box average.

**What it will NOT do:** No new screens (plan 5). No TRACE or GRADE code.

**Effort:** Large
**Risk:** High — big files, a box that changes size every frame, and a multi-step lab method. Each step is checked against the lab's own numbers.
**Decisions to sanity-check:**
- The thermal-parameter answer key is the lab's EtOH60 table, matched within 0.002 Å² or 5 %.
- The averaged-pattern score has two checks. The first starts from the lab's own sampled geometry and must match closely. The second starts from the raw trajectories and must land within 0.3 percentage points.

Your next move: after plan 3 finishes, type `/litclaude:start-work plans/clavisxrd-p2-4-md-thermal.md`. This is plan 4 of 5.

---

> TL;DR (machine): Large, High risk. Rust TRR/XTC/multi-frame GRO readers with byte-range frame index and per-frame 9-value box, .tpr topology, water/guest classification, drift removal + site tracking + cage/axis assignment → per-site Uij/Uiso, |<F>|² (whole-box and guest-on-host), "fix Uiso from MD" in the fit, worker file slicing; EtOH60 goldens.

## Scope

Series: P2-1 done. P2-2 (fit) and P2-3 (gpx reader, exports) must be complete. Next is P2-5.

Owner decisions:
- 2026-11-23: owner-authored ClavisCage code may be ported into Apache-2.0 CLAVISXRD. TRACE/GRADE-derived files and the F4 reference are excluded.
- 2026-11-24: batch with commit after each plan, no push.

### Must have
1. **Trajectory readers** (`src/traj/{trr,xtc,gro,index}.rs`), working on byte slices:
   - TRR: float and double, with precision taken from the header (`boxSize/9`).
   - XTC: a port of the Mol* 5.9.0 XTC decompression (`molstar/lib/commonjs/mol-io/reader/xtc/parser.js`, MIT, "Adapted from NGL"). Keep the MIT notice.
   - Multi-frame `.gro`: extend `src/gro.rs`.
   - A byte-range frame index (`index_trr`, `index_xtc`), so a worker can read any frame with `File.slice`.
   - Every frame keeps the full 3×3 box. The ClavisCage diagonal-only bug (`gromacsDecoder.ts:444-452`, `groParser.ts:140-145`) is fixed, not ported.
2. **Topology:** atom, residue and molecule ids from `.gro` (first frame or a companion file), and from `.tpr` via a port of `tprTopology.ts`.
3. **Classification:** water, guest, ion and other. Ported from ClavisCage `parser.rs:291-372`, `residues/classification.ts` and `guests/guestMolecules.ts`. It covers the EtOH60 names: water O `O`, virtual site `M`, EtOH `UNK`, CO₂ `Cc`/`Oc`.
4. **Per-site Uij/Uiso (method A)**, as in `MD_Uiso_screening.md` steps 1-4:
   - frame range and stride;
   - PBC unwrapping per molecule;
   - box-wide translational drift removed via the water-O framework mean;
   - cage centres from the space group of a reference structure (CIF or gpx) after aligning its origin on the water framework, each tracked as the mean of its 20 nearest water O;
   - guest assignment to the nearest cage by its anchor atom;
   - linear-guest axis snapping to the equivalent axes;
   - Uij = covariance about the site+axis mean, Uiso = trace/3, B = 8π²U;
   - replicate averaging weighted by frame count.
   - Output is a table: site, cage type, element, Uiso, Uij, N.
   - An optional Einstein note (U·coth form) appears as text only, with no automatic correction.
5. **|⟨F⟩|² (method B):**
   - (i) whole-box P1 complex average over frames, as a pattern;
   - (ii) guest-on-host: the averaged guest F, from guest atoms in their cage frames, added to the host F of a reference model (gpx/CIF), then pushed through the P2-2 forward model (profile, background, scale from the reference) to give Rwp against the measured data.
   - Bragg intensity uses |⟨F⟩|², never ⟨|F|²⟩.
6. **"Fix Uiso from MD":** apply the method-A table to a P2-2 project by mapping sites (by cage type, element and site label) and hold those Uiso. Refine the rest.
7. **Worker streaming:** `web/src/traj-worker.ts`:
   - index the files, then decode chosen frames from `File.slice` chunks (≤ 64 MB resident);
   - several replicate files merged;
   - progress messages and cancel.
   - Exposed through new WASM exports (`traj_index`, `traj_frames`, `md_uiso`, `md_average_f`, `apply_md_uiso`). The existing `parse_md`/`simulate_md` keep their signatures.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No UI beyond the worker module (P2-5).
- No port of `frontend/src/lib/trajectory/analysis.ts`, `session.ts` or any TRACE/GRADE/F4-derived file.
- No writes in `../02_CLAVISCAGE/` (read only).
- No raw trajectories committed (the 296 MB TRR files stay in the zip; extract to the scratchpad and skip when absent). Small synthetic trajectories (≤ 1 MB) and the ClavisCage test fixture `native_pair.xtc` (owner's, with provenance) may be committed.
- No change to existing goldens. No push, tag or version bump. No AI attribution.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD with `cargo test --release`, vitest for the worker protocol, and `tools/wasm_smoke.mjs`.
- **Golden source (EtOH60, from `REF_Notion-extra/MD+XRD.zip`, extracted to the scratchpad):**
  - `collaboration/2_Uiso_screening/MD_Uiso_screening.md` table: SC CO₂ C 0.026 / O 0.058 Å², LC CO₂ C 0.072 / O 0.099 Å², LC EtOH 0.0487 Å² raw;
  - `collaboration/1_Center_off_guest_refine/MD_XRD_EtOH60/results/md_structure_factor_average/summary.json` ensemble Rwp 3.109692869 % (full, 3–26.9976°) and 1.368787677 % (weak, 3–9.35°), with `reflection_structure_factors.csv` and `md_sampled_lc_geometry.npz`;
  - trajectories `MD_XRD_EtOH60_raw_trajectories/MD/Ethanol_SC_0.7{,_2,_3}/…/prod.{trr,tpr,gro}` and `finalbox.gro`;
  - reference model `MD_XRD_EtOH60/reference/LC_EtOH_OffCenter.gpx`, read with the P2-3 gpx reader;
  - `2_Uiso_screening/offcenter_MD.gpx` + `.lst` for the fixed-Uiso fit Rwp.
- **Golden script:** `tools/golden/make_golden_md_thermal.py` reads the zip, converts the npz and csv into JSON fixtures under `fixtures/golden/md_thermal/` (derived numbers only), and records the Rwp values.
- **Manual-QA channel:** `cli`. `tools/traj_bench.mjs` indexes and decodes the real TRR in Node wasm.
- **Evidence:** `.litclaude/evidence/clavisxrd-p2-4-md-thermal/task-<N>.txt`.

## Execution strategy
### Parallel execution waves
- Wave 1: Todo 1 (TRR + index), Todo 2 (XTC port), Todo 3 (topology + classification).
- Wave 2: Todo 4 (method A Uij/Uiso), Todo 5 (method B |⟨F⟩|²).
- Wave 3: Todo 6 (fix Uiso from MD), Todo 7 (worker + WASM + bench).
- Wave 4: Todo 8 (NOTICE, README, handoff).
- Final wave F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 4,5,7 | 2,3 |
| 2 | — | 7 | 1,3 |
| 3 | — | 4,5 | 1,2 |
| 4 | 1,3 | 6,7 | 5 |
| 5 | 1,3, P2-2, P2-3 | 7 | 4 |
| 6 | 4, P2-2 | 7 | — |
| 7 | 1,2,4,5,6 | F1–F4 | 8 |
| 8 | 1–6 | F1–F4 | 7 |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. TRR reader, frame index and multi-frame GRO with full boxes
  What to do / Must NOT do:
  - `src/traj/trr.rs` is ported from ClavisCage `frontend/src/lib/trajectory/decoder/gromacsDecoder.ts` (666 lines, owner's code) for header parsing, `indexTrrFrames` and frame decode, keeping all 9 box values.
  - `Frame { step, time, box: [[f64;3];3], x: Vec<[f32;3]> }`.
  - A TRR writer for tests only (`#[cfg(test)]`).
  - `.gro` multi-frame frames get the 3×3 box too.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 4,5,7
  References: `../02_CLAVISCAGE/web-app/frontend/src/lib/trajectory/decoder/gromacsDecoder.ts:65,265,386-393,444-452,484,505`; `src/gro.rs:16-19,37-64,120,214`.
  Acceptance criteria: `cargo test --release traj::trr`. A synthetic TRR (float and double, NPT boxes varying per frame) round-trips exactly, and the frame index offsets equal the writer's. With the zip present, frame 0 and frame 1600 of `prod.trr` decode, with the box matching `gmx dump`-equivalent values from the golden script (MDAnalysis-free: the script uses its own struct reader) to 1e-6 nm.
  QA scenarios: happy tests; failure = a truncated TRR indexes the complete frames and reports the cut. Evidence task-1.txt.
  Commit: Y | feat(traj): TRR reader, frame index and full triclinic boxes

- [x] 2. XTC decompression port
  What to do / Must NOT do:
  - Port the Mol* XTC parser to `src/traj/xtc.rs`, with the MIT notice in the file header and in NOTICE.
  - Copy `frontend/tests/fixtures/gromacs/native_pair.xtc` (with its paired reference, if any) into `fixtures/md/` with a provenance line.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 7
  References: `../02_CLAVISCAGE/web-app/frontend/node_modules/molstar/lib/commonjs/mol-io/reader/xtc/parser.js` (358 lines), `molstar/LICENSE`; `gromacsDecoder.ts:119`.
  Acceptance criteria: `cargo test --release traj::xtc`. The fixture decodes to the coordinates of its paired reference (or of Mol*'s output dumped by a Node script run against ClavisCage's node_modules, read only) within the XTC precision.
  QA scenarios: happy test; failure = a corrupted magic number returns `Err`. Evidence task-2.txt.
  Commit: Y | feat(traj): XTC reader ported from Mol* (MIT)

- [x] 3. Topology (.gro, .tpr) and water/guest classification
  What to do / Must NOT do:
  - Port `tprTopology.ts` (261 lines), `parser.rs:291-372` (owner's GPL header; the owner relicensed it on 2026-11-23, recorded in NOTICE), `residues/classification.ts` and `guests/guestMolecules.ts`.
  - The output is per-atom: element, residue, molecule, class.
  - Must NOT port the `mic_centroid` orthorhombic shortcut. Use the full-box minimum image.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 4,5
  References: ClavisCage `wasm-engine/src/parser.rs:291-372`, `frontend/src/lib/trajectory/decoder/tprTopology.ts`, `frontend/src/app/lib/residues/classification.ts`, `frontend/src/app/lib/guests/guestMolecules.ts`.
  Acceptance criteria: `cargo test --release traj::topo`. EtOH60 `prod.gro` gives 1242 waters (with M sites dropped from scattering), 103 CO₂ and 97 EtOH. `prod.tpr` gives the same atom order and names. The existing `.gro` fixtures still classify.
  QA scenarios: happy test; failure = an unknown residue is reported by name, not dropped. Evidence task-3.txt.
  Commit: Y | feat(traj): topology and water/guest classification

- [x] 4. Per-site Uij/Uiso from trajectories (method A)
  What to do / Must NOT do: Implement Must have 4 in `src/md_thermal/uiso.rs`, using `finalbox.gro` for alignment and Pm-3n cage centres from the reference gpx (54 SC, 162 LC in the 3×3×3 box). Run 400–2000 ps at 1 ps (1601 frames) × 3 replicates.
  Parallelization: Wave 2 | Blocked by: 1,3 | Blocks: 6,7
  References: `collaboration/2_Uiso_screening/MD_Uiso_screening.md` (steps 1-4), `.litclaude/litresearch/md-pxrd-thermal/synthesis.md` (Uij definition, Wyckoff symmetrisation).
  Acceptance criteria: `cargo test --release --test md_uiso -- --nocapture` (skips without the zip). Each table value matches the lab's within max(0.002 Å², 5 %). A synthetic harmonic-oscillator trajectory with known U recovers U to 1 %. A negative control without drift removal fails the synthetic check.
  QA scenarios: happy test; failure = the negative control. Evidence task-4.txt.
  Commit: Y | feat(md): per-site Uij and Uiso from trajectories

- [x] 5. Frame-averaged structure factor |⟨F⟩|² (method B)
  What to do / Must NOT do:
  - `src/md_thermal/average_f.rs` covers modes (i) and (ii).
  - Golden level 1: start from `md_sampled_lc_geometry.npz` (converted to JSON by the golden script) and the reference gpx. The per-reflection |⟨F⟩|² must match `reflection_structure_factors.csv` and the Rwp must match `summary.json`.
  - Golden level 2: start from the raw TRRs at a 10 ps stride (161 frames × 3).
  Parallelization: Wave 2 | Blocked by: 1,3, P2-2, P2-3 | Blocks: 7
  References: `MD_XRD_EtOH60/results/md_structure_factor_average/average_md_structure_factors.py` (lines 24-70, 171-215, read only, for the method), `summary.json`, `profiles.csv`.
  Acceptance criteria: `cargo test --release --test md_average_f -- --nocapture`.
  - Level 1: |⟨F⟩|² rel ≤ 1e-3 and Rwp within 0.05 pp of 3.10969 % and 1.36879 %.
  - Level 2: within 0.3 pp.
  - Mode (i) on a synthetic static box equals the single-frame pattern exactly.
  QA scenarios: happy test; failure = using ⟨|F|²⟩ instead of |⟨F⟩|² changes the weak-range Rwp by > 0.05 pp (asserted). Evidence task-5.txt.
  Commit: Y | feat(md): frame-averaged structure factors

- [x] 6. Fix Uiso from MD in the fit
  What to do / Must NOT do: `apply_md_uiso(project, table)` maps and holds the values. Refine the EtOH60 offcenter model from the gpx with MD Uiso fixed.
  Parallelization: Wave 3 | Blocked by: 4, P2-2 | Blocks: 7
  References: `2_Uiso_screening/offcenter_MD.gpx`, `.lst`, P2-2 `refine::recipe`.
  Acceptance criteria: `cargo test --release --test md_fixed_uiso`. Rwp within 0.3 pp of the `.lst` final Rwp. Unmapped sites are listed in a warning and nothing is guessed.
  QA scenarios: happy test; failure = a table for a different framework returns `Err`. Evidence task-6.txt.
  Commit: Y | feat(md): hold Uiso from MD in refinements

- [x] 7. Trajectory worker, WASM exports and benchmark
  What to do / Must NOT do:
  - `web/src/traj-worker.ts` holds the protocol (index → frames → results, with progress and cancel) and a vitest test with a synthetic TRR Blob.
  - WASM exports from Must have 7.
  - `tools/traj_bench.mjs` indexes the 296 MB TRR and computes method A on one replicate.
  - Rebuild `web/pkg`.
  Parallelization: Wave 3 | Blocked by: 1,2,4,5,6 | Blocks: F1–F4
  References: `web/src/md-worker.ts`, `src/wasm.rs`, `tools/md_bench.mjs`.
  Acceptance criteria: vitest passes. Smoke PASS for `traj_index`/`md_uiso` on the synthetic TRR. The bench indexes 296 MB in ≤ 10 s with ≤ 64 MB of file data resident, and method A for 1601 frames runs in ≤ 120 s (recorded). `bash scripts/check.sh` passes.
  QA scenarios: happy bench; failure = cancel mid-run returns within 1 s. Evidence task-7.txt.
  Commit: Y | feat(wasm): trajectory worker and MD thermal APIs

- [x] 8. NOTICE, README and handoff
  What to do / Must NOT do:
  - NOTICE: the Mol* MIT notice, the ClavisCage owner-provenance and relicence line, and the method citations (Hinuma 2025, Wych 2019 from the synthesis).
  - A README section "MD thermal link" with the goldens table.
  - `HANDOFF.md` is updated.
  Parallelization: Wave 4 | Blocked by: 1–6 | Blocks: F1–F4
  References: `NOTICE`, `README.md`, `HANDOFF.md`.
  Acceptance criteria: `rg -c "Mol\*|ClavisCage|NGL" NOTICE` ≥ 3.
  QA scenarios: grep. Evidence task-8.txt.
  Commit: Y | docs: MD thermal notes, NOTICE and handoff

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  - Must-have → test map.
  - The owner's licence decision is honoured: no TRACE/GRADE/F4 code (`rg -i "trace|grade" src/traj src/md_thermal` shows no ported code).
- [x] F2. Code quality review
  - clippy is clean.
  - A `code-reviewer` subagent reviews `src/traj` and `src/md_thermal`.
- [x] F3. Real Manual-QA
  - Fresh check.sh, smoke and traj_bench, saved to `final.txt`.
  - Scratch extractions are removed.
- [x] F4. Scope fidelity
  - No UI beyond the worker, no raw trajectories in git, and `../02_CLAVISCAGE` is untouched (`git -C ../02_CLAVISCAGE status` unchanged).

## Commit strategy
- **Commit:** pre-approved on 2026-11-24. Commit by meaning after `start-work complete`.
- **Push/tag/deploy:** never during P2-4.
- No AI attribution.
- **On resume:**
  - Re-read this plan.
  - P2-3 must be committed; otherwise STOP with `BLOCKED: P2-3 not complete`.
  - Check the golden env.

## Success criteria
- [x] C001 | channel: cli | test: traj::trr, traj::xtc | scenario: TRR/XTC/GRO frames with full boxes decode exactly
- [x] C002 | channel: cli | test: traj::topo | scenario: EtOH60 classification counts
- [x] C003 | channel: cli | test: tests/md_uiso.rs | scenario: Uiso table within max(0.002 Å², 5 %) of the lab table
- [x] C004 | channel: cli | test: tests/md_average_f.rs | scenario: |<F>|² Rwp within 0.05 pp (level 1) and 0.3 pp (level 2)
- [x] C005 | channel: cli | test: tests/md_fixed_uiso.rs | scenario: fixed-Uiso fit within 0.3 pp of the lab .lst
- [x] C006 | channel: cli | test: traj-worker vitest + tools/traj_bench.mjs | scenario: 296 MB TRR indexed ≤ 10 s, ≤ 64 MB resident

## Done when

check: `bash scripts/check.sh`

## DoneClaim
start-work may claim done only when:
- C001–C006 pass on fresh runs, with evidence saved;
- no GPL third-party code is ported;
- no raw trajectories are committed;
- `web/pkg` is rebuilt;
- scratch extractions are removed.
