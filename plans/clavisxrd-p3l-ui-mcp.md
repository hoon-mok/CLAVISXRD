# clavisxrd-p3l-ui-mcp — Work Plan

## TL;DR (For humans)

**What you'll get:**
- Ribbon and toolbar buttons with a visible outline and a clean flat icon each.
- Buttons placed and sized for how people actually run a fit.
- A tidier workspace.
- An "Agent link" in place of the in-page chat: Claude Code, Codex or any other MCP-capable CLI connects to the open page and drives it. You see every call the agent makes in the page.

**Why this approach:**
- The page already runs everything through one list of commands, and the existing local helper already passes those commands to an agent over MCP. Turning that around, so your own CLI session is the agent, needs no new server and no new dependency.
- The icons are copied in from the Lucide set (ISC licence). No icon package is installed.

**What it will NOT do:**
- No chat inside the page and no API keys. The 12 providers and the sign-in flow are removed.
- No new npm or Cargo dependency, no change to the fitting engine, and no new page layout. The 3-pane workspace stays.
- No publishing of the helper to npm, push, tag or release without your yes.

**Effort:** Large
**Risk:** Medium. The browser has to reach the helper on your own computer from the live https site. Chrome's local-network permission prompt and Safari's rules can block this, and that can only be proven on the live page.
**Decisions to sanity-check:**
- Removing the in-page chat entirely.
- The helper's version 0.2.0 drops its chat mode.
- Until 0.2.0 is published, the setup line uses a copy of the repository instead of `npx`.

Your next move: type `go` to start, or ask for a review of the plan first. Full execution detail follows below.

---

> TL;DR (machine): Large, medium risk. Deliverables:
> - Outlined Lucide-icon ribbon and toolbar.
> - Usage-driven placement and workspace polish.
> - MCP Agent link (bridge `mcp` subcommand plus page link) replacing the in-page agent chat.
> - Visual QA and real MCP end-to-end QA.

## Scope

### Must have

1. **Outlines.** Every ribbon item and toolbar button has a visible outline at rest, of `--bw-rule` width in `--c-line-strong`. It gets a stronger border on hover, the focus ring stays, and the pressed or current state uses the accent. Tokens only, radius 0.
2. **Icons.** Every ribbon item, ribbon tab and toolbar button carries a flat line icon.
   - Source: Lucide SVGs pinned to one release, copied into `web/src/icons/`.
   - Drawing: `currentColor`, `aria-hidden="true"`; the label text stays.
   - Icon-only buttons are allowed only where the label is also the `aria-label` and the `title`.
3. **Placement from real use.** Placement follows a written usage walk-through (row 3) of the real flows:
   - load → instrument → phase → fit → inspect → export;
   - MD;
   - series.

   Each tab's first group holds its main action as a large icon-over-label button: File → Open, Phases → Add phase, Fit → Run fit/Calculate, Analyze → Series, Export → Save project. The rest follow the order of the flow.
4. **Agent link** in place of the Agent panel.
   - Bridge: `clavisxrd-bridge mcp` is a stdio MCP server for any CLI. It also listens on 127.0.0.1 for the page.
   - Pairing: one code, which the agent gets from the `link_status` tool and the user types in the page.
   - Tools: the page's command list. The page runs each call through the same registry with source `agent`. Destructive commands still ask the user. Every call is logged.
   - Sync: the agent reads the current state through the existing `list_files` and `get_results` commands.
5. **Removal.** The in-page chat is removed:
   - `web/src/agent/`, `web/src/views/agent.ts`, `web/src/signin.ts`, `web/public/oauth/`;
   - the provider strings and the `agent_*` commands;
   - the CSP provider hosts;
   - the bridge chat mode (`src/claude.mjs`, `src/codex.mjs`, the `/chat` and `/reset` routes, `--agent` and `--command`).
6. **Workspace polish, in place.** Title row, panel headers, spacing rhythm, empty states, and the ribbon's density at 1024, 1280 and 1440.
7. **Language and themes.** Every new string in en and ko; light and dark both checked.

### Must NOT have (guardrails, anti-slop, scope boundaries)

- No new npm or Cargo dependency, and no icon package. SVG files are copied in with their licence. No MCP SDK; the bridge keeps its hand-written JSON-RPC (`bridge/src/mcp.mjs` pattern).
- No change to the Rust engine or `web/pkg`.
- No new layout shell: no left rail and no merged panels. The tour's steps must still find their targets.
- No gradients, blur, glow, soft shadows or radius. No literal colours or sizes where a token exists.
- The bridge never reads local files for the agent in P3-L. The agent adds data only through the page's existing commands and samples. Listed under risks to revisit.
- No npm publish of the bridge, no push, no tag and no version bump of the web app without the owner's yes. The bridge's `package.json` version may go to 0.2.0 in the commit, but it is not published.
- Never commit HANDOFF.md. No AI attribution in commits. No ClathRiet name. MMFF naming unchanged.

