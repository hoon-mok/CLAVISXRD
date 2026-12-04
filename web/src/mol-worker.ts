// SPDX-License-Identifier: Apache-2.0
// Geometry optimization of the molecule builder runs here, off the page thread, a slice of steps at
// a time: after each slice the page gets the geometry to draw, and a stop is seen before the next.
import init, { mol_embed_smiles, MolDescent } from "../pkg/clavisxrd.js";
import type { MolStructure, OptimizeOptions, OptimizeResult } from "./engine";

export type MolMessage =
  | { kind: "optimize"; id: number; structure: MolStructure; options?: Partial<OptimizeOptions> }
  | { kind: "smiles"; id: number; smiles: string }
  | { kind: "cancel"; id: number };
export type MolReply =
  | { id: number; event: OptimizeResult & { total: number } }
  | { id: number; ok: true; value: OptimizeResult & { total: number; cancelled: boolean } }
  | { id: number; ok: false; error: string; cancelled: boolean };

/** Steps per slice: small enough that many slices reach the page for a guest-sized molecule. */
export const SLICE = 5;
/** Steps of a whole run unless the page asks for fewer. */
export const MAX_TOTAL = 2000;

/** Let messages in. */
const turn = () => new Promise((r) => setTimeout(r));

export function serve(post: (reply: MolReply) => void): (m: MolMessage) => Promise<void> {
  const cancelled = new Set<number>();
  // A job can come in while an optimization waits between slices, so more than one may be running.
  const running = new Set<number>();

  async function optimize(m: Extract<MolMessage, { kind: "optimize" }>) {
    const { max_steps = MAX_TOTAL, ...rest } = m.options ?? {};
    // One descent for the whole run: it keeps its L-BFGS memory from slice to slice.
    const descent = new MolDescent(m.structure, { ...rest, max_steps });
    try {
      let total = 0;
      for (;;) {
        const r = descent.run(SLICE) as OptimizeResult;
        const slice = { ...r, steps: r.steps - total, total: r.steps };
        total = r.steps;
        if (r.converged || descent.done()) return { ...slice, cancelled: false };
        post({ id: m.id, event: slice });
        await turn();
        if (cancelled.has(m.id)) return { ...slice, cancelled: true };
      }
    } finally {
      descent.free();
    }
  }

  return async (m) => {
    if (m.kind === "cancel") {
      if (running.has(m.id)) cancelled.add(m.id);
      return;
    }
    running.add(m.id);
    try {
      const value = m.kind === "smiles" ? { ...(mol_embed_smiles(m.smiles) as OptimizeResult), total: 0, cancelled: false } : await optimize(m);
      post({ id: m.id, ok: true, value });
    } catch (e) {
      post({ id: m.id, ok: false, error: String((e as Error)?.message ?? e), cancelled: cancelled.has(m.id) });
    } finally {
      running.delete(m.id);
      cancelled.delete(m.id);
    }
  };
}

if ("importScripts" in globalThis) {
  const ready = init();
  const handle = serve((reply) => (self as unknown as Worker).postMessage(reply));
  self.onmessage = async (e: MessageEvent<MolMessage>) => {
    try {
      await ready;
    } catch (err) {
      (self as unknown as Worker).postMessage({ id: e.data.id, ok: false, error: String(err), cancelled: false } satisfies MolReply);
      return;
    }
    await handle(e.data);
  };
}
