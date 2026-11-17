# Brainstorm: ClavisCage expansion (2026-11-08)

Topic: (1) community-plugin platform for published+verified cage/ice identification algorithms incl. ML/DL; (2) PXRD analysis for hydrates (GSAS-II).
Hard constraints: algorithms must be published + verified; engine GPL-3.0-or-later in public repo; web app free/no-login; private repo stays private.
Grounding: owner already has GSAS-II Rietveld runner `2026-11-08_PXRD-GSAS-EXPANSION/03_Rietveld-script/Rietveld_Automation` (v0.2.0, recipe v41; sI/sII/sH, guests, IRF, rollback). Folder added to .gitignore.

Criteria (weights): researcher value 35, fit with existing assets 25, time to first test 20, scientific-credibility safety 20.

Lenses used: analogy (Obsidian/Homebrew/Kaggle), subtraction, extreme user, resource swap, inversion, combination.
Raw 24 -> dedupe 16 -> 7 clusters scored.

| Option | Value 35 | Fit 25 | Time 20 | Cred 20 | Weighted |
|---|---:|---:|---:|---:|---:|
| S1 Verified registry (Detector trait + golden benchmark, PR-reviewed) | 4 | 5 | 4 | 5 | 4.45 |
| P1 Simulated PXRD from MD frame/CIF + experimental overlay (Rust) | 4 | 5 | 4 | 4 | 4.25 |
| P2 Rietveld_Automation companion, MD vs Rietveld occupancy cross-check | 5 | 4 | 3 | 4 | 4.15 |
| S2 Result-import plugins (label/cage JSON schema) | 3 | 4 | 5 | 3 | 3.65 |
| S4 Self-trained ML detector (PointNet MIT / XGBoost per Kadre 2025) | 4 | 4 | 2 | 3 | 3.40 |
| S3 Runtime WASM/ONNX third-party plugin ABI | 5 | 3 | 2 | 2 | 3.30 |
| P3 Server-side GSAS-II service | 5 | 2 | 1 | 4 | 3.25 |

Sensitivity: value->fit shift keeps S1 first. P1 vs P2 is a tie (<0.3); P2 leads when value weight >= 45.
Research: ML lane (Crossref-checked; no hydrate model with public weights; PointNet GenStrIde MIT, retrain), PXRD lane (GSAS-II custom Argonne licence, not Pyodide; no Rust/JS powder-pattern lib; COD CC0 sI/sII CIFs; no sH CIF found).
Status: owner picked S1 + P1 -> P2 (2026-11-08). Next: deep-interview (post-submission work).