## Verification strategy

> Zero human intervention: every verification step is agent-executed.

- **Tests:** written with the change (vitest for the web, `node --test` for the bridge). Each row's tests are listed in that row.
- **Manual-QA channels:**
  - Browser: `agent-browser` against `vite preview --port 4318`. Port 4317 belongs to another session.
  - MCP: a stdio JSON-RPC client script, plus a real `claude -p` run with `--mcp-config`.
  - Interface probe: `node /Users/woojin/.claude/plugins/cache/wjgoarxiv-skills/design/0.3.2/skills/frontend-ui-ux/scripts/interface-probe.mjs`.
  - Independent check: Skill(design:visual-qa).
- **Evidence:** `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-<N>/`. Each row's note in this plan names its evidence.

## Execution strategy

### Parallel execution waves

- **Wave 1** (independent files): rows 1 (icons), 2 (bridge MCP mode), 3 (usage walk-through).
- **Wave 2:** row 4 (page Agent link and removal), then rows 5 → 6 (ribbon, then workspace). Rows 5 and 6 share `style.css`, `ribbon.ts` and `main.ts`, so they run in sequence. Row 4 touches `main.ts` and `strings.ts` too, so it runs before 5 in the same lane.
- **Wave 3:** row 7 (docs), row 8 (QA: visual and MCP end to end).
- **Final:** F1–F4.

### Dependency matrix

| Row | Needs first | Same lane as | Runs with | Who must act besides Claude |
| --- | --- | --- | --- | --- |
| 1 | — | web/src/icons (new) | 2, 3 | — |
| 2 | — | bridge/ | 1, 3 | — |
| 3 | — | notes/ (read-only UI walk) | 1, 2 | — |
| 4 | 2 | web/src (main.ts, strings.ts, commands) | — | — |
| 5 | 1, 3, 4 | web/src (style.css, ribbon.ts, main.ts) | — | — |
| 6 | 5 | web/src (style.css, views) | — | — |
| 7 | 4, 5, 6 | README, CHANGELOG, bridge/README | 8 | — |
| 8 | 4, 5, 6 | port 4318, port 43117 | 7 | Owner: on the live site after a deploy, accept Chrome's local-network prompt (only after the owner OKs a push) |

Orchestration: single lane

## Todos

> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->

