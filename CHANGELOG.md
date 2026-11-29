# Changelog

## Unreleased

- The tour goes all the way to a finished fit: it loads the sample pattern, adds sII THF as a phase and runs the
  staged recipe, each with one button, and the results stop shows that fit.
- Engine: guest molecules (`refine::guests`). A molecule from PDB text or the built-in list (CH4, CO2, N2, THF, R22,
  EtOH, Xe, neohexane) is placed at a cage centre of sI, sII or sH as one rigid body with occupancy θ·cages/m, moved
  to another pose, or taken out again. Cage groups may name their guest.
- Engine: two guests may share a cage. `guests::hypothesis` builds ClathRiet's `SC_only`, `SC_LC` and `pure` models;
  a cage marked full gets the equation Σθ = 1, and the occupancy report adds the cage sum with its σ. A free sum that
  passes one molecule per cage is rejected as `cage_sum`, naming the cage and both guests. Blocks may name one guest
  (`guest_occ@0/LC/N2`), and a guest Uiso limit is judged on the atoms of the block's cage and guest only. The checked
  routines no longer refuse such a project; they take the shared cage one guest at a time.
- Engine: structure H with its three cages runs through the checked routines. A cage marked full with one guest
  alone in it (neohexane in the large cage) keeps θ = 1 and gets no occupancy stage.
- Engine: pose search (`refine::search`). Monte Carlo with simulated annealing over the offset from the cage centre
  and the orientation of a guest, scored by Rwp with the scales solved at every pose; seeded, so a run repeats; a
  stopped run keeps its best pose; symmetry-equivalent poses are listed once; no pose brings a guest atom within
  2.0 Å of a host oxygen. A list of orientations can be scored instead.
- Engine: the structure routine can refine the origin and the orientation of guest molecules
  (`Options.refine_orientation`, off by default; blocks `guest_origin`, `guest_rot`). A stage that moves a guest atom
  more than `guest_shift_max` (1.0 Å) from its start or within 2.0 Å of a host oxygen is undone and held.
- MD: the typical pose of a guest in its cage from a trajectory (`md_thermal::pose`): the medoid of the molecule's
  poses, with their spread and the share that lies near it; a guest without a preferred pose is said to rotate freely.
- WASM: `guest_molecules`, `guest_from_pdb`, `place_guest`, `remove_guest`, `guest_hypothesis`, `guest_pose`,
  `apply_pose`, the pose search as a session (`guest_search_create`, `_run` in chunks, `_cancel`, `_result`) and
  `md_pose`. The page runs the search in a worker of its own, ten moves at a time, so a stop is seen at once.
- Page: a "Guests" block in the inspector of a phase with a framework. Add a molecule to a cage with its θ, take one
  out, or build the R22 + N2 models; choose where each guest starts (cage centre, search, or from the MD
  trajectories). A new bottom tab "Poses" shows the search with its seed, progress and stop, the ranked poses and
  the MD poses, each with "Use this pose"; a search leaves the project as it is and undo takes a used pose back. The
  structure routine has a switch "Refine guest orientation", and the limits table a row for the guest atom shift.
  Results name the guest of each cage and the sum of a shared cage. None of this is offered on phones.
- Lab record (README, "Guest models and start positions"): ClathRiet's examples 04 (R22 + N2 in sII) and 05 (Xe +
  neohexane in sH) are inside the target; 03 (R22 + N2 in sI) is a recorded gap in the sI fraction, at a lower Rwp.
  On the lab's EtOH60 model the searched start ends at Rwp 5.05 %, the MD start at 5.26 % and the cage centre at
  5.30 %, with occupancies that differ by more than their σ.
- Fixed before release: a pose applied to a guest now updates the occupancy tie rows to the new site
  multiplicities; a guest left alone in a cage it shared is free to refine; a PDB reads the element from the name
  columns, stops at the first model and takes at most 200 atoms.
- README: the rule for minor phases (cell, size and microstrain fixed below 3 % of the Bragg intensity; atoms fixed
  below a weight fraction of 0.10).

## 0.1.4 (2026-11-29)

