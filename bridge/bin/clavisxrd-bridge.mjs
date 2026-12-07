#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import { parseArgs } from "node:util";
import { readFileSync } from "node:fs";
import { DEFAULT_PORT, ORIGINS, allowedOrigin, createBridge } from "../src/server.mjs";
import { serveMcp } from "../src/mcp.mjs";

const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const HELP = `clavisxrd-bridge ${version}

Links the CLAVISXRD page to the agent CLI you use, as an MCP server. Add it to the CLI once:

  claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp     (Claude Code)
  codex mcp add clavisxrd -- npx -y clavisxrd-bridge mcp      (Codex CLI)
  agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp        (Antigravity CLI)

OpenCode: in opencode.json, "mcp": { "clavisxrd": { "type": "local",
  "command": ["npx", "-y", "clavisxrd-bridge", "mcp"] } }

The CLI starts it; ask the agent for the pairing code and type it in the page's Agent link tab.
It listens on 127.0.0.1 only and stops with the CLI.

The agent can add your files to the page (add_file): only from the folder the CLI was
started in, and only after you allow each one in the page. Hidden files, other folders,
types the page cannot open and files over 256 MB are refused.

  mcp                    Run as an MCP server on stdin and stdout
  --port <n>             Port for the page, ${DEFAULT_PORT} by default
  --allow-origin <url>   One more page that may connect (repeatable), such as
                         http://127.0.0.1:4318 for a local preview
  --help, --version

Pages that may connect: ${ORIGINS.join(", ")}`;

function fail(message) {
  console.error(message);
  process.exit(2);
}

let parsed;
try {
  parsed = parseArgs({
    allowPositionals: true,
    options: {
      port: { type: "string", default: String(DEFAULT_PORT) },
      "allow-origin": { type: "string", multiple: true, default: [] },
      help: { type: "boolean" },
      version: { type: "boolean" },
    },
  });
} catch (e) {
  fail(`${e.message}\n\n${HELP}`);
}
const { values: args, positionals } = parsed;
if (args.help) {
  console.log(HELP);
  process.exit(0);
}
if (args.version) {
  console.log(version);
  process.exit(0);
}
if (positionals.join(" ") !== "mcp") fail(`Since 0.2.0 the bridge runs as an MCP server of your agent CLI: clavisxrd-bridge mcp\n\n${HELP}`);
const port = Number(args.port);
if (!Number.isInteger(port) || port < 1 || port > 65535) fail(`--port ${args.port}: a number from 1 to 65535`);
for (const o of args["allow-origin"]) if (!allowedOrigin(o)) fail(`--allow-origin ${o}: an https origin or an http origin on this computer, such as http://127.0.0.1:4318`);

// Stdout carries the MCP messages only; everything else goes to stderr.
let mcp = null;
const bridge = createBridge({
  origins: [...ORIGINS, ...args["allow-origin"]],
  onPaired: (origin) => console.error(`clavisxrd-bridge: linked with ${origin}`),
  onTools: () => mcp?.toolsChanged(),
});
let portError = false;
try {
  await bridge.listen(port);
  bridge.newCode();
  console.error(`clavisxrd-bridge ${version} on http://127.0.0.1:${port}`);
} catch (e) {
  if (e.code !== "EADDRINUSE") fail(e.message);
  // The agent still starts; link_status tells it why no page can link.
  portError = true;
  console.error(`clavisxrd-bridge: port ${port} is in use`);
}
mcp = serveMcp({ bridge, version, port, portError });

const stop = async () => {
  await bridge.close().catch(() => {});
  process.exit(0);
};
mcp.closed.then(stop);
for (const s of ["SIGINT", "SIGTERM"]) process.on(s, stop);
