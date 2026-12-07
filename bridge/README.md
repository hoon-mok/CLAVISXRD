# clavisxrd-bridge

Links the [CLAVISXRD](https://clavisxrd.vercel.app) page to the agent CLI you already use, over MCP. Your agent
(Claude Code, Codex CLI, Antigravity CLI, OpenCode or any other MCP client) starts the bridge as an MCP server on stdio;
the page, open in a browser on the same computer, pairs with it on 127.0.0.1. The agent then sees the page's
commands as its tools and runs them in the page.

```bash
claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp     # Claude Code
codex mcp add clavisxrd -- npx -y clavisxrd-bridge mcp      # Codex CLI
agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp        # Antigravity CLI
```

OpenCode: `opencode.json` in the project,
`{ "mcp": { "clavisxrd": { "type": "local", "command": ["npx", "-y", "clavisxrd-bridge", "mcp"] } } }`.
From a copy of the repository, `node /path/to/CLAVISXRD/bridge/bin/clavisxrd-bridge.mjs mcp` does the same.

Node 20 or newer; the package has no dependencies. Ask the agent for the pairing code (its `link_status` tool),
then type it under Agent link in the page.

| Option | Meaning |
| --- | --- |
| `--port <n>` | Port on 127.0.0.1, 43117 by default |
| `--allow-origin <url>` | One more page that may connect, such as your own preview (repeatable) |
| `--help`, `--version` | |

Logs go to stderr; stdout carries MCP only. If the port is taken, the MCP server still starts and `link_status`
says so.

## What it does and does not do

- It listens on 127.0.0.1 only, and answers only pages on its list: `https://clavisxrd.vercel.app`, plus those
  you add. A page you serve yourself needs the option, for example
  `--allow-origin http://127.0.0.1:4317` for a local preview of the workspace.
- The code works once and closes after five wrong tries. The page gets a token that lives in memory on both sides;
  pairing again replaces it.
- The tools are `link_status` and the commands the page sends; the list changes with the page
  (`notifications/tools/list_changed`). A call waits for the page for up to 10 minutes. Without a page, a call
  answers with an error that gives the pairing code.
- It runs no agent, offers no sign-in, and reads, stores and sends no credential. The page runs every command,
  and asks you before anything is lost.

## Adding your files

Since 0.2.2 the agent has one tool of the bridge's own besides `link_status`: `add_file {path}`, which puts a file
of yours, such as a measured pattern or a CIF, into the page's files. The page then shows you the path and the size
and asks whether to add it; nothing is sent before you say yes. The agent then opens the file by its name, as with
any file in the list.

- Files come only from the folder the agent CLI was started in (the bridge's working folder), by a path relative
  to it or an absolute path inside it. A bridge started in your home folder or at `/` adds no file.
- Hidden files and folders (names that start with `.`), paths that lead outside the folder, also through a link,
  types the page cannot open and files over 256 MB are refused, with the reason.
- The page fetches the file once, from `GET /file/<id>` with its token; the bridge checks that it is still the same
  file of the same size. The file goes from the bridge to the page over 127.0.0.1 and stays in the browser.
- A page on 0.2.1 or older is not offered the tool.

## Routes for the page

Every request needs an allowed `Origin`; all but `/pair` need `Authorization: Bearer <token>`.

| Route | Body | Answer |
| --- | --- | --- |
| `POST /pair` | `{code}` | `{token, files: true}` |
| `POST /tools` | `{tools: [{name, description, inputSchema}]}` | The page's commands, offered to the agent |
| `GET /listen` | | Lines of JSON: `{call: {id, name, args}}`, and `{ping: true}` every 20 s |
| `POST /tool` | `{id, text, isError}` | The answer to a call |
| `GET /file/<id>` | | The bytes of a file offered with `add_file`, once |
| `POST /unpair` | | Ends the link |

## Since 0.2.0

The chat mode of 0.1.x (`POST /chat`, `--agent`, `--command`), in which the bridge ran `claude` or `codex` for
the page's agent panel, is gone with that panel. Started without `mcp`, the bridge says so and exits.

`node --test` runs the tests.
