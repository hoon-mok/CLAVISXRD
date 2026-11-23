# clavisxrd-p2-5-workspace-release — Work Plan

Scope roots: /Users/woojin/.claude/skills/080_woojin-go-brand (read)
Scope roots: /Users/woojin/.claude/plugins/cache/wjgoarxiv-skills (read)

## TL;DR (For humans)

**What you'll get:**
- **Workspace.** The web app becomes a three-panel engineering workspace in your Terminalcore brand:
  - project tree on the left;
  - plot with residual and tick marks in the middle;
  - parameters and fit controls on the right;
  - results and log at the bottom: Rwp, cage occupancy ± σ, the MD thermal table.

  It exposes everything plans 2–4 built: fitting, CIF overlay, images, time-of-flight, GSAS-II projects, MD trajectories and exports.
- **Agent support.** Every action goes through one command list, which the buttons, Ctrl+K and an AI agent all share. An agent can connect in three ways: your own API key, your own `claude` through a small local bridge, or `opencode serve`.
- **Release.** v0.1.0 is prepared for deployment.

**Why this approach:** One command list keeps the UI, the palette and the agent consistent. The bridge only starts your own unmodified tools on your machine, so no login or token passes through a server we run.

**What it will NOT do:** No fitting on a phone (phones get view and overlay only). No hosted login service, and no imitating another app's login. ChatGPT and xAI sign-in ship only if their official third-party flows are confirmed.

**Effort:** XL
**Risk:** High — a big UI rebuild, plus a security-sensitive local bridge. The interface probe, brand lint, a security review and a real-browser check gate it.
**Decisions to sanity-check:**
- If ChatGPT or xAI sign-in cannot be confirmed as allowed for third-party apps, it is left out and the reason is recorded.
- The deploy push still needs your fresh yes at the very end.

Your next move: after plan 4 finishes, type `/litclaude:start-work plans/clavisxrd-p2-5-workspace-release.md`. This is plan 5 of 5.

---

> TL;DR (machine): XL, High risk. Typed command registry + project store, 3-panel workspace UI (brownfield Terminalcore) wiring fit/CIF/image/TOF/gpx/MD/export, phone view-only, in-app agent with BYO key / local bridge (claude stream-json + MCP tool relay) / opencode serve, CSP + PNA, release prep for v0.1.0; push gated.

## Scope

Series: P2-1 through P2-4 must be committed. This plan ends the v0.1.0 series.

Owner decisions:
- Spec F7/F8, from `.litclaude/deep-interview/clavisxrd-v2-spec.md:60-72`.
- 2026-11-24: batch, commit after the plan, push only with a fresh yes.

### Must have
1. **Command layer** (`web/src/commands/`): a typed registry. Each command has `id`, `title` (en/ko), `args` schema (JSON-schema subset), `destructive: boolean`, `run(args) → Promise<result>` and `available(state)`.
   - The project store (`web/src/project.ts`) holds `clavisxrd.project/v1` from P2-3, with undo for non-destructive edits.
   - Every UI action, the Ctrl+K palette (`palette.ts` consumes the registry) and the agent call the same commands.
   - Destructive commands need a confirmation dialog, also when an agent asks for them.
   - The DOM-poking closures in `main.ts:887-990` are replaced.
2. **Workspace UI**: brownfield, Woojin Go Terminalcore brand kept. Built through `Skill(design:frontend-ui-ux)` in the brownfield lane, with the brand tokens.
   - Layout:
     - a left tree: project, phases, histograms, images, trajectories, results;
     - a centre uPlot with obs/calc/bkg, a residual strip and per-phase tick rows;
     - a right panel with a parameter table (value, σ, refine flag, constraint marker), recipe stages and run/stop with progress;
     - a bottom panel with results and log: Rwp/GOF per stage, cage θ ± σ, hydration number, the MD Uiso table and warnings.
   - Resizable splitters and a keyboard-reachable tree.
   - Views:
     - structure table for any CIF overlay;
     - 2D image preview with the integrate action;
     - TOF axis;
     - MD panel: trajectory index, Uiso table, |⟨F⟩|² curve, "fix Uiso from MD";
     - export menu: bundle, CIF, CSV, project JSON, figure.
   - Phone (< 768 px): view and overlay only, with the fit controls and agent panel hidden behind a notice.
   - Every string is in en and ko (`i18n.ts`). The existing tour is updated to the new layout.
