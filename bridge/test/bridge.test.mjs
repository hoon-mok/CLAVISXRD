// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { request, createServer } from "node:http";
import { connect } from "node:net";
import { networkInterfaces } from "node:os";
import { createInterface } from "node:readline";
import { afterEach, beforeEach, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { ORIGINS, allowedOrigin, createBridge } from "../src/server.mjs";
import { linkStatus } from "../src/mcp.mjs";

const BIN = fileURLToPath(new URL("../bin/clavisxrd-bridge.mjs", import.meta.url));
const PAGE = "http://127.0.0.1:4318";
const TOOLS = [{ name: "get_project", description: "The project", inputSchema: { type: "object", properties: {} } }];

let bridge, port, codes, changes;
beforeEach(async () => {
  codes = [];
  changes = 0;
  bridge = createBridge({ origins: [...ORIGINS, PAGE], onCode: (c) => codes.push(c), onTools: () => changes++ });
  port = await bridge.listen(0);
  bridge.newCode();
});
afterEach(() => bridge.close());

/** node:http, so that Origin and Host are sent as given. */
function call(path, { method = "POST", origin = PAGE, token, body, headers = {}, raw, at = port } = {}) {
  return new Promise((ok, no) => {
    const h = { ...headers };
    if (origin) h.origin = origin;
    if (token) h.authorization = `Bearer ${token}`;
    if (body !== undefined || raw !== undefined) h["content-type"] ??= "application/json";
    const req = request({ host: "127.0.0.1", port: at, path, method, headers: h }, async (res) => {
      let text = "";
      for await (const c of res.setEncoding("utf8")) text += c;
      ok({ status: res.statusCode, headers: res.headers, text, json: () => JSON.parse(text) });
    });
    req.on("error", no);
    req.end(raw ?? (body === undefined ? undefined : JSON.stringify(body)));
  });
}
const pair = async (at = port, code = codes.at(-1)) => (await call("/pair", { at, body: { code } })).json().token;

/** The page: listens for calls and answers each with `answer(call)`. Returns a stop function. */
function page(token, answer = () => ({ text: "{}" }), at = port) {
  const abort = new AbortController();
  const seen = [];
  const done = (async () => {
    const res = await fetch(`http://127.0.0.1:${at}/listen`, { headers: { origin: PAGE, authorization: `Bearer ${token}` }, signal: abort.signal });
    assert.equal(res.status, 200);
    let rest = "";
    for await (const chunk of res.body.pipeThrough(new TextDecoderStream())) {
      rest += chunk;
      const lines = rest.split("\n");
      rest = lines.pop();
      for (const l of lines) {
        const m = JSON.parse(l);
        seen.push(m);
        if (m.call) assert.equal((await call("/tool", { at, token, body: { id: m.call.id, ...answer(m.call) } })).status, 200);
      }
    }
  })().catch((e) => (e.name === "AbortError" ? null : e));
  return { seen, stop: () => (abort.abort(), done) };
}

test("a page pairs once with the code and gets a token", async () => {
  const code = codes[0];
  assert.match(code, /^[A-Z2-9]{8}$/);
  const r = await call("/pair", { body: { code: ` ${code.toLowerCase()} ` } });
  assert.equal(r.status, 200);
  assert.ok(r.json().token.length >= 40);
  assert.equal(r.headers["access-control-allow-origin"], PAGE);
  assert.equal((await call("/pair", { body: { code } })).status, 403, "the code works once");
  assert.notEqual(codes.at(-1), code, "a new code is made");
  assert.deepEqual(bridge.status(), { linked: true, listening: false, origin: PAGE, code: codes.at(-1) });
});

test("a wrong code is refused, and five of them close pairing", async () => {
  const code = codes[0];
  for (let i = 0; i < 4; i++) assert.equal((await call("/pair", { body: { code: "WRONG" } })).json().error, "wrong pairing code");
  assert.match((await call("/pair", { body: {} })).json().error, /closed/);
  assert.equal((await call("/pair", { body: { code } })).status, 403);
  assert.equal(codes.at(-1), null);
  assert.match(linkStatus(bridge.status(), { port }).text, /five wrong codes/);
});

test("a new pairing replaces the last one", async () => {
  const first = await pair();
  const second = await pair();
  assert.equal((await call("/tools", { token: first, body: { tools: TOOLS } })).status, 401);
  assert.equal((await call("/tools", { token: second, body: { tools: TOOLS } })).status, 200);
});

test("a page on this computer connects only when it was allowed at the start", async () => {
  const plain = createBridge({ onCode: (c) => codes.push(c) });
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
  for (const origin of ["https://evil.example", "null", "http://127.0.0.1:4317", "https://clavisxrd.vercel.app.evil.example", ""]) {
    for (const [path, method] of [["/pair", "POST"], ["/listen", "GET"], ["/tools", "POST"], ["/tool", "OPTIONS"]]) {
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
  for (const t of [undefined, "", "x", token + "x", token.slice(1)]) {
    for (const path of ["/tools", "/tool", "/unpair"]) assert.equal((await call(path, { token: t, body: {} })).status, 401, `${t} ${path}`);
    assert.equal((await call("/listen", { method: "GET", token: t })).status, 401, `${t} /listen`);
  }
});

test("preflight allows GET and POST and answers with the private-network header", async () => {
  const r = await call("/listen", { method: "OPTIONS", headers: { "access-control-request-private-network": "true" } });
  assert.equal(r.status, 204);
  assert.equal(r.headers["access-control-allow-private-network"], "true");
  assert.equal(r.headers["access-control-allow-headers"], "authorization, content-type");
  assert.equal(r.headers["access-control-allow-methods"], "GET, POST");
});

test("malformed requests get 4xx", async () => {
  const token = await pair();
  assert.equal((await call("/tools", { token, raw: "{" })).status, 400);
  assert.equal((await call("/tools", { token, raw: "[]" })).status, 400);
  assert.equal((await call("/tools", { token, raw: "{}", headers: { "content-type": "text/plain" } })).status, 415);
  assert.equal((await call("/tools", { token, body: { tools: [{ name: "--bad", description: "", inputSchema: {} }] } })).status, 400);
  assert.equal((await call("/tools", { token, body: { tools: [{ name: "link_status", description: "", inputSchema: {} }] } })).status, 400, "the bridge's own tool");
  // The bridge may close the connection before the whole body is sent.
  const big = await call("/tools", { token, raw: JSON.stringify({ tools: "x".repeat(5 << 20) }) }).catch((e) => ({ status: e.code }));
  assert.ok([413, "EPIPE", "ECONNRESET"].includes(big.status), String(big.status));
  assert.equal((await call("/tool", { token, body: { id: "1" } })).status, 404);
  assert.equal((await call("/none", { token, body: {} })).status, 404);
  assert.equal((await call("/pair", { method: "GET" })).status, 405);
  assert.equal((await call("/listen", { token, body: {} })).status, 405);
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

test("the page's tools are kept and announced; a call reaches the page and comes back", async () => {
  const token = await pair();
  assert.equal((await call("/tools", { token, body: { tools: TOOLS } })).status, 200);
  assert.equal(changes, 1);
  assert.deepEqual(bridge.tools(), TOOLS);
  const p = page(token, (c) => ({ text: JSON.stringify({ got: c.name, args: c.args }) }));
  assert.deepEqual(await bridge.call("get_project", { part: "phases" }), { text: '{"got":"get_project","args":{"part":"phases"}}', isError: false });
  assert.deepEqual(await bridge.call("rm_rf", {}), { text: "unknown tool rm_rf", isError: true });
  await p.stop();
});

test("a call made while the page is away waits for it to listen", async () => {
  const token = await pair();
  await call("/tools", { token, body: { tools: TOOLS } });
  const waiting = bridge.call("get_project", {});
  await sleep(50);
  const p = page(token, () => ({ text: "declined", isError: true }));
  assert.deepEqual(await waiting, { text: "declined", isError: true });
  await p.stop();
});

test("unpairing ends the calls, forgets the tools and makes a new code", async () => {
  const token = await pair();
  await call("/tools", { token, body: { tools: TOOLS } });
  const waiting = bridge.call("get_project", {});
  const before = codes.length;
  assert.equal((await call("/unpair", { token, body: {} })).status, 200);
  assert.deepEqual(await waiting, { text: "the page unlinked", isError: true });
  assert.deepEqual(bridge.tools(), []);
  assert.equal(changes, 2);
  assert.equal(bridge.status().linked, false);
  assert.equal(codes.length, before, "the code made after pairing still holds");
  assert.deepEqual(await bridge.call("get_project", {}), { text: "no page is linked", isError: true });
});

test("a call the page never answers times out", async () => {
  await bridge.close();
  bridge = createBridge({ origins: [PAGE], onCode: (c) => codes.push(c), callMs: 100 });
  port = await bridge.listen(0);
  bridge.newCode();
  const token = await pair();
  await call("/tools", { token, body: { tools: TOOLS } });
  assert.match((await bridge.call("get_project", {})).text, /did not answer/);
  // The timed-out call is not handed to a page that listens later, and every call says when it stops counting.
  const p = page(token);
  await sleep(80);
  assert.deepEqual(p.seen.filter((m) => m.call), []);
  const late = bridge.call("get_project", {});
  await sleep(30);
  const sent = p.seen.find((m) => m.call)?.call;
  assert.ok(typeof sent?.until === "number" && sent.until > Date.now() && sent.until <= Date.now() + 100, JSON.stringify(sent));
  await late;
  await p.stop();
});

test("the listener gets keep-alive lines, and a second listener replaces the first", async () => {
  await bridge.close();
  bridge = createBridge({ origins: [PAGE], onCode: (c) => codes.push(c), keepAliveMs: 30 });
  port = await bridge.listen(0);
  bridge.newCode();
  const token = await pair();
  const first = page(token);
  await sleep(120);
  assert.ok(first.seen.some((m) => m.ping), "keep-alive");
  const second = page(token);
  await sleep(60);
  assert.equal(await first.stop(), undefined, "the first stream ended without an error");
  assert.equal(bridge.status().listening, true);
  await second.stop();
});

test("link_status says what the agent should tell the user", () => {
  assert.match(linkStatus({ linked: false, code: "ABCD2345" }, { port: 43117 }).text, /type the code ABCD2345\.$/);
  assert.match(linkStatus({ linked: false, code: "ABCD2345" }, { port: 5000 }).text, /with port 5000/);
  assert.match(linkStatus({ linked: true, listening: true, origin: PAGE }, { port }).text, /^Linked with http:\/\/127\.0\.0\.1:4318\.$/);
  assert.match(linkStatus({ linked: true, listening: false, origin: PAGE }, { port }).text, /not listening/);
  // A reloaded page has lost its token; the agent needs the new code to link it again.
  assert.match(linkStatus({ linked: true, listening: false, origin: PAGE, code: "WXYZ6789" }, { port: 43117 }).text, /type the code WXYZ6789/);
  assert.match(linkStatus({ linked: true }, { port: 43117, portError: true }).text, /in use/);
});

test("origins that can be allowed", () => {
  for (const o of [...ORIGINS, "http://localhost:5173"]) assert.ok(allowedOrigin(o), o);
  for (const o of ["*", "null", "http://example.com", "https://example.com/", "file:///x", "https://example.com/a", "javascript:1"]) assert.ok(!allowedOrigin(o), o);
});

const freePort = () =>
  new Promise((ok) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const p = s.address().port;
      s.close(() => ok(p));
    });
  });

/** The MCP server as an agent CLI starts it: JSON-RPC on stdin and stdout. */
function mcpServer(...args) {
  const child = spawn(process.execPath, [BIN, "mcp", ...args], { stdio: ["pipe", "pipe", "pipe"] });
  const out = [];
  const waiters = [];
  let stderr = "";
  child.stderr.on("data", (d) => (stderr += d));
  createInterface({ input: child.stdout }).on("line", (line) => {
    const m = JSON.parse(line); // every line of stdout is JSON-RPC
    out.push(m);
    for (const w of waiters.splice(0)) w();
  });
  let id = 0;
  const next = async (pick) => {
    for (;;) {
      const i = out.findIndex(pick);
      if (i >= 0) return out.splice(i, 1)[0];
      await new Promise((ok) => waiters.push(ok));
    }
  };
  return {
    child,
    stderr: () => stderr,
    send: (method, params) => {
      const n = ++id;
      child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: n, method, params }) + "\n");
      return next((m) => m.id === n);
    },
    notify: (method) => child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method }) + "\n"),
    next,
    stop: () => new Promise((ok) => (child.once("exit", ok), child.stdin.end())),
  };
}

