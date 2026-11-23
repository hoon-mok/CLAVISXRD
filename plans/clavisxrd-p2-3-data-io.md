# clavisxrd-p2-3-data-io — Work Plan

## TL;DR (For humans)

**What you'll get:** The engine can now:
- turn a 2D detector image into a 1D pattern, using the GSAS-II calibration file and the lab's mask image;
- simulate and fit time-of-flight neutron patterns;
- read GSAS-II project files directly;
- export a project as a bundle with a ready-to-run GSAS-II script, which rebuilds the same project in GSAS-II.

It can also save structures, patterns and whole projects as CIF, CSV and project files. Each step is checked against GSAS-II. That includes the TBPB virtual-atom fit, which starts from an image.

**Why this approach:**
- GSAS-II project files can be read safely in the browser.
- Writing one directly would mean imitating Python's internal format and is easy to break. A bundle plus a GSAS-II script is reliable, and GSAS-II itself builds the file.
- No measured time-of-flight data exists locally, so that part is checked against GSAS-II's own simulation.

**What it will NOT do:** No new screens (plan 5), no MD (plan 4). No automatic spot masking: masks come from the lab's mask image and the thresholds in the calibration file.

**Effort:** XL
**Risk:** High — image geometry has many parameters, and the project file format is Python-specific. Answer keys from GSAS-II and a safe, allowlist-only file reader keep this in check.
**Decisions to sanity-check:**
- Pixel size comes from the lab's analysis settings (78.125 µm), not from GSAS-II's TIFF default.
- Time-of-flight is checked against simulated data only.

Your next move: after plan 2 finishes, type `/litclaude:start-work plans/clavisxrd-p2-3-data-io.md`. This is plan 3 of 5.

---

> TL;DR (machine): XL, High risk. TIFF + imctrl + bmp mask readers, GSAS-II image integration port, TBPB v2 image→fit golden, TOF (epsvoigt) simulate + fit with synthetic goldens, safe pickle .gpx reader → project JSON, export bundle with GSAS-II driver script, CIF/CSV/project-JSON exports, WASM APIs.

## Scope

Series: P2-1 done, P2-2 (Rietveld core) must be complete before this plan starts. Next come P2-4 MD and P2-5 workspace/release.

Owner decisions (2026-11-24, chat):
- TOF: "합성 골든으로 포함 (Recommended)".
- .gpx write: "번들 + 드라이버 스크립트 (Recommended)". Reading `.gpx` happens in the browser.
- Batch: "계획서 4개 + 단계마다 커밋 (Recommended)". Commit after completion, no push.

### Must have
1. **Binary input path:** WASM functions take `&[u8]`, and the web side uses `file.arrayBuffer()`.
2. **TIFF reader** (`src/io/tiff.rs`): baseline little- and big-endian; uncompressed strips or tiles; 8/16/32-bit unsigned, 32-bit signed and 32-bit float; tag 270 read. Anything else is a named error.
3. **`.imctrl` reader**: GSAS-II `LoadControls` keys (`GSASIIfiles.py:1015`), parsed as plain values with no eval. Pixel size and other missing keys come from a user value or the RA `analysis.json` (78.125 µm).
4. **`.bmp` mask reader**: 1/8/24-bit, with the polarity of the ACELAB `bmp_mask.py` convention (black = excluded; confirm by reading that file). Threshold masks are taken from `.imctrl`.
5. **Image integration** (`src/io/image.rs`), a port of `GSASIIimage.ImageIntegrate` (l.1715):
   - geometry from `GetTthAzmG` (l.894): distance, centre, tilt, rotation, DetDepth, det2theta;
   - polarisation divide and re-multiply (l.1427, l.1850, `GSASIIpwd.Polarization` l.224);
   - `Oblique` (l.1852);
   - 2θ binning into `outChannels` over `IOtth` and the azimuth range, as in `histogram2d.for`;
   - linear interpolation over empty bins (l.1831);
   - σ from counts × `esd_mul`.
