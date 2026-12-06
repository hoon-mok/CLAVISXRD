# P3-K: a ribbon for the workspace commands

Owner decision 2026-12-06: a stage-ordered ribbon (File · Phases · Fit · Analyze · Export · View)
that replaces the space of the title bar, so the commands that today live only in the ⌘K palette
(about 97 lines) are visible, without taking room from the workspace.

## Findings that shape the work

- Every action is already a command in one registry (`web/src/commands/core.ts`), with a palette
  group, a title in en and ko, an `available()` reason and, for commands with arguments, palette
  `entries(state)`. `paletteEntries()` turns them into lines. The ribbon reuses the same commands and
  entries: no new action logic.
- Buttons are `btn(ctx, id, args)` (`views/common.ts`); clicks reach the registry through
  `delegate($(id), run)` in `main.ts`. A ribbon root registered with `delegate` gets the same path.
- The toolbar (`#toolbar`: Undo, Redo, Run fit/Stop, Save menu) and "Open files" sit in `.xrd-bar`
  next to the page title. The tour's first step targets `#open-files`.
- `.xrd-space` height is `max(720px, calc(100vh - 190px))`. At 1440×900 the page scrolls; the ribbon
  must not make that worse.

## Decisions

- One row: title, ribbon tabs, and the quick-access strip on the right (Open files, Undo, Redo,
  Run fit/Stop, Save menu: the current `#toolbar`, kept as is so the tour and habits stay).
- A second row, the ribbon body, shows the groups of the chosen tab. Clicking the chosen tab again
  folds the body away; the choice and the fold are kept with the stored layout.
- Ribbon items are only command ids: a command without arguments is a button; a command with
  `entries` is a menu (`details.xrd-menu`) of its palette lines, with the palette's hint
  ("current", "on") shown. Unavailable commands are disabled with their reason as title.
- Tab state goes through `show_view` (`ribbon`, `ribbonOpen` args), like the other tabs.
- With the body open the workspace gives up the body's height; folded, it is as today. Minimum
  workspace height 640 px (rows need 612 px).
- Phones (< 768 px): no ribbon tabs or body; the quick-access strip stays.
- Every label in en and ko. Kit tokens only, radius 0, no gradients, blur, glow or soft shadows.

## Rows

- [x] 1. State: `RIBBONS` in `app.ts`, `app.ribbon`, `app.ribbonOpen`; `show_view` takes `ribbon`
      and `ribbonOpen`; `Layout` keeps `ribbon` and `ribbonOpen` (`prefs.ts` `cleanLayout`). Tests
      in `commands/core.test.ts` and the prefs test.
- [x] 2. Spec: `web/src/ribbon.ts`, the tabs, groups and items, and their rendering. Test
      `ribbon.test.ts`: every item is a registered command, every label exists in en and ko, a menu
      lists the command's entries, an unavailable command is disabled.
- [x] 3. Page: `index.html` row and body, `main.ts` render and delegate, `style.css`, workspace
      height, phone rule; strings in `strings.ts`.
- [x] 4. Browser QA on port 4318: every tab at 1440×900, 1280×800, 1024×768 and in Korean; no
      clipped label, no sideways scroll; fold and unfold; a menu command (sample pattern) and a
      button (Run fit) work from the ribbon; the tour's first step still points at Open files;
      the workspace bottom is no lower than before; phone 390×844 shows no ribbon; console clean.
- [x] 5. Docs: README workspace paragraph, CHANGELOG Unreleased.
- [x] F. `cd web && npm test`, `npm run build`, `cargo test` untouched; review; commit.
      Done: web 201 tests, tsc clean, build ok; `.litclaude/tmp/qa_p3k.mjs` 0 failed
      (evidence `.litclaude/evidence/clavisxrd-p3k-ribbon/`); interface probe 0 HIGH/MEDIUM. Review: no
      HIGH/MEDIUM; fixed aria-current on on/off hints, menu edge alignment kept across redraws
      (`data-end`), aria-controls only while open, no ribbon built on the phone. No Rust change.
