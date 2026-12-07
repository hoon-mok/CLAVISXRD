# clavisxrd-p3n-agent-files — Work Plan

## TL;DR (For humans)

**What you'll get:** A linked agent can now put one of your own files into the CLAVISXRD page, such as a measured pattern, a CIF or a trajectory, instead of only the bundled samples. Before each file goes in, the page asks you, showing the file's path and size. After you say yes, the agent opens the file with the usual commands. This ships as bridge 0.2.2.

**Why this approach:** The bridge reads only files inside the folder where you started the agent CLI, and only file types the page can open. The page asks you about every file, so the agent never adds anything without your yes. The file stays on your computer: it goes from the bridge to the page over 127.0.0.1 and passes through no server.

**What it will NOT do:**
- It never reads hidden files or folders (for example `.env` or `.ssh`), never reads outside the project folder, and refuses any file over 256 MB.
- It does not open the file by itself; the agent chooses the command that opens it.
- Nothing is pushed or published to npm without your separate yes.

**Effort:** Medium
**Risk:** Medium — the bridge reads files from disk, so the path checks must hold against symlinks, `..`, hidden names and a file that changes between the check and the read.
**Decisions to sanity-check:** If the CLI starts the bridge in your home folder or at `/`, the bridge refuses every file. Files dropped in by hand and files added by the agent share one list, so the same name replaces the earlier file, just as a second drop does. A page linked to an older bridge (0.2.1) never offers the agent this command.

Your next move: answer the approval question below. An exact `yes` starts the work.

---

> TL;DR (machine): Medium effort, medium risk. Bridge MCP tool `add_file` (cwd-rooted, hidden names refused, 256 MiB cap, page-side confirm per file, one-time `GET /file/<id>`); page command `add_file` with an `asks` confirm; bridge 0.2.2; docs; real QA through the MCP stdio and a browser.

## Scope
### Must have
- A bridge MCP tool `add_file { path }`. The path may be absolute or relative to the bridge's working folder (the root).
  - The bridge resolves the path with `realpath` and requires it to sit inside `realpath(root)`.
  - Every path segment below the root must not start with `.`.
  - The target must be a regular file of at most 256 MiB (`256 << 20` bytes).
  - Its extension must be one the page opens: `xy xye dat txt csv instprm prm cif tif tiff imctrl bmp gpx json gro trr xtc tpr pdb mol sdf xyz`.
- The root is refused outright when it is the user's home folder or `/`. The agent is then told to start its CLI in the project folder.
- The bridge forwards the call to the page's `add_file { id, name, size, path }`, which the agent never fills in itself. The bridge serves the bytes once at `GET /file/<id>` with the page's bearer token.
  - Before serving, the bridge opens the file and checks it again with `fstat`: same inode, same size, still a regular file.
  - The entry is forgotten after it is served, when the call ends, or on unlink.
- A page command `add_file`, marked `asks`:
  - The registry confirms it like a destructive command. The confirm shows the path and the size in en and ko.
  - On yes, the page fetches `/file/<id>` through `Link`, checks that the byte count equals `size`, and puts the file in `app.shelf` under its base name.
  - It returns `{ file, bytes }`. On no, the agent gets `declined`.
- Pairing tells the page whether the bridge serves files: `/pair` answers `{ token, files: true }`. Without that flag (bridge 0.2.1), the page leaves `add_file` out of the tools it sends.
- `link_status` and `INSTRUCTIONS` tell the agent:
  - which folder files can come from;
  - that the user is asked first;
  - that the file is then opened by name with `load_data`, `load_cif` and the other loaders.
- Bridge 0.2.2: `bridge/package.json`, `--help`, `bridge/README.md`, `CHANGELOG.md` and the README's Agent link section.

