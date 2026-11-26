#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// Stands in for the codex command: speaks `exec --json` and starts the MCP server of its --config options.
// The last line of the prompt decides: "tool <name> <json>", "fail", "exit", "wait" or "about".
import { spawn } from "node:child_process";
import { readdirSync } from "node:fs";
import { createInterface } from "node:readline";

const args = process.argv.slice(2);
if (args[0] === "--version") {
  console.log("codex-cli 0.0.0 (fake)");
  process.exit(0);
}
const out = (m) => process.stdout.write(JSON.stringify(m) + "\n");
const say = (text) => out({ type: "item.completed", item: { id: "i", type: "agent_message", text } });
const config = (key) => JSON.parse(args.find((a) => a.startsWith(`--config=mcp_servers.clavisxrd.${key}=`)).split("=").slice(2).join("="));

let prompt = "";
for await (const c of process.stdin) prompt += c;
out({ type: "thread.started", thread_id: "t" });
const last = prompt.trim().split("\n").at(-1);
const [word, name, ...rest] = last.split(" ");
if (word === "exit") {
  process.stderr.write("going away");
  process.exit(3);
}
if (word === "wait") await new Promise(() => setInterval(() => {}, 1000));
if (word === "fail") {
  out({ type: "turn.failed", error: { message: "not signed in" } });
  process.exit(1);
}
if (word === "about") say(JSON.stringify({ args, prompt, cwd: readdirSync("."), env: Object.keys(process.env).filter((k) => k.startsWith("CLAVISXRD")) }));
if (word === "tool") {
  const mcp = spawn(config("command"), config("args"), { stdio: ["pipe", "pipe", "inherit"] });
  const waiting = new Map();
  createInterface({ input: mcp.stdout }).on("line", (line) => {
    const m = JSON.parse(line);
    waiting.get(m.id)?.(m);
  });
  let ids = 0;
  const rpc = (method, params) =>
    new Promise((ok) => {
      const id = ++ids;
      waiting.set(id, ok);
      mcp.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  await rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "fake", version: "0" } });
  const list = await rpc("tools/list", {});
  const call = await rpc("tools/call", { name, arguments: JSON.parse(rest.join(" ") || "{}") });
  say(JSON.stringify({ tools: list.result.tools.map((t) => t.name), result: call.result }));
  mcp.kill();
}
out({ type: "turn.completed", usage: {} });
