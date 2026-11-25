// SPDX-License-Identifier: Apache-2.0
// The tool loop on the real commands, with the replies of the providers scripted.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import start from "../../../fixtures/golden/refine/syn_si_ch4/start.json?raw";
import { App } from "../app";
import { createCommands, type Host } from "../commands/core";
import type { Engine } from "../engine";
import { textOf } from "../ui/vdom";
import { parseProject } from "../project";
import type { Settings } from "../settings";
import { agentView } from "../views/agent";
import { readReply } from "./providers";

const settings: Settings = { theme: "system", lang: "en", motion: "auto", ticks: true, scene: true, lens: true, toured: true };
const KEY = "sk-test-0123456789";

interface Sent {
  url: string;
  headers: Record<string, string>;
  body: Record<string, any>;
  init: RequestInit & { targetAddressSpace?: string };
}
let app: App;
let reg: ReturnType<typeof createCommands>["reg"];
let asked: string[];
let answer: boolean;
let sent: Sent[];
/** Replies in order; a function sees the request. */
let replies: (unknown | ((s: Sent) => unknown))[];

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

beforeEach(() => {
  app = new App({ ...settings });
  asked = [];
  answer = true;
  sent = [];
  replies = [];
  reg = createCommands(app, { reducedScreen: () => false } as Host).reg;
  reg.confirm = async (c) => {
    asked.push(c.id);
    return answer;
  };
  app.engine = {} as Engine;
  app.store.replace("open", parseProject(start));
  vi.stubGlobal("fetch", async (url: string, init: RequestInit = {}) => {
    const s: Sent = { url, headers: { ...(init.headers as Record<string, string>) }, body: init.body ? JSON.parse(init.body as string) : {}, init };
    sent.push(s);
    if (!replies.length) throw new TypeError("no reply scripted");
    const r = replies.shift();
    const v = typeof r === "function" ? r(s) : r;
    return v instanceof Response ? v : json(v);
  });
});
afterEach(() => vi.unstubAllGlobals());

async function ok(id: string, args = {}) {
  const r = await reg.run(id, args);
  if (!r.ok) throw new Error(`${id}: ${r.error.code} ${r.error.message}`);
}
async function send(text: string) {
  await ok("agent_send", { text });
  await app.agent.done;
}
const anthropicModels = { data: [{ id: "claude-opus-5-5" }, { id: "claude-sonnet-5-5" }] };
async function withAnthropic() {
  replies.push(anthropicModels);
  await ok("agent_key", { key: KEY });
}
const use = (id: string, name: string, input: unknown) => ({ type: "tool_use", id, name, input });
const turn = (...content: unknown[]) => ({ content, stop_reason: content.some((c) => (c as { type: string }).type === "tool_use") ? "tool_use" : "end_turn" });
const said = () => app.agent.lines.map((l) => `${l.who}: ${l.text}`);