### Must NOT have (guardrails, anti-slop, scope boundaries)
- No folder flag or extra setting, and no change to the four setup lines.
- No auto-open of the added file, and no change to the drop or load flow for the user's own files.
- No file bytes inside the `/listen` NDJSON stream, and no raising of `MAX_BODY`.
- No new dependencies (web or bridge). No changes to secrets, settings or git config.
- No `git push`, `npm publish` or tag without the owner's separate yes. The version bump to 0.2.2 is approved (owner, 2026-12-08).
- Every UI string in en and ko; kit tokens only, radius 0, no gradients.

## Verification strategy
> Zero human intervention — every verification step is agent-executed.
- Test decision: TDD. Bridge with `node --test` (from `bridge/`), web with vitest.
- Manual-QA channels:
  - **CLI:** the real `clavisxrd-bridge mcp` driven over stdio by a small node script, with JSON-RPC `tools/call add_file`.
  - **Browser:** agent-browser against `vite build` + `vite preview --port 4318`, with the bridge started with `--allow-origin http://127.0.0.1:4318`.
- Evidence goes to `.litclaude/evidence/clavisxrd-p3n-agent-files/task-<N>.<ext>`.

## Execution strategy
### Parallel execution waves
- Wave 1: rows 1 and 2. Row 2 is written against the line contract fixed in row 1 (`/pair` → `files`, page tool `add_file {id,name,size,path}`, `GET /file/<id>`), but it is safer to run them in order in one lane.
- Wave 2: row 3 (docs and version), then row 4 (real end-to-end QA).
- Final wave: F1–F4.

### Dependency matrix
| Row | Needs first | Same lane as | Runs with | Who must act besides Claude |
| --- | --- | --- | --- | --- |
| 1 | — | main checkout | — | — |
| 2 | 1 | main checkout | — | — |
| 3 | 1, 2 | main checkout | — | — |
| 4 | 1, 2, 3 | main checkout | — | — |
| F1–F4 | 4 | main checkout | each other (read-only) | — |

Orchestration: single lane

## Bootstrap and PIN
- Reread before row 1:
  - this plan;
  - `HANDOFF.md`;
  - `bridge/src/server.mjs` (whole);
  - `bridge/src/mcp.mjs` (whole);
  - `bridge/test/bridge.test.mjs:1-70,172-240,300-345`;
  - `web/src/link.ts:93-140,187-205`;
  - `web/src/commands/registry.ts:20-30,90-125`;
  - `web/src/commands/core.ts:41-55,110-125,318-345`;
  - `web/src/main.ts:139-150`.
- State at planning time: `main` at `d524bc8`, level with origin, clean tree. If the tree is dirty at start for files outside this plan, leave them alone and stage by path.
- Port 4317 belongs to another session; the preview uses 4318.
- Ports for the bridge in QA:
  - The real bridge's default port is 43117. Use `--port 43127` in QA, so an agent session of the owner that runs on 43117 is not hit.
  - The page's Agent link tab takes that port.
- Commit boundary: commits on `main` are allowed under the run charter. Push and npm publish are not.
- Cleanup after QA:
  - Stop the preview, the bridge and the agent-browser session `qa-p3n`.
  - Delete the scratch project folder under the session scratchpad.
  - Ports 4318 and 43127 must be free.

## TDD loop (every row)
`PIN -> RED -> GREEN -> VERIFY -> SURFACE -> REVIEW -> CLEAN -> RECORD`.
- RED means the new tests run and fail for the missing behaviour before the code exists.

