// SPDX-License-Identifier: Apache-2.0
// The page side: who may talk to the bridge, the pairing, and the calls of the agent that the page runs.
import { createHash, randomBytes, randomInt, timingSafeEqual } from "node:crypto";
import { constants, realpathSync } from "node:fs";
import { lstat, open, realpath } from "node:fs/promises";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { basename, dirname, extname, isAbsolute, relative, resolve, sep } from "node:path";
import { pipeline } from "node:stream/promises";

export const DEFAULT_PORT = 43117;
export const ORIGINS = ["https://clavisxrd.vercel.app"];
/** How long a call may run on the page; a fit can take minutes. */
export const CALL_MS = 10 * 60_000;
const HOST = "127.0.0.1";
const LETTERS = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_MISSES = 5;
const MAX_BODY = 4 << 20;
const MAX_TOOLS = 200;
const KEEP_ALIVE_MS = 20_000;
/** The largest file the page is sent. */
export const MAX_FILE = 256 << 20;
/** The file types the page opens (`ACCEPT` in web/src/commands/core.ts). */
export const FILE_TYPES = ["xy", "xye", "dat", "txt", "csv", "instprm", "prm", "cif", "tif", "tiff", "imctrl", "bmp", "gpx", "json", "gro", "trr", "xtc", "tpr", "pdb", "mol", "sdf", "xyz"];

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

function toolList(list) {
  const ok = (t) => plainObject(t) && /^[a-z][a-z0-9_]{0,63}$/.test(t.name) && t.name !== "link_status" && typeof t.description === "string" && plainObject(t.inputSchema);
  if (!Array.isArray(list) || list.length > MAX_TOOLS || !list.every(ok)) throw new HttpError(400, "tools must be a list of {name, description, inputSchema}");
  return list.map((t) => ({ name: t.name, description: t.description, inputSchema: t.inputSchema }));
}

/**
 * The bridge between one page and one agent. The agent's calls are queued for the page, which reads them from
 * `GET /listen` and answers each on `POST /tool`.
 */