describe("the tool loop", () => {
  it("reads the project, then sets a parameter, with every call in the log", async () => {
    await withAnthropic();
    const thinking = { type: "thinking", thinking: "", signature: "s" };
    replies.push(turn(thinking, { type: "text", text: "Looking." }, use("a", "get_project", {})), turn(use("b", "set_parameter", { name: ":0:Zero", value: 0.02 })), turn({ type: "text", text: "Zero is 0.02." }));
    reg.onCall = ({ id, source, result }) => app.say("info", `${source} ${id} ${result.ok}`);
    await send("Set the zero shift to 0.02");
    expect(app.store.project.histogram.instrument.Zero).toBe(0.02);
    expect(app.log.map((l) => l.text).filter((x) => x.startsWith("agent "))).toEqual(["agent get_project true", "agent set_parameter true"]);
    expect(said()).toEqual(["user: Set the zero shift to 0.02", "agent: Looking.", "tool: get_project ✓", 'tool: set_parameter {"name":":0:Zero","value":0.02} ✓', "agent: Zero is 0.02."]);
    const [, first, second, third] = sent;
    expect(first.url).toBe("https://api.anthropic.com/v1/messages");
    expect(first.headers).toMatchObject({ "x-api-key": KEY, "anthropic-dangerous-direct-browser-access": "true", "anthropic-version": "2026-10-21" });
    expect(first.body.model).toBe("claude-opus-5-5");
    const names = first.body.tools.map((x: { name: string }) => x.name);
    expect(names).toEqual(expect.arrayContaining(["get_project", "set_parameter", "run_fit", "clear"]));
    expect(names.filter((n: string) => n.startsWith("agent_"))).toEqual([]);
    expect(second.body.messages[1].content[0]).toEqual(thinking);
    const result = second.body.messages[2].content[0];
    expect(result).toMatchObject({ type: "tool_result", tool_use_id: "a", is_error: false });
    expect(JSON.parse(result.content)).toMatchObject({ schema: "clavisxrd.project/v1" });
    expect(third.body.messages).toHaveLength(5);
  });

  it("asks the user before clear, and tells the model when they decline", async () => {
    await withAnthropic();
    answer = false;
    replies.push(turn(use("a", "clear", {})), turn({ type: "text", text: "Kept." }));
    await send("Start over");
    expect(asked).toEqual(["clear"]);
    expect(app.store.project.phases).toHaveLength(1);
    expect(sent[2].body.messages[2].content[0]).toMatchObject({ is_error: true, content: expect.stringContaining("declined") });
    answer = true;
    replies.push(turn(use("b", "clear", {})), turn({ type: "text", text: "Cleared." }));
    await send("Start over, really");
    expect(asked).toEqual(["clear", "clear"]);
    expect(app.store.project.phases).toHaveLength(0);
  });

  it("gives bad arguments, unknown commands and commands that are not tools back as errors", async () => {
    await withAnthropic();
    replies.push(turn(use("a", "set_parameter", { name: 1 }), use("b", "nope", {}), use("c", "agent_key", { key: "another-key" }), use("d", "get_project", "x")), turn({ type: "text", text: "." }));
    await send("x");
    expect(sent[2].body.messages[2].content.map((c: { is_error: boolean }) => c.is_error)).toEqual([true, true, true, true]);
    expect(sent[2].headers["x-api-key"]).toBe(KEY);
  });

  it("keeps the conversation, and drops a run that failed half-way", async () => {
    await withAnthropic();
    replies.push(turn({ type: "text", text: "Hello." }));
    await send("one");
    replies.push(turn(use("a", "get_project", {})), json({ error: { message: "overloaded" } }, 529));
    await send("two");
    expect(app.agent.lines[app.agent.lines.length - 1]).toEqual({ who: "error", text: "529 overloaded" });
    replies.push(turn({ type: "text", text: "Again." }));
    await send("three");
    expect(sent[sent.length - 1].body.messages.map((m: { role: string }) => m.role)).toEqual(["user", "assistant", "user"]);
    await ok("agent_reset");
    replies.push(turn({ type: "text", text: "New." }));
    await send("four");
    expect(sent[sent.length - 1].body.messages).toHaveLength(1);
  });

  it("stops at once, also while a command runs", async () => {
    await withAnthropic();
    let release = (_: boolean) => {};
    reg.confirm = () => new Promise((r) => (release = r));
    replies.push(turn(use("a", "clear", {})));
    await ok("agent_send", { text: "x" });
    for (let i = 0; i < 20; i++) await Promise.resolve();
    await new Promise((r) => setTimeout(r, 10));
    expect(reg.available("agent_send")).toBe("whyAgentRunning");
    await ok("agent_stop");
    await app.agent.done;
    release(false);
    expect(app.agent.running).toBeNull();
    expect(app.agent.lines[app.agent.lines.length - 1].who).toBe("note");
    expect(sent).toHaveLength(2);
  });

  it("says when the model declines or goes round in circles", async () => {
    await withAnthropic();
    replies.push({ content: [], stop_reason: "refusal", stop_details: { explanation: "no" } });
    await send("x");
    expect(said()[1]).toBe("error: the model declined: no");
    for (let i = 0; i < 45; i++) replies.push(turn(use("a", "get_project", {})));
    await send("y");
    expect(said()[said().length - 1]).toBe("error: stopped after 40 steps");
  });
});