## Todos
> Implementation + Test = ONE todo. Never separate them.
> Rows start at column zero as `- [ ] N. <title>`; start-work cannot see an indented row.
<!-- APPEND TASK BATCHES BELOW THIS LINE — never rewrite the headers above. -->
- [x] 1. Bridge: `add_file` tool, path checks and one-time `GET /file/<id>`
  What to do:
  - In `bridge/src/server.mjs`:
    - Add `createBridge({ root = process.cwd(), maxFile = 256 << 20, ... })`.
    - Add `offer(path)`, which:
      1. refuses a root that is `os.homedir()` or `/`, after realpath;
      2. resolves the path against the root and realpaths it;
      3. requires `path.relative(realRoot, real)` to have no `..` lead and not be absolute;
      4. refuses any segment starting with `.`;
      5. requires `stat.isFile()`, size ≤ `maxFile` and an extension in the list;
      6. stores `{ real, ino, size, name: basename }` under a random id (`randomBytes(16)`).
    - Add `GET /file/<id>` (bearer required; method check extended):
      - open the file and `fstat` it, then require the same ino, the same size and a regular file;
      - stream it with `content-type: application/octet-stream` and `content-length`;
      - delete the entry before streaming.
    - Forget every offer on `unlink()` and once its call settles.
    - `/pair` answers `{ token, files: true }`.
    - `toolList` keeps a page tool named `add_file`; the MCP side hides it from the agent (next step).
  - In `bridge/src/mcp.mjs`:
    - Add the bridge's own `ADD_FILE` tool (`path`, required string). It is listed only when the page offers `add_file`, and the page's `add_file` is never listed.
    - `tools/call add_file`: `offer(path)`, then `bridge.call("add_file", { id, name, size, path: real })`. An `offer` error becomes the `isError` text.
    - Extend `INSTRUCTIONS` and `linkStatus` with the root: "Files can be added from <root> with add_file; the user is asked in the page first."
  - Must NOT do:
    - no path from the agent reaches `fs` without the checks;
    - no sync reads of big files;
    - no change to `/listen`;
    - do not follow a symlink that leaves the root (realpath covers this).
  - Parallelization: Wave 1 | Blocked by: — | Blocks: 2, 3, 4
  - References:
    - `bridge/src/server.mjs:33-38` (`allowedOrigin` style);
    - `:62-70` (`toolList`);
    - `:121-135` (`pair`);
    - `:150-188` (`fromPage` routes and method check);
    - `:89-105` (`unlink`);
    - `:213-232` (`call`, pending/timeout);
    - `bridge/src/mcp.mjs:15-37` (`LINK_STATUS`, `linkStatus`), `:63-73` (`tools/list`, `tools/call`);
    - tests `bridge/test/bridge.test.mjs:172-207,300-333`.
  - Acceptance criteria:
    - `cd bridge && node --test` passes with new tests that:
      - (a) add a file inside a temp root and get the same bytes from `GET /file/<id>`, with 404 on a second GET;
      - (b) refuse each of these: `../x.dat`, an absolute path outside the root, a symlink pointing outside, `.hidden/x.dat`, `x.env`, `x.exe`, a directory, a 256 MiB + 1 byte file (sparse via `truncate`), and a root equal to `os.homedir()`;
      - (c) give 401 on `GET /file/<id>` without the bearer and 403 from a foreign origin;
      - (d) give 409, or refuse with an error, when the file was swapped or resized between offer and GET;
      - (e) in MCP, list `add_file` with the bridge schema (`path`) only after a page sends tools that include `add_file`, and call the page with `{ id, name, size, path }`;
      - (f) make `/pair` return `files: true`;
      - (g) have `link_status` name the root.
    - Existing 20 tests still pass.
  - QA scenarios:
    - `tool=cli` (node, scripted).
    - steps: start `bin/clavisxrd-bridge.mjs mcp --port 43127` with cwd = a scratch project holding `pure.dat` and `.secret/key.dat`; pair as a fake page with `fetch` (`Origin: https://clavisxrd.vercel.app`), send tools including `add_file`, listen, then send JSON-RPC `tools/call add_file {path:"pure.dat"}`; answer the page call by fetching `/file/<id>`.
    - expected: the fetched bytes are equal to the file (sha256 match), and `{path:".secret/key.dat"}` and `{path:"../x.dat"}` come back `isError` with a reason.
    - Evidence: `.litclaude/evidence/clavisxrd-p3n-agent-files/task-1.txt`.
  - Commit: Y | `feat(bridge): add_file, a file of the project folder sent to the page once the user allows it`

