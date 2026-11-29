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
import page from "../../index.html?raw";
import cimd from "../../public/.well-known/oauth-cimd?raw";
import { HF_CLIENT, type SignInWindow } from "./oauth";
import { BASE, CHECK, KEY_PROVIDERS, readReply } from "./providers";

const settings: Settings = { theme: "system", lang: "en", motion: "auto", ticks: true, scene: true, lens: true, preset: "brand", toured: true };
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
let win: SignInWindow | null;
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
  win = null;
  reg = createCommands(app, { reducedScreen: () => false, signIn: () => win } as Host).reg;
  reg.confirm = async (c) => {
    asked.push(c.id);
    return answer;
  };
  app.engine = {} as Engine;
  app.store.replace("open", parseProject(start));
  vi.stubGlobal("fetch", async (url: string, init: RequestInit = {}) => {
    const s: Sent = { url, headers: { ...(init.headers as Record<string, string>) }, body: typeof init.body !== "string" ? {} : init.body.startsWith("{") ? JSON.parse(init.body) : Object.fromEntries(new URLSearchParams(init.body)), init };
    sent.push(s);
    if (!replies.length) throw new TypeError("no reply scripted");
    const r = replies.shift();
    const v = typeof r === "function" ? await r(s) : r;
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

describe("the chat completions providers", () => {
  for (const id of KEY_PROVIDERS.filter((k) => k !== "anthropic")) {
    const base = BASE[id];
    it(`${id}: needs a model, then runs the loop`, async () => {
      await ok("agent_provider", { provider: id });
      const before = CHECK[id] ? 1 : 0;
      if (before) replies.push({});
      replies.push({ data: [{ id: "m1" }, { id: "models/m2" }] });
      await ok("agent_key", { key: KEY });
      if (before) expect(sent.shift()!.url).toBe(CHECK[id]);
      expect(sent[0].url).toBe(`${base}/models`);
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

describe("providers on other hosts", () => {
  it("are all allowed by the page, and no other host is", () => {
    const allowed = /connect-src ([^;]*);/.exec(page)![1].split(" ").filter((x) => x.startsWith("https:")).sort();
    const used = [...Object.values(BASE), ...Object.values(CHECK)].map((u) => new URL(u!).origin);
    expect(allowed).toEqual([...new Set(used)].sort());
  });

  it("show the reason in each of their error forms", async () => {
    for (const [body, text] of [[[{ error: { message: "bad key" } }], "400 bad key"], [{ detail: "Invalid API Key" }, "400 Invalid API Key"], [{ error: "nope" }, "400 nope"]] as const) {
      replies.push(json(body, 400));
      expect(await reg.run("agent_key", { key: KEY })).toMatchObject({ ok: false, error: { message: text } });
    }
  });

  it("get the reasoning of a call back with its result", async () => {
    await ok("agent_provider", { provider: "deepseek" });
    replies.push([{ id: "m" }]);
    await ok("agent_key", { key: KEY });
    await ok("agent_model", { model: "m" });
    replies.push({ choices: [{ message: { content: null, reasoning_content: "hm", tool_calls: [{ id: "1", type: "function", extra_content: { s: 1 }, function: { name: "get_project", arguments: "" } }] } }] }, { choices: [{ message: { content: "ok", reasoning_content: "x" } }] }, { choices: [{ message: { content: "again" } }] });
    await send("a");
    expect(sent[2].body.messages[2]).toMatchObject({ reasoning_content: "hm", tool_calls: [{ extra_content: { s: 1 } }] });
    await send("b");
    expect(sent[3].body.messages[4]).toEqual({ role: "assistant", content: "ok" });
  });
});

describe("signing in with a provider", () => {
  const REDIRECT = "https://clavisxrd.vercel.app/oauth/callback.html";
  /** A window in which the user agrees, or not. */
  function agree(params: Record<string, string>) {
    const w = { url: null as URL | null, win: null as unknown as SignInWindow };
    w.win = { redirect: REDIRECT, go: (u) => void (w.url = new URL(u)), answer: async (state) => (await Promise.resolve(), new URLSearchParams({ ...params, state })) };
    return w;
  }
  const hash = async (s: string) => btoa(String.fromCharCode(...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s))))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");

  it("gets an OpenRouter key with PKCE that ends by itself", async () => {
    await ok("agent_provider", { provider: "openrouter" });
    const w = agree({ code: "c0de" });
    win = w.win;
    replies.push({ key: KEY }, {}, { data: [{ id: "a/b" }] });
    await ok("agent_sign_in");
    const q = Object.fromEntries(w.url!.searchParams);
    expect(w.url!.origin + w.url!.pathname).toBe("https://openrouter.ai/auth");
    expect(q).toMatchObject({ callback_url: REDIRECT, code_challenge_method: "S256", expiration: "1-day" });
    expect(sent[0]).toMatchObject({ url: "https://openrouter.ai/api/v1/auth/keys", body: { code: "c0de", code_challenge_method: "S256" } });
    expect(await hash(sent[0].body.code_verifier)).toBe(q.code_challenge);
    expect(q.state.length).toBeGreaterThan(30);
    expect(sent[1].headers.authorization).toBe(`Bearer ${KEY}`);
    expect(app.agent).toMatchObject({ connected: true, signing: null });
    expect(app.agent.isKept("openrouter")).toBe(false);
    expect(textOf(agentView({ app, reg }))).not.toContain(KEY);
  });

  it("gets a Hugging Face token as the app of its own document", async () => {
    const doc = JSON.parse(cimd);
    expect(doc).toMatchObject({ client_id: HF_CLIENT, token_endpoint_auth_method: "none" });
    expect(doc.redirect_uris).toContain(REDIRECT);
    await ok("agent_provider", { provider: "huggingface" });
    const w = agree({ code: "c0de" });
    win = w.win;
    replies.push({ access_token: KEY, token_type: "bearer" }, {}, { data: [{ id: "a/b" }] });
    await ok("agent_sign_in");
    expect(Object.fromEntries(w.url!.searchParams)).toMatchObject({ client_id: HF_CLIENT, redirect_uri: REDIRECT, response_type: "code", scope: "openid inference-api" });
    expect(sent[0]).toMatchObject({ url: "https://huggingface.co/oauth/token", body: { grant_type: "authorization_code", client_id: HF_CLIENT, code: "c0de", redirect_uri: REDIRECT } });
    expect(app.agent.connected).toBe(true);
  });

  it("says when the user declines, the window is blocked, or the code is refused", async () => {
    await ok("agent_provider", { provider: "openrouter" });
    expect(await reg.run("agent_sign_in")).toMatchObject({ ok: false, error: { message: expect.stringContaining("blocked") } });
    win = agree({ error: "access_denied" }).win;
    expect(await reg.run("agent_sign_in")).toMatchObject({ ok: false, error: { message: "the sign-in ended without a code: access_denied" } });
    win = agree({ code: "x" }).win;
    replies.push(json({ error: "bad" }, 403));
    expect(await reg.run("agent_sign_in")).toMatchObject({ ok: false, error: { message: "the sign-in was refused (403)" } });
    expect(app.agent).toMatchObject({ connected: false, signing: null });
    await ok("agent_provider", { provider: "openai" });
    expect(reg.available("agent_sign_in")).toBe("whyNoSignIn");
  });

  it("can be cancelled", async () => {
    await ok("agent_provider", { provider: "openrouter" });
    win = { redirect: REDIRECT, go: () => {}, answer: (_s, signal) => new Promise((_, no) => signal.addEventListener("abort", () => no(signal.reason))) };
    const run = reg.run("agent_sign_in");
    await new Promise((r) => setTimeout(r, 5));
    expect(app.agent.signing).toBe("openrouter");
    await ok("agent_sign_in_cancel");
    expect(await run).toMatchObject({ ok: false, error: { message: "the sign-in was cancelled" } });
    expect(app.agent.signing).toBeNull();
    expect(sent).toHaveLength(0);
  });

  it("keeps its key out of the storage, and each key by its own choice", async () => {
    const kept = new Map<string, string>();
    vi.stubGlobal("sessionStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) });
    replies.push(anthropicModels);
    await ok("agent_key", { key: "kept-key-1", keep: true });
    await ok("agent_provider", { provider: "openrouter" });
    win = agree({ code: "c" }).win;
    replies.push({ key: "granted-key" }, {}, { data: [] });
    await ok("agent_sign_in");
    await ok("agent_provider", { provider: "mistral" });
    replies.push({ data: [] });
    await ok("agent_key", { key: "memory-key" });
    await ok("agent_provider", { provider: "groq" });
    replies.push({ data: [] });
    await ok("agent_key", { key: "kept-key-2", keep: true });
    expect(JSON.parse([...kept.values()].join())).toEqual({ anthropic: "kept-key-1", groq: "kept-key-2" });
  });

  it("connects nothing when it is cancelled after the key came", async () => {
    await ok("agent_provider", { provider: "openrouter" });
    win = agree({ code: "c" }).win;
    let end!: (r: Response) => void;
    replies.push({ key: KEY }, {}, () => new Promise((r) => (end = r as never)));
    const run = reg.run("agent_sign_in");
    await new Promise((r) => setTimeout(r, 10));
    await ok("agent_sign_in_cancel");
    end(json({ data: [] }));
    expect(await run).toMatchObject({ ok: false, error: { message: "the sign-in was cancelled" } });
    expect(app.agent.connected).toBe(false);
  });

  it("is not a tool of the agent", () => {
    expect(reg.tools().filter((x) => /agent|sign|login/.test(x.name))).toEqual([]);
  });
});

describe("a model server on this computer", () => {
  it("is reached on this computer only, with or without a key", async () => {
    await ok("agent_provider", { provider: "local" });
    for (const url of ["https://evil.example/v1", "http://192.168.0.2:11434/v1"]) expect((await reg.run("agent_local", { url, key: "" })).ok).toBe(false);
    expect(sent).toHaveLength(0);
    replies.push({ data: [{ id: "qwen3" }] });
    await ok("agent_local", { url: "http://localhost:11434/v1/", key: "" });
    expect(sent[0]).toMatchObject({ url: "http://127.0.0.1:11434/v1/models", init: { targetAddressSpace: "loopback" } });
    expect(sent[0].headers.authorization).toBeUndefined();
    expect(reg.available("agent_send")).toBe("whyNoModel");
    await ok("agent_model", { model: "qwen3" });
    replies.push({ choices: [{ message: { content: "Hi." } }] });
    await send("x");
    expect(sent[1].url).toBe("http://127.0.0.1:11434/v1/chat/completions");
    expect(said()).toEqual(["user: x", "agent: Hi."]);
  });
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
    expect(textOf(agentView({ app, reg }))).toContain("Paired. 2.1");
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

  it("pairs with codex for a ChatGPT sign-in, and says when the bridge runs another command", async () => {
    await ok("agent_provider", { provider: "codex" });
    expect(textOf(agentView({ app, reg }))).toContain("--agent codex");
    replies.push({ token: "tok", agent: "claude", version: "2.1", claude: "2.1" });
    expect(await reg.run("agent_pair", { port: 43117, code: "ABCD2345" })).toMatchObject({ ok: false, error: { message: expect.stringContaining("--agent codex") } });
    expect(app.agent.connected).toBe(false);
    replies.push({ token: "tok", agent: "codex", version: "codex-cli 0.172.0" });
    await ok("agent_pair", { port: 43117, code: "ABCD2345" });
    expect(textOf(agentView({ app, reg }))).toContain("Paired. codex-cli 0.172.0");
    expect(reg.available("agent_send")).toBeNull();
    replies.push(stream({ type: "text", text: "Hi." }, { type: "done" }));
    await send("x");
    expect(sent.at(-1)!.url).toBe("http://127.0.0.1:43117/chat");
    await ok("agent_provider", { provider: "bridge" });
    expect(app.agent.connected).toBe(false);
  });

  it("says that a command does not start", async () => {
    await ok("agent_provider", { provider: "codex" });
    replies.push({ token: "tok", agent: "codex", version: null });
    await ok("agent_pair", { port: 43117, code: "ABCD2345" });
    expect(textOf(agentView({ app, reg }))).toContain("the codex command does not start");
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
    replies.push({ healthy: true, version: "1" }, { providers: [{ id: "p", models: { "a/b": {} } }] }, json({}, 404));
    await ok("agent_opencode", { url: "http://localhost:4096/", password: "pä" });
    expect(sent[0].url).toBe("http://127.0.0.1:4096/global/health");
    expect(sent[0].headers.authorization).toBe(`Basic ${btoa(String.fromCharCode(...new TextEncoder().encode("opencode:pä")))}`);
    await ok("agent_model", { model: "p/a/b" });
    const part = (text: string) => ({ info: {}, parts: [{ type: "text", text }] });
    replies.push({ id: "ses_1" }, part('Sure:\n```json\n{"text":"","calls":[{"name":"set_parameter","args":{"name":":0:Zero","value":0.04}}]}\n```'), part('{"text":"Set.","calls":[]}'));
    await send("Zero 0.04");
    expect(app.store.project.histogram.instrument.Zero).toBe(0.04);
    expect(sent[4].url).toBe("http://127.0.0.1:4096/session/ses_1/message");
    expect(sent[4].body).toMatchObject({ tools: { "*": false }, model: { providerID: "p", modelID: "a/b" } });
    expect(sent[5].body.parts[0].text).toContain("set_parameter");
    expect(said()[said().length - 1]).toBe("agent: Set.");
    replies.push({ info: { error: { name: "ProviderAuthError", data: { message: "no key" } } }, parts: [] });
    await send("x");
    expect(said()[said().length - 1]).toBe("error: no key");
  });

  const auth = {
    openai: [{ type: "oauth", label: "ChatGPT (browser)" }, { type: "api", label: "key" }],
    "github-copilot": [{ type: "oauth", label: "Copilot", prompts: [{ type: "select", key: "deploymentType", message: "Type", options: [{ label: "GitHub.com", value: "github.com" }] }, { type: "text", key: "enterpriseUrl", message: "URL", when: { key: "deploymentType", op: "eq", value: "enterprise" } }] }],
  };
  async function connected() {
    await ok("agent_provider", { provider: "opencode" });
    replies.push({ healthy: true }, { providers: [] }, auth);
    await ok("agent_opencode", { url: "http://127.0.0.1:4096", password: "p" });
  }

  it("opens its sign-ins, waits, and lists the new models", async () => {
    await connected();
    expect(app.agent.opencode!.logins.map((m) => [m.provider, m.method])).toEqual([["openai", 0], ["github-copilot", 0]]);
    await ok("agent_login_choice", { login: "github-copilot:0" });
    expect(textOf(agentView({ app, reg }))).toContain("GitHub.com");
    let end!: (r: Response) => void;
    replies.push({ url: "https://github.com/login/device", instructions: "Enter ABCD", method: "auto" }, () => new Promise((r) => (end = r as never)), true, { healthy: true }, { providers: [{ id: "github-copilot", models: { m: {} } }] });
    const run = reg.run("agent_login", { inputs: [{ key: "deploymentType", value: "github.com" }, { key: "enterpriseUrl", value: "evil.example" }] });
    await new Promise((r) => setTimeout(r, 5));
    expect(sent[3]).toMatchObject({ url: "http://127.0.0.1:4096/provider/github-copilot/oauth/authorize", body: { method: 0, inputs: { deploymentType: "github.com" } } });
    expect(sent[3].body.inputs).not.toHaveProperty("enterpriseUrl");
    expect(textOf(agentView({ app, reg }))).toContain("Enter ABCD");
    end(json(true));
    expect(await run).toMatchObject({ ok: true });
    expect(sent.slice(4).map((s) => s.url.slice(21))).toEqual(["/provider/github-copilot/oauth/callback", "/instance/dispose", "/global/health", "/config/providers"]);
    expect(app.agent.models.opencode).toEqual(["github-copilot/m"]);
    expect(app.agent.login.at).toBeNull();
  });

  it("takes a code, and refuses a sign-in page that is not https", async () => {
    await connected();
    await ok("agent_login_choice", { login: "openai:0" });
    replies.push({ url: "https://auth.example/x", instructions: "", method: "code" });
    await ok("agent_login", { inputs: [] });
    expect(app.agent.login.at).toMatchObject({ code: true });
    replies.push(true, true, { healthy: true }, { providers: [] });
    await ok("agent_login_code", { code: " abc " });
    expect(sent[4].body).toEqual({ method: 0, code: "abc" });
    for (const url of ["javascript:alert(1)", "http://evil.example/"]) {
      replies.push({ url, instructions: "", method: "auto" });
      expect((await reg.run("agent_login", { inputs: [] })).ok, url).toBe(false);
      expect(app.agent.login.at).toBeNull();
    }
  });

  it("reads replies with words around the object, and plain words as an answer", () => {
    expect(readReply('x {"text":"a","calls":[{"name":"undo"}]} y')).toEqual({ text: "a", calls: [{ name: "undo", args: {} }] });
    expect(readReply("Just words.")).toEqual({ text: "Just words.", calls: [] });
    expect(readReply('{"other":1}')).toEqual({ text: '{"other":1}', calls: [] });
  });
});
