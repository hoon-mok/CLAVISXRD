// SPDX-License-Identifier: Apache-2.0
// The pose search runs here, off the page thread, a few moves at a time: between two chunks the
// worker looks at its messages, so a stop is seen within one chunk and the best pose so far is kept.
import init, { guest_search_create, guest_search_result, guest_search_run } from "../pkg/clavisxrd.js";
import type { SearchEvent, SearchOptions, SearchResult, SearchTarget } from "./engine";

export type SearchMessage =
  | { kind: "search"; id: number; project: string; targets: SearchTarget[]; options?: Partial<SearchOptions> }
  | { kind: "cancel"; id: number };
export type SearchReply =
  | { id: number; event: SearchEvent }
  | { id: number; ok: true; value: SearchResult }
  | { id: number; ok: false; error: string; cancelled: boolean };

/** Moves between two looks at the messages. */
export const CHUNK = 10;

/** Let messages in. */
const turn = () => new Promise((r) => setTimeout(r));

export function serve(post: (reply: SearchReply) => void): (m: SearchMessage) => Promise<void> {
  const cancelled = new Set<number>();
  let running: number | null = null;

  async function run(m: Extract<SearchMessage, { kind: "search" }>): Promise<SearchResult> {
    const handle = guest_search_create(m.project, m.targets, m.options);
    for (;;) {
      const state = guest_search_run(handle, CHUNK, (e: SearchEvent) => post({ id: m.id, event: e })) as { finished: boolean };
      if (state.finished) break;
      await turn();
      if (cancelled.has(m.id)) break;
    }
    return { ...(guest_search_result(handle) as SearchResult), cancelled: cancelled.has(m.id) };
  }

  return async (m) => {
    if (m.kind === "cancel") {
      if (running === m.id) cancelled.add(m.id);
      return;
    }
    running = m.id;
    try {
      post({ id: m.id, ok: true, value: await run(m) });
    } catch (e) {
      post({ id: m.id, ok: false, error: String((e as Error)?.message ?? e), cancelled: cancelled.has(m.id) });
    } finally {
      running = null;
      cancelled.delete(m.id);
    }
  };
}

if ("importScripts" in globalThis) {
  const ready = init();
  const handle = serve((reply) => (self as unknown as Worker).postMessage(reply));
  self.onmessage = async (e: MessageEvent<SearchMessage>) => {
    try {
      await ready;
    } catch (err) {
      (self as unknown as Worker).postMessage({ id: e.data.id, ok: false, error: String(err), cancelled: false } satisfies SearchReply);
      return;
    }
    await handle(e.data);
  };
}