- [x] 1. Lucide icon set, copied in, with a vnode helper
  Fetched: lucide-static 0.469.0 (ISC), tarball shasum edf4eb55476fa1b2ae1e1c1922152365dec66854, in the work's temp folder.
  Built: `web/src/icons/icons.ts` (55 icons as element tuples), `LICENSE-lucide.txt`, `icon()`/`withIcon()` in `views/common.ts`, polygon/ellipse in the vdom SVG set, `src/icons/icons.test.ts`. The first build read attribute names without digits, so 4 `<line>` shapes have no coordinates; the test caught it; the fixed generator ran again and 172 of 172 pass. A copy of the tarball is kept in `.litclaude/tmp/`. NOTICE has the Lucide paragraph. Evidence `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-1/vitest.txt`.
  **What to do:**
  - Fetch one pinned Lucide release (record the version and URL) into the scratchpad. Copy only the SVGs used into `web/src/icons/`:
    - one per ribbon item and tab (`web/src/ribbon.ts` `RIBBON`);
    - one per toolbar button (`main.ts` toolbar: Open files, Undo, Redo, Run fit, Stop, Save);
    - the Agent link status.
  - Store them as `web/src/icons/icons.ts`: `export const ICONS: Record<IconName, string>`, holding each icon's inner SVG elements, with a header naming the source and licence.
  - Add `icon(name, size?)` in `views/common.ts`. It returns `h("svg", { class: "xrd-icon", viewBox: "0 0 24 24", "aria-hidden": "true", fill: "none", stroke: "currentColor", "stroke-width": 1.75, "stroke-linecap": "round", "stroke-linejoin": "round" })`.
    - Check how `ui/vdom.ts` creates elements. SVG needs `createElementNS`; add namespace support if it is missing, with a test.
    - The inner markup must render without `innerHTML` from untrusted input. The strings are our own constants, but prefer parsing them into vnodes at build or module load.
  - Lucide's ISC licence text goes in `web/src/icons/LICENSE-lucide.txt` and a NOTICE paragraph.

  **Must NOT do:** no npm package, no icon font, no remote fetch at runtime.

  **Parallelization:** Wave 1 | Blocked by: — | Blocks: 5

  **References:**
  - `web/src/ui/vdom.ts`: `h` and `render`.
  - `web/src/views/common.ts`: `btn`.
  - `web/src/ribbon.ts`: `RIBBON`.
  - `NOTICE`.
  - `web/index.html` CSP: `img-src 'self' data:`, `style-src 'self'`. Inline SVG elements are fine.

  **Acceptance criteria:**
  - `cd web && npx vitest run src/icons` passes:
    - every `IconName` used in `ribbon.ts` and `main.ts` exists in `ICONS`;
    - `icon()` renders an `svg` in the SVG namespace with `aria-hidden`;
    - no icon string contains `<script`, `on*=` or `href`.
  - `npx tsc --noEmit -p .` is clean.

  **QA scenarios:**
  - Happy path: render one icon in vitest jsdom and check `namespaceURI === "http://www.w3.org/2000/svg"`.
  - Failure path: an unknown name is a type error (a tsc check in a `// @ts-expect-error` test).
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-1/vitest.txt`.

  **Commit:** N (one commit after F).

- [x] 2. Bridge `mcp` subcommand: stdio MCP for any CLI, page link on 127.0.0.1, chat mode removed
  **What to do:**
  - `bridge/bin/clavisxrd-bridge.mjs`: a new subcommand `mcp`, the only mode, with `--port` (default 43117) and `--allow-origin` (repeatable), plus `--help` and `--version`.
    - Drop `--agent`, `--command` and `--claude`.
    - Port in use: the MCP server still starts. `link_status` then answers "another session holds the page link on port N; close it or start with --port".
  - `bridge/src/server.mjs`: keep origin checking (`allowedOrigin`), pairing (`/pair`: a one-time code, five tries, bearer token) and the token rules. Routes:
    - `GET /listen`: Bearer. It streams NDJSON lines `{"call":{id,name,args}}`, or `{"tools":true}` when the agent asks for the list. A keep-alive line comes every 20 s. One listener at a time; a new one replaces the old.
    - `POST /tools`: the page sends `{tools}`, its registry `tools()`, after it pairs and whenever the list changes.
    - `POST /tool`: `{id, text, isError}`, the answer to a call.
    - `POST /unpair`.
    - `/chat` and `/reset` are removed.
  - `bridge/src/mcp.mjs` becomes in-process; there is no relay env. The stdio JSON-RPC loop answers:
    - `initialize` with the `tools` capability and `listChanged: true`;
    - `tools/list`: the page's tools plus `link_status`;
    - `tools/call`: forwarded to the page and answered with its reply.
      - No page: `{isError: true, text: "CLAVISXRD is not linked. Open the page, choose Agent link and type the code <code>."}`.
      - A call waits up to 10 min; a fit may run long.
    - It sends `notifications/tools/list_changed` when the page pairs, unpairs or sends a new list.
    - `link_status` returns: linked or not, the pairing code when not, the page origin and the port.
    - Stdout carries JSON-RPC only. Every log line goes to stderr.
  - Delete `bridge/src/claude.mjs`, `bridge/src/codex.mjs`, `bridge/src/talk.mjs` (if it is unused after the change), `fixtures/fake-claude.mjs` and `fixtures/fake-codex.mjs`.
  - `bridge/package.json`: version 0.2.0 and a new description: "Links the CLAVISXRD page to your own agent CLI over MCP". Not published.

  **Must NOT do:**
  - No dependency.
  - No listening on anything but 127.0.0.1.
  - No file reads for the agent.
  - The token is never written to argv or to disk.

  **Parallelization:** Wave 1 | Blocked by: — | Blocks: 4, 8

  **References:**
  - `bridge/src/server.mjs`: routes at lines 155–186, `allowedOrigin` at lines 33–39, pairing.
  - `bridge/src/mcp.mjs`: the JSON-RPC loop and `VERSIONS`.
  - `bridge/bin/clavisxrd-bridge.mjs`: arg parsing and EADDRINUSE at line 67.
  - `bridge/test/bridge.test.mjs`.
  - `bridge/README.md`.

  **Acceptance criteria:** `cd bridge && node --test` passes. The new tests drive the subcommand as a child process over stdio and use a fake page with `fetch`:
  1. `initialize` and `tools/list` before pairing return only `link_status`.
  2. `link_status` gives a code. `/pair` with a wrong origin → 403; with a wrong code ×5 → closed; with the right code → token.
  3. After the page posts `/tools`, a `list_changed` notification arrives and `tools/list` includes them.
  4. A `tools/call` reaches `/listen` as a call line. The page's `/tool` answer comes back as the MCP result.
  5. With no page, a call gives an `isError` message with the code.
  6. Port in use → `link_status` says so, and the process stays up.
  7. Stdout never holds a non-JSON line.

  **QA scenarios:**
  - Happy path: the scripted client in tests 2–4.
  - Failure path: tests 5 and 6.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-2/node-test.txt`.

  **Commit:** N.