6. **TOF neutron**: d ↔ TOF (`GSASIIlattice.py:1555,1584-1601`) and the back-to-back exponential ⊗ pseudo-Voigt profile (port of `epsvoigt.for` via `getEpsVoigt` `GSASIIpwd.py:1426`, widths l.928-945). TOF instprm keys (`Type:PNT`, difC/difA/difB, alpha, beta-0/1/q, sig-0/1/2/q, X/Y/Z, fltPath, 2-theta). TOF parameters plug into the P2-2 parameter model and refine.
7. **Safe `.gpx` reader** (`src/io/gpx.rs`):
   - pickle protocols 1 and 2;
   - only the globals in GSAS-II `_GPX_SAFE_GLOBALS` (`GSASIIfiles.py:2611-2630`): numpy `_reconstruct`/`scalar`/`ndarray`/`dtype`, `_codecs.encode`, numpy.ma `MaskedArray`/`_mareconstruct`, `G2VarObj`/`ExpressionObj`, `copy_reg._reconstructor`, `wx._core.Point`;
   - any other global is an error naming it, and nothing executes;
   - output: `clavisxrd.project/v1` with phases (cell, SG, atoms incl. pseudo types, Uij, RB), histograms (x, y, w), instrument, background, limits, refine flags, constraints and the last refinement result.
8. **Export bundle**: a zip (stored, no compression) with:
   - `phase_<n>.cif` (CIF writer with su);
   - `data_<n>.xye`, `inst_<n>.instprm`;
   - `project.json`;
   - `make_gpx.py`, a GSASIIscriptable driver that builds the `.gpx` with the same parameters, refine flags and constraints.
9. **Plain exports**: CIF (structure after fit, values with su), CSV (2θ or TOF, obs, calc, bkg, diff, σ) and project JSON. Project JSON round-trips losslessly.
10. **WASM APIs**: `parse_image`, `integrate_image`, `parse_imctrl`, `parse_gpx`, `export_bundle`, `export_cif`, `export_csv`, `project_to_json`/`project_from_json`, and the TOF simulate path in `simulate_structure`. The existing signatures are unchanged.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No UI (P2-5). No trajectories (P2-4).
- No direct `.gpx` writer.
- No auto pixel masking (`GeneratePixelMask`/`fmask`), and no port of `fmask.c` (unchecked AIRXD licence).
- No pickle opcode that can call arbitrary code: REDUCE and BUILD only for allowlisted globals.
- No measured lab images or patterns committed. Image goldens store GSAS-II-integrated 1D numbers derived from local files and skip when those are absent. Synthetic images (generated by the golden script) may be committed if ≤ 2 MB each.
- No writes in the read-only folders. Extract zips to the scratchpad.
- No change to existing goldens. No push, tag or version bump. No AI attribution.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD with `cargo test --release`, `tools/wasm_smoke.mjs` and vitest.
- **Golden source:** upstream GSAS-II 5.10.3 in `gsas2-golden` via `node .litclaude/tmp/sh.mjs g2.sh <script>`. The golden scripts are new: `make_golden_image.py`, `make_golden_tof.py`, `make_golden_gpx.py`, `check_bundle.py`.
- **Local-data rule:** the same as P2-2. Tests print `skipped: <path> not present` when RA or zip data is missing.
- **Manual-QA channel:** `cli` (Node smoke and bench), plus running the exported driver script in `gsas2-golden`.
- **Evidence:** `.litclaude/evidence/clavisxrd-p2-3-data-io/task-<N>.txt`.

