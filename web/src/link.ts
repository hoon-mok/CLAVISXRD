// SPDX-License-Identifier: Apache-2.0
// The Agent link: an agent CLI runs the page's commands through clavisxrd-bridge, its MCP server on this computer.
import type { Args, CommandResult, Tool } from "./commands/registry";

export const DEFAULT_PORT = 43117;
/** The agent CLIs the Agent link explains, each with its own way to add CLAVISXRD. */
export const AGENT_CLIS = ["claude", "codex", "antigravity", "opencode"] as const;
export type AgentCli = (typeof AGENT_CLIS)[number];
/** The page the bridge allows without --allow-origin. */
export const HOME = "https://clavisxrd.vercel.app";
/** Longer results are cut, and say so. */
const MAX_RESULT = 60_000;
const MAX_CALLS = 20;
/** Waits before listening again after the stream dropped, in ms. */
const RETRY = [1000, 2000, 4000, 8000, 16000, 30000];
/** Chrome lets an https page reach this computer only when it says so and the user allows it. */
const LOOPBACK = { targetAddressSpace: "loopback", credentials: "omit", referrerPolicy: "no-referrer" } as RequestInit;
/** A pairing, its commands and an unlink get this long for an answer, in ms. */
const SHORT_MS = 5000;
/** The longest wait for a file's bytes, in ms. */
const FILE_MS = 60_000;
/**
 * How long a confirm the agent asked for stays open, in ms: less than the bridge's 10 minutes for a call, so the user
 * cannot say yes to a call the agent was already told had failed.
 */
export const AGENT_CONFIRM_MS = 9 * 60_000;

/** The commands, as the agent sees them. */
export interface Runner {
  tools(): Tool[];
  run(id: string, args: Args, source: "agent"): Promise<CommandResult>;
}

export interface CallLine {
  at: number;
  name: string;
  ok: boolean;
}

type Call = { id: string; name: string; args: unknown; until?: number };
type Line = { call?: Call; ping?: true };

/** The lines to add CLAVISXRD to an agent CLI; a page served elsewhere names its origin. */
export function setupLines(origin: string, port = DEFAULT_PORT): { claude: string; codex: string; antigravity: string; opencode: string; json: string } {
  const extra = [...(origin === HOME ? [] : ["--allow-origin", origin]), ...(port === DEFAULT_PORT ? [] : ["--port", String(port)])];
  const args = ["-y", "clavisxrd-bridge", "mcp", ...extra];
  return {
    claude: `claude mcp add clavisxrd -- npx ${args.join(" ")}`,
    codex: `codex mcp add clavisxrd -- npx ${args.join(" ")}`,
    antigravity: `agy mcp add clavisxrd -- npx ${args.join(" ")}`,
    // OpenCode asks for a server step by step; its config file says it in one go.
    opencode: JSON.stringify({ $schema: "https://opencode.ai/config.json", mcp: { clavisxrd: { type: "local", command: ["npx", ...args] } } }, null, 2),
    json: JSON.stringify({ mcpServers: { clavisxrd: { command: "npx", args } } }, null, 2),
  };
}

export class Link {
  status: "off" | "linked" | "lost" = "off";
  /** Linked, but the stream dropped and the page is listening again. */
  retrying = false;
  port = DEFAULT_PORT;
  calls: CallLine[] = [];
  /** Why the link ended, when it did. */
  why = "";
  /** Why the last pairing failed: the bridge did not answer, or it said no. */
  failed: { unreachable: boolean; message: string } | null = null;
  /** The bridge sends files of the agent's folder (bridge 0.2.2 and later). */
  files = false;
  #token: string | null = null;
  #stop: AbortController | null = null;
  #pairing = false;

  constructor(
    private changed: () => void,
    private io: { fetch: typeof fetch; sleep: (ms: number, signal: AbortSignal) => Promise<void> } = { fetch: (...a) => fetch(...a), sleep: wait },
  ) {}

  get linked() {
    return this.status === "linked";
  }

