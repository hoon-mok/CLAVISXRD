// SPDX-License-Identifier: Apache-2.0
// The models an agent can run on. Each turns one message of the user into text and tool calls; the calls go
// through `Io.call` to the commands of the page.
import type { Tool } from "../commands/registry";

export const KEY_PROVIDERS = ["anthropic", "openai", "google", "xai", "openrouter", "huggingface", "mistral", "deepseek", "groq", "together", "fireworks", "moonshot"] as const;
export type KeyProvider = (typeof KEY_PROVIDERS)[number];
export const PROVIDERS = [...KEY_PROVIDERS, "bridge", "codex", "opencode", "local"] as const;
/** Providers reached through the local bridge, and the command each one runs. */
export const BRIDGES = { bridge: "claude", codex: "codex" } as const;
export type BridgeId = keyof typeof BRIDGES;
export type ProviderId = (typeof PROVIDERS)[number];

export interface ToolCall {
  name: string;
  args: unknown;
}
export interface ToolResult {
  text: string;
  isError: boolean;
}
export interface Io {
  system: string;
  tools: Tool[];
  call(c: ToolCall): Promise<ToolResult>;
  say(text: string): void;
  signal: AbortSignal;
}
export interface Provider {
  run(text: string, io: Io): Promise<void>;
  /** Forget the conversation. */
  reset(): Promise<void>;
}

/** Requests to a model in one run; a model that goes round in circles ends here. */
const MAX_STEPS = 40;
const MAX_TOKENS = 16_000;

type Json = Record<string, unknown>;

/** The reason an API gives, without the rest of its reply. */
function reason(body: unknown, status: number): string {
  const b = (Array.isArray(body) ? body[0] : body) as { error?: unknown; message?: unknown; detail?: unknown } | null;
  const e = b?.error;
  const text = typeof e === "string" ? e : ((e as { message?: unknown } | undefined)?.message ?? b?.message ?? b?.detail);
  return `${status}${typeof text === "string" ? ` ${text.slice(0, 400)}` : ""}`;
}

async function getJson(url: string, init: RequestInit): Promise<never> {
  const res = await fetch(url, { ...init, credentials: "omit", referrerPolicy: "no-referrer" });
  const body = (await res.json().catch(() => null)) as unknown;
  if (!res.ok) throw new Error(reason(body, res.status));
  return body as never;
}

const post = (body: unknown, headers: Record<string, string>, signal?: AbortSignal): RequestInit => ({ method: "POST", headers: { "content-type": "application/json", ...headers }, body: JSON.stringify(body), signal });

/** Asks until a reply has no calls. `ask` keeps the history and returns the text and the calls of a reply. */
async function loop<C extends ToolCall>(io: Io, ask: () => Promise<{ text: string; calls: C[] }>, give: (results: { call: C; result: ToolResult }[]) => void) {
  for (let step = 0; step < MAX_STEPS; step++) {
    const { text, calls } = await ask();
    if (text) io.say(text);
    if (!calls.length) return;
    const results: { call: C; result: ToolResult }[] = [];
    for (const call of calls) {
      io.signal.throwIfAborted();
      results.push({ call, result: await io.call(call) });
    }
    io.signal.throwIfAborted();
    give(results);
  }
  throw new Error(`stopped after ${MAX_STEPS} steps`);
}

/* ---------- Own API key ---------- */

const anthropicHeaders = (key: string) => ({ "x-api-key": key, "anthropic-version": "2026-10-21", "anthropic-dangerous-direct-browser-access": "true" });
/** Where each API is; all but Anthropic's speak the chat completions format and answer pages of any origin. */
export const BASE: Record<KeyProvider, string> = {
  anthropic: "https://api.anthropic.com/v1",
  openai: "https://api.openai.com/v1",
  google: "https://generativelanguage.googleapis.com/v1beta/openai",
  xai: "https://api.x.ai/v1",
  openrouter: "https://openrouter.ai/api/v1",
  huggingface: "https://router.huggingface.co/v1",
  mistral: "https://api.mistral.ai/v1",
  deepseek: "https://api.deepseek.com",
  groq: "https://api.groq.com/openai/v1",
  together: "https://api.together.xyz/v1",
  fireworks: "https://api.fireworks.ai/inference/v1",
  moonshot: "https://api.moonshot.ai/v1",
};
/** These list their models to anyone, so the key is checked elsewhere. */
export const CHECK: Partial<Record<KeyProvider, string>> = { openrouter: "https://openrouter.ai/api/v1/key", huggingface: "https://huggingface.co/api/whoami-v2" };

