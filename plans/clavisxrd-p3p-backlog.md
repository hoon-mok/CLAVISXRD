# CLAVISXRD backlog: remaining work, ranked

Status: DRAFT, 2026-12-24, v0.1.15 (`e386af8`). A ranked list, not an approved plan; no code was changed. Each group below can become its own plan. Built from five rounds of reading, using and measuring the app, including twelve of the lab's own patterns.

Every item was opened in the code by a second reader, and items marked "run" were reproduced on the built WASM. Effort: S is a small change in one or two files with a test, M several files or a new view, L a new engine part. Every UI string needs en and ko.

## 1. Do first: results that are wrong or blocked on an ordinary path

| # | Problem | Evidence | Fix | Effort |
|---|---|---|---|---|
| 1.1 | A guest placed with `place_guest` gets no hydrate equations, so the default recipe refines each guest atom's occupancy alone. On the tutorial's own path (THF sample) θ is 1.152 ± 0.43 and the hydration number 14.8 ± 5.5, not converged; with the equations 1.012 ± 0.003 and 16.79 ± 0.06, converged (run) | `src/refine/guests.rs:254`; the template path adds them at `:286` | Add `hydrate_constraints` in `place_guest`; test that the placed THF fits like the reference. Also refuse a cage sum above 1 and set the full flag, as `build_phase` does (`src/refine/builder.rs:202,221`) | S |
| 1.2 | After a default fit, identify, quantify, structure and every series row stop with "nothing could be refined": 6 of 9 lab hydrate patterns, the public THF pattern among them (run). Three causes stand behind each other: the template's fixed Lorentzian microstrain drives the instrument width negative; the default fit leaves negative Uiso; and it leaves θ slightly above 1. The routines judge all three as absolute rules, even in stages that do not touch the value | `web/src/commands/core.ts:500`, `src/refine/builder.rs:187`; `src/refine/gates.rs:321,350-357,385-390`; `src/refine/routines.rs:974` | Two changes, together: (a) start the phase template with Lorentz mix 0; (b) let a gate refuse a value only when a stage makes it worse than it was at the start. With both, THF structure ends at 4.20 % (scratch build). (a) alone turns the THF error into a wrong result (69.5 %). Also show the reason when every stage is refused. Open: the Xe sH pattern still meets the width gate with (a) and needs the sample-derived profile; the lab series test was not run with (b) | M |
| 1.3 | The sH reference carries θ 1.0008 (occupancy rounded to 0.0417), so structure on a fresh sH project refuses its stages and reports Rwp 47.2 %; with exactly 1/24 it is 5.56 % (run). On fresh sII THF, quantify shows the Le Bail Rwp and weight fractions with σ 0 | `web/src/commands/core.ts:507`; `fixtures/structures/sH-Xe-NH.cif:71-90` | Scale such a cage to θ = 1 in `add_phase`. Leave the CIF files as they are: rounding them breaks the GSAS-II intensity test | S |
| 1.4 | "Replace" on a phase imported from CIF removes nothing and says nothing: 35 atoms, θ 0.056, hydration number 320 (run). Without "replace", a guest added to a reference that already has one is doubled the same way (run) | `src/refine/guests.rs:314-320`; `web/src/commands/core.ts:1163-1170`; `web/src/views/inspect.ts:319` | Say how many atoms were removed, warn on 0, and turn "replace" on when the cage is not empty | S |
| 1.5 | A second routine ends about 1 percentage point worse in Rwp than the first, because the microstrain start value is not reset (run; θ unchanged) | `src/refine/routines.rs:313-314` | Reset `mustrain.value` beside `mix` and `size` | S |
| 1.6 | A LaB₆ standard added in the app cannot be calibrated: `irf` ends at Rwp 25.5 and 49.5 % on two of three standards, and at 8.07 and 7.09 % once its microstrain is 0 (run) | `web/src/commands/core.ts:499-500`; `src/refine/irf.rs:24-49` | Covered by 1.2 (a) | S |
| 1.7 | A phase under the 10 wt% limit keeps its start θ, but Results and the series print it as θ ± σ (run) | `src/refine/routines.rs:935,1011-1016`; `minor_structure` is read by no view | Print "not refined, start value" and leave it out of the series chart | S |

## 2. Speed

