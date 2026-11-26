// SPDX-License-Identifier: Apache-2.0
// The HTTP side: who may talk to the bridge, and the routes of the page and of the MCP relay.
import { createHash, randomBytes, randomInt, timingSafeEqual } from "node:crypto";
import { createServer } from "node:http";
import { resolve } from "node:path";
import { Conversation, commandVersion } from "./claude.mjs";
import { CodexConversation } from "./codex.mjs";

export const DEFAULT_PORT = 43117;
export const ORIGINS = ["https://clavisxrd.vercel.app", "http://127.0.0.1:4317"];
const HOST = "127.0.0.1";
const LETTERS = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_MISSES = 5;
const MAX_BODY = 4 << 20;
const MAX_TOOLS = 200;
/** The commands the bridge can run, each signed in by the user in its own way. */
export const AGENTS = { claude: Conversation, codex: CodexConversation };

const hash = (s) => createHash("sha256").update(String(s)).digest();
const same = (a, b) => typeof a === "string" && typeof b === "string" && timingSafeEqual(hash(a), hash(b));
const secret = () => randomBytes(32).toString("base64url");
const plainObject = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

class HttpError extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

/** An https origin, or an http origin on this computer. */
export function allowedOrigin(text) {
  let url;
  try {
    url = new URL(text);
  } catch {
    return false;
  }
  return url.origin === text && (url.protocol === "https:" || (url.protocol === "http:" && ["127.0.0.1", "localhost"].includes(url.hostname)));
}

async function readJson(req) {
  if (!/^application\/json\b/.test(req.headers["content-type"] ?? "")) throw new HttpError(415, "content-type must be application/json");
  const chunks = [];
  let size = 0;
  for await (const c of req) {
    size += c.length;
    if (size > MAX_BODY) throw new HttpError(413, "body too large");
    chunks.push(c);
  }
  let body;
  try {
    body = JSON.parse(Buffer.concat(chunks).toString("utf8"));
  } catch {
    throw new HttpError(400, "body is not JSON");
  }
  if (!plainObject(body)) throw new HttpError(400, "body must be an object");
  return body;
}

function reply(res, status, body) {
  res.writeHead(status, { "content-type": "application/json", "cache-control": "no-store", "x-content-type-options": "nosniff" });
  res.end(JSON.stringify(body));
}

function chatBody(b) {
  if (typeof b.text !== "string" || !b.text.trim()) throw new HttpError(400, "text is missing");
  if (typeof b.system !== "string" || b.system.length > 64_000 || b.system.includes("\0")) throw new HttpError(400, "system must be a text of at most 64000 characters");
  const ok = (t) => plainObject(t) && /^[a-z][a-z0-9_]{0,63}$/.test(t.name) && typeof t.description === "string" && plainObject(t.inputSchema);
  if (!Array.isArray(b.tools) || b.tools.length > MAX_TOOLS || !b.tools.every(ok)) throw new HttpError(400, "tools must be a list of {name, description, inputSchema}");
  return { text: b.text, system: b.system, tools: b.tools.map((t) => ({ name: t.name, description: t.description, inputSchema: t.inputSchema })) };
}

