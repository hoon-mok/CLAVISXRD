#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import { parseArgs } from "node:util";
import { readFileSync } from "node:fs";
import { AGENTS, DEFAULT_PORT, ORIGINS, allowedOrigin, createBridge } from "../src/server.mjs";

const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
const HELP = `clavisxrd-bridge ${version}

Lets the CLAVISXRD page talk to an agent command installed and signed in on this computer.
It listens on 127.0.0.1 only and stops with Ctrl+C.

  --agent <name>         claude (default) or codex
  --command <path>       The command to run, the agent's name by default
  --claude <path>        Same as --command, for claude
  --port <n>             Port, ${DEFAULT_PORT} by default
  --allow-origin <url>   One more page that may connect (repeatable), such as
                         http://127.0.0.1:4317 for a local preview
  --help, --version

Pages that may connect: ${ORIGINS.join(", ")}`;

function fail(message) {
  console.error(message);
  process.exit(2);
}

let args;
try {
  args = parseArgs({
    options: {
      port: { type: "string", default: String(DEFAULT_PORT) },
      "allow-origin": { type: "string", multiple: true, default: [] },
      agent: { type: "string", default: "claude" },
      command: { type: "string" },
      claude: { type: "string" },
      help: { type: "boolean" },
      version: { type: "boolean" },
    },
  }).values;
} catch (e) {
  fail(`${e.message}\n\n${HELP}`);
}
if (args.help) {
  console.log(HELP);
  process.exit(0);
}
if (args.version) {
  console.log(version);
  process.exit(0);
}
const port = Number(args.port);
if (!Number.isInteger(port) || port < 1 || port > 65535) fail(`--port ${args.port}: a number from 1 to 65535`);
if (!Object.hasOwn(AGENTS, args.agent)) fail(`--agent ${args.agent}: ${Object.keys(AGENTS).join(" or ")}`);
for (const o of args["allow-origin"]) if (!allowedOrigin(o)) fail(`--allow-origin ${o}: an https origin or an http origin on this computer, such as http://127.0.0.1:4317`);

const bridge = createBridge({
  origins: [...ORIGINS, ...args["allow-origin"]],
  agent: args.agent,
  command: args.command ?? args.claude ?? args.agent,
  onCode: (code) => console.log(code ? `Pairing code: ${code}` : "Too many wrong codes. Restart the bridge for a new one."),
  onPaired: (origin) => console.log(`Paired with ${origin}`),
});
try {
  await bridge.listen(port);
} catch (e) {
  fail(e.code === "EADDRINUSE" ? `port ${port} is in use; choose another with --port` : e.message);
}
console.log(`clavisxrd-bridge ${version} on http://127.0.0.1:${port}, running ${args.agent}`);
bridge.newCode();

let closing = false;
for (const s of ["SIGINT", "SIGTERM"])
  process.on(s, async () => {
    if (closing) process.exit(1);
    closing = true;
    await bridge.close();
    process.exit(0);
  });
