// SPDX-License-Identifier: Apache-2.0
// One conversation with the claude command. It has no tools of its own here: the only ones are the
// commands of the page, offered by the MCP server in mcp.mjs.
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { Talk } from "./talk.mjs";

const MCP = fileURLToPath(new URL("./mcp.mjs", import.meta.url));

/** The version of a command, or null when it does not start. */
export function commandVersion(command) {
  return new Promise((ok) => {
    const p = spawn(command, ["--version"], { stdio: ["ignore", "pipe", "ignore"], timeout: 10_000 });
    let out = "";
    p.stdout.on("data", (d) => (out += d));
    p.on("error", () => ok(null));
    p.on("close", (status) => ok(status === 0 ? out.trim().slice(0, 80) : null));
  });
}

export class Conversation extends Talk {
  #stderr = "";

  constructor({ command: claude, system, relayUrl, relayToken }) {
    super();
    this.system = system;
    this.dir = mkdtempSync(join(tmpdir(), "clavisxrd-bridge-"));
    // The relay secret goes into a private file: arguments can be read by other users of the computer.
    const config = join(this.dir, "mcp.json");
    const env = { CLAVISXRD_RELAY_URL: relayUrl, CLAVISXRD_RELAY_TOKEN: relayToken };
    writeFileSync(config, JSON.stringify({ mcpServers: { clavisxrd: { command: process.execPath, args: [MCP], env } } }), { mode: 0o600 });
    const cwd = join(this.dir, "empty");
    mkdirSync(cwd);
    const args = [
      "-p",
      "--input-format=stream-json",
      "--output-format=stream-json",
      "--verbose",
      "--restricted",
      "--tools=",
      "--strict-mcp-config",
      `--mcp-config=${config}`,
      "--allowedTools=mcp__clavisxrd",
      "--permission-mode=dontAsk",
      "--no-session-persistence",
      "--disable-slash-commands",
      `--system-prompt=${system}`,
    ];
    this.child = spawn(claude, args, { cwd, stdio: ["pipe", "pipe", "pipe"] });
    this.child.stdin.on("error", () => {});
    this.child.stderr.on("data", (d) => (this.#stderr = (this.#stderr + d).slice(-2000)));
    createInterface({ input: this.child.stdout }).on("line", (line) => this.#line(line));
    this.closed = new Promise((ok) => {
      const end = (message) => {
        if (this.ended) return ok();
        this.ended = true;
        this.done({ type: "error", message });
        rmSync(this.dir, { recursive: true, force: true });
        ok();
      };
      this.child.on("error", (e) => end(e.code === "ENOENT" ? "the claude command was not found" : `the claude command did not start (${e.code})`));
      this.child.on("close", (status) => end(this.stopping ? "stopped" : `the claude command ended (${status}) ${this.#stderr.trim()}`.trim()));
    });
  }

  deliver(text) {
    this.child.stdin.write(JSON.stringify({ type: "user", message: { role: "user", content: [{ type: "text", text }] } }) + "\n");
  }

  #line(line) {
    let m;
    try {
      m = JSON.parse(line);
    } catch {
      return;
    }
    if (m.type === "assistant")
      for (const c of m.message?.content ?? []) if (c.type === "text") this.say(c.text);
    if (m.type === "result") this.done(m.is_error ? { type: "error", message: String(m.result ?? m.subtype) } : { type: "done" });
  }

  async stop() {
    if (this.ended) return;
    this.stopping = true;
    this.child.kill("SIGTERM");
    const force = setTimeout(() => this.child.kill("SIGKILL"), 2000);
    await this.closed;
    clearTimeout(force);
  }
}