- [x] 3. Usage walk-through: where each action should live
  Done: `notes/p3l-usage.md` (four flows, clicks before/after, group order for all six tabs). Flow (a) in a real browser is the P3-K QA evidence (`.litclaude/evidence/clavisxrd-p3k-ribbon/task-4/`); the new screenshots come in row 8.
  **What to do:**
  - In the running preview (`vite preview --port 4318`), perform the real flows and count clicks and pointer travel. Note where each step's control sits today: ribbon tab and group, side panel tab, toolbar or palette.
    - (a) Load the sample sII THF pattern, set the instrument and wavelength, add the sII reference, Calculate, Run fit, read Rwp and occupancy, save the project.
    - (b) MD: load a .gro sample frame, see its pattern, apply Uiso.
    - (c) Series: load several patterns, run the series, save the series CSV.
    - (d) Export a figure and the CIF.
  - Write `notes/p3l-usage.md`, containing:
    - a table of step → current place → clicks → proposed place;
    - the proposed group order per ribbon tab;
    - the main action per tab;
    - which ribbon items are rarely used and should go to the end or stay palette-only;
    - toolbar contents: keep Open, Undo, Redo, Run fit/Stop and Save; decide whether Search ⌘K joins it.

  **Must NOT do:** no code change. Moving controls between side panels is only a proposal here, and row 5 or 6 applies it only if it needs no new layout.

  **Parallelization:** Wave 1 | Blocked by: — | Blocks: 5, 6

  **References:**
  - `web/src/ribbon.ts` `RIBBON`.
  - `web/src/main.ts` toolbar (lines ~200–215).
  - README "workspace" table (line ~74).
  - `.litclaude/tmp/qa_p3k.mjs`: agent-browser helpers to reuse.

  **Acceptance criteria:** `notes/p3l-usage.md` exists with the four flows, a click count before and a target after each, and a group order for all six tabs.

  **QA scenarios:**
  - Screenshots of each flow's key step.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-3/*.png`, plus the note.

  **Commit:** N. The note is committed with the plan if the owner wants it; `notes/` is local by default. Check `.gitignore`.

