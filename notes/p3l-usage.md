# P3-L usage walk-through: where each action should live

Date: 2026-12-06. Basis: the P3-K workspace (ribbon File · Phases · Fit · Analyze · Export · View, the title-row
toolbar Open files · Undo · Redo · Run fit/Stop · Save, side panels Inspector · Parameters · Fit · Agent, bottom
panels Results · Covariance · Series · Poses · MD · Log). Flow (a) was run end to end in the browser by the P3-K QA
(`.litclaude/evidence/clavisxrd-p3k-ribbon/task-4/`: sample → Add phase → Calculate → Orientation toggle); the
counts below are clicks from a fresh page with the File tab open, counted on the control map in `web/src/ribbon.ts`
and `web/src/main.ts`. A menu costs two clicks (open, choose); a tab switch costs one.

## Flows

### (a) A fit: pattern, instrument, phase, fit, results, save

| Step | Today | Clicks | Proposed | Clicks |
| --- | --- | --- | --- | --- |
| Load the pattern | toolbar Open files, or File · Pattern | 1 | File · **Open** (large, first) or the toolbar | 1 |
| Load the instrument | File · Instrument | 1 | same, second in File | 1 |
| Choose the wavelength (no file) | Fit tab · Wavelength ▾ | 3 | same | 3 |
| Add the reference phase | Phases tab · Add phase ▾ · line | 3 | Phases tab · **Add phase ▾** (large, first) · line | 3 |
| Calculate | Fit tab · Calculate | 2 | Fit tab · **Run fit** (large) / Calculate beside it | 2 |
| Run the fit | toolbar Run fit | 1 | toolbar Run fit, and Fit · Run fit | 1 |
| Read Rwp, occupancy | bottom Results (shown) | 0 | same | 0 |
| Save the project | toolbar Save | 1 | toolbar Save, and Export · **Save project** (large) | 1 |

Total: 12 clicks today, 12 after. The gain is not in clicks but in finding them: each tab's first, largest control
is the step the user came for, and Run fit, which today exists only in the toolbar, is also where the fit options are.

### (b) MD: a .gro frame, its pattern, Uiso

| Step | Today | Clicks | Proposed | Clicks |
| --- | --- | --- | --- | --- |
| Load the frame | File · .gro frame (second group) | 1 | File · MD group, after Samples | 1 |
| Its pattern | Analyze tab · Box pattern | 2 | Analyze tab · MD group | 2 |
| Uiso from a trajectory | File · Trajectory, Analyze · MD Uiso | 3 | same | 3 |

### (c) Series: several patterns, run, CSV

| Step | Today | Clicks | Proposed | Clicks |
| --- | --- | --- | --- | --- |
| Add patterns to the series | Analyze tab · Add to series | 2 | Analyze tab · **Add to series** (large, first) | 2 |
| Watch it | Analyze · Series panel | 1 | same | 1 |
| Save the series CSV | Export tab · Series (CSV) | 2 | Export tab · Results group | 2 |

### (d) A figure and a CIF

| Step | Today | Clicks | Proposed | Clicks |
| --- | --- | --- | --- | --- |
| Figure | Export tab · Figure ▾ · line, or Plot · Figure… | 3 | same | 3 |
| CIF of a phase | Export tab · CIF ▾ · line | 3 | same | 3 |

## Group order per tab (first group = the main action, drawn large)

- **File:** Open (Pattern [main], Instrument, CIF, Image, GSAS-II, Project) · Samples (Sample ▾) · MD (.gro, Trajectory,
  Topology) · Project (Start over, last: it loses work).
- **Phases:** References (Add phase ▾ [main], Overlay ▾) · Build (Hydrate builder, Molecule builder) · Model (Hydrate
  constraints, Pseudo-atoms ▾).
- **Fit:** Run (Run fit [main], Calculate, Stop while running) · Recipe (Recipe ▾, Wavelength ▾) · Options (the four
  switches) · Panels (Parameters, Fit panel; last, they only move the side panel).
- **Analyze:** Series (Add to series [main], Series panel) · MD (Uiso, Average, Box pattern, Pose) · Image (Integrate,
  Image panel) · Statistics (Correlation).
- **Export:** Project (Save project [main], GSAS-II bundle, CIF ▾, Instrument) · Results (Fit curves, Series,
  Correlation) · Figure (Figure ▾).
- **View:** Plot (Reset zoom [main], Axis ▾, Scale ▾, Difference ▾, Cumulative χ²) · Colours (Preset ▾) · Page
  (Settings ▾, Reset layout, Tour).

## Rarely used: end of their tab, kept

Reset layout, Tour, Start over, Correlation (CSV), Instrument (.instprm), Topology. None leaves the ribbon; the
palette keeps every command anyway.

## Toolbar

Keep Open files, Undo, Redo, Run fit/Stop and Save, each with an icon; the tour's first step targets Open files.
Search ⌘K stays in the site header, where it already is: no duplicate.

## In-place workspace polish (row 6)

- Empty plot `[ EMPTY ]`: add the next step as buttons, Open files and Sample (existing commands).
- Results empty text: point at Run fit.
- Panel tab strips and the ribbon tabs share one height (36 px) so the title row reads as one line.
- No panel moves: the measured flows gain nothing from moving a panel, and the tour depends on them.
