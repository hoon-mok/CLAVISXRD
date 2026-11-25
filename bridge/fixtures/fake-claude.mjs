#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// Stands in for the claude command: speaks stream-json and starts the MCP server of --mcp-config.
// A message "tool <name> <json>" calls that tool; "fail", "exit" and "wait" do what they say.
import { spawn } from "node:child_process";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { createInterface } from "node:readline";

const args = process.argv.slice(2);
if (args[0] === "--version") {
  console.log("0.0.0 (fake)");
  process.exit(0);
}
const value = (name) => args.find((a) => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const out = (m) => process.stdout.write(JSON.stringify(m) + "\n");
const say = (text) => out({ type: "assistant", message: { role: "assistant", content: [{ type: "text", text }] } });

const file = value("mcp-config");
const config = JSON.parse(readFileSync(file, "utf8")).mcpServers.clavisxrd;
const mcp = spawn(config.command, config.args, { env: { ...process.env, ...config.env }, stdio: ["pipe", "pipe", "inherit"] });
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

const hello = await rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "fake", version: "0" } });
mcp.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }) + "\n");
out({ type: "system", subtype: "init" });

createInterface({ input: process.stdin }).on("line", async (line) => {
  const text = JSON.parse(line).message.content[0].text;
  const [word, name, ...rest] = text.split(" ");
  if (word === "exit") {
    process.stderr.write("going away");
    process.exit(3);
  }
  if (word === "wait") return;
  if (word === "fail") return out({ type: "result", subtype: "error_during_execution", is_error: true, result: "not signed in" });
  if (word === "about") {
    const unknown = await rpc("no/such", {});
    say(JSON.stringify({ args: args.filter((a) => a !== `--mcp-config=${file}`), mode: statSync(file).mode & 0o777, cwd: readdirSync("."), hello: hello.result, unknown: unknown.error }));
  }
  if (word === "tool") {
    const list = await rpc("tools/list", {});
    const call = await rpc("tools/call", { name, arguments: JSON.parse(rest.join(" ") || "{}") });
    say(JSON.stringify({ tools: list.result.tools.map((t) => t.name), result: call.result }));
  }
  out({ type: "result", subtype: "success", is_error: false, result: "" });
}).on("close", () => process.exit(0));
