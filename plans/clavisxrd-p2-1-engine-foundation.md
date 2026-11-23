# clavisxrd-p2-1-engine-foundation — Work Plan

## TL;DR (For humans)

**What you'll get:** The engine learns to read almost any crystal structure file and to calculate its powder pattern correctly. That covers every element and ion, the lab's six virtual atoms, atoms that vibrate unevenly in different directions, and neutron as well as X-ray beams. Semiclathrate (TBAB, TBPB) and dry-ice reference structures come with it. Every new calculation is checked against GSAS-II.

**Why this approach:** The fitting engine in the next plan is built on top of this calculation, so it has to be proven right first. All tables are generated from GSAS-II's own data rather than typed by hand.

**What it will NOT do:** No fitting yet, no new screens, no trajectory files, no image files, no release.

**Effort:** Large
**Risk:** Medium — wide data tables and the CIF format's many variants. Golden tests keep this in check.
**Decisions to sanity-check:**
- Which semiclathrate CIFs may ship publicly. The lab's TBPB single-crystal CIF needs your yes.
- Atoms in a CIF that list no displacement value default to zero, with a visible warning.

Your next move: answer the approval question below. This is plan 1 of 5 for v0.1.0; the other four are written after this one passes.

---

> TL;DR (machine): Large, Medium risk. Generated space-group/scattering/neutron/pseudo-atom tables, Uij, full CIF reader, neutron CW, semiclathrate + dry-ice references, WASM structure API. All golden-tested against GSAS-II 5.10.3.

## Scope

Series context, from the spec `.litclaude/deep-interview/clavisxrd-v2-spec.md`. Release v0.1.0 ships once, after all five plans pass:
- **P2-1 (this plan):** engine foundation.
- **P2-2:** Rietveld core. Profile derivatives, background, LM least squares, constraints, rigid bodies, occupancy ± σ, regenerated GSAS-II goldens.
- **P2-3:** data I/O. 2D image integration, TOF, .gpx read plus export bundle with a GSAS-II driver script, project JSON.
- **P2-4:** MD. .trr/.xtc/.gro reader ported from ClavisCage, alignment, per-site Uiso, |<F>|² averaging, EtOH60 golden.
- **P2-5:** 3-panel workspace UI, command layer, agent bridge, then the v0.1.0 deploy.

### Must have
1. Generated Rust data tables (script → `src/data/*.rs`, like `scatter_data.rs`):
   - Space groups: every standard H-M symbol GSAS-II's `GSASIIspc.SpcGroup` accepts, plus alternate settings and origin choices it accepts. Each entry has the operator list and the centring.
   - X-ray f0: 4-Gaussian coefficients for all `atmdata.XrayFF` entries (elements and ions).
   - f′/f″: orbital data for all elements in `Xsect.dat`.
   - Neutron coherent scattering lengths: `atmdata.AtmBlens`, natural element and isotopes, with the 'BW-LS' resonant entries flagged as unsupported.
   - The six ACELAB pseudo atoms: Wa, Gb, Xa, Xb, Xc, Me.
2. One species model (`scatter.rs`) that resolves:
   - element, ion (`O2-`, `Br1-`, `Br-`), isotope (`D`, `2H`, `13C`) and pseudo atom;
   - from a CIF `_atom_site_type_symbol`, else from the label.
   - Pseudo atoms carry their valid range s ≤ 0.40 Å⁻¹ and produce a warning when the pattern goes beyond it.
3. Anisotropic displacement (Uij) in the structure factor, using the GSAS-II convention. Uiso stays the default.
4. A CIF reader that handles:
   - semicolon text fields;
   - multiple data blocks, either a block chosen by name or the first block that has atoms;
   - an H-M or Hall symbol when no operator loop exists, via the generated table;
   - the `_atom_site_aniso_*` loop and `B_iso`/`U_iso` aliases;
   - su suffixes such as `0.123(4)`;
   - a missing occupancy (taken as 1);
   - a missing displacement (taken as 0, with a warning carried in the parsed result).
