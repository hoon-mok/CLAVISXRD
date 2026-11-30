# clavisxrd-bridge

A small helper for the agent panel of [CLAVISXRD](https://clavisxrd.vercel.app). It runs on your computer and
lets the page talk to the `claude` or `codex` command you installed and signed in to yourself.

```bash
npx clavisxrd-bridge                        # Node 20 or newer; the package has no dependencies
node bridge/bin/clavisxrd-bridge.mjs        # the same, from a copy of the repository
```

For ChatGPT, sign in once with `codex login` and start the bridge with `--agent codex`. It prints a pairing code. Open the Agent panel, choose the local bridge and type the code. Stop it with Ctrl+C.

| Option | Meaning |
| --- | --- |
| `--port <n>` | Port on 127.0.0.1, 43117 by default |
| `--allow-origin <url>` | One more page that may connect, such as your own preview (repeatable) |
| `--agent <name>` | `claude` (default) or `codex` |
| `--command <path>` | The command to run, the agent's name by default (`--claude` is the same) |

## What it does and does not do

- It listens on 127.0.0.1 only, and answers only pages on its list: `https://clavisxrd.vercel.app`, plus those
  you add. A page you serve yourself needs the option, for example
  `--allow-origin http://127.0.0.1:4317` for a local preview of the workspace.
- The code works once and closes after five wrong tries. The page gets a token that lives in memory on both sides;
  pairing again replaces it.
- `claude` runs in an empty temporary folder, without its own tools, your settings or other MCP servers. `codex`
  runs there too, once per message, with `--ephemeral --ignore-user-config --sandbox=read-only`, its shell, browser,
  web search, plugins and memories turned off, and the conversation so far in the prompt. All it can
  do is call the commands of the page, which you see in the page's log, and the page asks you before anything is
  lost.
- It offers no sign-in, and it reads, stores and sends no credential. `claude` is your own tool under your own terms
  with Anthropic. Anthropic's public pages do not name this use of a subscription; an API key is the route they
  document for products, and the Agent panel takes one directly.

## Routes

Every request needs an allowed `Origin`; all but `/pair` need `Authorization: Bearer <token>`.

| Route | Body | Answer |
| --- | --- | --- |
| `POST /pair` | `{code}` | `{token, agent, version}`; `version` is null when the command does not start (`claude` is also sent for the claude agent) |
| `POST /chat` | `{text, system, tools}` | Lines of JSON: `text`, `tool` (`id`, `name`, `args`), then `done` or `error` |
| `POST /tool` | `{id, text, isError}` | The answer to a `tool` line |
| `POST /reset` | | Ends the conversation |

Closing the `/chat` reply stops the run. `node --test` runs the tests; they use `fixtures/fake-claude.mjs` and `fixtures/fake-codex.mjs`.
