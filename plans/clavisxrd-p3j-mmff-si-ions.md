# P3-J: MMFF94 for silicon and the MMFF94 ions

Owner decision 2026-12-06: option (b) of the P3-I handoff. Extend MMFF94/MMFF94s to every atom type
MMFF94 itself defines beyond P3-I: Si (type 19) and the ions Fe2+ 87, Fe3+ 88, F- 89, Cl- 90,
Br- 91, Li+ 92, Na+ 93, K+ 94, Zn2+ 95, Ca2+ 96, Cu+ 97, Cu2+ 98, Mg2+ 99.

## Findings that shape the work

- RDKit 2026.03.1 types all of them (`MMFFHasAllMoleculeParams` true for TMS, SiH4, silanol,
  hexamethyldisiloxane, SiF4, phenylsilane, NaCl, LiF, KBr, MgCl2, each metal ion with waters,
  sodium acetate).
- The eight metals (Li, Na, K, Mg, Ca, Fe, Cu, Zn) are not in `src/molecule/elements.rs` and have
  no UFF rows, so `[Na+]` does not parse today. They must be added for UFF (the default and the
  SMILES embedder) before MMFF can see them.
- RDKit ignores interactions between fragments by default (`ignoreInterfragInteractions=True`);
  our MMFF and UFF already do the same. An ion is its own fragment, so it carries no energy
  terms: MMFF types and charges it, and it stays where it is during an optimisation. Kept for
  RDKit parity; stated in the README.
- The builder has no UI for formal charges; ions come in through SMILES (`[Na+].[Cl-]`).

## Decisions

- Metals get empty `valences` (no hydrogens added, no bonds from coordinates), Cordero radii.
- UFF label per metal, fixed: Li, Na, K_, Mg3+2, Ca6+2, Fe6+2, Cu3+1, Zn3+2 (RDKit Params.cpp rows).
- MMFF ion types only for a metal with no bonds and the charge of the type; anything else is
  refused with the UFF pointer. `SUPPORTED` (typing.rs) and `COVERED` (field.rs) become one list.

## Rows

- [x] 1. Elements + UFF: 8 metals in `elements.rs`, UFF rows and labels, coordinate perception
      skips them. Tests: SMILES `[Na+].[Cl-]`, `[Mg+2].O.O` embed under UFF.
- [x] 2. Goldens: Si and ion molecules in `tools/golden/make_golden_mmff.py`, regenerate (RED).
- [x] 3. MMFF typing: Si 19, metal ions 87-99, merged element list. `tests/mmff_golden.rs` GREEN.
- [x] 4. Optimizer tests: `tests/molecule_optimize_mmff.rs` for TMS and an ion pair.
      Covered by `every_molecule_reaches_the_rdkit_minimum_in_both_variants`, which walks the golden
      manifest (TMS, NaCl and the other ion goldens are in it).
- [x] 5. Docs: README force-field paragraph, CHANGELOG Unreleased.
- [x] 6. Browser QA on port 4318: SMILES `C[Si](C)(C)C` and `[Na+].[Cl-]` under MMFF94.
      Done: `.litclaude/tmp/qa_p3j.mjs` 9/9 PASS (TMS, `[Na+].[Cl-]`, `[Mg+2].O.O`, neutral `[Na]` refused),
      evidence in `.litclaude/evidence/clavisxrd-p3j-mmff-si-ions/task-6/`.
- [x] F. `cargo test` and web tests green; review.
      Full `cargo test --release` 0 failed; web 197 passed, build ok. Review: no HIGH/MEDIUM; LOW fixed
      (ion types need the type's charge, editor refuses metal bonds, CHANGELOG merged, README Si gaps).
