// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import type { Args, CommandResult } from "./commands/registry";
import { HOME, Link, setupLines } from "./link";

/** The bridge as the page sees it: routes answered in memory, and a stream of calls the test writes to. */
function fakeBridge() {
  const posted: { path: string; body: Record<string, unknown>; auth?: string }[] = [];
  const enc = new TextEncoder();
  let stream: ReadableStreamDefaultController<Uint8Array> | null = null;
  const state = { listens: 0, listenStatus: 200 };
  const fake = (async (url: string, init: RequestInit) => {
    const path = new URL(url).pathname;
    const auth = (init.headers as Record<string, string> | undefined)?.authorization;
    if (path === "/listen") {
      state.listens++;
      if (state.listenStatus !== 200) return new Response(null, { status: state.listenStatus });
      return new Response(new ReadableStream<Uint8Array>({ start: (c) => void (stream = c) }), { status: 200 });
    }
    const body = JSON.parse(String(init.body)) as Record<string, unknown>;
    posted.push({ path, body, auth });
    if (path === "/pair") return body.code === "GOOD" ? Response.json({ token: "T" }) : Response.json({ error: "wrong pairing code" }, { status: 403 });
    return Response.json({ ok: true });
  }) as typeof globalThis.fetch;
  return {
    fetch: fake,
    posted,
    state,
    send: (line: unknown) => stream!.enqueue(enc.encode(JSON.stringify(line) + "\n")),
    drop: () => stream!.close(),
  };
}

const runner = (run: (id: string, args: Args, source: string) => CommandResult) => ({
  tools: () => [{ name: "calculate", description: "Calculate the pattern.", schema: { type: "object" as const, properties: {} } }],
  run: async (id: string, args: Args, source: "agent") => run(id, args, source),
});

async function until(test: () => boolean) {
  for (let i = 0; i < 200 && !test(); i++) await new Promise((r) => setTimeout(r, 5));
  expect(test()).toBe(true);
}

const make = (b: ReturnType<typeof fakeBridge>) => new Link(() => {}, { fetch: b.fetch, sleep: () => new Promise((r) => setTimeout(r, 2)) });