| # | Item | Measured in the browser build | Effort |
|---|---|---|---|
| 2.1 | Compute the constants of each peak once instead of at every grid point (`src/profile.rs:24-42,90-135`; callers `src/pattern.rs:99,116,146`) | Default fit 1.41 → 0.47 s; identify 6.5 → 2.5 s; quantify 7.8 → 2.7 s; structure 11.0 → 3.9 s; MD slider step up to 198 → 19 ms. Routine results byte-identical; 425 tests pass on a patched copy | S |
| 2.2 | Move the overlay simulation to a worker, newest request wins (`web/src/commands/core.ts:2291-2306`) | A TBAB slider step blocks the page for over 1 s | M |
| 2.3 | Stop computing every F² twice in the overlay (`src/wasm.rs:146-183`), and do not draw overlays finer than 0.02° (`web/src/physics.ts:43`) | About 37 % of the TBAB overlay cost (native) | S |
| 2.4 | Move image reading and integration to a worker (`web/src/commands/core.ts:204,1685`) | About 0.4 s blocked for each on a 17 MB image | M |
| 2.5 | Run series frames in parallel workers (`src/refine/series.rs:240-258`) | Not prototyped; gain grows with the number of cores | L |
| 2.6 | TBAB default fit: still not done after 10 minutes, and the ETA is far off. 2.1 cuts its lattice scan from 303 to 34 s with the same Rwp; the host-atom stage after it stays slow | Stage 12 reached after 403 s today, 50 s with 2.1 | M |
| 2.7 | Split the 2 MB Korean font so that a cold load fetches less | 2.06 MB transferred today | S-M |

Do 2.1 first: it changes no result, and it also makes the test suite about three times faster. Merging symmetry images and dropping the last calculation in `jacobian()` gain little on top, and the results are no longer byte-identical, so they rank low.

## 3. Results that are easy to misread

| # | Item | Evidence | Effort |
|---|---|---|---|
| 3.1 | No verdict in the default recipe: an sI model on the sII pattern gives Rwp 49 % and θ −8.2 in a plain table, and 5 of 9 lab patterns ended with a negative Uiso and no warning. Add a "not usable" line for Rwp far above Rexp, θ below 0, negative atoms, or a Uiso below 0 or above 1, and name the parameters behind "not converged" | `web/src/views/fit.ts:186-206`; `src/refine/recipe.rs:78-81,419` | S |
| 3.2 | The default model has 12 background terms, the routines 36. On the THF sample that is Rwp 6.36 % against 4.46 % (run); θ and the hydration number agree within 1σ. State the term count beside Rwp; changing the template to 36 is a decision (section 7) | `web/src/project.ts:157`; `src/refine/routines.rs:148` | S |
| 3.3 | Series rows, chart and CSV have no σ and only a count of held blocks | `src/refine/series.rs:70-88,276` | S-M |
| 3.4 | After "Calculate", or after leaving a series row, an old fit looks current; exported figures of an edited model carry no mark. Keep with each result the project it came from | `web/src/app.ts:259`; `web/src/commands/core.ts:1405-1414,1616-1625,1843-1851` | S |
| 3.5 | No list of unexplained peaks after quantify and structure, so a missing phase is not named | `src/refine/routines.rs:881` | S-M |
| 3.6 | Say once in Results: σ is multiplied by GOF, where the weights come from, and that weight fractions cover crystalline phases only | `src/refine/lsq.rs:507-509`; `src/refine/quant.rs:25-30` | S |
| 3.7 | TBAB and TBPB show no θ and no hydration number, with no message. With the cation group added by hand, TBPB equals GSAS-II (Rwp 3.03 %, θ 0.957, hydration number 39.72; run) | `src/refine/builder.rs:145-150`; `web/src/params.ts:270-274` | S |
| 3.8 | Engine warnings and reasons are English with internal names in Korean mode | `src/refine/cages.rs:304,340` | M |

## 4. Lost work and files

| # | Item | Evidence | Effort |
|---|---|---|---|
| 4.1 | Reload or close loses the project without a question. Ask before leaving when there are unsaved changes | no `beforeunload` in `web/src`; `store.revision` exists | S |
| 4.2 | A reopened project shows no θ ± σ, hydration number or warnings until it is fitted again; series rows and the structure switches are not saved | `web/src/views/fit.ts:179-183`; `web/src/project.ts:116`; `web/src/app.ts:173-178` | S-M |
| 4.3 | Loading a trajectory during an MD analysis discards the analysis | `web/src/commands/core.ts:277-291,1736` | S |
| 4.4 | The `.xy` reader refuses decimal commas, repeated 2θ, a count line or a trailing line with a cryptic message, and one σ of 0 drops the whole σ column with no reason given | `src/expdata.rs:19-62` | S |
| 4.5 | Empty channels of a masked image stay in the pattern and can raise a routine's Rwp three to four times; after integration one Undo leaves the wrong wavelength | `web/src/commands/core.ts:1694-1703` | S |
| 4.6 | A `.gpx` with only a structure leaves the instrument empty, and fits then fail one missing field at a time. A `.gpx` with a rigid-body guest carries its own tie, which clashes with the app's equations | `src/io/gpx.rs:819`; `web/src/commands/core.ts:515-518` | S |