## Execution strategy
### Parallel execution waves
- Wave 1: Todo 1 (TIFF, imctrl, bmp readers), Todo 4 (TOF), Todo 5 (pickle + gpx reader).
- Wave 2: Todo 2 (integration, after 1), Todo 6 (exports + bundle, after 5).
- Wave 3: Todo 3 (TBPB v2 image → fit golden, after 2 and P2-2), Todo 7 (WASM APIs + smoke + bench).
- Wave 4: Todo 8 (NOTICE, README, handoff).
- Final wave F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2 | 4,5 |
| 2 | 1 | 3,7 | 6 |
| 3 | 2, P2-2 | 7 | 6 |
| 4 | P2-2 | 7 | 1,5 |
| 5 | — | 6,7 | 1,4 |
| 6 | 5 | 7 | 2,3 |
| 7 | 2,3,4,6 | F1–F4 | 8 |
| 8 | 1–6 | F1–F4 | 7 |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [ ] 1. TIFF, .imctrl and .bmp mask readers
  What to do / Must NOT do:
  - `src/io/{mod,tiff,imctrl,bmpmask}.rs`. Read `GSASII_plugin/runtime/GSASII/acelab_plugin/bmp_mask.py` to fix the mask polarity, and record the rule in the code comment and NOTICE.
  - The golden script `make_golden_image.py` (part 1) dumps the pixel sums and spot pixels of each RA tif through GSAS-II `GetTifData` (`imports/G2img_1TIF.py:59`), and the parsed `.imctrl` dicts.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2
  References:
  - `G2/imports/G2img_1TIF.py:59,254-257,383-392`, `G2/GSASIIfiles.py:1015,1190`.
  - RA `_references/*/calibration/*.imctrl`, `*/raw_2D/*.tif`, `06_CH4_MCP_noIRF/calibration/{from_setupinfo.imctrl,mask.bmp}`, `01_CH4/2D/analysis.json`.
  Acceptance criteria: `cargo test --release io::`. Synthetic TIFFs (written in the test) in every supported type round-trip. With the RA data present, the pixel sums match GSAS-II exactly for integer types and to 1e-6 relative for float. `.imctrl` values match the dumped dicts. The bmp mask pixel count matches a Python count with the same rule.
  QA scenarios: happy tests; failure = a compressed TIFF returns `Err("TIFF compression <n> unsupported")`. Evidence task-1.txt.
  Commit: Y | feat(io): TIFF, image-control and mask readers

- [ ] 2. Image integration matched to GSAS-II
  What to do / Must NOT do:
  - Port the geometry, polarisation, oblique, binning and empty-bin interpolation from Must have 5.
  - Process in pixel blocks so a 2880² float image fits in browser memory (≤ 300 MB peak).
  - `make_golden_image.py` (part 2) runs `G2Image.Integrate` (`GSASIIscriptable.py:7030`) on the RA 01_CH4 and 06 tif files with their imctrl and the bmp mask, passed as a pixel mask array. It writes `fixtures/golden/image/<case>.csv` (2θ, I) and records the RA `2D/expected/pattern.npz` comparison for reference only.
  - Also a synthetic case: a 512² image generated from rings at known 2θ with tilt, committed.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 3,7
  References: `G2/GSASIIimage.py:894,1393,1427,1480,1525,1715,1831,1850-1852`, `G2/sources/histogram2d.for`, `G2/GSASIIpwd.py:117,224`.
  Acceptance criteria: `cargo test --release --test golden_image`. For the synthetic and RA cases, per-bin relative error ≤ 1e-3 where I ≥ 1e-3·Imax, and Rwp(rust, gsas) ≤ 0.5 %. A negative control without the tilt correction fails. `tools/image_bench.mjs` integrates a 2880² image in ≤ 15 s in release wasm.
  QA scenarios: happy test + bench; failure = the negative control. Evidence task-2.txt.
  Commit: Y | feat(io): 2D image integration matched to GSAS-II

- [ ] 3. TBPB v2: image → virtual-atom refinement golden
  What to do / Must NOT do:
  - Extend P2-2's `make_golden_refine.py` with `tbpb_v2`: from the zip's `v2_original_wavelength_image_virtual_atom/` take `TBPB_257_100k_15S_0067.tif`, `240327_6D.imctrl`, `240327_6D_image.instprm`, `mask.bmp` and `0.gpx` as the start model.
  - GSAS-II integrates and then refines with `hydrate_default` adapted to Pmma: per-cage equivalences from the structure and virtual atoms Wa/Me/Xc etc. as in the gpx.
  - The Rust test integrates with Todo 2, loads the start model and refines.
  - Record the lab `2.gpx` Rwp (from its `.lst`) for reference only.
  Parallelization: Wave 3 | Blocked by: 2, P2-2 | Blocks: 7
  References: `REF_Notion-extra/Semi-clathrate_Pmma_data.zip` listing (P2-2 grounding), `tests/refine_ra.rs`.
  Acceptance criteria: `cargo test --release --test refine_ra tbpb_v2`. Rwp within 0.3 pp of GSAS-II and θ within max(2σ, 0.02); it skips without the zip. If upstream GSAS-II cannot refine the start model (a missing plugin type), write `BLOCKED:` with the reason and keep the integration-only golden.
  QA scenarios: happy test; failure = the cation-removed negative control raises Rwp above 1 %. Evidence task-3.txt.
  Commit: Y | test(refine): TBPB virtual-atom image-to-fit golden