- [x] 2. Page: `add_file` command with a per-file confirm, the fetch and the shelf
  What to do:
  - `web/src/commands/registry.ts`:
    - Add `asks?: boolean` to the command definition.
    - Confirm when `command.destructive || command.asks`.
    - The tool description of an `asks` command ends with "The user is asked to allow it."
  - `web/src/link.ts`:
    - Keep `files` from the `/pair` answer as `this.files`.
    - Send the tools without `add_file` when `files` is false.
    - Add `async file(id: string, size: number, signal?): Promise<Blob>`, which does a GET of `/file/<id>` with the bearer and `LOOPBACK`.
    - It throws on a non-OK answer (with the bridge's `error`), and when `blob.size !== size`.
  - `web/src/commands/core.ts`:
    - Add `define("add_file", "gFiles", ...)` with `asks: true` and `noAgent` false.
    - Args: `obj({ id: str, name: str({maxLength:255}), size: int({minimum:0, maximum: 256<<20}), path: str({maxLength:4096}) }, all required)`.
    - Its description says only the bridge fills these, and the agent uses the bridge's `add_file { path }`.
    - `available` while the link is linked.
    - It runs `app.link.file(a.id, a.size)` and then `app.shelf.set(a.name, new File([blob], a.name))`.
    - It returns `{ file: a.name, bytes: a.size }`.
    - It refuses a `name` with `/`, `\` or a leading `.`.
    - Pass `Link` into `createCommands`'s reach the way other commands reach `app.link`. Check how `link_status` or `app.link` is used in `core.ts` first.
  - `web/src/main.ts` `reg.confirm`:
    - For `add_file`, the text is `t("confirm_add_file", { path, size })`, with the size in MB at one decimal; it fills in the args (`_args` → `args`).
    - Other commands are unchanged.
  - `web/src/strings.ts`:
    - en and ko `c_add_file`, for example "Add a file from the agent" / "에이전트가 보낸 파일 추가".
    - en and ko `confirm_add_file`, for example "The agent asks to add {path} ({size} MB) to the files of this page. It stays in this browser." / "에이전트가 {path} ({size} MB)를 이 페이지의 파일에 추가하려 합니다. 파일은 이 브라우저 안에만 있습니다."
  - The guide's catalogue (step 5) lists `add_file` among the agent's commands automatically. Keep `guide.test.ts` green.
  - Must NOT do:
    - no auto-open;
    - no change to `openFiles` or the drop path;
    - no new dialog (reuse `#confirm`).
  - Parallelization: Wave 1 (after 1) | Blocked by: 1 | Blocks: 3, 4
  - References:
    - `web/src/link.ts:93-128` (`#pair`, tools sent), `:75-91` (`#post`, `LOOPBACK`, `Unreachable`);
    - `web/src/commands/registry.ts:20-30,90-125`;
    - `web/src/commands/core.ts:110-125` (`file()`, the shelf), `:318-345` (`load_sample`, `list_files`);
    - `web/src/main.ts:139-150` (`reg.confirm`, `AGENT_CONFIRM_MS`);
    - `web/src/link.test.ts:46-100` (fake io pattern);
    - `web/src/i18n.test.ts` (en/ko parity).
  - Acceptance criteria:
    - `node node_modules/vitest/vitest.mjs run` passes, from `web/`, with new tests that:
      - (a) with a fake bridge answering `files:true`, send tools that include `add_file`, and with `files` missing, send tools without it;
      - (b) make `add_file` run from source `agent` ask the confirm; a no gives `declined` and leaves the shelf unchanged;
      - (c) on yes, put a `File` of the fetched bytes in the shelf under `name`, and make `list_files` show it;
      - (d) on a size mismatch or a 404, give an error and leave the shelf unchanged;
      - (e) refuse `name` values `../a.dat` and `.env`.
    - `tsc --noEmit` is clean.
  - QA scenarios: covered end-to-end in row 4; this row's evidence is the vitest output. Evidence: `.litclaude/evidence/clavisxrd-p3n-agent-files/task-2.txt`.
  - Commit: Y | `feat(web): add_file, a file the agent names, added once the user allows it`

- [x] 3. Docs and version 0.2.2
  What to do:
  - Set `bridge/package.json` to 0.2.2.
  - Update `bridge/bin/clavisxrd-bridge.mjs` `HELP`: one paragraph saying files can be added from the folder the CLI starts in, after the user allows each one in the page; hidden files, other folders and files over 256 MB are refused.
  - Add an "Adding your files" paragraph to `bridge/README.md`.
  - Add one sentence and an example ask ("add pure_THF.dat and fit it") to the Agent link section of `README.md`.
  - Add `CHANGELOG.md`: "Bridge 0.2.2: add_file …".
  - Must NOT do: change the setup lines, regenerate the GIF, or tag.
  - Parallelization: Wave 2 | Blocked by: 1, 2 | Blocks: 4
  - References: `bridge/bin/clavisxrd-bridge.mjs:8-28`, `bridge/README.md`, `README.md` (Agent link section), `CHANGELOG.md` (top entry "Bridge 0.2.1").
  - Acceptance criteria:
    - `node bridge/bin/clavisxrd-bridge.mjs --version` prints `0.2.2`.
    - `--help` contains "add_file" or "your files".
    - `cd bridge && npm pack --dry-run` lists 6 files at version 0.2.2.
    - `grep -c "0.2.2" CHANGELOG.md` ≥ 1.
  - QA scenarios: `tool=cli`, the commands above. Evidence: `.litclaude/evidence/clavisxrd-p3n-agent-files/task-3.txt`.
  - Commit: Y | `feat(bridge): 0.2.2, add_file in --help and the READMEs`

- [x] 4. Real end-to-end QA: agent → bridge → page confirm → shelf → fit
  What to do:
  1. Build the web app and start `vite preview --port 4318 --strictPort --host 127.0.0.1`.
  2. Make a scratch project at `<scratchpad>/p3n-proj` holding a copy of `web/public/samples/pure_THF_0026.dat` (find the sample's real path first) and `.secret/x.dat`.
  3. From that folder, start `node <repo>/bridge/bin/clavisxrd-bridge.mjs mcp --port 43127 --allow-origin http://127.0.0.1:4318` under a node driver that speaks JSON-RPC over stdio.
  4. Get the code from `link_status`.
  5. In agent-browser (session `qa-p3n`, localStorage `clavisxrd-settings` = en/dark first), open the Agent link tab, set port 43127, type the code and pair.
  6. The driver calls `add_file {path:"pure_THF_0026.dat"}`.
  7. In the page, take a screenshot of the confirm, then click Allow.
  8. The driver then calls `list_files`, `load_data {file}`, `add_phase` (as in `session.json`) and `run_fit`.
  9. Repeat once with No → `declined`, and once with `.secret/x.dat` → refused by the bridge, with no confirm shown.
  10. Run in ko/light once for the confirm text.
  - Must NOT do: use port 43117 or 4317; use a real agent CLI login.
  - Parallelization: Wave 2 | Blocked by: 1, 2, 3 | Blocks: F1–F4
  - References:
    - `.litclaude/tmp/qa_p3m.mjs` (agent-browser pattern; absolute screenshot paths);
    - `web/src/guide/session.json` (`add_phase`/`run_fit` args used before);
    - `.litclaude/evidence/clavisxrd-p3m-connect-guide/f3/` (earlier pairing-from-scratch run).
  - Acceptance criteria:
    - The driver log shows `add_file` ok with `bytes` equal to the file size.
    - `list_files` includes the name.
    - `run_fit` converges, with an Rwp close to the earlier 6.362 for the same sample and phase.
    - The No run gives `declined`.
    - The hidden file gives `isError` with no dialog opened (`#confirm` not open).
    - Screenshots exist for the en-dark and ko-light confirms.
    - `agent-browser errors` is empty.
  - QA scenarios:
    - `tool=browser+cli`, steps as above.
    - expected: all of the acceptance criteria above.
    - Evidence: `.litclaude/evidence/clavisxrd-p3n-agent-files/task-4/` (`driver.log`, `confirm-en-dark.png`, `confirm-ko-light.png`, `shelf.png`).
    - Cleanup receipt: `lsof -ti :4318 :43127` is empty, the `qa-p3n` session is closed, and the scratch folder is deleted.
  - Commit: N (evidence only; `.litclaude/` is not committed).

## Final verification wave
> Runs in parallel after ALL todos. ALL must APPROVE. Surface the results, then complete the work; a commit and push still ask first.
- [x] F1. Plan compliance audit
  - Every Must have is present and every Must NOT have is absent.
  - Checked with `git diff d524bc8..HEAD --stat`, then by reading the diff.
- [x] F2. Code quality review
  - Reviewer: the `security-reviewer` agent, on the bridge path checks and `GET /file`, plus `code-reviewer` on the web diff.
  - HIGH or MEDIUM findings are fixed, or written down with a reason.
- [x] F3. Real Manual-QA
  - Row 4 is run again from a fresh build after any F2 fix, with evidence in `f3/`.
- [x] F4. Scope fidelity
  - The setup lines and the demo are unchanged, there are no new dependencies (`git diff d524bc8..HEAD -- '*package*.json'` shows only the version), and the en/ko parity test passes.

## Commit strategy
Run charter: commit on main in /Users/woojin/Desktop/02_Areas/01_Codes_automation/40_CLAVISXRD
- One commit per row 1–3 on `main` under the run charter, with no AI attribution.
- `HANDOFF.md` and `.litclaude/` are never committed.
- The final plan tick commit is `chore(plan): P3-N plan, every row ticked`.
- Push and `npm publish` of 0.2.2 wait for the owner's separate yes. The owner publishes by hand with 2FA (`npm publish --otp=<code>`).

## Stop rules
- Stop if live state contradicts the plan: `main` moved, bridge files differ from the referenced lines, or port 43127 or 4318 is busy.
- Stop if a needed change would add a dependency, push, publish or tag.
- Stop after the same failure three times in a row, and report it.
- Stop if a path check cannot be made to refuse a case in row 1(b). Never ship with a refusal test skipped.

## DoneClaim
Completion may be claimed only with all of these:
- `cd bridge && node --test` passes.
- From `web/`: `tsc --noEmit` is clean, vitest passes and `vite build` passes.
- The row 4 and F3 evidence files exist, with every acceptance line met.
- The cleanup receipt (ports free, session closed, scratch folder deleted).
- The commits are listed. No push and no publish happened, unless the owner said yes.

## Success criteria
- [x] C001 | channel: cli | test: bridge/test/bridge.test.mjs::add_file refusals | scenario: hidden, outside, symlinked, oversized and unknown-type paths are refused with a reason
- [x] C002 | channel: cli | test: bridge/test/bridge.test.mjs::add_file serves once | scenario: an allowed file reaches the page byte for byte, once
- [x] C003 | channel: browser | test: web/src/link.test.ts::add_file | scenario: the page asks, shows path and size, and adds the file only on yes
- [x] C004 | channel: browser+cli | test: row 4 driver | scenario: the agent adds the user's pattern, loads it and fits it to convergence

## Done when

check: `cd bridge && node --test && cd ../web && node node_modules/typescript/bin/tsc --noEmit -p . && node node_modules/vitest/vitest.mjs run`