Refinement that checks itself, after ClathRiet 0.2.0 (the same group's GSAS-II driver).

- Three checked routines beside the staged recipe: **identify** (Le Bail fit, peaks the phases do not explain),
  **quantify** (weight fractions) and **structure** (guest occupancy, Uiso and host positions too). Each stage is kept
  only when it passes its gates; otherwise it is undone and its block is held with the reason.
- Limits for guest Uiso, host Uiso, microstrain, crystallite size and host shift, kept in the project and editable.
  No value is clipped to pass a limit.
- A status with every routine result: `stable_candidate` or `needs_review`, with held blocks, warnings and notes.
- Background set from the pattern (Bragg-aware, with broad humps as background peaks) and checked against the fitted
  model; a background-check plot beside the fit plot.
- Le Bail intensity extraction, a non-negative least-squares start for the phase scales, crystallite size,
  microstrain and their Lorentzian fractions as refinable blocks.
- A profile derived from the sample when no instrument calibration exists, marked as not transferable; the
  instrument values can be saved as a GSAS-II `.instprm` file.
- Progress by part with the time left; a stopped routine keeps what it had accepted.
- `.gpx` projects: background peaks and the size and microstrain mixing flags are read and written.

## 0.1.3 (2026-11-26)

- A B (Å²) column, B = 8π²·Uiso, beside Uiso in the parameter, structure and MD tables; with σ after a fit.

## 0.1.2 (2026-11-26)

- Agent panel: ChatGPT through the local bridge, which runs your own `codex` (signed in with `codex login`) with
  only the page's commands: `clavisxrd-bridge --agent codex`.
- Bridge: `--agent` and `--command`; a command given by a relative path now starts.
- A smaller footer, and no "files stay in this browser" line in the status bar or the tour.

## 0.1.1 (2026-11-26)

- Agent panel: nine more APIs with your own key (Google Gemini, OpenRouter, Hugging Face, Mistral, DeepSeek, Groq,
  Together AI, Fireworks AI, Moonshot), sign-in with OpenRouter or Hugging Face, the sign-ins of your own `opencode`
  (ChatGPT, GitHub Copilot, xAI and others), and a model server on your computer.
- Keeping a key until the tab is closed is now a choice per provider.

## 0.1.0 (2026-11-26)

First release: a powder-diffraction engine matched to GSAS-II 5.10.3, and a browser workspace around it.

### Engine (Rust and WebAssembly)

- Patterns of clathrate hydrates and any CIF: X-ray (Cu Kα1, Kα1+Kα2, any wavelength), constant-wavelength and
  time-of-flight neutrons, isotropic and anisotropic displacement parameters.
- Seven references: sI CH4, sII THF, sH Xe + neohexane, ice Ih, TBAB and TBPB semiclathrates, dry ice.
- Rietveld refinement: GSAS-II least squares, constraints, rigid bodies, pseudo atoms, the staged `hydrate_default`
  recipe, cage occupancy θ ± σ, hydration number and weight fractions.
- Detector images: TIFF, `.imctrl`, `.bmp` masks, integration by azimuth sector.
- GSAS-II projects: a safe `.gpx` reader, and an export bundle that rebuilds a `.gpx` with GSAS-II.
- Exports: CIF with uncertainties, CSV, project JSON (`clavisxrd.project/v1`).
- MD: `.gro` boxes as P1 supercells, `.trr`, `.xtc` and `.gro` trajectories, Uiso and U<sub>ij</sub> per site,
  frame-averaged structure factors, MD Uiso held in a fit.

### Workspace (web)

- Project tree, plot with difference and reflection rows, inspector, parameter table, fit panel, results and log.
- One typed command list behind the buttons, the Ctrl+K palette and the agent; undo and redo; a question before
  anything is lost.
- Fits run in a worker with live curves and cancel; full-atom and pseudo-atom models are compared side by side.
- Agent panel: Anthropic, OpenAI or xAI with your own key, your own `claude` through the local bridge, or
  `opencode serve`.
- English and Korean, day and night, phone view for looking and comparing, guided tour, figure export.

### Bridge (`bridge/`)

- `clavisxrd-bridge`: pairing code, Origin and Host checks, 127.0.0.1 only, no dependencies. Not published to npm yet.
