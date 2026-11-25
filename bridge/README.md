# clavisxrd-bridge

A small helper for the agent panel of [CLAVISXRD](https://clavisxrd.vercel.app). It runs on your computer and
lets the page talk to the `claude` command you installed and signed in to yourself.

```bash
node bridge/bin/clavisxrd-bridge.mjs        # Node 20 or newer, no packages to install
```

It prints a pairing code. Open the Agent panel, choose the local bridge and type the code. Stop it with Ctrl+C.

| Option | Meaning |
| --- | --- |
| `--port <n>` | Port on 127.0.0.1, 43117 by default |
| `--allow-origin <url>` | One more page that may connect, such as your own preview (repeatable) |
| `--claude <path>` | The command to run, `claude` by default |

## What it does and does not do

- It listens on 127.0.0.1 only, and answers only pages on its list: `https://clavisxrd.vercel.app` and
  `http://127.0.0.1:4317`, plus those you add.
- The code works once and closes after five wrong tries. The page gets a token that lives in memory on both sides;
  pairing again replaces it.
- `claude` runs in an empty temporary folder, without its own tools, your settings or other MCP servers. All it can
  do is call the commands of the page, which you see in the page's log, and the page asks you before anything is
  lost.
- It offers no sign-in, and it reads, stores and sends no credential. `claude` is your own tool under your own terms
  with Anthropic. Anthropic's public pages do not name this use of a subscription; an API key is the route they
  document for products, and the Agent panel takes one directly.

## Routes

Every request needs an allowed `Origin`; all but `/pair` need `Authorization: Bearer <token>`.

| Route | Body | Answer |
| --- | --- | --- |
| `POST /pair` | `{code}` | `{token, claude}`; `claude` is its version or null |
| `POST /chat` | `{text, system, tools}` | Lines of JSON: `text`, `tool` (`id`, `name`, `args`), then `done` or `error` |
| `POST /tool` | `{id, text, isError}` | The answer to a `tool` line |
| `POST /reset` | | Ends the conversation |

Closing the `/chat` reply stops the run. `node --test` runs the tests; they use `fixtures/fake-claude.mjs`.