- [x] 4. Page Agent link replaces the Agent panel; in-page chat removed
  Done: `web/src/link.ts`, `web/src/views/link.ts`, commands `link_pair`/`link_unlink`/`copy_text`; chat, OAuth and provider hosts removed; 169 tests, tsc, build green (`.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-4/vitest.txt`). Labels name the commands `claude`/`codex`: the i18n test forbids the product name in the page.
  **What to do:**
  - New `web/src/link.ts`, class `Link`:
    - State: `{ status: "off"|"pairing"|"linked"|"lost", origin, port, calls: {at, name, ok}[] }`.
    - `pair(code, port = 43117)`: POST `/pair` → token, kept in memory only.
    - Then `POST /tools` with `reg.tools()`, and open `GET /listen`, read as a stream.
    - For each call: `reg.run(name, args, "agent")`. A destructive command keeps its confirm. The answer is POSTed to `/tool` as JSON text of the command result, or as `isError` with the reason, using the same text format the old agent tool results used (see `agent/agent.ts`).
    - After any `available()` change the tools list can stay as it is: the command answers "not available: <reason>".
    - A dropped stream reconnects with backoff (1, 2, 4… up to 30 s) while the token is valid. A 401 → `lost`, asking to pair again.
    - `unpair()` → `POST /unpair` and clear the state.
  - Commands, replacing `agent_*`:
    - `link_pair {code, port?}`;
    - `link_disconnect`.
    - Both are `noAgent` and group `gAgent`, renamed to "Agent link" / "에이전트 연결".
  - `web/src/views/link.ts`, the Agent tab content:
    - Status with icon and text: not linked / waiting / linked · origin / lost.
    - Three setup lines, each with a Copy button (`navigator.clipboard`) and a JSON config block:
      - Claude Code: `claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp`;
      - Codex: `codex mcp add clavisxrd -- npx -y clavisxrd-bridge mcp`. Verify the exact Codex syntax with `codex mcp add --help` and correct the line if needed;
      - Other CLIs: `{"mcpServers":{"clavisxrd":{"command":"npx","args":["-y","clavisxrd-bridge","mcp"]}}}`.
    - While 0.2.0 is unpublished, show the repository line too: `node bridge/bin/clavisxrd-bridge.mjs mcp`. Row 7 decides whether the npx line shows yet.
    - A note: the bridge must allow this page's origin. Add `--allow-origin <this origin>` for a local preview.
    - The code field and Pair button.
    - The last 20 calls (time, command, ok/failed).
  - The `SIDES` id `agent` stays, so stored layouts keep working. The tab label is `agentLink`.
  - Remove `web/src/agent/` (agent.ts, oauth.ts, providers.ts, agent.test.ts), `web/src/views/agent.ts`, `web/src/signin.ts`, `web/public/oauth/`, every `ag*` string that only the chat used (en and ko), and `agent_*` commands with their `whyAgentRunning` and `whyNoAgent` uses.
  - `app.agent` becomes `app.link`. `index.html` CSP `connect-src` becomes `'self' http://127.0.0.1:*`, with no provider hosts.
  - Remove the provider hosts from any `vercel.json` header if they are listed there.

  **Must NOT do:**
  - No key storage.
  - No call that bypasses `reg.run` or the confirm.
  - Commands marked `noAgent` stay hidden from the tool list.

  **Parallelization:** Wave 2 | Blocked by: 2 | Blocks: 5, 7, 8

  **References:**
  - `web/src/app.ts:3,13,217`.
  - `web/src/commands/core.ts:3-5,123,1882,2220-2270` (the `agent_*` commands).
  - `web/src/commands/registry.ts:26-35,93-103` (`tools()`, `run`, the destructive confirm at line 65).
  - `web/src/main.ts:24` (`openSignIn`).
  - `web/src/views/agent.ts`.
  - `web/src/agent/agent.ts:17-26,286` (the tool format and system text).
  - `web/index.html:7-8` (the CSP).
  - `web/src/strings.ts` (`ag*` keys).
  - `web/src/commands/core.test.ts` (agent tests to replace).

  **Acceptance criteria:**
  - `cd web && npx vitest run` passes. New `src/link.test.ts`, with a fake bridge from a stubbed `fetch` and ReadableStream:
    - pair → tools posted → a call runs `calculate` through the registry and answers;
    - a destructive call waits for the confirm, and a "no" answer gives `isError`;
    - a 401 on listen → `lost`;
    - reconnect after a dropped stream;
    - `noAgent` commands are not in the posted tools.
  - `grep -rn "providers\|oauth\|signin\|agent_key" web/src web/index.html web/public` → nothing.
  - `npx tsc --noEmit -p .` is clean, and `npm run build` succeeds.

  **QA scenarios:**
  - Covered by row 8's end-to-end run.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-4/vitest.txt`.

  **Commit:** N.