export function createBridge({ origins = ORIGINS, root = process.cwd(), onCode = () => {}, onPaired = () => {}, onTools = () => {}, callMs = CALL_MS, keepAliveMs = KEEP_ALIVE_MS } = {}) {
  let code = null;
  let misses = 0;
  let token = null;
  let pageOrigin = null;
  let tools = [];
  /** The open `/listen` reply, if the page is listening. */
  let listener = null;
  /** Calls made while the page was not listening; it gets them when it listens again. */
  const queue = [];
  const pending = new Map();
  let calls = 0;
  /** Files offered to the page and not fetched yet, by id. */
  const offers = new Map();
  // Files come only from the folder the agent CLI started the bridge in, and never from the home folder or `/`.
  const realRoot = realpathSync(root);
  // A filesystem root, `/` or a drive such as `C:\`, is its own parent.
  const rootRefused = dirname(realRoot) === realRoot || realRoot === realpathSync(homedir());

  /** Checks a path the agent names and keeps it under a new id; throws with the reason it is refused. */
  async function offer(path) {
    if (typeof path !== "string" || !path) throw new Error("path must be the file's path, relative to the project folder or absolute");
    if (rootRefused) throw new Error(`The agent CLI was started in ${realRoot}, the home folder or /, so no file can be added. Start the agent CLI in the project folder that holds the file.`);
    // Checked on the path as written, before anything outside the folder is touched, and again on the real path.
    const inside = (p) => {
      const rel = relative(realRoot, p);
      if (!rel || rel === ".." || rel.startsWith(`..${sep}`) || isAbsolute(rel)) throw new Error(`${path} is outside ${realRoot}, the folder the agent CLI was started in; files can only come from there`);
      if (rel.split(sep).some((s) => s.startsWith("."))) throw new Error(`${path} is a hidden file or sits in a hidden folder; those are never read`);
    };
    inside(resolve(realRoot, path));
    let real;
    try {
      real = await realpath(resolve(realRoot, path));
    } catch {
      throw new Error(`${path}: no such file in ${realRoot}`);
    }
    inside(real);
    const s = await lstat(real);
    if (!s.isFile()) throw new Error(`${path} is not a file`);
    if (!FILE_TYPES.includes(extname(real).slice(1).toLowerCase())) throw new Error(`${path}: the page does not open this type of file; it opens .${FILE_TYPES.join(", .")}`);
    if (s.size > MAX_FILE) throw new Error(`${path} is larger than 256 MB`);
    const id = randomBytes(16).toString("base64url");
    offers.set(id, { real, dev: s.dev, ino: s.ino, size: s.size });
    return { id, name: basename(real), size: s.size, path: real };
  }

  /** Sends an offered file once: the same file, of the same size, as when it was offered. */
  async function serveFile(res, id) {
    const o = offers.get(id);
    if (!o) throw new HttpError(404, "no such file, or it was sent already");
    offers.delete(id);
    let fh;
    try {
      fh = await open(o.real, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK);
    } catch {
      throw new HttpError(409, "the file changed after it was offered");
    }
    const s = await fh.stat();
    if (!s.isFile() || s.dev !== o.dev || s.ino !== o.ino || s.size !== o.size) {
      await fh.close();
      throw new HttpError(409, "the file changed after it was offered");
    }
    res.writeHead(200, { "content-type": "application/octet-stream", "content-length": String(s.size), "cache-control": "no-store", "x-content-type-options": "nosniff" });
    const stream = fh.createReadStream({ start: 0, end: Math.max(0, s.size - 1), autoClose: true });
    if (!s.size) return (stream.destroy(), res.end());
    // The file is closed as soon as the page goes away.
    await pipeline(stream, res).catch(() => res.destroy());
  }

  function newCode() {
    code = Array.from({ length: 8 }, () => LETTERS[randomInt(LETTERS.length)]).join("");
    misses = 0;
    onCode(code);
  }

  function endListener() {
    const l = listener;
    listener = null;
    l?.end();
  }

  /** Forgets the page: its token, its tools and the calls it did not answer. */
  function unlink(why) {
    token = pageOrigin = null;
    endListener();
    queue.length = 0;
    offers.clear();
    for (const p of pending.values()) {
      clearTimeout(p.timer);
      p.ok({ text: why, isError: true });
    }
    pending.clear();
    if (tools.length) {
      tools = [];
      onTools();
    }
  }

  function send(line) {
    if (listener) listener.write(JSON.stringify(line) + "\n");
    else queue.push(line);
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
    unlink("the page was linked again");
    token = secret();
    pageOrigin = origin;
    onPaired(origin);
    reply(res, 200, { token, files: true });
    newCode();
  }

  function listen(res) {
    endListener();
    res.writeHead(200, { "content-type": "application/x-ndjson", "cache-control": "no-store", "x-content-type-options": "nosniff" });
    res.flushHeaders();
    listener = res;
    for (const line of queue.splice(0)) res.write(JSON.stringify(line) + "\n");
    const alive = setInterval(() => res.writableEnded || res.write('{"ping":true}\n'), keepAliveMs);
    res.on("close", () => {
      clearInterval(alive);
      if (listener === res) listener = null;
    });
  }

  async function fromPage(req, res, path, origin) {
    if (req.method === "OPTIONS") {
      res.writeHead(204, {
        "access-control-allow-methods": "GET, POST",
        "access-control-allow-headers": "authorization, content-type",
        "access-control-allow-private-network": "true",
        "access-control-max-age": "600",
      });
      return res.end();
    }
    const method = path === "/listen" || path.startsWith("/file/") ? "GET" : "POST";
    if (req.method !== method) throw new HttpError(405, `${method} only`);
    if (path === "/pair") return pair(req, res, origin);
    if (!token || !same(bearer(req), token)) throw new HttpError(401, "pair first");
    if (path === "/listen") return listen(res);
    if (path.startsWith("/file/")) return serveFile(res, path.slice(6));
    if (path === "/tools") {
      tools = toolList((await readJson(req)).tools);
      onTools();
      return reply(res, 200, { ok: true });
    }
    if (path === "/tool") {
      const b = await readJson(req);
      const p = pending.get(String(b.id ?? ""));
      if (!p) throw new HttpError(404, "no such call");
      pending.delete(String(b.id));
      clearTimeout(p.timer);
      p.ok({ text: String(b.text ?? ""), isError: b.isError === true });
      return reply(res, 200, { ok: true });
    }
    if (path === "/unpair") {
      unlink("the page unlinked");
      if (!code) newCode();
      return reply(res, 200, { ok: true });
    }
    throw new HttpError(404, "no such route");
  }

  const server = createServer((req, res) => {
    const handle = async () => {
      const port = server.address()?.port;
      if (![`${HOST}:${port}`, `localhost:${port}`].includes(req.headers.host ?? "")) throw new HttpError(403, "host not allowed");
      const path = (req.url ?? "/").split("?")[0];
      const origin = req.headers.origin;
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
    /** What the agent may know: whether a page is linked, from where, and the code that links one. */
    status: () => ({ linked: !!token, listening: !!listener, origin: pageOrigin, code }),
    tools: () => tools,
    /** The folder files come from, and whether it is refused (the home folder or `/`). */
    files: () => ({ root: realRoot, refused: rootRefused }),
    offer,
    /** Runs a command on the page; resolves with its answer. */
    call(name, args) {
      if (!token) return Promise.resolve({ text: "no page is linked", isError: true });
      if (!tools.some((t) => t.name === name)) return Promise.resolve({ text: `unknown tool ${name}`, isError: true });
      const id = String(++calls);
      // `until` lets the page refuse a call it gets after the agent was told it failed.
      const line = { call: { id, name, args, until: Date.now() + callMs } };
      return new Promise((ok) => {
        const timer = setTimeout(() => {
          pending.delete(id);
          const i = queue.indexOf(line);
          if (i >= 0) queue.splice(i, 1);
          ok({ text: `the page did not answer within ${Math.round(callMs / 60_000)} minutes`, isError: true });
        }, callMs);
        pending.set(id, { ok, timer });
        send(line);
      });
    },
    /** Offers a file the agent names to the page, whose add_file asks the user and fetches it once. */
    async addFile(path) {
      if (!token) return { text: "no page is linked", isError: true };
      if (!tools.some((t) => t.name === "add_file")) return { text: "the linked page cannot take files; reload it from https://clavisxrd.vercel.app", isError: true };
      let o;
      try {
        o = await offer(path);
      } catch (e) {
        return { text: e.message, isError: true };
      }
      try {
        return await this.call("add_file", o);
      } finally {
        offers.delete(o.id);
      }
    },
    listen: (port) =>
      new Promise((ok, no) => {
        server.once("error", no);
        server.listen(port, HOST, () => ok(server.address().port));
      }),
    close: async () => {
      code = null;
      unlink("the bridge stopped");
      server.closeAllConnections();
      await new Promise((ok) => server.close(ok));
    },
  };
}