export function createBridge({ origins = ORIGINS, agent = "claude", command = agent, onCode = () => {}, onPaired = () => {} } = {}) {
  let code = null;
  let misses = 0;
  let token = null;
  let relayToken = null;
  if (!Object.hasOwn(AGENTS, agent)) throw new Error(`unknown agent ${agent}`);
  // The command runs in an empty folder, so a path is made absolute here; a bare name is looked up in PATH.
  if (command.includes("/")) command = resolve(command);
  /** @type {import("./talk.mjs").Talk | null} */
  let talk = null;

  function newCode() {
    code = Array.from({ length: 8 }, () => LETTERS[randomInt(LETTERS.length)]).join("");
    misses = 0;
    onCode(code);
  }

  function endTalk() {
    const t = talk;
    talk = null;
    relayToken = null;
    return t?.stop() ?? Promise.resolve();
  }

  const bearer = (req) => /^Bearer (\S+)$/.exec(req.headers.authorization ?? "")?.[1] ?? "";

  async function pair(req, res, origin) {
    const b = await readJson(req);
    if (!code || !same(String(b.code ?? "").trim().toUpperCase(), code)) {
      if (code && ++misses >= MAX_MISSES) {
        code = null;
        onCode(null);
      }
      throw new HttpError(403, code ? "wrong pairing code" : "pairing is closed; restart the bridge");
    }
    code = null;
    // A new pairing replaces the last one, so a reloaded page can come back.
    await endTalk();
    token = secret();
    const version = await commandVersion(command);
    onPaired(origin);
    reply(res, 200, { token, agent, version, ...(agent === "claude" ? { claude: version } : {}) });
    newCode();
  }

  async function chat(req, res) {
    const b = chatBody(await readJson(req));
    if (talk && !talk.busy && (talk.ended || talk.system !== b.system)) await endTalk();
    if (talk?.busy) throw new HttpError(409, "a reply is still running");
    if (!talk) {
      relayToken = secret();
      talk = new AGENTS[agent]({ command, system: b.system, relayUrl: `http://${HOST}:${server.address().port}`, relayToken });
    }
    const t = talk;
    res.writeHead(200, { "content-type": "application/x-ndjson", "cache-control": "no-store", "x-content-type-options": "nosniff" });
    res.flushHeaders();
    let open = true;
    // The page went away or pressed stop.
    res.on("close", () => {
      if (open && talk === t) endTalk();
      open = false;
    });
    const last = await t.send(b.text, b.tools, (event) => open && res.write(JSON.stringify(event) + "\n"));
    if (open) {
      open = false;
      res.end(JSON.stringify(last) + "\n");
    }
    if (last.type === "error" && talk === t) await endTalk();
  }

  async function fromPage(req, res, path, origin) {
    if (req.method === "OPTIONS") {
      res.writeHead(204, {
        "access-control-allow-methods": "POST",
        "access-control-allow-headers": "authorization, content-type",
        "access-control-allow-private-network": "true",
        "access-control-max-age": "600",
      });
      return res.end();
    }
    if (req.method !== "POST") throw new HttpError(405, "POST only");
    if (path === "/pair") return pair(req, res, origin);
    if (!token || !same(bearer(req), token)) throw new HttpError(401, "pair first");
    if (path === "/chat") return chat(req, res);
    if (path === "/tool") {
      const b = await readJson(req);
      if (!talk?.answer(String(b.id ?? ""), String(b.text ?? ""), b.isError === true)) throw new HttpError(404, "no such call");
      return reply(res, 200, { ok: true });
    }
    if (path === "/reset") {
      await endTalk();
      return reply(res, 200, { ok: true });
    }
    throw new HttpError(404, "no such route");
  }

  /** The MCP server that the command started; it has no Origin and its own secret. */
  async function fromRelay(req, res, path) {
    if (req.method !== "POST") throw new HttpError(405, "POST only");
    if (!relayToken || !same(bearer(req), relayToken)) throw new HttpError(401, "unauthorized");
    const b = await readJson(req);
    if (path === "/relay/tools") return reply(res, 200, { tools: talk?.tools ?? [] });
    if (path === "/relay/call") return reply(res, 200, (await talk?.call(b.name, b.arguments ?? {})) ?? { text: "the page is not connected", isError: true });
    throw new HttpError(404, "no such route");
  }

  const server = createServer((req, res) => {
    const handle = async () => {
      const port = server.address()?.port;
      if (![`${HOST}:${port}`, `localhost:${port}`].includes(req.headers.host ?? "")) throw new HttpError(403, "host not allowed");
      const path = (req.url ?? "/").split("?")[0];
      const origin = req.headers.origin;
      if (path.startsWith("/relay/")) {
        if (origin !== undefined) throw new HttpError(403, "origin not allowed");
        return fromRelay(req, res, path);
      }
      if (!origin || !origins.includes(origin)) throw new HttpError(403, "origin not allowed");
      res.setHeader("access-control-allow-origin", origin);
      res.setHeader("vary", "Origin");
      return fromPage(req, res, path, origin);
    };
    handle().catch((e) => {
      if (res.headersSent) return res.destroy();
      res.setHeader("connection", "close");
      reply(res, e instanceof HttpError ? e.status : 500, { error: e instanceof HttpError ? e.message : "internal error" });
    });
  });

  return {
    server,
    newCode,
    listen: (port) =>
      new Promise((ok, no) => {
        server.once("error", no);
        server.listen(port, HOST, () => ok(server.address().port));
      }),
    close: async () => {
      token = code = null;
      await endTalk();
      server.closeAllConnections();
      await new Promise((ok) => server.close(ok));
    },
  };
}