/** A list of models, as `{data: [...]}` or a bare list. */
function modelIds(body: unknown): string[] {
  const list = (Array.isArray(body) ? body : (body as { data?: unknown } | null)?.data) as { id?: unknown }[] | undefined;
  return (Array.isArray(list) ? list : []).flatMap((m) => (typeof m?.id === "string" ? [m.id.replace(/^models\//, "")] : []));
}

const bearer = (key: string): Record<string, string> => (key ? { authorization: `Bearer ${key}` } : {});

/** Ids of the models that a key can use. */
export async function listModels(id: KeyProvider, key: string): Promise<string[]> {
  const headers: Record<string, string> = id === "anthropic" ? anthropicHeaders(key) : { authorization: `Bearer ${key}` };
  if (CHECK[id]) await getJson(CHECK[id], { headers });
  return modelIds(await getJson(`${BASE[id]}/models${id === "anthropic" ? "?limit=100" : ""}`, { headers }));
}

interface Block {
  type: string;
  text?: string;
  id?: string;
  name?: string;
  input?: unknown;
}

export function anthropic(key: string, model: () => string): Provider {
  let messages: Json[] = [];
  return {
    reset: async () => void (messages = []),
    async run(text, io) {
      // A run that ends early leaves no half-answered tool call behind.
      const draft: Json[] = [...messages, { role: "user", content: text }];
      const tools = io.tools.map((x) => ({ name: x.name, description: x.description, input_schema: x.schema }));
      await loop(
        io,
        async () => {
          const body = { model: model(), max_tokens: MAX_TOKENS, system: io.system, tools, messages: draft, cache_control: { type: "ephemeral" } };
          const r = (await getJson(`${BASE.anthropic}/messages`, post(body, anthropicHeaders(key), io.signal))) as { content: Block[]; stop_reason: string; stop_details?: { explanation?: string } | null };
          if (r.stop_reason === "refusal") throw new Error(`the model declined${r.stop_details?.explanation ? `: ${r.stop_details.explanation}` : ""}`);
          const calls = r.content.flatMap((b) => (b.type === "tool_use" ? [{ id: b.id, name: b.name ?? "", args: b.input }] : []));
          if (r.stop_reason === "max_tokens" && calls.length) throw new Error("the reply was cut at its length limit");
          draft.push({ role: "assistant", content: r.content });
          return { text: r.content.flatMap((b) => (b.type === "text" ? [b.text] : [])).join("\n"), calls };
        },
        (results) => draft.push({ role: "user", content: results.map(({ call, result }) => ({ type: "tool_result", tool_use_id: call.id, content: result.text, is_error: result.isError })) }),
      );
      messages = draft;
    },
  };
}

/** The chat completions format of OpenAI, which most APIs and local servers speak. */
export function chatCompletions(base: string, key: string, model: () => string, send: (url: string, init: RequestInit) => Promise<never> = getJson): Provider {
  let messages: Json[] = [];
  return {
    reset: async () => void (messages = []),
    async run(text, io) {
      const draft: Json[] = [...messages, { role: "user", content: text }];
      const tools = io.tools.map((x) => ({ type: "function", function: { name: x.name, description: x.description, parameters: x.schema } }));
      await loop(
        io,
        async () => {
          const body = { model: model(), messages: [{ role: "system", content: io.system }, ...draft], tools };
          const r = (await send(`${base}/chat/completions`, post(body, bearer(key), io.signal))) as {
            choices?: { message?: Json & { content?: string | null; tool_calls?: { id: string; function: { name: string; arguments: string } }[] } }[];
          };
          const m = r.choices?.[0]?.message;
          if (!m) throw new Error("the reply has no message");
          // Models that reason want their reasoning back with the results of the calls.
          const { reasoning_content, reasoning_details } = m;
          draft.push({ role: "assistant", content: m.content ?? null, ...(m.tool_calls?.length ? { tool_calls: m.tool_calls, ...(reasoning_content ? { reasoning_content } : {}), ...(reasoning_details ? { reasoning_details } : {}) } : {}) });
          return { text: m.content ?? "", calls: (m.tool_calls ?? []).map((c) => ({ id: c.id, name: c.function.name, args: parse(c.function.arguments || "{}") })) };
        },
        (results) => draft.push(...results.map(({ call, result }) => ({ role: "tool", tool_call_id: call.id, content: result.text }))),
      );
      messages = draft;
    },
  };
}

/** Arguments that are not JSON stay a string, which the command's schema refuses. */
function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

/* ---------- Programs on this computer ---------- */

/** Chrome lets an https page reach this computer only when it says so and the user allows it. */
const LOOPBACK = { targetAddressSpace: "loopback", credentials: "omit", referrerPolicy: "no-referrer" } as RequestInit;

async function local(url: string, init: RequestInit): Promise<Response> {
  try {
    return await fetch(url, { ...LOOPBACK, ...init });
  } catch (e) {
    if ((e as Error).name === "AbortError") throw e;
    throw new Error(`no answer from ${new URL(url).origin}; check that it runs and that the browser may reach this computer`);
  }
}

async function localJson(url: string, init: RequestInit): Promise<never> {
  const res = await local(url, init);
  const body = (await res.json().catch(() => null)) as unknown;
  if (!res.ok) throw new Error(reason(body, res.status));
  return body as never;
}

/** A model server on this computer, such as Ollama or LM Studio. */
export const localServer = (url: string, key: string, model: () => string): Provider => chatCompletions(url, key, model, localJson);
export const localModels = async (url: string, key: string): Promise<string[]> => modelIds(await localJson(`${url}/models`, { headers: bearer(key) }));

/** The bridge's token, the command it runs (older bridges run claude only) and that command's version. */
export async function pairBridge(port: number, code: string): Promise<{ token: string; agent: string; version: string | null }> {
  const r = (await localJson(`http://127.0.0.1:${port}/pair`, post({ code }, {}))) as { token?: unknown; agent?: unknown; version?: unknown; claude?: unknown };
  if (typeof r.token !== "string") throw new Error("the bridge gave no token");
  const agent = typeof r.agent === "string" ? r.agent.slice(0, 40) : "claude";
  const version = typeof r.version === "string" ? r.version : r.claude;
  return { token: r.token, agent, version: typeof version === "string" ? version.slice(0, 80) : null };
}

type BridgeEvent = { type: "text"; text: string } | { type: "tool"; id: string; name: string; args: unknown } | { type: "done" } | { type: "error"; message: string };

/** Lines of JSON from a reply, as they arrive. */
async function* lines(res: Response): AsyncGenerator<BridgeEvent> {
  const reader = res.body!.pipeThrough(new TextDecoderStream() as never).getReader() as ReadableStreamDefaultReader<string>;
  let rest = "";
  for (;;) {
    const { value, done } = await reader.read();
    if (done) return;
    rest += value;
    const all = rest.split("\n");
    rest = all.pop()!;
    for (const l of all) if (l) yield JSON.parse(l) as BridgeEvent;
  }
}

export function bridge(port: number, token: string): Provider {
  const base = `http://127.0.0.1:${port}`;
  const headers = { authorization: `Bearer ${token}` };
  return {
    reset: async () => void (await localJson(`${base}/reset`, post({}, headers))),
    async run(text, io) {
      const tools = io.tools.map((x) => ({ name: x.name, description: x.description, inputSchema: x.schema }));
      const res = await local(`${base}/chat`, post({ text, system: io.system, tools }, headers, io.signal));
      if (!res.ok) throw new Error(reason(await res.json().catch(() => null), res.status));
      for await (const e of lines(res)) {
        if (e.type === "text") io.say(e.text);
        else if (e.type === "error") throw new Error(e.message);
        else if (e.type === "done") return;
        else {
          io.signal.throwIfAborted();
          const r = await io.call({ name: e.name, args: e.args });
          io.signal.throwIfAborted();
          await localJson(`${base}/tool`, post({ id: e.id, text: r.text, isError: r.isError }, headers, io.signal));
        }
      }
      throw new Error("the bridge closed the connection");
    },
  };
}

export const opencodeHeaders = (password: string): Record<string, string> => (password ? { authorization: `Basic ${btoa(String.fromCharCode(...new TextEncoder().encode(`opencode:${password}`)))}` } : {});

/** Checks the server and lists its models as `provider/model`. */
export async function opencodeModels(url: string, password: string): Promise<string[]> {
  const headers = opencodeHeaders(password);
  const health = (await localJson(`${url}/global/health`, { headers })) as { healthy?: unknown };
  if (health.healthy !== true) throw new Error("the opencode server is not healthy");
  const r = (await localJson(`${url}/config/providers`, { headers })) as { providers?: { id: string; models?: Record<string, unknown> }[] };
  return (r.providers ?? []).flatMap((p) => Object.keys(p.models ?? {}).map((m) => `${p.id}/${m}`));
}

export interface LoginPrompt {
  key: string;
  message: string;
  placeholder?: string;
  options?: { label: string; value: string }[];
  when?: { key: string; op: "eq" | "neq"; value: string };
}
/** A sign-in that opencode offers. */
export interface LoginMethod {
  provider: string;
  method: number;
  label: string;
  prompts: LoginPrompt[];
}

export async function opencodeLogins(url: string, password: string): Promise<LoginMethod[]> {
  const r = (await localJson(`${url}/provider/auth`, { headers: opencodeHeaders(password) })) as Record<string, { type?: string; label?: string; prompts?: LoginPrompt[] }[]>;
  return Object.entries(r ?? {}).flatMap(([provider, list]) => list.flatMap((m, method) => (m.type === "oauth" ? [{ provider, method, label: m.label ?? provider, prompts: m.prompts ?? [] }] : [])));
}

/** Starts a sign-in; the user finishes it on the page at `url`, and opencode keeps what it grants. */
export async function opencodeLogin(base: string, password: string, m: LoginMethod, inputs: Record<string, string>, signal: AbortSignal): Promise<{ url: string; instructions: string; code: boolean }> {
  const body = { method: m.method, ...(Object.keys(inputs).length ? { inputs } : {}) };
  const r = (await localJson(`${base}/provider/${encodeURIComponent(m.provider)}/oauth/authorize`, post(body, opencodeHeaders(password), signal))) as { url?: unknown; method?: unknown; instructions?: unknown } | null;
  const url = new URL(String(r?.url));
  if (url.protocol !== "https:" && !(url.protocol === "http:" && ["127.0.0.1", "localhost"].includes(url.hostname))) throw new Error("opencode gave an address that is not https");
  return { url: url.href, instructions: typeof r?.instructions === "string" ? r.instructions.slice(0, 400) : "", code: r?.method === "code" };
}

/** Waits for the sign-in, or ends it with a code, and lets opencode read its sign-ins again. */
export async function opencodeLoginEnd(base: string, password: string, m: LoginMethod, code: string | null, signal: AbortSignal) {
  const headers = opencodeHeaders(password);
  if ((await localJson(`${base}/provider/${encodeURIComponent(m.provider)}/oauth/callback`, post({ method: m.method, ...(code ? { code } : {}) }, headers, signal))) !== (true as never)) throw new Error("the sign-in did not finish");
  await localJson(`${base}/instance/dispose`, post({}, headers, signal));
}

/** The object in a reply that may have words or a code fence around it. */
export function readReply(text: string): { text: string; calls: ToolCall[] } {
  const tries = [text, /```(?:json)?\s*([\s\S]*?)```/.exec(text)?.[1] ?? "", text.slice(text.indexOf("{"), text.lastIndexOf("}") + 1)];
  for (const s of tries) {
    const v = parse(s.trim()) as { text?: unknown; calls?: unknown } | null;
    if (typeof v !== "object" || v === null || !(Array.isArray(v.calls) || typeof v.text === "string")) continue;
    const calls = (Array.isArray(v.calls) ? v.calls : []) as { name?: unknown; args?: unknown }[];
    return { text: typeof v.text === "string" ? v.text : "", calls: calls.flatMap((c) => (typeof c?.name === "string" ? [{ name: c.name, args: c.args ?? {} }] : [])) };
  }
  return { text, calls: [] };
}

const PROTOCOL = `You have no tools of your own here. Reply with one JSON object and nothing else:
{"text": "what the user reads", "calls": [{"name": "a tool", "args": {}}]}
Leave calls empty when you are done. The results of the calls come as the next message. The tools:
`;

export function opencode(url: string, password: string, model: () => string): Provider {
  const headers = opencodeHeaders(password);
  let session: string | null = null;
  return {
    reset: async () => void (session = null),
    async run(text, io) {
      session ??= ((await localJson(`${url}/session`, post({ title: "CLAVISXRD" }, headers, io.signal))) as { id: string }).id;
      const id = session;
      const [providerID, ...rest] = model().split("/");
      const system = `${io.system}\n\n${PROTOCOL}${JSON.stringify(io.tools)}`;
      let next = text;
      const stop = () => void localJson(`${url}/session/${encodeURIComponent(id)}/abort`, post({}, headers)).catch(() => {});
      io.signal.addEventListener("abort", stop, { once: true });
      try {
        await loop(
          io,
          async () => {
            // Its own tools are off: it acts through the page and nothing else.
            const body = { parts: [{ type: "text", text: next }], system, tools: { "*": false }, ...(rest.length ? { model: { providerID, modelID: rest.join("/") } } : {}) };
            const r = (await localJson(`${url}/session/${encodeURIComponent(id)}/message`, post(body, headers, io.signal))) as {
              info?: { error?: { name?: string; data?: { message?: string } } };
              parts?: { type: string; text?: string }[];
            };
            if (r.info?.error) throw new Error(r.info.error.data?.message ?? r.info.error.name ?? "opencode failed");
            return readReply((r.parts ?? []).flatMap((p) => (p.type === "text" && p.text ? [p.text] : [])).join("\n"));
          },
          (results) => void (next = JSON.stringify(results.map(({ call, result }) => ({ name: call.name, error: result.isError, result: result.text })))),
        );
      } finally {
        io.signal.removeEventListener("abort", stop);
      }
    },
  };
}