3. **Fit in a worker**: `web/src/fit-worker.ts` runs the P2-2 WASM fit with progress and cancel, so the UI stays responsive.
4. **Agent panel**, labelled "Claude Agent" for Claude; never "Claude Code" as a product name.
   - A tool-call loop whose tools are the command registry (schema → tool definitions) plus `get_project`.
   - Providers:
     - **(a) BYO API key:** Anthropic with the `anthropic-dangerous-direct-browser-access` header, OpenAI and xAI, if their browser CORS works. The key is kept in memory by default, with opt-in sessionStorage.
     - **(b) Local bridge.**
     - **(c) `opencode serve --cors <origin>`** with its pairing.
5. **Bridge package** (`bridge/`, npm name `clavisxrd-bridge`, `bin`, Node ≥ 20, no runtime dependencies beyond Node built-ins if feasible):
   - It listens on 127.0.0.1 only, on a fixed default port plus `--port`.
   - It prints a one-time pairing code. The page exchanges it for a session token.
   - An Origin allowlist (`https://clavisxrd.vercel.app`, `http://127.0.0.1:4317`, plus `--allow-origin`) and the `Access-Control-Allow-Private-Network` response header.
   - It spawns the user's own `claude` with the stream-json input/output flags verified in Todo 1, and an `--mcp-config` pointing at a stdio MCP server inside the bridge. That server relays tool calls to the page over WebSocket/SSE and returns the command results.
   - ChatGPT ("Sign in with ChatGPT", loopback PKCE) and xAI (device code) ship only if Todo 1 confirms an official flow that third-party apps may use. Otherwise they are left out, with the reason in the README.
   - Tokens stay in the bridge process memory or the user's OS-standard config dir, never in the page and never on a server.
6. **CSP and headers**: `connect-src` adds `http://127.0.0.1:*`, `ws://127.0.0.1:*` and the provider API origins actually used. Everything else stays as strict as today.
7. **Release prep (v0.1.0)**:
   - version labels (`Cargo.toml`, `web/package.json`, `bridge/package.json`, UI `version()`) read 0.1.0;
   - `CHANGELOG.md`;
   - README for all features;
   - NOTICE complete;
   - `bash scripts/check.sh` green;
   - the clean-copy check (as in P2-1 Todo 8);
   - a final `HANDOFF.md`.
   - The push and the Vercel live check happen after this plan, only with the owner's fresh yes.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No hosted OAuth proxy, no client-id impersonation, no Claude.ai login inside the app, no "Claude Code" as a product name.
- No gradients, blur, glow or soft shadows. Radius via token, stepped motion only, no fake data: empty states say what to load.
- No engine changes beyond bug fixes found by the UI. Any fix gets a regression test.
- No fit workflow on phones.
- No push, tag or publish (npm) during this plan. Publishing `clavisxrd-bridge` to npm is a separate owner decision after release.
- No writes outside the project. The brand-kit and probe folders are read only.
- No AI attribution.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- **Test decision:** TDD with vitest for commands, store, worker protocol, bridge (`node --test` in `bridge/`) and i18n completeness. `bash scripts/check.sh` is extended to run the bridge tests.
- **Manual-QA channels:**
  - **Browser:** the local vite preview at `http://127.0.0.1:4317`, driven with Chrome automation, with screenshots for each workflow: fit RA-style synthetic data, overlay a CIF, integrate the synthetic image, load a synthetic trajectory, export a bundle, run an agent command with confirmation.
  - **HTTP/tmux:** bridge pairing, Origin rejection and token checks with `curl -i`.
  - **Interface probe:** the `design:frontend-ui-ux` interface probe (320/390/768/1440, dark, reduced motion, 200 % zoom). It must exit 0 with no HIGH finding.
  - **Brand lint:** `python3 -B ~/.claude/skills/080_woojin-go-brand/adapters/web/scripts/brand_lint.py` on a copy of `web/index.html` + `web/src`. It must be clean.