  #url(path: string) {
    return `http://127.0.0.1:${this.port}${path}`;
  }

  async #post(path: string, body: unknown, signal?: AbortSignal): Promise<Response> {
    const headers: Record<string, string> = { "content-type": "application/json" };
    if (this.#token) headers.authorization = `Bearer ${this.#token}`;
    try {
      return await this.io.fetch(this.#url(path), { ...LOOPBACK, method: "POST", headers, body: JSON.stringify(body), signal: signal ?? AbortSignal.timeout(SHORT_MS) });
    } catch (e) {
      if ((e as Error).name === "AbortError") throw e;
      throw new Unreachable(`no answer from the bridge on port ${this.port}; check that your agent CLI started it and that the browser may reach this computer`);
    }
  }

  /** Links with the bridge by the code the agent gave, sends the commands and starts listening. */
  async pair(code: string, port: number, runner: Runner) {
    if (this.#pairing) throw new Error("a pairing is already under way");
    this.#pairing = true;
    try {
      await this.#pair(code, port, runner);
      this.failed = null;
    } catch (e) {
      this.failed = { unreachable: e instanceof Unreachable, message: (e as Error).message };
      this.changed();
      throw e;
    } finally {
      this.#pairing = false;
    }
  }

  async #pair(code: string, port: number, runner: Runner) {
    this.#end();
    this.status = "off";
    this.port = port;
    const res = await this.#post("/pair", { code: code.trim() });
    const body = (await res.json().catch(() => null)) as { token?: unknown; error?: unknown; files?: unknown } | null;
    if (!res.ok || typeof body?.token !== "string") throw new Error(typeof body?.error === "string" ? body.error : `the bridge answered ${res.status}`);
    this.#token = body.token;
    this.files = body.files === true;
    // An older bridge would hand the page's add_file to the agent, which cannot fill it in.
    const tools = runner
      .tools()
      .filter((x) => this.files || x.name !== "add_file")
      .map((x) => ({ name: x.name, description: x.description, inputSchema: x.schema }));
    const sent = await this.#post("/tools", { tools }).catch((e: Error) => e);
    if (!(sent instanceof Response) || !sent.ok) {
      // The bridge took the code; tell it the page is gone, so it offers a new one.
      await this.#post("/unpair", {}).catch(() => {});
      this.#end();
      throw sent instanceof Response ? new Error(`the bridge refused the commands (${sent.status})`) : sent;
    }
    this.status = "linked";
    this.why = "";
    this.retrying = false;
    this.calls = [];
    const stop = new AbortController();
    this.#stop = stop;
    this.changed();
    void this.#listen(runner, stop.signal);
  }

  /** The bytes of a file the bridge offered under `id`, which it sends once; all `size` of them, or an error. */
  async file(id: string, size: number): Promise<Blob> {
    if (!this.#token || !this.#stop) throw new Error("no agent is linked");
    // Ends with the link, and a file over 127.0.0.1 never takes a minute.
    const signal = AbortSignal.any([this.#stop.signal, AbortSignal.timeout(FILE_MS)]);
    let res: Response;
    try {
      res = await this.io.fetch(this.#url(`/file/${encodeURIComponent(id)}`), { ...LOOPBACK, headers: { authorization: `Bearer ${this.#token}` }, signal });
    } catch {
      throw new Unreachable(signal.aborted ? "the link ended, or the bridge took over a minute, before the file came" : `no answer from the bridge on port ${this.port}`);
    }
    if (!res.ok) {
      const body = (await res.json().catch(() => null)) as { error?: unknown } | null;
      throw new Error(`the bridge did not send the file: ${typeof body?.error === "string" ? body.error : res.status}`);
    }
    const blob = await res.blob();
    if (blob.size !== size) throw new Error(`the bridge sent ${blob.size} of ${size} bytes`);
    return blob;
  }

  /** Ends the link; the bridge forgets the page and makes a new code. */
  async unlink() {
    const had = !!this.#token;
    if (had) await this.#post("/unpair", {}).catch(() => {});
    this.#end();
    this.status = "off";
    this.failed = null;
    this.changed();
  }

  #end() {
    this.#stop?.abort();
    this.#stop = null;
    this.#token = null;
    this.retrying = false;
  }

  #lose(why: string) {
    this.#end();
    this.status = "lost";
    this.why = why;
    this.changed();
  }

  async #listen(runner: Runner, signal: AbortSignal) {
    let tries = 0;
    while (!signal.aborted) {
      try {
        const res = await this.io.fetch(this.#url("/listen"), { ...LOOPBACK, headers: { authorization: `Bearer ${this.#token}` }, signal });
        if (res.status === 401) return this.#lose("the bridge no longer knows this page; it was restarted or linked again");
        if (!res.ok || !res.body) throw new Error(String(res.status));
        tries = 0;
        if (this.retrying) {
          this.retrying = false;
          this.changed();
        }
        for await (const line of lines(res.body)) {
          if (signal.aborted) return;
          // Each call runs on its own, so a stop or a look can reach a fit that is still running.
          if (line.call) void this.#run(runner, line.call, signal);
        }
      } catch {
        if (signal.aborted) return;
      }
      if (!this.retrying) {
        this.retrying = true;
        this.changed();
      }
      await this.io.sleep(RETRY[Math.min(tries++, RETRY.length - 1)], signal).catch(() => {});
    }
  }

  async #run(runner: Runner, call: Call, signal: AbortSignal) {
    const answer = (text: string, isError: boolean) => (signal.aborted ? Promise.resolve() : this.#post("/tool", { id: call.id, text, isError }, signal).then(() => {}, () => {}));
    // The bridge has told the agent this call failed; running it now would act behind the agent's back.
    if (typeof call.until === "number" && Date.now() > call.until) return answer("the call came too late to run; the agent was told it failed", true);
    const args = call.args && typeof call.args === "object" && !Array.isArray(call.args) ? (call.args as Args) : {};
    const r = await runner.run(call.name, args, "agent");
    this.calls = [{ at: Date.now(), name: call.name, ok: r.ok }, ...this.calls].slice(0, MAX_CALLS);
    this.changed();
    let full: string;
    try {
      full = r.ok ? (JSON.stringify(r.value) ?? "null") : JSON.stringify(r.error);
    } catch (e) {
      return answer(`the command ran, but its result cannot be sent as JSON: ${(e as Error).message}`, true);
    }
    const text = full.length > MAX_RESULT ? `${full.slice(0, MAX_RESULT)} … cut: ${full.length} characters in all` : full;
    return answer(text, !r.ok);
  }
}

class Unreachable extends Error {}

function wait(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((ok, no) => {
    const timer = setTimeout(ok, ms);
    signal.addEventListener("abort", () => (clearTimeout(timer), no(signal.reason)), { once: true });
  });
}

/** Lines of JSON from a stream, as they arrive. */
async function* lines(body: ReadableStream<Uint8Array>): AsyncGenerator<Line> {
  const reader = body.pipeThrough(new TextDecoderStream() as never).getReader() as ReadableStreamDefaultReader<string>;
  let rest = "";
  for (;;) {
    const { value, done } = await reader.read();
    if (done) return;
    rest += value;
    const all = rest.split("\n");
    rest = all.pop()!;
    for (const l of all) {
      if (!l) continue;
      try {
        yield JSON.parse(l) as Line;
      } catch {
        // A broken line is skipped; the bridge only writes JSON.
      }
    }
  }
}