5. Neutron constant-wavelength patterns: scattering length in place of f0, no anomalous term, and the neutron polarisation rule as in GSAS-II.
6. Built-in references added: TBAB tetragonal (COD 1512260), dry ice CO2 (Pa-3, from COD), and TBPB·38H2O Pmma. TBPB is gated by Todo 6. Each is golden-tested against a GSAS-II simulation.
7. WASM API:
   - `parse_structure(cif_text, block?)` returns cell, space group, atom table, warnings and a handle.
   - `simulate_structure(handle, req)` takes the radiation (`xray` | `neutron`), the instrument (polariz, U V W, X Y, SH/L, zero) and the wavelength pairs.
   - `list_references` includes the new references.
   - The existing `simulate` and `simulate_md` keep their signatures.
8. `scripts/check.sh` runs `cargo test --release`, `python3 tools/golden/check_fixtures.py`, then `cd web && npm test && npm run build`. `expdata::tests::reads_ra_examples` skips with a message when its git-ignored folder is absent.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No refinement, derivatives or least squares (P2-2). No TOF, images or .gpx (P2-3). No trajectory reading (P2-4). No UI redesign (P2-5).
- No change to existing golden tolerances. No regeneration of existing fixtures unless a task says so and the diff is explained.
- No writes in `../02_CLAVISCAGE/`, `2026-11-08_PXRD-GSAS-EXPANSION/`, `REF_Mok-Clathriet/` or `REF_Notion-extra/` (read only).
- No ClathRiet code. No GPL code. No CIF with a non-redistributable licence committed to the repo.
- No version bump, tag, commit or push without the owner's explicit yes. No AI attribution in commits.
- No hand-typed coefficient tables. Every table comes from a generator script reading GSAS-II 5.10.3 data.
- `HANDOFF.md` and `.gitignore` are already modified. Preserve both changes; do not normalise them.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD. Write the failing Rust test (golden or unit) before the implementation. Framework: `cargo test` (tests/*.rs + unit tests), vitest for web, `tools/wasm_smoke.mjs` for the WASM API.
- **Golden source:** GSAS-II 5.10.3 at git `e75dbcf` in conda env `gsas2-golden`, source in `tools/golden/.gsas2-src/GSAS-II-main/`. Driven with `conda run -n gsas2-golden python tools/golden/<script>.py` (see `tools/golden/env.md`, `g2env.py`).
- **Manual-QA channel:** `cli`. This plan has no user-facing UI change. The WASM API is exercised through `node tools/wasm_smoke.mjs` against the rebuilt `web/pkg`.
- **Evidence:** `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-<N>.txt`, holding the command output with the PASS/FAIL line.

## Execution strategy
### Parallel execution waves
- **Wave 1:** Todo 1 (generated tables) and Todo 8 (check script, expdata skip, NOTICE skeleton). These are independent.
- **Wave 2** (after 1): Todo 2 (species model), Todo 3 (Uij), Todo 4 (CIF reader). Todos 3 and 4 both touch `cif::Site`. Land Todo 4's `Site` field additions first, or serialise 3 after 4 if they conflict.
- **Wave 3** (after 2, 3 and 4): Todo 5 (neutron), Todo 6 (new references).
- **Wave 4** (after 5 and 6): Todo 7 (WASM API + smoke + `web/pkg` rebuild).
- Then the final wave, F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 2,3,4,5,6 | 8 |
| 2 | 1 | 5,6,7 | 3,4 |
| 3 | 1 | 6,7 | 2,4 (shared `Site` struct: coordinate) |
| 4 | 1, 2 (type symbols with charges) | 6,7 | 3 |
| 5 | 2 | 7 | 6 |
| 6 | 2,3,4 | 7 | 5 |
| 7 | 5,6 | F1–F4 | — |
| 8 | — (NOTICE lines: after 1–7) | F1–F4 | 1 |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Generate space-group, scattering, neutron and pseudo-atom tables from GSAS-II
  Done 2026-11-24 with `tools/golden/gen_tables.py`, which replaces `gen_scatter_data.py`. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-1.txt`. Deviations, all recorded here:
  - `spacegroups.rs` stores numeric operators (rotation plus translation in 24ths) instead of `x,y,z` strings. `SpaceGroupData::full_ops()` expands them, and the symbol lookup goes through an alias table.
  - The table has 576 settings, covering all 230 IT numbers.
  - Neutron b is kept in the GSAS-II unit, 1e-12 cm, rather than fm.
  - Pseudo-atom f′/f″ is set to 0. Neither GSAS-II nor the ACELAB plugin has Xsect data for them, so 0 keeps parity with GSAS-II. Todo 2 applies this.
  What to do / Must NOT do:
  - Extend `tools/golden/gen_scatter_data.py`, or add `tools/golden/gen_tables.py`, run under `gsas2-golden`. It writes:
    - `src/data/spacegroups.rs`: for each H-M symbol accepted by `GSASIIspc.SpcGroup`, the operators expanded with the lattice centring and the inversion, as rational `x,y,z` strings parsable by `symmetry::SymOp::parse`, plus the GSAS-II `SGLaue` and `SGSys`. Cover the 230 standard settings plus the alternate settings and origin choices GSAS-II lists.
    - `src/data/scatter_data.rs`, regenerated for all `atmdata.XrayFF` keys including ions, and for f′/f″ orbitals of all elements in `Xsect.dat`.
    - `src/data/neutron_data.rs`, from `atmdata.AtmBlens`: natural element and isotopes, real b in fm, plus a resonant flag.
    - `src/data/pseudo_data.rs`, for Wa, Gb, Xa, Xb, Xc and Me:
      - X-ray f0 coefficients copied from the ACELAB `install_acelab_plugin.py` table (~L485). That file is read-only data; Wa must match `REF_Notion-extra/README_pseudo_molecule.md`, A=(1.2834,5.5480,9.9007,0.0016), B=(39.4745,12.9327,0.3921,234.6536), C=-6.7345.
      - Z.
      - The summed f′/f″ of the constituent atoms (for example Wa = O + 2H), computed at run time from the element orbitals, not stored.
      - Neutron b as the sum of the constituents' b. ACELAB stores 0; document the deviation in NOTICE.
  - Emit a `fixtures/golden/tables_manifest.json` with sha256 of each generated file and spot values for the tests.
  - Must NOT edit generated files by hand.
  - Must NOT drop the existing seven elements' exact values (the regression in `tests/golden.rs::scatter`).
  Parallelization: Wave 1 | Blocked by: — | Blocks: 2,3,4,5,6
  References:
  - `tools/golden/gen_scatter_data.py`, `src/data/scatter_data.rs`, `src/data/mod.rs`, `src/scatter.rs:24-60`.
  - GSAS-II: `GSASII/atmdata.py` (XrayFF, AtmBlens ~l.1184), `GSASII/GSASIIspc.py:SpcGroup`, `GSASII/GSASIIElem.py:GetBLtable l.134, getBLvalues l.163`.
  - Pseudo-atom source: `2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation/GSASII_plugin/source_reference/install_acelab_plugin.py:485-510`, `REF_Notion-extra/README_pseudo_molecule.md`.
  Acceptance criteria:
  - `cargo test --release tables` passes. The new `tests/tables.rs` asserts that:
    - every manifest spot value matches to 1e-6;
    - `spacegroups` holds at least 230 distinct standard symbols;
    - Pmma, P-4, Pa-3, Pm-3n, Fd-3m, P6/mmm and P6_3/mmc expand to the operator counts GSAS-II reports (`SGOps` × centring × inversion). The generator stores those counts as spot values in `tables_manifest.json`.
    - Wa f0(0) is 9.9992 ± 1e-3 and f0(s=0.20) is 6.58404 ± 1e-4.
  - The existing `tests/golden.rs` still passes unchanged.
  QA scenarios:
  - **Happy:** `cargo test --release --test tables -- --nocapture` prints the counts, and `python3 tools/golden/check_fixtures.py` exits 0.
  - **Failure:** temporarily flip one coefficient in a scratch copy (never commit it); the test fails naming that symbol.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-1.txt`
  Commit: N (ask first) | feat(engine): generated space-group, scattering, neutron and pseudo-atom tables

- [x] 2. Species model: element, ion, isotope and pseudo-atom resolution
  Done 2026-11-24. `scatter::Species` is in place and `sf::UnitCell` uses it; `element()` is kept for the MD path. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-2.txt`.
  What to do / Must NOT do:
  - Replace `scatter::element(symbol)` with a `Species` resolver that keeps `element()` as a thin wrapper so existing callers compile.
  - Resolution order:
    1. exact pseudo type (case-sensitive `Wa`, `Gb`, `Xa`, `Xb`, `Xc`, `Me`);
    2. ion (`O2-`, `O-2`, `Br1-`, `Br-`) to the XrayFF ion key, falling back to the neutral atom with a warning;
    3. isotope (`D`, `2H`, `13C`) for neutron, using the natural element for X-ray;
    4. element by symbol, with CIF-style case normalisation.
  - Expose `Species::f0(s²)`, `fprime(λ)`, `b_neutron()` and `valid_s_max()`, which is `Some(0.40)` for pseudo atoms.
  - Must NOT guess unknown symbols: return `Err` with the symbol.
  - Must NOT map `Me` to methyl or to metal. It is pseudo CH4 only, as in ACELAB.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 5,6,7
  References: `src/scatter.rs`, `src/sf.rs:36-60`, `src/cif.rs:96-104` (`element()` from type symbol), `src/gro.rs:element_for`.
  Acceptance criteria:
  - `cargo test --release species` passes. Unit tests cover:
    - `O2-` resolves to the ion table and `Br-` to `Br1-`;
    - `D` resolves to H for X-ray and to the D b-value for neutron;
    - `Wa` gives the pseudo table;
    - `Qz` gives `Err`.
  - All existing tests stay green.
  QA scenarios:
  - **Happy:** `cargo test --release species -- --nocapture`.
  - **Failure:** the `Qz` case asserts the error text contains `Qz`.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-2.txt`
  Commit: N (ask first) | feat(engine): species model with ions, isotopes and ACELAB pseudo atoms

- [x] 3. Anisotropic displacement (Uij) in the structure factor
  Done 2026-11-24. The goldens are synthetic Pmma and P2₁/c CIFs, and |F|² agrees within 5e-10. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-3.txt`.
  What to do / Must NOT do:
  - Add `Displacement::{Iso(f64), Aniso([f64;6])}` to `cif::Site`. Apply the GSAS-II StructureFactor2 convention:
    - T = exp(−2π²·Σ h_i h_j a*_i a*_j U_ij);
    - transform Uij by each symmetry operator's rotation before applying it to the reflection, i.e. use the rotated hkl.
  - `Ueq` is the trace / 3 used where a scalar is needed.
  - Add `tools/golden/make_golden_aniso.py`. It builds a GSAS-II project from a synthetic Pmma CIF the script writes itself, with Uij on low-symmetry sites, and dumps `|F|²` per reflection to `fixtures/golden/aniso/`. This avoids any dependency on Todo 6.
  - Must NOT change the isotropic path's numbers. Existing goldens must stay bit-identical within their tolerances.
  Parallelization: Wave 2 | Blocked by: 1 | Blocks: 6,7
  References:
  - `src/sf.rs:14-80`, `src/cif.rs:11-30`.
  - GSAS-II `GSASII/GSASIIstrMath.py:StructureFactor2 l.1161-1317`.
  - Ueq definition: Trueblood et al. 1996, doi:10.1107/S0108767396005697.
  Acceptance criteria:
  - `cargo test --release --test golden_aniso` passes with |F|² relative error ≤ 1e-3 for I/Imax ≥ 1e-4. This matches the existing `sf_errors` rule in `tests/golden.rs`.
  - Negative control: zeroing the off-diagonal Uij makes the test fail.
  QA scenarios:
  - **Happy:** `cargo test --release --test golden_aniso -- --nocapture` prints the worst error.
  - **Failure:** the negative-control test asserts the error is > 1e-3.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-3.txt`
  Commit: N (ask first) | feat(engine): anisotropic displacement parameters, golden-tested

- [x] 4. CIF reader for real-world files
  Done 2026-11-24. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-4.txt`.
  - `Site` gains `u_aniso: Option<[f64;6]>`; `u_iso` stays and holds Ueq for an aniso site. This is a simpler form than the planned `Displacement` enum.
  - `Structure` gains `space_group` and `warnings`.
  - A given type symbol is authoritative; the label is used only when the type symbol is missing.
  - The TBPB CIF turns out to come from CSD (CCDC 960764). That matters for Todo 6's licence gate.
  What to do / Must NOT do:
  - Upgrade `src/cif.rs` to handle:
    - semicolon text fields;
    - multiple `data_` blocks, through `parse_cif_block(text, Some(name))` or the first block with an `_atom_site_` loop;
    - an H-M (`_symmetry_space_group_name_H-M`, `_space_group_name_H-M_alt`) or Hall symbol when there is no operator loop. Look it up in the generated table and normalise spaces, underscores and `:1`/`:2` origin suffixes.
    - su parentheses;
    - `_atom_site_B_iso_or_equiv` → U = B/8π²;
    - `_atom_site_aniso_label` with U_11..U_23 or B_11..B_23;
    - a missing occupancy (1.0);
    - a missing displacement (0.0, plus an entry in `Structure.warnings`);
    - `_atom_site_type_symbol` with charges, through Todo 2.
  - Add `warnings: Vec<String>` to `cif::Structure`, which does not exist today.
  - Keep `parse_cif(text)` returning the first usable block.
  - Must NOT silently drop atoms. Every skipped row becomes a warning with its label.
  Parallelization: Wave 2 | Blocked by: 1 (2 for type symbols) | Blocks: 6,7
  References:
  - `src/cif.rs:105-232`.
  - Test inputs:
    - the GSAS-II-exported `fixtures/structures/*.cif` (regression);
    - synthetic multi-block, H-M-only (Pmma, Pa-3) and aniso CIFs written inside the test, with no download needed;
    - `REF_Notion-extra/Semi-clathrate_Pmma_data.zip` → `TBPB_semi_single_crystal.cif`. Read it from a scratch extraction and do not commit it before Todo 6's gate.
  Acceptance criteria:
  - `cargo test --release cif` passes. Unit tests cover:
    - text fields and multi-block selection;
    - H-M-only CIFs for Pmma and Pa-3 yielding GSAS-II operator counts;
    - B→U conversion within 1e-9;
    - aniso rows attached to the right sites;
    - warnings listing the defaulted sites.
  - The existing goldens still pass.
  QA scenarios:
  - **Happy:** `cargo test --release cif -- --nocapture`.
  - **Failure:** a CIF with neither operators nor a symbol returns `Err` naming both missing tags.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-4.txt`
  Commit: N (ask first) | feat(engine): CIF reader for multi-block, symbol-only and anisotropic files

- [x] 5. Neutron constant-wavelength patterns
  Done 2026-11-24. The goldens for Ih and sI-CH4 (PNC) agree within 5e-10 with Rwp 0.005 %. The tests are in `tests/golden_neutron.rs`. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-5.txt`.
  What to do / Must NOT do:
  - Add `Radiation::{XRay, Neutron}` to the pattern request:
    - Neutron uses `Species::b_neutron()` in place of f0+f′+if″.
    - The polarisation factor is 1, matching GSAS-II neutron CW (check `GSASIIpwd.Polarization` usage for 'PNC').
    - The Lorentz factor is unchanged.
  - Add golden generation in `tools/golden/make_golden.py`, or a sibling script: a `PNC` instprm (`fixtures/golden/instrument_neutron.instprm`, λ = 1.5 Å, GSAS-II default U/V/W) and simulated histograms for Ih and sI-CH4 written to `fixtures/golden/`.
  - Must NOT support resonant isotopes. Return `Err` naming the isotope.
  Parallelization: Wave 3 | Blocked by: 2 | Blocks: 7
  References:
  - `src/pattern.rs`, `src/intensity.rs`, `src/sf.rs`.
  - GSAS-II: `GSASIIstrMath.StructureFactor2` (the `'N' in hType` branch) and `GSASIIElem.getBLvalues`.
  Acceptance criteria:
  - `cargo test --release --test golden` covers the new neutron cases: |F|² within 1e-3 relative and pattern Rwp ≤ 1 %, the same rules as the X-ray cases.
  - Negative control: a test that swaps in X-ray f0 for b on the neutron case asserts the worst |F|² relative error is > 1e-3.
  QA scenarios:
  - **Happy:** `cargo test --release --test golden -- --nocapture | grep neutron`.
  - **Failure:** the negative-control assertion.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-5.txt`
  Commit: N (ask first) | feat(engine): neutron constant-wavelength patterns

- [x] 6. Semiclathrate and dry-ice references with goldens (licence-gated)
  Done 2026-11-24. The owner approved (a) TBPB and (b) both COD files. TBAB P-4 (COD 1512260), TBPB Pmma (CCDC 960764) and CO2-I Pa-3 at 1.0 GPa (COD 2007414) all reach Rwp ≤ 0.025 %. TBAB exposed two engine fixes, recorded in the evidence: the hkl representative now matches GSAS-II's Friedel member, and peaks below the 2θ grid are skipped. The goldens are in `tests/golden_refs.rs`. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-6.txt`.
  What to do / Must NOT do:
  - **Decision gate (ask the owner in chat before committing any third-party CIF):**
    - **(a)** The TBPB·38H2O single-crystal CIF from `REF_Notion-extra/Semi-clathrate_Pmma_data.zip`: may it ship publicly in the repo and on the deployed site?
    - **(b)** Downloading COD 1512260 (TBAB tetragonal, Rodionova 2013, doi:10.1021/jp406082z) and one COD dry-ice CO2 Pa-3 entry. COD data are public domain (CC0). Name the file, source URL and size when asking.
    - **If (a) is no:** TBPB stays out of `fixtures/` and `list_references`. Its golden runs only when the local zip exists, the same skip rule as `expdata`.
    - **If (b) is no:** use a GSAS-II-exported CIF the owner supplies, or drop that reference and record `BLOCKED: <reason>` under this row.
  - For each approved structure:
    - put the CIF in `fixtures/structures/`, with a provenance line in `NOTICE` and `fixtures/structures/PROVENANCE.md` (source, DOI/COD id, licence, sha256);
    - add a case to `tools/golden/make_golden.py` (cu1 and sync instruments) and regenerate only the new cases' CSVs;
    - add the reference to `wasm.rs` (`include_str!`) with label and cell.
  - TBAB type B Pmma (Shimada 2005) is included only if a redistributable CIF is found. Otherwise record it as not shipped.
  - Must NOT commit `TBPB_semi_single_crystal.cif` without (a) = yes.
  Parallelization: Wave 3 | Blocked by: 2,3,4 | Blocks: 7
  References:
  - `tools/golden/make_golden.py:48` (CASES), `export_reference` (L112-143), `src/wasm.rs:18-30`, `NOTICE`.
  - Research: `.litclaude/litresearch/md-pxrd-thermal/synthesis.md` ("Findings used in the spec", item 9).
  Acceptance criteria:
  - `cargo test --release --test golden` includes every approved new reference. Site multiplicities are exact, |F|² is within 1e-3 and Rwp ≤ 1 %.
  - `python3 tools/golden/check_fixtures.py` passes, with its `REFERENCES` tuple extended.
  - `NOTICE` names every new structure's source.
  QA scenarios:
  - **Happy:** the golden run prints a line per new reference.
  - **Failure:** the negative control (guests removed → Rwp > 1 %) applies to TBAB and TBPB.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-6.txt`, which also records the owner's gate answers verbatim.
  Commit: N (ask first) | feat(engine): semiclathrate and dry-ice reference structures

- [x] 7. WASM structure API, smoke test and rebuilt engine
  Done 2026-11-24. `parse_structure` and `simulate_structure` are in, with an LRU store of 16. All 6 smoke checks PASS and `web/pkg` is rebuilt. The 7 references show in the preview. Three small data-driven web fixes went in: the cell label, the dash cycle and the MD figure slot. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-7.txt`.
  What to do / Must NOT do:
  - Add to `src/wasm.rs`:
    - `parse_structure(cif_text, block?)` → `{handle, block, cell, space_group, laue, atoms:[{label, species, xyz, occ, uiso|uij, mult}], warnings}`. Handles live in a bounded map (max 16, LRU) like the MD cache pattern.
    - `simulate_structure(handle, req)`, where `req` extends `SimRequest` with `radiation`, `polariz`, `uvw`, `xy`, `shl` and `zero`. Validate ranges as `pattern::validate` does.
    - Pseudo-atom range warnings in the result when 2θ_max exceeds s = 0.40.
  - `list_references` includes the Todo 6 entries.
  - Extend `tools/wasm_smoke.mjs` to:
    - parse an H-M-only Pmma CIF;
    - simulate X-ray and neutron;
    - assert a non-empty pattern and the warning for a pseudo-atom CIF at 2θ = 90° Cu Kα.
  - Rebuild with `cd web && npm run wasm`. `web/pkg/` changes go with this todo's commit when one is approved.
  - Must NOT change the `simulate` / `simulate_md` signatures or the web UI.
  Parallelization: Wave 4 | Blocked by: 5,6 | Blocks: F1–F4
  References: `src/wasm.rs` (exports ~l.300-340, MD cache ~l.232), `tools/wasm_smoke.mjs`, `web/package.json` (`wasm` script).
  Acceptance criteria:
  - `node tools/wasm_smoke.mjs` exits 0 and prints PASS for each new check.
  - `cd web && npm test && npm run build` passes, with all existing web tests green.
  QA scenarios:
  - **Happy:** `node tools/wasm_smoke.mjs` → all PASS.
  - **Failure:** a malformed CIF returns a JS error string naming the missing tag, with no panic and no abort.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-7.txt`
  Commit: N (ask first) | feat(wasm): structure parsing and simulation API

- [x] 8. One check script, clean-clone tests and NOTICE upkeep
  Done 2026-11-24. Nothing is committed, so the "clean clone" check copied the would-be commit (`git ls-files -co --exclude-standard`) into the scratchpad. There, `npm ci` and `scripts/check.sh` give CHECK_OK and the skip line prints. NOTICE now covers all of Todos 1–7. Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-8.txt`.
  What to do / Must NOT do:
  - Create `scripts/check.sh` with `set -euo pipefail`. It runs:
    - `cargo test --release`;
    - `python3 tools/golden/check_fixtures.py`;
    - `node tools/wasm_smoke.mjs`, only if `web/pkg` exists;
    - `cd web && npm test && npm run build`.
  - Make `expdata::tests::reads_ra_examples` print `skipped: <path> not present` and return early when the git-ignored folder is missing.
  - Extend `NOTICE` with every new GSAS-II-derived file: the generated tables and the Uij/neutron code paths. Keep the existing UChicago Argonne text, add the LANL Fortran copyright line where profile code is touched later, and add the ACELAB pseudo-atom coefficient source.
  - Must NOT weaken any test to make it pass.
  Parallelization: Wave 1 for the script and the skip. The NOTICE lines are written as each of Todos 1–7 lands, and F2 checks they are complete. | Blocked by: — | Blocks: F1–F4
  References: `src/expdata.rs` (tests module), `NOTICE`, `HANDOFF.md` (open issue: Rust test needs local data).
  Acceptance criteria:
  - `bash scripts/check.sh` exits 0 in the repo.
  - In a scratch clone without git-ignored folders (`git clone . <scratchpad>/clone && cd <scratchpad>/clone && bash scripts/check.sh`, after `npm ci` in web), it also exits 0 and prints the skip line.
  QA scenarios:
  - **Happy:** both runs exit 0.
  - **Failure:** introduce a failing assertion in a scratch copy; the script exits non-zero at that step.
  - Cleanup: `rm -rf <scratchpad>/clone`, recorded in the evidence file.
  - Evidence: `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/task-8.txt`
  Commit: N (ask first) | chore: single check script, clean-clone test skip, NOTICE

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  - Every Must-have item maps to a passing test named in the evidence files.
  - Todo 6's gate answers are recorded.
- [x] F2. Code quality review
  - `cargo clippy --release -- -D warnings` is clean for new code.
  - No dead code. Generated files are untouched by hand: their sha256 matches `tables_manifest.json`.
- [x] F3. Real Manual-QA
  - Fresh `bash scripts/check.sh` and `node tools/wasm_smoke.mjs` runs, with output saved to `.litclaude/evidence/clavisxrd-p2-1-engine-foundation/final.txt`.
  - The scratch clone is removed.
- [x] F4. Scope fidelity
  - `git status` shows changes only in `src/`, `tests/`, `tools/golden/`, `fixtures/`, `scripts/`, `web/pkg/`, `NOTICE`, `plans/`, `.litclaude/`, plus the pre-existing `HANDOFF.md` and `.gitignore`.
  - No UI, refinement, image, TOF or trajectory code.

## Commit strategy
- **Commits:** no commit or push without the owner's explicit yes, given per action. Once approved, use one Conventional Commit per todo, using the messages above. No AI attribution or Co-Authored-By.
- **Deploys:** pushing to `main` redeploys Vercel. Do not push during the P2 series unless the owner asks; v0.1.0 deploys at the end of P2-5.
- **On resume:**
  - Re-read this plan.
  - Run `git status -sb` and `git log --oneline -3` (pinned start: `0f9403c`, with `HANDOFF.md` and `.gitignore` modified).
  - Check `conda run -n gsas2-golden python -c "import GSASII"`. If it fails, STOP and report `BLOCKED: golden env`.
- **Stop** on dirty files outside scope, a missing GSAS-II env, or any golden tolerance change request.

## Success criteria
- [x] C001 | channel: cli | test: tests/tables.rs | scenario: generated tables match GSAS-II spot values; 230+ space groups; Wa f0(0)=9.9992
- [x] C002 | channel: cli | test: species unit tests | scenario: ions, isotopes, pseudo atoms resolve; unknown symbol errors
- [x] C003 | channel: cli | test: tests/golden_aniso.rs | scenario: Uij |F|² within 1e-3 of GSAS-II; negative control fails
- [x] C004 | channel: cli | test: cif unit tests | scenario: multi-block, H-M-only, aniso, B→U, warnings
- [x] C005 | channel: cli | test: tests/golden.rs neutron cases | scenario: neutron |F|² within 1e-3, Rwp ≤ 1 %
- [x] C006 | channel: cli | test: tests/golden.rs new references | scenario: TBAB / dry ice (and TBPB if approved) match GSAS-II
- [x] C007 | channel: cli | test: tools/wasm_smoke.mjs | scenario: parse_structure + simulate_structure X-ray and neutron PASS; pseudo-range warning shown
- [x] C008 | channel: cli | test: scripts/check.sh | scenario: exits 0 in repo and in a clean clone

## Done when

check: `bash scripts/check.sh`

## DoneClaim
start-work may claim done only when:
- C001–C008 pass on fresh runs, with evidence files saved;
- Todo 6's licence gate answers are recorded and honoured;
- existing goldens are unchanged;
- `web/pkg` is rebuilt;
- the scratch clone is cleaned;
- `HANDOFF.md` and `.gitignore` pre-existing changes are preserved;
- no commit, push, tag or deploy happened without an explicit yes.