- **Evidence:** `.litclaude/evidence/clavisxrd-p2-5-workspace-release/task-<N>.txt` plus screenshots.

## Execution strategy
### Parallel execution waves
- Wave 1: Todo 1 (agent protocol and policy verification), Todo 2 (command registry + project store).
- Wave 2: Todo 3 (workspace layout + views, after 2), Todo 4 (fit worker, after 2).
- Wave 3: Todo 5 (bridge, after 1), Todo 6 (agent panel + providers + CSP, after 1, 2, 5).
- Wave 4: Todo 7 (phone mode, tour, i18n, probe + lint), Todo 8 (release prep).
- Final wave F1–F4.

### Dependency matrix
| Todo | Depends on | Blocks | Can parallelize with |
| --- | --- | --- | --- |
| 1 | — | 5,6 | 2 |
| 2 | — | 3,4,6 | 1 |
| 3 | 2 | 7 | 4,5 |
| 4 | 2 | 7 | 3,5 |
| 5 | 1 | 6 | 3,4 |
| 6 | 1,2,5 | 7 | — |
| 7 | 3,4,6 | 8 | — |
| 8 | 7 | F1–F4 | — |

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [ ] 1. Verify agent protocols and provider policies
  What to do / Must NOT do:
  - Run `claude --help` locally to confirm the stream-json input/output flags, `--mcp-config`, `--allowedTools` and `--verbose` requirements.
  - Read the official docs (WebFetch, public pages only) for:
    - Anthropic browser access (`anthropic-dangerous-direct-browser-access`) and the third-party usage policy;
    - OpenAI "Sign in with ChatGPT" for third-party apps: client registration, loopback redirect, allowed use;
    - xAI device-code OAuth: endpoints, client registration, policy;
    - `opencode serve` flags and its pairing handshake;
    - Chrome Private Network Access rules for HTTPS → loopback.
  - Write `.litclaude/evidence/clavisxrd-p2-5-workspace-release/protocols.md` with URLs and dates, and a SHIP/OMIT decision per provider.
  - Default rule: OMIT unless an official page allows third-party use without impersonating another client id.
  - Must NOT send the owner's email or personal details anywhere, and must NOT sign in to anything.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 5,6
  References: `.litclaude/litresearch/agent-oauth/synthesis.md:3-14`.
  Acceptance criteria: `protocols.md` lists every provider with a source URL and a SHIP/OMIT line, and the flags are confirmed from the local `claude --help` output.
  QA scenarios: happy = the file exists with all rows; failure = a provider with no official source is marked OMIT. Evidence task-1.txt.
  Commit: Y | docs: agent protocol and provider policy notes

- [ ] 2. Command registry and project store
  What to do / Must NOT do:
  - `web/src/commands/{registry,schema,core}.ts` and `web/src/project.ts` hold every action in Must have 1: load data/CIF/image/gpx/trajectory, overlay, set parameter, set refine flag, add constraint, run/stop fit, integrate, MD Uiso, apply MD Uiso, export, settings, and clear (destructive).
  - The palette consumes the registry.
  - Must NOT leave any action outside the registry: a vitest scans `main.ts` and the views for `addEventListener` handlers that call engine functions directly.
  Parallelization: Wave 1 | Blocked by: — | Blocks: 3,4,6
  References: `web/src/main.ts:104-112,887-990`, `web/src/palette.ts:5-36`.
  Acceptance criteria: `cd web && npm test`. Every command validates its args against its schema. Destructive commands call the confirm hook. Project JSON round-trips. The registry-coverage test passes.
  QA scenarios: happy vitest; failure = an invalid arg returns a structured error. Evidence task-2.txt.
  Commit: Y | feat(web): command registry and project store