- [ ] 4. Time-of-flight neutron: simulate and refine
  What to do / Must NOT do:
  - Add `Instrument::Tof{…}` with the profile from Must have 6.
  - `make_golden_tof.py` simulates Ih and sI-CH4 with the GSAS-II default TOF instprm (`G2/defaultIparms.py:74-118`, one bank) and writes `fixtures/golden/tof/`, the same layout as `fixtures/golden/neutron/`.
  - A synthetic noisy TOF pattern is refined by P2-2 LM (difC, Zero, alpha, beta-0, sig-1, scale, background).
  - Add the LANL Fortran copyright line to NOTICE.
  Parallelization: Wave 1 | Blocked by: P2-2 | Blocks: 7
  References: `G2/GSASIIpwd.py:928-945,1426`, `G2/sources/pypowder.for:270`, `G2/sources/powsubs/epsvoigt.for`, `G2/sources/INCLDS/COPYRIGT.FOR`, `G2/GSASIIlattice.py:1555,1584-1601`.
  Acceptance criteria: `cargo test --release --test golden_tof`. Peak positions match to 1e-6 relative in TOF, |F|² to 1e-3, pattern Rwp ≤ 1 %, and the refinement recovers the truth within 3σ. A negative control using the CW profile on TOF data fails.
  QA scenarios: happy test; failure = an instprm missing `difC` returns `Err` naming it. Evidence task-4.txt.
  Commit: Y | feat(engine): time-of-flight neutron simulation and refinement

- [ ] 5. Safe pickle decoder and .gpx reader
  What to do / Must NOT do:
  - `src/io/pickle.rs` is a stack machine for protocols 0–2 with the allowlist from Must have 7. Numpy arrays are rebuilt from dtype, shape and bytes (latin-1 `_codecs.encode` strings).
  - `src/io/gpx.rs` maps the GSAS-II tree to `clavisxrd.project/v1`.
  - `make_golden_gpx.py` loads each test gpx in GSAS-II and dumps the same fields as JSON to `fixtures/golden/gpx/<case>.json`. Test gpx files: RA `structure/initial.gpx`, `1D/expected/final.gpx` (local), the zip's TBPB `0.gpx`/`2.gpx` and EtOH60 `LC_EtOH_OffCenter.gpx` (local), plus a synthetic gpx created by the script and committed.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 6,7
  References: `G2/GSASIIstrIO.py:62,839,874`, `G2/GSASIIscriptable.py:255,1009`, `G2/GSASIIfiles.py:2611-2630`.
  Acceptance criteria: `cargo test --release --test gpx_read`. Every field in the dump matches (floats to 1e-12). A pickle naming `os.system` or `builtins.eval` returns `Err("pickle global not allowed: …")`. A fuzz test with 1,000 random byte strings never panics.
  QA scenarios: happy test; failure = the malicious pickle. Evidence task-5.txt.
  Commit: Y | feat(io): safe GSAS-II project reader

- [ ] 6. Exports and the GSAS-II bundle
  What to do / Must NOT do:
  - A CIF writer (round-trips through `cif::parse_cif`), a CSV writer, project JSON serialise and parse, and `export_bundle` (a stored zip writer).
  - `make_gpx.py` template: GSASIIscriptable `G2Project(newgpx=…)`, `add_phase` per CIF, `add_powder_histogram` with the instprm, then background, limits, refine flags, constraints and rigid bodies.
  - `tools/golden/check_bundle.py` runs the driver in `gsas2-golden`, refines at `max cyc = 0` and compares GSAS-II's Rwp with CLAVISXRD's on the same project.
  Parallelization: Wave 2 | Blocked by: 5 | Blocks: 7
  References: `G2/GSASIIscriptable.py` (`add_phase`, `add_powder_histogram`, `set_refinements`, `add_EquivConstr`), `src/cif.rs`.
  Acceptance criteria: `cargo test --release io::export` covers round-trips. `node .litclaude/tmp/sh.mjs g2.sh check_bundle.py` prints `BUNDLE_OK <case> drwp=<x>` with |ΔRwp| ≤ 0.1 pp for `syn_si_ch4`, `ra01_ch4` (local) and a TOF case.
  QA scenarios: happy = check_bundle; failure = a bundle with a constraint on a missing parameter makes the driver exit non-zero with the name. Evidence task-6.txt.
  Commit: Y | feat(io): CIF, CSV, project JSON and GSAS-II export bundle

