// SPDX-License-Identifier: Apache-2.0
// MD (.gro) simulations run here, off the page thread: the first call on a large box
// builds its structure-factor sums and can take seconds.
import init, { parse_md, simulate_md } from "../pkg/clavisxrd.js";

export type MdJob = { kind: "load"; text: string } | { kind: "simulate"; frame: number; req: unknown };
export type MdMessage = MdJob & { id: number };

export type MdReply = { id: number; ok: true; value: unknown } | { id: number; ok: false; error: string };

const ready = init();
let text = "";

self.onmessage = async (e: MessageEvent<MdMessage>) => {
  const m = e.data;
  let reply: MdReply;
  try {
    await ready;
    if (m.kind === "load") {
      const info = parse_md(m.text);
      text = m.text;
      reply = { id: m.id, ok: true, value: info };
    } else {
      reply = { id: m.id, ok: true, value: simulate_md(text, m.frame, m.req) };
    }
  } catch (err) {
    reply = { id: m.id, ok: false, error: String((err as Error)?.message ?? err) };
  }
  (self as unknown as Worker).postMessage(reply);
};