- [ ] 3. Three-panel workspace and views
  What to do / Must NOT do:
  - Load `Skill(design:frontend-ui-ux)`, brownfield lane, and keep the Terminalcore brand.
  - Build Must have 2 with the kit's `ui-*` classes and tokens: `.ui-app`, `.ui-panel`, `.ui-table`, `.ui-tabs`, plus new tree and splitter components in the same style. Wire every view to the commands.
  - Must NOT invent data. Empty states name the file to load.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 7
  References: `web/index.html`, `web/src/style.css`, `web/src/brand/css/components.css:203-317`, `web/src/brand/style/*.json`.
  Acceptance criteria: `npm test && npm run build`. The browser QA shows each workflow from the Verification strategy working on the preview, with screenshots saved.
  QA scenarios: happy = the browser workflows; failure = a fit started with no data shows the empty-state message, not an error. Evidence task-3.txt.
  Commit: Y | feat(web): three-panel engineering workspace

- [ ] 4. Fit worker
  What to do / Must NOT do: `web/src/fit-worker.ts` handles fit create/run/cancel with progress events. The UI shows stage progress and stays responsive.
  Parallelization: Wave 2 | Blocked by: 2 | Blocks: 7
  References: `web/src/md-worker.ts`, P2-2 WASM fit API.
  Acceptance criteria: a vitest of the worker protocol passes. In the browser, a synthetic fit completes, cancel stops it within 1 s, and the plot animates while it runs.
  QA scenarios: happy = browser; failure = cancel. Evidence task-4.txt.
  Commit: Y | feat(web): fit worker with progress and cancel

- [ ] 5. Local bridge package
  What to do / Must NOT do:
  - Build `bridge/` per Must have 5, with `node --test` covering:
    - pairing;
    - a bad Origin rejected with 403;
    - a missing or invalid token rejected with 401;
    - binding to 127.0.0.1 only;
    - the stdio MCP relay round-trip with a fake page client;
    - spawning a fake `claude` (a test script that speaks stream-json).
  - Providers marked OMIT in Todo 1 are not implemented.
  - Must NOT log tokens. Must NOT listen on 0.0.0.0.
  Parallelization: Wave 3 | Blocked by: 1 | Blocks: 6
  References: Todo 1 `protocols.md`.
  Acceptance criteria: `cd bridge && node --test` passes. `curl -i` from a disallowed Origin returns 403, saved as evidence. A `security-reviewer` subagent reviews `bridge/` and approves, or its findings are fixed.
  QA scenarios: happy tests + curl; failure = the Origin and token cases. Cleanup: the bridge process is killed and the port is free (`lsof -i :<port>` empty), recorded. Evidence task-5.txt.
  Commit: Y | feat(bridge): local agent bridge with pairing and Origin allowlist

- [ ] 6. Agent panel, providers and CSP
  What to do / Must NOT do:
  - The agent panel with the tool loop from Must have 4, the providers marked SHIP, and the CSP update.
  - Every tool call is shown in the log.
  - Destructive calls wait for the user's confirm.
  Parallelization: Wave 3 | Blocked by: 1,2,5 | Blocks: 7
  References: `web/index.html:8` (CSP), Todo 1 notes.
  Acceptance criteria:
  - A vitest with a mock provider runs a two-step tool loop (`get_project`, then `set_parameter`) and shows the confirm for `clear`.
  - Browser QA: the page on the preview pairs with the real bridge and runs one command through a fake `claude`.
  - A live `claude` run happens only if it is installed and the owner is signed in; it is never forced. If it is skipped, the reason is recorded.
  QA scenarios: happy = browser + bridge; failure = a wrong pairing code is refused. Evidence task-6.txt.
  Commit: Y | feat(web): agent panel with key, bridge and opencode providers

- [ ] 7. Phone mode, tour, i18n, interface probe and brand lint
  What to do / Must NOT do:
  - Phone view-only behaviour.
  - The tour is updated to the new layout.
  - An i18n completeness test: every key exists in en and ko.
  - Run the interface probe from the `design:frontend-ui-ux` skill folder across the full matrix, and fix HIGH findings (at most three rounds).
  - Run the brand lint.
  Parallelization: Wave 4 | Blocked by: 3,4,6 | Blocks: 8
  References: `web/src/tour.ts`, `web/src/i18n.ts`, `HANDOFF.md:47-48` (lint and probe commands).
  Acceptance criteria: the probe exits 0 with no HIGH finding, the brand lint is clean, `npm test` passes, and phone screenshots show no fit controls.
  QA scenarios: happy = probe + lint; failure = a missing ko string fails the i18n test. Evidence task-7.txt plus the probe output folder.
  Commit: Y | feat(web): phone view mode, tour and i18n completeness