test("mcp: an agent CLI lists link_status, links a page by its code, and runs the page's commands", async () => {
  const at = await freePort();
  const m = mcpServer("--port", String(at), "--allow-origin", PAGE);
  try {
    const init = await m.send("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "0" } });
    assert.equal(init.result.protocolVersion, "2025-06-18");
    assert.deepEqual(init.result.capabilities, { tools: { listChanged: true } });
    assert.match(init.result.instructions, /link_status/);
    m.notify("notifications/initialized");
    assert.deepEqual((await m.send("tools/list")).result.tools.map((t) => t.name), ["link_status"]);

    const status = (await m.send("tools/call", { name: "link_status", arguments: {} })).result;
    const code = /code ([A-Z2-9]{8})/.exec(status.content[0].text)[1];
    const blocked = (await m.send("tools/call", { name: "get_project", arguments: {} })).result;
    assert.equal(blocked.isError, true);
    assert.match(blocked.content[0].text, new RegExp(`type the code ${code}`));

    const token = await pair(at, code);
    assert.equal((await call("/tools", { at, token, body: { tools: TOOLS } })).status, 200);
    await m.next((x) => x.method === "notifications/tools/list_changed");
    assert.deepEqual((await m.send("tools/list")).result.tools.map((t) => t.name), ["link_status", "get_project"]);
    const p = page(token, (c) => ({ text: JSON.stringify({ name: "sII", args: c.args }) }), at);
    const r = (await m.send("tools/call", { name: "get_project", arguments: { part: "phases" } })).result;
    assert.deepEqual(r, { content: [{ type: "text", text: '{"name":"sII","args":{"part":"phases"}}' }], isError: false });
    assert.match((await m.send("tools/call", { name: "link_status", arguments: {} })).result.content[0].text, /^Linked with http:\/\/127\.0\.0\.1:4318\.$/);
    assert.equal((await m.send("nope")).error.code, -32601);
    await p.stop();
    assert.ok(!m.stderr().includes(token), "the token is never printed");
  } finally {
    await m.stop();
  }
});

test("mcp: a port in use still starts the server, and link_status says why", async () => {
  const m = mcpServer("--port", String(port));
  try {
    await m.send("initialize", {});
    const s = (await m.send("tools/call", { name: "link_status", arguments: {} })).result;
    assert.match(s.content[0].text, new RegExp(`Port ${port} on 127\\.0\\.0\\.1 is in use`));
  } finally {
    await m.stop();
  }
});

test("the command line: help, bad options, the old chat mode is gone", () => {
  const run = (...a) => spawnSync(process.execPath, [BIN, ...a], { encoding: "utf8", timeout: 5000 });
  assert.equal(run("--version").stdout.trim(), JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version);
  assert.match(run("--help").stdout, /127\.0\.0\.1 only/);
  assert.match(run("--help").stdout, /claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp/);
  assert.match(run().stderr, /clavisxrd-bridge mcp/);
  for (const a of [[], ["chat"], ["mcp", "--port", "0"], ["mcp", "--port", "x"], ["mcp", "--allow-origin", "http://example.com"], ["mcp", "--nope"], ["mcp", "--agent", "claude"]]) assert.equal(run(...a).status, 2, a.join(" "));
});