## 5. Agent link

One bridge release can carry 5.1 to 5.3 with cancellation, a free port and a pairing retry. The npm publish needs the owner.

| # | Item | Evidence | Effort |
|---|---|---|---|
| 5.1 | After a page reload the next agent call waits 10 minutes. Wait about 60 s, then return an error the agent can act on | `bridge/src/mcp.mjs:80`; `bridge/src/server.mjs:14` | S |
| 5.2 | No read-only marks on tools, so a client can ask for approval on every read | `web/src/commands/registry.ts:65-69`; `bridge/src/server.mjs:76` | S |
| 5.3 | A confirm dialog in a background tab goes unseen, and a second one is reported as declined | `web/src/main.ts:141` | S |
| 5.4 | `get_results` lacks R_exp, χ², the checked status and the reasons | `web/src/commands/core.ts:374-385` | M |
| 5.5 | Edits an agent sends during a fit are answered "ok" and then overwritten (Undo brings them back) | `web/src/commands/core.ts:1561` | S |

## 6. New features

| # | Item | Why | Effort |
|---|---|---|---|
| 6.1 | Bragg R per phase and a reflection table | Shows which phase misfits | M |
| 6.2 | Parameter table with σ as CSV or copy, later a powder CIF | Numbers for papers | S, then M |
| 6.3 | Excluded 2θ regions | Window and cryostat peaks | M |
| 6.4 | Stacked raw patterns for a series, and a T or P axis label | In-situ runs | M |
| 6.5 | Sample displacement in the checked routines | They refine Zero only; matters for flat cells. `README.md:324` says the term does not exist, which is wrong | S-M |
| 6.6 | March-Dollase preferred orientation | Non-spinning cells and textured ice | L |
| 6.7 | Editable absorption as a fixed value, not refined, because it correlates with Uiso | Xe and Br hydrates | S |

Smaller: the routines' starting background runs far negative at the end of a wide pattern (simulated X-ray over 5 to 150° ends at Rwp 27 %; most lab patterns stop below 70°), and the default time-of-flight recipe leaves difC, alpha and beta-0 fixed by design, which the guide should say.

Later, or only with data from the lab: checked routines on time-of-flight data, joint X-ray and neutron refinement, detector calibration, vendor file formats, anisotropic broadening, cubic ice.

## 7. Owner decisions

- Warn when θ is above 1 by more than σ? The 1.15 on the tutorial path was item 1.1. But 6 of 8 default fits on lab patterns also ended above 1, mostly between 1.01 and 1.2, and one mixed-guest fit gave 3.99 with no warning. Item 1.2 (b) would carry such a value into a routine's result unmarked, so the two belong together. No cap is proposed.
- 36 background terms for new projects? The GSAS-II comparison files keep their own 12 terms, but the recorded guide session and the README example would need new numbers.
- Autosave in the browser: safe on a personal computer, a privacy question on a shared lab computer.
- GCMC occupancies as an input or comparison: what the colleagues meant is still unknown.
- A bridge release (npm publish by hand) and CI on GitHub.

## Suggested order

1. A fix release: section 1, item 2.1 and item 4.1. All small except 1.2; 2.1 changes no result.
2. Readable results: section 3 with 4.2 and 5.4, which share the same result data.
3. Smooth pages: 2.2 to 2.4.
4. The bridge release: section 5.
5. Features from section 6, starting with 6.1 to 6.3.

## Agreement with GSAS-II on lab patterns

From the same start model the app matches GSAS-II: TBPB to 0.01 % in Rwp, and THF 6.116 against 6.117 % with θ 1.0391 against 1.0390. From the app's own THF reference the fit is better (4.87 %) and θ is 1.014, because the atom positions differ. Which θ is closer to the truth is unknown; a GSAS-II run from the same reference would settle it.

## Not covered

`make_gpx.py` (GSAS-II is not importable here), measured time-of-flight data, an MD trajectory with guests, and the TBAB fit to its end. The five rounds never ran dry: each still found new items, though from round 3 on mostly small ones. Fixing section 1 first is worth more than a sixth round, because those faults shape the results of everything run after them.