- [ ] 8. Release preparation for v0.1.0
  What to do / Must NOT do:
  - Must have 7.
  - Extend `scripts/check.sh` with `cd bridge && node --test`.
  - The clean-copy check runs in the scratchpad, which is removed afterwards.
  - The final `HANDOFF.md` states that the only remaining step is the owner-approved push and live check.
  - Must NOT push, tag or npm publish.
  Parallelization: Wave 4 | Blocked by: 7 | Blocks: F1–F4
  References: `scripts/check.sh`, `vercel.json`, `README.md`, `NOTICE`, `CHANGELOG.md`.
  Acceptance criteria: `bash scripts/check.sh` exits 0 in the repo and in the clean copy, and `rg -n "0.1.0" Cargo.toml web/package.json bridge/package.json` shows all three.
  QA scenarios: happy = both runs; failure = n/a. Cleanup: the clean copy is removed. Evidence task-8.txt.
  Commit: Y | chore: v0.1.0 release preparation

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [ ] F1. Plan compliance audit
  - Every Must-have item maps to evidence.
  - Provider SHIP/OMIT decisions are honoured.
  - The spec's F1–F8 are all reachable in the UI: a checklist with a screenshot per feature.
- [ ] F2. Code quality review
  - A `code-reviewer` subagent reviews `web/src` and `bridge/`.
  - A `security-reviewer` subagent reviews the CSP, bridge and key handling.
  - Both approve, or their findings are fixed.
- [ ] F3. Real Manual-QA
  - Fresh browser run of all workflows on the preview, plus bridge curl checks, saved to `final.txt` with screenshots.
  - The preview server and bridge are stopped and the ports are free.
- [ ] F4. Scope fidelity
  - No hosted proxy, no impersonated client ids, no "Claude Code" product label (`rg -n "Claude Code" web/src bridge` shows only allowed mentions, such as docs saying "your own claude CLI").
  - No phone fit controls, and no push or tag happened.

## Commit strategy
- **Commit:** pre-approved on 2026-11-24. Commit by meaning after `start-work complete`.
- **Push and deploy:** after this plan completes, ask the owner for a fresh yes. Only then push `main`, which redeploys Vercel, and verify https://clavisxrd.vercel.app live in the browser.
- **Tag `v0.1.0` and npm publish of the bridge:** separate yeses.
- No AI attribution.
- **On resume:**
  - Re-read this plan.
  - P2-4 must be committed; otherwise STOP with `BLOCKED: P2-4 not complete`.

## Success criteria
- [ ] C001 | channel: cli | test: web vitest (commands, store, registry coverage) | scenario: every action is a validated command; destructive ones confirm
- [ ] C002 | channel: browser | test: preview workflows | scenario: fit, CIF overlay, image, TOF, gpx, MD, export all work in the workspace
- [ ] C003 | channel: browser | test: fit-worker vitest + preview | scenario: responsive fit with progress and cancel
- [ ] C004 | channel: http | test: bridge node --test + curl | scenario: pairing, Origin 403, token 401, loopback only, MCP relay
- [ ] C005 | channel: browser | test: agent vitest + preview with bridge | scenario: agent runs commands; destructive needs confirm
- [ ] C006 | channel: browser | test: interface probe + brand lint + i18n test | scenario: 0 HIGH, lint clean, en/ko complete, phone view-only
- [ ] C007 | channel: cli | test: scripts/check.sh | scenario: green in repo and clean copy; versions 0.1.0

## Done when

check: `bash scripts/check.sh`

## DoneClaim
start-work may claim done only when:
- C001–C007 pass with evidence;
- the security review approves;
- the provider decisions are recorded;
- the preview and bridge are stopped;
- no push, tag or publish happened.
