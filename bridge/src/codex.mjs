// SPDX-License-Identifier: Apache-2.0
// A conversation with the codex command, signed in to ChatGPT by the user. Each message runs `codex exec` once,
// without its own tools, settings or saved sessions; the conversation so far goes with the message.
import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { Talk } from "./talk.mjs";

const MCP = fileURLToPath(new URL("./mcp.mjs", import.meta.url));
/** Codex features that act on the computer or outside it; the page's commands are all it keeps. */
export const CODEX_OFF = ["shell_tool", "unified_exec", "apps", "plugins", "memories", "browser_use", "browser_use_external", "in_app_browser", "computer_use", "image_generation", "hooks", "multi_agent_v2", "view_image", "skill_search", "tool_suggest", "sleep_tool"];
/** Earlier turns that go with a message, newest last. */
const KEEP = 40;
const toml = (s) => JSON.stringify(s);

export class CodexConversation extends Talk {
  #command;
  #history = [];
  #child = null;
  #env;

  constructor({ command, system, relayUrl, relayToken }) {
    super();
    this.#command = command;
    this.system = system;
    this.dir = mkdtempSync(join(tmpdir(), "clavisxrd-bridge-"));
    this.cwd = join(this.dir, "empty");
    mkdirSync(this.cwd);
    // The relay secret reaches the MCP server through the environment, not through arguments.
    this.#env = { ...process.env, CLAVISXRD_RELAY_URL: relayUrl, CLAVISXRD_RELAY_TOKEN: relayToken };
    this.closed = new Promise((ok) => (this.#closed = ok));
  }
  #closed;

  args() {
    return [
      "exec",
      "--json",
      "--ephemeral",
      "--skip-git-repo-check",
      "--ignore-user-config",
      "--ignore-rules",
      "--sandbox=read-only",
      `--cd=${this.cwd}`,
      ...CODEX_OFF.map((f) => `--disable=${f}`),
      "--config=approval_policy=\"never\"",
      "--config=web_search=\"disabled\"",
      `--config=mcp_servers.clavisxrd.command=${toml(process.execPath)}`,
      `--config=mcp_servers.clavisxrd.args=[${toml(MCP)}]`,
      '--config=mcp_servers.clavisxrd.env_vars=["CLAVISXRD_RELAY_URL","CLAVISXRD_RELAY_TOKEN"]',
      '--config=mcp_servers.clavisxrd.default_tools_approval_mode="approve"',
      `--config=developer_instructions=${toml(this.system)}`,
      "-",
    ];
  }

  deliver(text) {
    const earlier = this.#history.slice(-KEEP).map((m) => `${m.who}: ${m.text}`).join("\n\n");
    const prompt = earlier ? `The conversation so far:\n\n${earlier}\n\nThe user's new message:\n\n${text}` : text;
    const said = [];
    let end = null;
    let stderr = "";
    const child = spawn(this.#command, this.args(), { cwd: this.cwd, env: this.#env, stdio: ["pipe", "pipe", "pipe"] });
    this.#child = child;
    child.stdin.on("error", () => {});
    child.stdin.end(prompt);
    child.stderr.on("data", (d) => (stderr = (stderr + d).slice(-2000)));
    createInterface({ input: child.stdout }).on("line", (line) => {
      let m;
      try {
        m = JSON.parse(line);
      } catch {
        return;
      }
      if (m.type === "item.completed" && m.item?.type === "agent_message" && typeof m.item.text === "string") {
        said.push(m.item.text);
        this.say(m.item.text);
      } else if (m.type === "turn.completed") end ??= { type: "done" };
      else if (m.type === "turn.failed" || m.type === "error") end ??= { type: "error", message: String(m.error?.message ?? m.message ?? "codex failed").slice(0, 2000) };
    });
    const finish = (event) => {
      if (this.#child !== child) return;
      this.#child = null;
      if (event.type === "done") this.#history.push({ who: "User", text }, { who: "Assistant", text: said.join("\n") });
      this.done(event);
    };
    child.on("error", (e) => finish({ type: "error", message: e.code === "ENOENT" ? "the codex command was not found" : `the codex command did not start (${e.code})` }));
    child.on("close", (status) => finish(end ?? { type: "error", message: `the codex command ended (${status}) ${stderr.trim()}`.trim() }));
  }

  async stop() {
    if (this.ended) return;
    this.ended = true;
    const child = this.#child;
    this.#child = null;
    if (child && child.exitCode === null) {
      const gone = new Promise((ok) => child.once("close", ok));
      child.kill("SIGTERM");
      const force = setTimeout(() => child.kill("SIGKILL"), 2000);
      await gone;
      clearTimeout(force);
    }
    this.done({ type: "error", message: "stopped" });
    rmSync(this.dir, { recursive: true, force: true });
    this.#closed();
  }
}
