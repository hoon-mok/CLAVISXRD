# clavisxrd-p3m-connect-guide — Work Plan

## TL;DR (For humans)

> **Changed on 2026-12-07 by the owner:** a coded demo replaces the screen recordings. The four registration lines are proven with each CLI (task-1 evidence); the demo replays a real MCP session with the bridge (tool calls, arguments and answers verbatim, the page's own screenshots), while the agent's words and each CLI's terminal look are drawn for the demo and the demo says so. Video, captions, MP4/WebM, per-CLI recordings and "not verified" marks are dropped. The rows below are authoritative. On 2026-12-08 the owner swapped Gemini CLI for Antigravity CLI (`agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp`, proven in task-1/antigravity.txt).

**What you'll get:**
- The Agent link tab: four cards with each CLI's logo and name (Claude Code, Codex CLI, Antigravity CLI, OpenCode), the chosen CLI's line with copy, a self-playing demo, and the pairing form with a localized error.
- "How it works" opens a full-screen guide in five steps: how it connects, add, link, talk (the session word for word), and every command an agent can and cannot run.
- No change to the engine, the bridge protocol or the agent tool list; no new dependency; no push, tag, bump or publish without your yes.

## Todos

- [x] 1. Verify the four registrations and capture a real session
  - (Changed 2026-12-07 by the owner: a coded demo replaces screen recordings, so no CLI logins are needed.)
  - Each CLI registers `clavisxrd` in a scratch folder and lists it: `.litclaude/evidence/clavisxrd-p3m-connect-guide/task-1/<cli>.txt`.
  - The live page is paired with the published bridge, and the demo's calls are made over MCP (link_status, load_sample, add_phase, run_fit). Their answers are kept verbatim in `web/src/guide/session.json` and the evidence folder.
  - Screenshots of the page after each step, en/ko × dark/light, go to `web/public/guide/`.
- [x] 2. Logos with provenance
  - Fetch the official SVGs for Anthropic/Claude, OpenAI/Codex, Google Gemini and OpenCode.
  - Keep them unchanged in `web/src/brands/`, with `SOURCES.md` and a NOTICE entry.
  - Test that each file is an SVG with no script, `on*` or external href.
- [x] 3. Coded demo
  - A self-playing demo per CLI: its terminal (typed register line, the agent asking link_status, the real tool calls and answers) beside the page (the pairing code typed, then the real screenshots, zoomed on what changed).
  - Agent prose is written for the demo and is marked as a re-creation; tool names, arguments and answers are verbatim.
  - Play/pause, restart, step dots; reduced motion shows the steps without movement; follows language and theme.
- [x] 4. Agent link tab: provider cards, line, demo, pairing (with a localized error and the Chrome permission hint); the stale repo line removed; tests.
- [x] 5. Full-screen guide: five steps, a real-transcript step and a registry-generated catalogue; dialog keyboard and focus; tests.
- [x] 6. Docs:
  - README and bridge README with the four lines and a GIF recorded from the demo, for GitHub;
  - CHANGELOG;
  - bridge `--help` lines and version 0.2.1, held until your yes.
  - BLOCKED: the version bump to 0.2.1 and its publish wait for the owner's yes; the help text and README are changed.
- [x] 7. QA:
  - the visual matrix on the tab and the guide;
  - the demo in each CLI, reduced motion and chapter holds;
  - keyboard;
  - console clean;
  - cleanup of the scratch folders, tmux sessions and browser session.

## Final verification wave
- [x] F1. Plan compliance (litclaude:lit-verifier).
- [x] F2. Code review of the new views, the dialog focus handling and the SVG handling (litclaude:quality-reviewer).
- [x] F3. One CLI re-paired from scratch after the review fixes.
- [x] F4. Scope: no dependency change, no global CLI config change, no engine change.

## Commit strategy
One commit for the feature and one for the plan, with no AI attribution, after your yes. Push and publish only on your yes.

## Risks to revisit
- Chrome's local-network permission prompt on the live https site. It cannot be proven on localhost.
- Logo terms change over time. SOURCES.md keeps the date each logo was retrieved.
