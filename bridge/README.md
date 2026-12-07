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
- It runs no agent, offers no sign-in, and reads, stores and sends no credential. It cannot open your files: the
  page runs every command, and asks you before anything is lost.

## Routes for the page

Every request needs an allowed `Origin`; all but `/pair` need `Authorization: Bearer <token>`.

| Route | Body | Answer |
| --- | --- | --- |
| `POST /pair` | `{code}` | `{token}` |
| `POST /tools` | `{tools: [{name, description, inputSchema}]}` | The page's commands, offered to the agent |
| `GET /listen` | | Lines of JSON: `{call: {id, name, args}}`, and `{ping: true}` every 20 s |
| `POST /tool` | `{id, text, isError}` | The answer to a call |
| `POST /unpair` | | Ends the link |

## Since 0.2.0

The chat mode of 0.1.x (`POST /chat`, `--agent`, `--command`), in which the bridge ran `claude` or `codex` for
the page's agent panel, is gone with that panel. Started without `mcp`, the bridge says so and exits.

`node --test` runs the tests.