describe("keys", () => {
  it("are checked, stay out of views, log, project and tool results", async () => {
    replies.push(json({ error: { message: "invalid x-api-key" } }, 401));
    expect(await reg.run("agent_key", { key: KEY })).toMatchObject({ ok: false, error: { message: "401 invalid x-api-key" } });
    expect(app.agent.connected).toBe(false);
    await withAnthropic();
    replies.push(turn({ type: "text", text: "Hi." }));
    await send("x");
    const seen = [textOf(agentView({ app, reg })), JSON.stringify(app.log), JSON.stringify(app.agent), app.store.toJson(), JSON.stringify(sent[2].body)].join();
    expect(seen).not.toContain(KEY);
    for (const s of sent) expect(s.url).not.toContain(KEY);
  });

  it("are in session storage only when asked, and forgotten with the connection", async () => {
    const kept = new Map<string, string>();
    vi.stubGlobal("sessionStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) });
    await withAnthropic();
    expect(kept.size).toBe(0);
    replies.push(anthropicModels);
    await ok("agent_key", { key: KEY, keep: true });
    expect([...kept.values()].join()).toContain(KEY);
    expect(new App({ ...settings }).agent.connected).toBe(true);
    await ok("agent_disconnect");
    expect(kept.size).toBe(0);
    expect(app.agent.connected).toBe(false);
    expect(reg.available("agent_send")).toBe("whyNoAgent");
  });
});

describe("OpenAI and xAI", () => {
  for (const [id, base] of [["openai", "https://api.openai.com/v1"], ["xai", "https://api.x.ai/v1"]]) {
    it(`${id}: needs a model, then runs the loop`, async () => {
      await ok("agent_provider", { provider: id });
      replies.push({ data: [{ id: "m1" }, { id: "m2" }] });
      await ok("agent_key", { key: KEY });
      expect(reg.available("agent_send")).toBe("whyNoModel");
      await ok("agent_model", { model: "m2" });
      const call = (cid: string, name: string, args: string) => ({ choices: [{ message: { role: "assistant", content: null, tool_calls: [{ id: cid, type: "function", function: { name, arguments: args } }] } }] });
      replies.push(call("1", "get_project", ""), call("2", "set_parameter", '{"name":":0:Zero","value":0.03}'), call("3", "set_parameter", "{oops"), { choices: [{ message: { role: "assistant", content: "Done." } }] });
      await send("x");
      expect(app.store.project.histogram.instrument.Zero).toBe(0.03);
      expect(sent[1].url).toBe(`${base}/chat/completions`);
      expect(sent[1].headers.authorization).toBe(`Bearer ${KEY}`);
      expect(sent[1].body).toMatchObject({ model: "m2", messages: [{ role: "system" }, { role: "user", content: "x" }] });
      expect(sent[4].body.messages[7]).toMatchObject({ role: "tool", tool_call_id: "3", content: expect.stringContaining("invalid_args") });
      expect(said()[said().length - 1]).toBe("agent: Done.");
    });
  }
});

describe("the local bridge", () => {
  const stream = (...events: unknown[]) => new Response(events.map((e) => JSON.stringify(e) + "\n").join(""));

  it("refuses a wrong code and shows the reason", async () => {
    await ok("agent_provider", { provider: "bridge" });
    replies.push(json({ error: "wrong pairing code" }, 403));
    expect(await reg.run("agent_pair", { port: 43117, code: "NOPE" })).toMatchObject({ ok: false, error: { message: "403 wrong pairing code" } });
    expect(app.agent.connected).toBe(false);
  });

  it("pairs, then answers the calls of claude", async () => {
    await ok("agent_provider", { provider: "bridge" });
    replies.push({ token: "tok", claude: "2.1" });
    await ok("agent_pair", { port: 43117, code: "ABCD2345" });
    expect(sent[0]).toMatchObject({ url: "http://127.0.0.1:43117/pair", body: { code: "ABCD2345" }, init: { targetAddressSpace: "loopback" } });
    expect(textOf(agentView({ app, reg }))).toContain("Paired. claude 2.1");
    replies.push(stream({ type: "tool", id: "1", name: "get_project", args: {} }, { type: "text", text: "One phase." }, { type: "done" }), { ok: true });
    await send("What is loaded?");
    expect(sent[1]).toMatchObject({ url: "http://127.0.0.1:43117/chat", headers: { authorization: "Bearer tok" } });
    expect(sent[1].body.tools[0]).toHaveProperty("inputSchema");
    expect(sent[2]).toMatchObject({ url: "http://127.0.0.1:43117/tool", body: { id: "1", isError: false } });
    expect(said()).toEqual(["user: What is loaded?", "tool: get_project ✓", "agent: One phase."]);
    replies.push(stream({ type: "error", message: "not signed in" }));
    await send("x");
    expect(said()[said().length - 1]).toBe("error: not signed in");
    replies.push(stream());
    await send("x");
    expect(said()[said().length - 1]).toBe("error: the bridge closed the connection");
  });

  it("says that nothing answers", async () => {
    await ok("agent_provider", { provider: "bridge" });
    expect(await reg.run("agent_pair", { port: 43117, code: "x" })).toMatchObject({ ok: false, error: { message: expect.stringContaining("no answer from http://127.0.0.1:43117") } });
  });
});

describe("opencode", () => {
  it("connects to this computer only", async () => {
    await ok("agent_provider", { provider: "opencode" });
    for (const url of ["https://evil.example", "http://evil.example:4096", "http://127.0.0.1.evil.example", "nonsense"]) expect((await reg.run("agent_opencode", { url, password: "p" })).ok, url).toBe(false);
    expect(sent).toHaveLength(0);
  });

  it("runs the loop over JSON replies with its own tools off", async () => {
    await ok("agent_provider", { provider: "opencode" });
    replies.push({ healthy: true, version: "1" }, { providers: [{ id: "p", models: { "a/b": {} } }] });
    await ok("agent_opencode", { url: "http://localhost:4096/", password: "pä" });
    expect(sent[0].url).toBe("http://127.0.0.1:4096/global/health");
    expect(sent[0].headers.authorization).toBe(`Basic ${btoa(String.fromCharCode(...new TextEncoder().encode("opencode:pä")))}`);
    await ok("agent_model", { model: "p/a/b" });
    const part = (text: string) => ({ info: {}, parts: [{ type: "text", text }] });
    replies.push({ id: "ses_1" }, part('Sure:\n```json\n{"text":"","calls":[{"name":"set_parameter","args":{"name":":0:Zero","value":0.04}}]}\n```'), part('{"text":"Set.","calls":[]}'));
    await send("Zero 0.04");
    expect(app.store.project.histogram.instrument.Zero).toBe(0.04);
    expect(sent[3].url).toBe("http://127.0.0.1:4096/session/ses_1/message");
    expect(sent[3].body).toMatchObject({ tools: { "*": false }, model: { providerID: "p", modelID: "a/b" } });
    expect(sent[4].body.parts[0].text).toContain("set_parameter");
    expect(said()[said().length - 1]).toBe("agent: Set.");
    replies.push({ info: { error: { name: "ProviderAuthError", data: { message: "no key" } } }, parts: [] });
    await send("x");
    expect(said()[said().length - 1]).toBe("error: no key");
  });

  it("reads replies with words around the object, and plain words as an answer", () => {
    expect(readReply('x {"text":"a","calls":[{"name":"undo"}]} y')).toEqual({ text: "a", calls: [{ name: "undo", args: {} }] });
    expect(readReply("Just words.")).toEqual({ text: "Just words.", calls: [] });
    expect(readReply('{"other":1}')).toEqual({ text: '{"other":1}', calls: [] });
  });
});