- [x] 5. Ribbon and toolbar: outlined icon buttons, placement from the walk-through
  Partly done: outlines, the larger first step per tab, Fit › Run fit, View › Reset zoom and the Panels group removed (tests green, every tab one row at 1440 en and 1280 ko).
  Icons in: every ribbon item, menu, toggle (the `[ ]` marker gone) and tab, the toolbar (Undo/Redo icon-only with their names as aria-label and title), Open files and the Agent link status. Owner's request: the site bar row is 48 px instead of the kit's 64. Group names and the drop hint hide below 1680; File labels shortened (Image, GSAS-II). Every tab one row at 1440 en dark and 1280 ko light (`.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-5/`). Main buttons keep the icon beside the label, not above it: above would raise the ribbon and push the workspace bottom past P3-K's.
  Evidence `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-5/vitest.txt`.
  **What to do:**
  - `ribbon.ts`:
    - Every `Item` gains `icon: IconName`, and so does every tab.
    - Each tab's first group is its main action, rendered large: `xrd-ribbon__main`, with the icon (20 px) above the label and the group's full height.
    - Other items are small: a 16 px icon before the label.
    - Groups and items are reordered per `notes/p3l-usage.md`. Items the note marks rare move to the end of their tab.
    - Menus and toggles keep their behaviour. A toggle shows its icon plus the pressed state: accent border and fill token, instead of the `[ ]` text marker. Keep `aria-pressed`.
  - `style.css`:
    - `.xrd-ribbon__items .ui-btn` gets an outline at rest (`border: var(--bw-rule) solid var(--c-line-strong)`), a hover border in `--c-ink-2`, a visible focus ring, and a disabled state that shows a dashed border with `--c-ink-3` text.
    - Spacing comes from tokens. Main buttons have a 64 px minimum width.
    - The 1440/1280/1024 rules are rechecked: every tab must still fit one row at 1280 in en and ko, and labels may hide only below 1280, where they become `aria-label` and `title`.
  - Toolbar (`main.ts`): icons on Open files, Undo, Redo, Run fit/Stop and Save, plus the changes from the note.
  - Ribbon tabs: a 16 px icon before each tab name.

  **Must NOT do:**
  - No new command.
  - No icon without an accessible name.
  - No shadows or radius.
  - Do not break the tour: the target `#open-files` must stay.

  **Parallelization:** Wave 2 | Blocked by: 1, 3, 4 | Blocks: 6

  **References:**
  - `web/src/ribbon.ts` (`RIBBON`, `menu()`, `ribbonTabs`, `ribbonBody`).
  - `web/src/style.css:1263-1370`.
  - `web/src/main.ts` toolbar (~200–215) and `fitSpace`.
  - `web/src/strings.ts` `rb*`.
  - `web/src/commands/core.test.ts` describe "the ribbon".
  - `web/src/workspace.test.ts`.

  **Acceptance criteria:**
  - The existing ribbon tests are updated, and they pass with new assertions:
    - every item and tab has an icon that exists;
    - each tab's first group is a main button;
    - disabled items keep their reason as `title`.
  - `npx vitest run`, tsc and build are green.

  **QA scenarios:**
  - Row 8 covers the visuals.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-5/vitest.txt`.

  **Commit:** N.

- [x] 6. Workspace polish in place
  Done: every ribbon tab fits one row at 1440 (en, dark) and 1280 (ko, light); the workspace bottom is 868 at 1440×900, the same as P3-K. Plot and Results empty states carry their next action (Pattern, THF sample, Run fit). Export labels shortened, full names stay in the title. Tab strips all 40 px, side section titles one size (13 px). At 1024 the stacked layout lets the ribbon wrap to two rows, by design. Evidence `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-6/`.
  **What to do:**
  - Apply the note's in-place proposals:
    - Title row: align the heights of title, tabs and toolbar to one baseline.
    - Panel tab strips: one height, with the icon-free text kept.
    - Section headers in Inspector, Parameters and Fit: one type size and rule.
    - Empty states (Plot `[ EMPTY ]`, Results, Structures, MD): the next action as a button, using existing commands, e.g. Open files and Sample.
    - Spacing on the 4/8 scale.
  - Re-measure the workspace height (`--ws-top`): it must not end lower than in P3-K at 1440×900.
  - Recheck the light and dark themes.

  **Must NOT do:**
  - No new layout or panels.
  - No moved panel tabs unless the note shows a measured gain, and the tour steps still resolve.
  - No literal colours.

  **Parallelization:** Wave 2 | Blocked by: 5 | Blocks: 7, 8

  **References:**
  - `web/src/style.css` (workspace, `.xrd-space`, panel rules).
  - `web/src/views/*.ts` (empty states).
  - `web/src/tour.ts` (step targets).
  - `web/src/brand/css/tokens.css`.
  - `notes/p3l-usage.md`.

  **Acceptance criteria:**
  - `npx vitest run` is green; the tour test still finds every target.
  - The workspace bottom at 1440×900 is ≤ its P3-K value: the screenshot `.litclaude/evidence/clavisxrd-p3k-ribbon/task-4/file-1440x900.png` puts the workspace bottom at about 868 px.

  **QA scenarios:**
  - Row 8.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-6/`.

  **Commit:** N.

- [x] 7. Docs: Agent link, icons, ribbon
  Done: README "Agent link (MCP)" (repository command first, npx after the 0.2.0 release), privacy, features cell, contents and workspace row; `bridge/README.md` rewritten for `mcp`; CHANGELOG Unreleased has the three entries. The NOTICE Lucide paragraph goes in with row 1. Evidence `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-7/grep.txt`.
  **What to do:**
  - README:
    - Replace "The agent panel" with "Agent link (MCP)". Give the setup per CLI (the Claude Code and Codex lines and the JSON config), the pairing steps, what the agent can and cannot do (only the page's commands, with confirm), and that it works with the page open in a browser on the same computer.
    - Update the features table cell and the privacy paragraph: the CSP now allows only the page and 127.0.0.1, and no provider is contacted by the page.
    - Update the workspace table row "Agent".
  - `bridge/README.md`: rewrite it for the `mcp` subcommand: its routes and options, and the removed chat mode.
  - CHANGELOG Unreleased:
    - "Web: Agent link replaces the in-page agent";
    - "Web: ribbon and toolbar icons and outlines";
    - "Bridge 0.2.0: `mcp` subcommand; chat mode removed".
  - NOTICE: the Lucide ISC paragraph, done in row 1; check it here.
  - Decide the npx line: if 0.2.0 is not published at the time of commit, the README shows the repository command first and the npx command marked "after the 0.2.0 release".

  **Must NOT do:** no ClathRiet name, no "Merck", no claim that the agent can open local files.

  **Parallelization:** Wave 3 | Blocked by: 4, 5, 6 | Blocks: F

  **References:**
  - README lines 26, 34, 49, 74, 79 and 119–130.
  - `bridge/README.md`.
  - `CHANGELOG.md` Unreleased.
  - `NOTICE`.

  **Acceptance criteria:** `grep -n "API key\|OpenRouter\|sign in" README.md` shows no chat-provider text, and the README links resolve (the anchor `#agent-link-mcp` exists).

  **QA scenarios:**
  - A read-through.
  - Evidence: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-7/grep.txt`.

  **Commit:** N.

- [x] 8. QA: visual matrix and a real MCP end to end
  Done within the guard: the scripted MCP end to end passes 18 of 18 (rerun after F2: 18 of 18) (`.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-8/mcp-scripted.txt`). The visual matrix `qa_p3l.mjs` reports 0 failed: 12 combinations × 6 tabs (outlines, icons in the SVG namespace, names, no clipping or sideways scroll, main first, one row at ≥ 1280), workspace bottom 868, toggle, tour target, phone and console (`task-8/qa.txt`, `console.txt`, screenshots). To fit English at 1280: tighter ribbon padding below 1440 and short labels "Reset layout" and "Tour".
  IMPOSSIBLE: the interface probe and Skill(design:visual-qa) run scripts from the design plugin's folder, which the start-work guard refuses outright (a host tool's home folder); they can run only outside this work.
  Cleanup: `task-8/cleanup.txt`.
  Left to the owner: a single `claude -p` run starts its own bridge, whose pairing code only that run sees, so the page cannot pair during it; the real-CLI check is left for the owner in an interactive `claude` session.
  **What to do:**
  - **Build and serve:** `cd web && npm run build && npx vite preview --port 4318 --strictPort`.
  - **Visual QA script** `.litclaude/tmp/qa_p3l.mjs` (agent-browser):
    - Every ribbon tab at 1440×900, 1280×800 and 1024×768, in en and ko, light and dark.
    - Checks:
      - every ribbon button shows its outline (computed border width > 0 and colour not transparent);
      - every button has an `svg.xrd-icon`;
      - no clipped label and no sideways scroll;
      - the main button is first per tab;
      - toggles change `aria-pressed`;
      - the tour's first step targets Open files;
      - the workspace bottom is ≤ P3-K's;
      - phone 390×844 shows no ribbon and the toolbar icons fit;
      - the console is clean.
  - **Interface probe** with `--out` into the evidence folder: 0 HIGH. Fix any MEDIUM or say why it stays.
  - **Skill(design:visual-qa)**, run as an independent check on the same URL, with its report saved.
  - **MCP end to end, scripted:**
    - Start `node bridge/bin/clavisxrd-bridge.mjs mcp --allow-origin http://127.0.0.1:4318` under a small stdio client script (`.litclaude/tmp/mcp_client.mjs`).
    - The client calls `link_status` and takes the code. agent-browser opens Agent link, types the code and pairs.
    - The client checks `tools/list` (it now holds the page commands), then calls `load_sample` (or the sample command's real id) with the sII THF pattern, then `calculate`, then `get_results`.
    - Assert that the page shows the pattern and the log rows "agent", and that `get_results` returns numbers.
    - Then a destructive command: the page shows the confirm; agent-browser clicks Cancel, and the call returns `isError`.
  - **MCP end to end, real CLI:**
    - `claude -p "Use the clavisxrd tools: report link_status, then load the sII THF sample and calculate; report Rwp" --mcp-config <file> --allowedTools mcp__clavisxrd --permission-mode dontAsk`, with the page already paired, run through a config pointing at the repository bridge.
    - Save the transcript. If `claude` is not installed or not signed in, record BLOCKED with the reason; the scripted run remains the proof.

  **Must NOT do:**
  - Never use port 4317.
  - Do not leave servers running: record cleanup.
  - Do not use the live site; that is post-push and only with the owner's OK.

  **Parallelization:** Wave 3 | Blocked by: 4, 5, 6 | Blocks: F

  **References:**
  - `.litclaude/tmp/qa_p3k.mjs`: helpers, console hooks, the overflow check.
  - The interface-probe path in "Verification strategy".
  - `bridge/README.md`.

  **Acceptance criteria:**
  - `node .litclaude/tmp/qa_p3l.mjs` → "0 failed".
  - The probe exits with 0 HIGH.
  - The scripted MCP run asserts pass.
  - The `claude -p` transcript shows tool calls and a Rwp value, or BLOCKED with the reason.

  **QA scenarios:**
  - Evidence in `.litclaude/evidence/clavisxrd-p3l-ui-mcp/task-8/`: the screenshots, `qa.txt`, `console.txt`, the probe folder, `visual-qa.md`, `mcp-scripted.txt`, `mcp-claude.txt` and `cleanup.txt`.

  **Commit:** N.

## Final verification wave

> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.

- [x] F1. Plan compliance audit (litclaude:lit-verifier). Every Must-have is met, with its evidence path.
  Done: three findings, two fixed and one shown not to be a defect by a test; `.litclaude/evidence/clavisxrd-p3l-ui-mcp/final/f1-f3.txt`.
- [x] F2. Code quality review (litclaude:quality-reviewer) of `web/src/link.ts`, `bridge/src/*` and `ribbon.ts`: token handling, stream reconnect, stdout purity and the confirm path.
  Done: no critical or high; M1–M3 and L4, L5, L6, L8 fixed with tests; L7 and L9 left; `final/f1-f3.txt`.
- [x] F3. Real Manual-QA. Row 8's evidence is reread, and the scripted MCP run is repeated once after the review fixes.
  Done: tsc, 176 web and 20 bridge tests, the visual matrix (0 failed) and the scripted MCP run (18 of 18) after the fixes; `final/f1-f3.txt`.
- [x] F4. Scope fidelity. No dependency added (`git diff web/package.json bridge/package.json` shows only the version and description), no Rust or `web/pkg` change, and no layout shell change.
  Done: `.litclaude/evidence/clavisxrd-p3l-ui-mcp/final/f4-scope.txt`.

## Commit strategy

After F, local commits, one per concern:
- `feat(bridge): an mcp subcommand that links the page to any agent CLI; chat mode removed`
- `feat(web): Agent link over MCP replaces the in-page agent`
- `feat(web): outlined ribbon and toolbar buttons with icons, placed for the fit flow`
- `style(web): workspace polish`
- `docs: Agent link, bridge 0.2.0, icons`
- `chore(plan): P3-L plan, every row ticked`

No AI attribution. Pushing, publishing bridge 0.2.0 to npm and any tag each wait for the owner's yes.

## Success criteria

- A user adds one line to Claude Code or Codex, pairs once, and the agent loads a sample, calculates and reads the results on the open page, with each call visible in the page log.
- Every ribbon and toolbar button is outlined and carries an icon. Each tab leads with its main action, and the en and ko layouts fit one row at 1280.
- The in-page chat, provider keys and sign-in are gone, and the CSP is reduced to the page and 127.0.0.1.

## Done when

- Rows 1–8 and F1–F4 are ticked, with evidence.
- `cd web && npm test && npm run build` passes, and `cd bridge && node --test` passes.
- `node .litclaude/tmp/qa_p3l.mjs` reports 0 failed, and the probe reports 0 HIGH.

## Risks to revisit

- The live https page reaching `http://127.0.0.1:43117` is the same path the old bridge used. Chrome's Local Network Access prompt and Safari's mixed-content rules may block or prompt. This is UNPROVEN on the live site until a deploy, so the README must name the prompt.
- Two CLI sessions each start a bridge: the second gets EADDRINUSE and reports it through `link_status`. Sharing one page between two agents is out of scope.
- The agent cannot add the user's own files (the page needs a drop). A later plan could let the bridge send a file the user names, as an explicit opt-in.
- Until bridge 0.2.0 is published, `npx -y clavisxrd-bridge mcp` runs the old 0.1.0, which has no `mcp` subcommand. Publishing needs the owner's yes.

check: `cd web && npm test && npm run build && cd ../bridge && node --test`