- [ ] 7. WASM I/O APIs, smoke and bench
  What to do / Must NOT do:
  - Exports from Must have 10.
  - Extend `tools/wasm_smoke.mjs`: integrate the synthetic image, parse the synthetic gpx, export and re-import project JSON, simulate TOF.
  - Rebuild `web/pkg`. The web UI is unchanged.
  Parallelization: Wave 3 | Blocked by: 2,3,4,6 | Blocks: F1–F4
  References: `src/wasm.rs`, `tools/wasm_smoke.mjs`.
  Acceptance criteria: smoke PASS for each new check and `bash scripts/check.sh` passes.
  QA scenarios: happy smoke; failure = a truncated TIFF gives a JS error naming the offset, with no abort. Evidence task-7.txt.
  Commit: Y | feat(wasm): image, gpx, TOF and export APIs

- [ ] 8. NOTICE, README and handoff
  What to do / Must NOT do: NOTICE gets GSAS-II image/TOF/gpx-derived lines, the LANL Fortran notice and the ACELAB bmp mask convention. README sections: images, TOF, gpx, exports. `HANDOFF.md` is updated.
  Parallelization: Wave 4 | Blocked by: 1–6 | Blocks: F1–F4
  References: `NOTICE`, `README.md`, `HANDOFF.md`.
  Acceptance criteria: `rg -c "ImageIntegrate|epsvoigt|Los Alamos|_GPX_SAFE_GLOBALS" NOTICE` ≥ 4.
  QA scenarios: grep. Evidence task-8.txt.
  Commit: Y | docs: data I/O notes, NOTICE and handoff

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [ ] F1. Plan compliance audit
  - Every Must-have item maps to a passing test in the evidence files.
  - The owner decisions are honoured: TOF is synthetic, and there is no direct gpx writer.
- [ ] F2. Code quality review
  - clippy is clean.
  - A `security-reviewer` subagent reviews the pickle decoder and approves.
  - A `code-reviewer` subagent reviews `src/io/`.
- [ ] F3. Real Manual-QA
  - Fresh `bash scripts/check.sh`, smoke, `image_bench.mjs` and `check_bundle.py`, saved to `final.txt`.
  - Scratch extractions are removed.
- [ ] F4. Scope fidelity
  - Changes stay in engine, tests, tools, fixtures, `web/pkg`, docs, plans and `.litclaude`.
  - No lab images or patterns in git, and no UI changes.

## Commit strategy
- **Commit:** pre-approved on 2026-11-24. Commit by meaning after `start-work complete`.
- **Push/tag/deploy:** never during P2-3.
- No AI attribution.
- **On resume:**
  - Re-read this plan.
  - Check `git status -sb` and `git log --oneline -3`. P2-2 must be committed; otherwise STOP with `BLOCKED: P2-2 not complete`.
  - Check the golden env.

## Success criteria
- [ ] C001 | channel: cli | test: io:: unit tests | scenario: TIFF/imctrl/bmp readers match GSAS-II reads
- [ ] C002 | channel: cli | test: tests/golden_image.rs + tools/image_bench.mjs | scenario: integration within 1e-3/bin, Rwp ≤ 0.5 %, ≤ 15 s
- [ ] C003 | channel: cli | test: refine_ra tbpb_v2 | scenario: TBPB virtual-atom fit from image matches GSAS-II
- [ ] C004 | channel: cli | test: tests/golden_tof.rs | scenario: TOF simulate + refine match GSAS-II synthetic goldens
- [ ] C005 | channel: cli | test: tests/gpx_read.rs | scenario: gpx fields match; disallowed globals refused; fuzz no panic
- [ ] C006 | channel: cli | test: check_bundle.py | scenario: exported driver rebuilds the project in GSAS-II, ΔRwp ≤ 0.1 pp
- [ ] C007 | channel: cli | test: tools/wasm_smoke.mjs | scenario: new I/O exports PASS

## Done when

check: `bash scripts/check.sh`

## DoneClaim
start-work may claim done only when:
- C001–C007 pass on fresh runs, with evidence saved;
- the security review approves the pickle decoder;
- no lab data is committed;
- `web/pkg` is rebuilt;
- scratch extractions are removed.