describe("the Agent link", () => {
  it("pairs, sends the commands as MCP tools, runs a call as the agent and answers it", async () => {
    const b = fakeBridge();
    const link = make(b);
    const seen: [string, Args, string][] = [];
    await link.pair(" GOOD ", 5000, runner((id, args, source) => (seen.push([id, args, source]), { ok: true, value: { rwp: 7.5 } })));
    expect(link.status).toBe("linked");
    expect(b.posted[0]).toMatchObject({ path: "/pair", body: { code: "GOOD" } });
    expect(b.posted[1]).toEqual({ path: "/tools", body: { tools: [{ name: "calculate", description: "Calculate the pattern.", inputSchema: { type: "object", properties: {} } }] }, auth: "Bearer T" });
    await until(() => b.state.listens === 1);
    b.send({ ping: true });
    b.send({ call: { id: "1", name: "calculate", args: { range: [5, 60] } } });
    await until(() => b.posted.some((p) => p.path === "/tool"));
    expect(seen).toEqual([["calculate", { range: [5, 60] }, "agent"]]);
    expect(b.posted.find((p) => p.path === "/tool")!.body).toEqual({ id: "1", text: '{"rwp":7.5}', isError: false });
    expect(link.calls.map((c) => [c.name, c.ok])).toEqual([["calculate", true]]);
    await link.unlink();
  });

  it("answers a failed or declined command as an error", async () => {
    const b = fakeBridge();
    const link = make(b);
    await link.pair("GOOD", 43117, runner(() => ({ ok: false, error: { code: "declined", message: "the user said no" } })));
    await until(() => b.state.listens === 1);
    b.send({ call: { id: "7", name: "calculate", args: [] } });
    await until(() => b.posted.some((p) => p.path === "/tool"));
    expect(b.posted.find((p) => p.path === "/tool")!.body).toEqual({ id: "7", text: '{"code":"declined","message":"the user said no"}', isError: true });
    expect(link.calls[0].ok).toBe(false);
    await link.unlink();
  });

  it("says a wrong code and stays unlinked", async () => {
    const b = fakeBridge();
    const link = make(b);
    await expect(link.pair("BAD", 43117, runner(() => ({ ok: true, value: null })))).rejects.toThrow("wrong pairing code");
    expect(link.status).toBe("off");
    expect(b.posted.map((p) => p.path)).toEqual(["/pair"]);
  });

  it("keeps why a pairing failed: no answer from the bridge, or a code it refused; a good pairing forgets it", async () => {
    const b = fakeBridge();
    const down = (async () => {
      throw new TypeError("Failed to fetch");
    }) as unknown as typeof globalThis.fetch;
    const off = new Link(() => {}, { fetch: down, sleep: () => new Promise((r) => setTimeout(r, 2)) });
    await expect(off.pair("GOOD", 43117, runner(() => ({ ok: true, value: null })))).rejects.toThrow("no answer from the bridge");
    expect(off.failed?.unreachable).toBe(true);
    const link = new Link(() => {}, { fetch: b.fetch, sleep: () => new Promise((r) => setTimeout(r, 2)) });
    await expect(link.pair("BAD", 43117, runner(() => ({ ok: true, value: null })))).rejects.toThrow();
    expect(link.failed).toEqual({ unreachable: false, message: "wrong pairing code" });
    await link.unlink();
    expect(link.failed).toBeNull();
    await link.pair("GOOD", 43117, runner(() => ({ ok: true, value: null })));
    expect(link.failed).toBeNull();
    await link.unlink();
  });

  it("is lost when the bridge no longer knows the page", async () => {
    const b = fakeBridge();
    b.state.listenStatus = 401;
    const link = make(b);
    await link.pair("GOOD", 43117, runner(() => ({ ok: true, value: null })));
    await until(() => link.status === "lost");
    expect(link.why).toMatch(/no longer knows/);
  });

  it("listens again after the stream dropped, and says so meanwhile", async () => {
    const b = fakeBridge();
    const link = make(b);
    await link.pair("GOOD", 43117, runner(() => ({ ok: true, value: 1 })));
    await until(() => b.state.listens === 1);
    b.drop();
    await until(() => b.state.listens === 2);
    await until(() => !link.retrying);
    expect(link.status).toBe("linked");
    b.send({ call: { id: "2", name: "calculate", args: {} } });
    await until(() => b.posted.some((p) => p.path === "/tool"));
    await link.unlink();
  });

  it("unlinks: the bridge is told and the page forgets the token", async () => {
    const b = fakeBridge();
    const link = make(b);
    await link.pair("GOOD", 43117, runner(() => ({ ok: true, value: 1 })));
    await link.unlink();
    expect(link.status).toBe("off");
    expect(b.posted.at(-1)).toEqual({ path: "/unpair", body: {}, auth: "Bearer T" });
  });

  it("runs calls side by side, so a stop can reach a fit that is still running", async () => {
    const b = fakeBridge();
    const link = make(b);
    let release = () => {};
    const fitting = new Promise<void>((r) => (release = r));
    const r = { tools: runner(() => ({ ok: true, value: null })).tools, run: async (id: string) => (id === "run_fit" ? (await fitting, { ok: true as const, value: "fit" }) : { ok: true as const, value: "stopped" }) };
    await link.pair("GOOD", 43117, r);
    await until(() => b.state.listens === 1);
    b.send({ call: { id: "1", name: "run_fit", args: {} } });
    b.send({ call: { id: "2", name: "stop_fit", args: {} } });
    await until(() => b.posted.some((p) => p.path === "/tool" && p.body.id === "2"));
    expect(b.posted.some((p) => p.path === "/tool" && p.body.id === "1")).toBe(false);
    release();
    await until(() => b.posted.some((p) => p.path === "/tool" && p.body.id === "1"));
    await link.unlink();
  });

  it("does not run a call whose time with the bridge has run out", async () => {
    const b = fakeBridge();
    const link = make(b);
    const seen: string[] = [];
    await link.pair("GOOD", 43117, runner((id) => (seen.push(id), { ok: true, value: null })));
    await until(() => b.state.listens === 1);
    b.send({ call: { id: "3", name: "clear", args: {}, until: Date.now() - 1 } });
    await until(() => b.posted.some((p) => p.path === "/tool"));
    expect(seen).toEqual([]);
    expect(b.posted.find((p) => p.path === "/tool")!.body).toMatchObject({ id: "3", isError: true });
    await link.unlink();
  });

  it("answers a result that is not JSON as an error and keeps listening", async () => {
    const b = fakeBridge();
    const link = make(b);
    await link.pair("GOOD", 43117, runner(() => ({ ok: true, value: { n: 1n } })));
    await until(() => b.state.listens === 1);
    b.send({ call: { id: "4", name: "calculate", args: {} } });
    await until(() => b.posted.some((p) => p.path === "/tool"));
    expect(b.posted.find((p) => p.path === "/tool")!.body).toMatchObject({ id: "4", isError: true });
    expect(b.state.listens).toBe(1);
    await link.unlink();
  });

  it("tells the bridge when it gives up after the code was taken", async () => {
    const b = fakeBridge();
    const failing = (async (url: string, init: RequestInit) => (new URL(url).pathname === "/tools" ? new Response(null, { status: 400 }) : b.fetch(url, init))) as typeof globalThis.fetch;
    const link = new Link(() => {}, { fetch: failing, sleep: () => new Promise((r) => setTimeout(r, 2)) });
    await expect(link.pair("GOOD", 43117, runner(() => ({ ok: true, value: null })))).rejects.toThrow("refused the commands");
    expect(b.posted.map((p) => [p.path, p.auth])).toEqual([["/pair", undefined], ["/unpair", "Bearer T"]]);
    expect(link.status).toBe("off");
  });

  it("gives setup lines that name a page served elsewhere and a port other than the default", () => {
    const home = setupLines(HOME);
    expect(home.claude).toBe("claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(home.codex).toBe("codex mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(JSON.parse(home.json)).toEqual({ mcpServers: { clavisxrd: { command: "npx", args: ["-y", "clavisxrd-bridge", "mcp"] } } });
    // The lines of the registrations proven in .litclaude/evidence/clavisxrd-p3m-connect-guide/task-1.
    expect(home.antigravity).toBe("agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(JSON.parse(home.opencode)).toEqual({ $schema: "https://opencode.ai/config.json", mcp: { clavisxrd: { type: "local", command: ["npx", "-y", "clavisxrd-bridge", "mcp"] } } });
    expect(Object.keys(home).sort()).toEqual(["antigravity", "claude", "codex", "json", "opencode"]);
    const preview = setupLines("http://127.0.0.1:4318", 5000);
    expect(preview.claude).toBe("claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp --allow-origin http://127.0.0.1:4318 --port 5000");
    expect(preview.antigravity).toBe("agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp --allow-origin http://127.0.0.1:4318 --port 5000");
    expect(JSON.parse(preview.opencode).mcp.clavisxrd.command).toEqual(["npx", "-y", "clavisxrd-bridge", "mcp", "--allow-origin", "http://127.0.0.1:4318", "--port", "5000"]);
  });
});
