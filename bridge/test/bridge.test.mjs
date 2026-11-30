// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { chmodSync, existsSync, readdirSync } from "node:fs";
import { request } from "node:http";
import { connect } from "node:net";
import { networkInterfaces, tmpdir } from "node:os";
import { afterEach, beforeEach, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { ORIGINS, allowedOrigin, createBridge } from "../src/server.mjs";

const FAKE = fileURLToPath(new URL("../fixtures/fake-claude.mjs", import.meta.url));
const FAKE_CODEX = fileURLToPath(new URL("../fixtures/fake-codex.mjs", import.meta.url));
const BIN = fileURLToPath(new URL("../bin/clavisxrd-bridge.mjs", import.meta.url));
chmodSync(FAKE, 0o755);
const PAGE = "http://127.0.0.1:4317";
const TOOLS = [{ name: "get_project", description: "The project", inputSchema: { type: "object", properties: {} } }];

let bridge, port, codes;
beforeEach(async () => {
  codes = [];
  bridge = createBridge({ origins: [...ORIGINS, PAGE], command: FAKE, onCode: (c) => codes.push(c) });
  port = await bridge.listen(0);
  bridge.newCode();
});
afterEach(() => bridge.close());

/** node:http, so that Origin and Host are sent as given. */
function call(path, { method = "POST", origin = PAGE, token, body, headers = {}, raw } = {}) {
  return new Promise((ok, no) => {
    const h = { ...headers };
    if (origin) h.origin = origin;
    if (token) h.authorization = `Bearer ${token}`;
    if (body !== undefined || raw !== undefined) h["content-type"] ??= "application/json";
    const req = request({ host: "127.0.0.1", port, path, method, headers: h }, async (res) => {
      let text = "";
      for await (const c of res.setEncoding("utf8")) text += c;
      ok({ status: res.statusCode, headers: res.headers, text, json: () => JSON.parse(text) });
    });
    req.on("error", no);
    req.end(raw ?? (body === undefined ? undefined : JSON.stringify(body)));
  });
}
const pair = async () => (await call("/pair", { body: { code: codes.at(-1) } })).json().token;

/** The page: reads the events and answers tool calls. */
async function chat(token, text, tool = () => ({ text: "{}" }), { system = "You help.", signal } = {}) {
  const res = await fetch(`http://127.0.0.1:${port}/chat`, {
    method: "POST",
    headers: { origin: PAGE, authorization: `Bearer ${token}`, "content-type": "application/json" },
    body: JSON.stringify({ text, system, tools: TOOLS }),
    signal,
  });
  const events = [];
  let rest = "";
  for await (const chunk of res.body.pipeThrough(new TextDecoderStream())) {
    rest += chunk;
    const lines = rest.split("\n");
    rest = lines.pop();
    for (const l of lines) {
      const e = JSON.parse(l);
      events.push(e);
      if (e.type === "tool") assert.equal((await call("/tool", { token, body: { id: e.id, ...tool(e) } })).status, 200);
    }
  }
  return events;
}

test("a page pairs once with the printed code and gets a token", async () => {
  const code = codes[0];
  assert.match(code, /^[A-Z2-9]{8}$/);
  const r = await call("/pair", { body: { code: ` ${code.toLowerCase()} ` } });
  assert.equal(r.status, 200);
  assert.equal(r.json().claude, "0.0.0 (fake)");
  assert.ok(r.json().token.length >= 40);
  assert.equal(r.headers["access-control-allow-origin"], PAGE);
  assert.equal((await call("/pair", { body: { code } })).status, 403, "the code works once");
  assert.notEqual(codes.at(-1), code, "a new code is printed");
});

test("a wrong code is refused, and five of them close pairing", async () => {
  const code = codes[0];
  for (let i = 0; i < 4; i++) assert.equal((await call("/pair", { body: { code: "WRONG" } })).json().error, "wrong pairing code");
  assert.match((await call("/pair", { body: {} })).json().error, /closed/);
  assert.equal((await call("/pair", { body: { code } })).status, 403);
  assert.equal(codes.at(-1), null);
});

test("a new pairing replaces the last one", async () => {
  const first = await pair();
  const second = await pair();
  assert.equal((await call("/reset", { token: first, body: {} })).status, 401);
  assert.equal((await call("/reset", { token: second, body: {} })).status, 200);
});

test("a page on this computer connects only when it was allowed at the start", async () => {
  const plain = createBridge({ command: FAKE, onCode: (c) => codes.push(c) });
  const at = await plain.listen(0);
  plain.newCode();
  try {
    const ask = (origin) => fetch(`http://127.0.0.1:${at}/pair`, { method: "POST", headers: { origin, "content-type": "application/json" }, body: JSON.stringify({ code: codes.at(-1) }) });
    assert.deepEqual(ORIGINS, ["https://clavisxrd.vercel.app"]);
    assert.equal((await ask(PAGE)).status, 403);
    assert.equal((await ask(ORIGINS[0])).status, 200);
  } finally {
    await plain.close();
  }
});

test("other origins get 403 and no CORS headers", async () => {
  const token = await pair();
  for (const origin of ["https://evil.example", "null", "http://127.0.0.1:4318", "https://clavisxrd.vercel.app.evil.example", ""]) {
    for (const [path, method] of [["/pair", "POST"], ["/chat", "POST"], ["/reset", "OPTIONS"]]) {
      const r = await call(path, { origin, method, token, body: method === "POST" ? { code: codes.at(-1) } : undefined });
      assert.equal(r.status, 403, `${origin} ${path}`);
      assert.equal(r.headers["access-control-allow-origin"], undefined);
    }
  }
});

test("a foreign Host header is refused, as after DNS rebinding", async () => {
  assert.equal((await call("/pair", { headers: { host: `evil.example:${port}` }, body: {} })).status, 403);
});

test("a missing or invalid token gets 401", async () => {
  const token = await pair();
  for (const t of [undefined, "", "x", token + "x", token.slice(1)])
    for (const path of ["/chat", "/tool", "/reset"]) assert.equal((await call(path, { token: t, body: {} })).status, 401, `${t} ${path}`);
  for (const path of ["/relay/tools", "/relay/call"]) {
    assert.equal((await call(path, { origin: "", token, body: {} })).status, 401, "the page token is no relay token");
    assert.equal((await call(path, { token, body: {} })).status, 403, "a browser may not use the relay routes");
  }
});

test("preflight answers with the private-network header", async () => {
  const r = await call("/chat", { method: "OPTIONS", headers: { "access-control-request-private-network": "true" } });
  assert.equal(r.status, 204);
  assert.equal(r.headers["access-control-allow-private-network"], "true");
  assert.equal(r.headers["access-control-allow-headers"], "authorization, content-type");
});

test("malformed requests get 4xx", async () => {
  const token = await pair();
  assert.equal((await call("/reset", { token, raw: "{" })).status, 200, "reset reads no body");
  assert.equal((await call("/chat", { token, raw: "{" })).status, 400);
  assert.equal((await call("/chat", { token, raw: "[]" })).status, 400);
  assert.equal((await call("/chat", { token, raw: "{}", headers: { "content-type": "text/plain" } })).status, 415);
  assert.equal((await call("/chat", { token, body: { text: "", system: "", tools: [] } })).status, 400);
  assert.equal((await call("/chat", { token, body: { text: "x", system: "a\0b", tools: [] } })).status, 400);
  assert.equal((await call("/chat", { token, body: { text: "x", system: "", tools: [{ name: "--bad", description: "", inputSchema: {} }] } })).status, 400);
  // The bridge may close the connection before the whole body is sent.
  const big = await call("/chat", { token, raw: JSON.stringify({ text: "x".repeat(5 << 20) }) }).catch((e) => ({ status: e.code }));
  assert.ok([413, "EPIPE", "ECONNRESET"].includes(big.status), String(big.status));
  assert.equal((await call("/tool", { token, body: { id: "1" } })).status, 404);
  assert.equal((await call("/none", { token, body: {} })).status, 404);
  assert.equal((await call("/pair", { method: "GET" })).status, 405);
});

test("it listens on 127.0.0.1 only", async () => {
  assert.equal(bridge.server.address().address, "127.0.0.1");
  const others = Object.values(networkInterfaces()).flat().filter((i) => i.family === "IPv4" && !i.internal);
  for (const { address } of others) {
    const got = await new Promise((ok) => {
      const s = connect({ host: address, port, timeout: 1000 }, () => ok("connected"));
      s.on("error", () => ok("refused"));
      s.on("timeout", () => ok("refused"));
      s.on("close", () => s.destroy());
    });
    assert.equal(got, "refused", address);
  }
});

test("claude gets no tools of its own, an empty folder and a private config", async () => {
  const token = await pair();
  const events = await chat(token, "about", undefined, { system: "--dangerously odd" });
  const about = JSON.parse(events[0].text);
  for (const a of ["-p", "--restricted", "--tools=", "--strict-mcp-config", "--allowedTools=mcp__clavisxrd", "--permission-mode=dontAsk", "--no-session-persistence", "--disable-slash-commands", "--system-prompt=--dangerously odd"])
    assert.ok(about.args.includes(a), a);
  assert.equal(about.mode, 0o600);
  assert.deepEqual(about.cwd, []);
  assert.equal(about.hello.protocolVersion, "2025-06-18");
  assert.equal(about.unknown.code, -32601);
  assert.deepEqual(events.at(-1), { type: "done" });
});

test("a tool call goes to the page and back, twice in one conversation", async () => {
  const token = await pair();
  for (const name of ["sI", "sII"]) {
    const events = await chat(token, 'tool get_project {"part":"phases"}', (e) => {
      assert.equal(e.name, "get_project");
      assert.deepEqual(e.args, { part: "phases" });
      return { text: JSON.stringify({ name }) };
    });
    assert.deepEqual(events.map((e) => e.type), ["tool", "text", "done"]);
    assert.deepEqual(JSON.parse(events[1].text), { tools: ["get_project"], result: { content: [{ type: "text", text: JSON.stringify({ name }) }], isError: false } });
  }
});

test("an error of the page and an unknown tool come back as tool errors", async () => {
  const token = await pair();
  const failed = await chat(token, "tool get_project", () => ({ text: "declined", isError: true }));
  assert.equal(JSON.parse(failed[1].text).result.isError, true);
  const unknown = await chat(token, "tool rm_rf");
  assert.deepEqual(unknown.map((e) => e.type), ["text", "done"]);
  assert.equal(JSON.parse(unknown[0].text).result.isError, true);
});

test("errors of claude reach the page", async () => {
  const token = await pair();
  assert.deepEqual(await chat(token, "fail"), [{ type: "error", message: "not signed in" }]);
  assert.deepEqual(await chat(token, "exit"), [{ type: "error", message: "the claude command ended (3) going away" }]);
  assert.deepEqual((await chat(token, "about")).at(-1), { type: "done" }, "the next message starts again");
});

test("a missing claude command is said plainly", async () => {
  await bridge.close();
  bridge = createBridge({ origins: [...ORIGINS, PAGE], command: "/no/such/claude", onCode: (c) => codes.push(c) });
  port = await bridge.listen(0);
  bridge.newCode();
  const r = (await call("/pair", { body: { code: codes.at(-1) } })).json();
  assert.equal(r.claude, null);
  assert.deepEqual(await chat(r.token, "hello"), [{ type: "error", message: "the claude command was not found" }]);
});

test("closing the stream stops claude and removes its folder; a second message waits for the first", async () => {
  const token = await pair();
  const folders = () => readdirSync(tmpdir()).filter((f) => f.startsWith("clavisxrd-bridge-"));
  const before = folders().length;
  const abort = new AbortController();
  const run = chat(token, "wait", undefined, { signal: abort.signal }).catch((e) => e.name);
  await sleep(500);
  assert.equal(folders().length, before + 1);
  assert.equal((await call("/chat", { token, body: { text: "x", system: "You help.", tools: [] } })).status, 409);
  abort.abort();
  assert.equal(await run, "AbortError");
  for (let i = 0; i < 40 && folders().length > before; i++) await sleep(50);
  assert.equal(folders().length, before);
  assert.deepEqual((await chat(token, "about")).at(-1), { type: "done" });
});

async function codex(command = FAKE_CODEX) {
  await bridge.close();
  bridge = createBridge({ origins: [...ORIGINS, PAGE], agent: "codex", command, onCode: (c) => codes.push(c) });
  port = await bridge.listen(0);
  bridge.newCode();
  return (await call("/pair", { body: { code: codes.at(-1) } })).json();
}

test("codex: pairs with its name, and runs without its own tools, settings, sessions or the secret in its arguments", async () => {
  const r = await codex();
  assert.deepEqual({ agent: r.agent, version: r.version, claude: r.claude }, { agent: "codex", version: "codex-cli 0.0.0 (fake)", claude: undefined });
  const events = await chat(r.token, "about", undefined, { system: "You help." });
  const about = JSON.parse(events[0].text);
  for (const a of ["exec", "--json", "--ephemeral", "--ignore-user-config", "--ignore-rules", "--sandbox=read-only", "--disable=shell_tool", "--disable=unified_exec", "--disable=browser_use", "--disable=computer_use", '--config=approval_policy="never"', '--config=web_search="disabled"', '--config=developer_instructions="You help."', "-"])
    assert.ok(about.args.includes(a), a);
  assert.ok(!about.args.join(" ").includes(r.token));
  assert.ok(!/RELAY_TOKEN=|[A-Za-z0-9_-]{43}/.test(about.args.join(" ")), "no relay secret in the arguments");
  assert.deepEqual(about.env.sort(), ["CLAVISXRD_RELAY_TOKEN", "CLAVISXRD_RELAY_URL"]);
  assert.deepEqual(about.cwd, []);
  assert.equal(about.prompt, "about");
  assert.deepEqual(events.at(-1), { type: "done" });
});

test("codex: tool calls reach the page, and the next message carries the conversation", async () => {
  const { token } = await codex();
  const events = await chat(token, 'tool get_project {"part":"phases"}', (e) => {
    assert.deepEqual([e.name, e.args], ["get_project", { part: "phases" }]);
    return { text: '{"name":"sI"}' };
  });
  assert.deepEqual(events.map((e) => e.type), ["tool", "text", "done"]);
  assert.deepEqual(JSON.parse(events[1].text).result.content, [{ type: "text", text: '{"name":"sI"}' }]);
  const next = JSON.parse((await chat(token, "about"))[0].text);
  assert.match(next.prompt, /^The conversation so far:\n\nUser: tool get_project/);
  assert.match(next.prompt, /Assistant: \{"tools":\["get_project"\]/);
  assert.match(next.prompt, /The user's new message:\n\nabout$/);
});

test("codex: its errors reach the page, a stop ends it, and a missing command is said plainly", async () => {
  const { token } = await codex();
  assert.deepEqual(await chat(token, "fail"), [{ type: "error", message: "not signed in" }]);
  assert.deepEqual(await chat(token, "exit"), [{ type: "error", message: "the codex command ended (3) going away" }]);
  const folders = () => readdirSync(tmpdir()).filter((f) => f.startsWith("clavisxrd-bridge-"));
  const abort = new AbortController();
  const run = chat(token, "wait", undefined, { signal: abort.signal }).catch((e) => e.name);
  await sleep(400);
  const during = folders().length;
  abort.abort();
  assert.equal(await run, "AbortError");
  for (let i = 0; i < 60 && folders().length >= during; i++) await sleep(50);
  assert.equal(folders().length, during - 1);
  const missing = await codex("/no/such/codex");
  assert.equal(missing.version, null);
  assert.deepEqual(await chat(missing.token, "hello"), [{ type: "error", message: "the codex command was not found" }]);
});

test("a command given by a relative path still starts in the empty folder", async () => {
  const back = process.cwd();
  process.chdir(fileURLToPath(new URL("..", import.meta.url)));
  try {
    const r = await codex("fixtures/fake-codex.mjs");
    assert.deepEqual((await chat(r.token, "about")).at(-1), { type: "done" });
  } finally {
    process.chdir(back);
  }
});

test("origins that can be allowed", () => {
  for (const o of [...ORIGINS, "http://localhost:5173"]) assert.ok(allowedOrigin(o), o);
  for (const o of ["*", "null", "http://example.com", "https://example.com/", "file:///x", "https://example.com/a", "javascript:1"]) assert.ok(!allowedOrigin(o), o);
});

test("the command line: help, bad options, no secrets in the output", async () => {
  const run = (...a) => spawnSync(process.execPath, [BIN, ...a], { encoding: "utf8", timeout: 5000 });
  assert.equal(run("--version").stdout.trim(), "0.1.0");
  assert.match(run("--help").stdout, /127\.0\.0\.1 only/);
  assert.match(run("--help").stdout, /--agent <name> +claude \(default\) or codex/);
  for (const a of [["--port", "0"], ["--port", "x"], ["--allow-origin", "http://example.com"], ["--nope"], ["--agent", "grok"], ["--agent", "__proto__"]]) assert.equal(run(...a).status, 2, a.join(" "));
  assert.match(run("--port", String(port)).stderr, /in use/);
  assert.ok(existsSync(BIN));
});
