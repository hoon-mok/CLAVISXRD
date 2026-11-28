// SPDX-License-Identifier: Apache-2.0
// Refinements run here, off the page thread. The stages of a recipe run one by one on one fit, so the
// page gets the curves of every stage and a message to stop is seen between them; a stop inside a long
// stage is the page ending this worker.
import init, { fit_cancel, fit_create, fit_run } from "../pkg/clavisxrd.js";
import type { FitEvent, FitResult, StageRow } from "./engine";
import type { Recipe, Stage } from "./params";

export type FitMessage = { kind: "fit"; id: number; project: string; recipe: Recipe } | { kind: "cancel"; id: number };
export type FitReply =
  | { id: number; event: FitEvent }
  | { id: number; ok: true; value: FitResult }
  | { id: number; ok: false; error: string; cancelled: boolean };

/** Let messages in. */
const turn = () => new Promise((r) => setTimeout(r));

/** Stages that run together: the engine scans the cell only before another stage. */
function grouped(stages: Stage[]): Stage[][] {
  const out: Stage[][] = [];
  for (const s of stages) {
    const last = out[out.length - 1];
    if (last && last[last.length - 1].name === "lattice_scan") last.push(s);
    else out.push([s]);
  }
  return out;
}

export function serve(post: (reply: FitReply) => void): (m: FitMessage) => Promise<void> {
  const cancelled = new Set<number>();
  let running: number | null = null;

  /** A checked routine is one call: it has its own order, and sends what it has accepted with every part. */
  function routine(m: Extract<FitMessage, { kind: "fit" }>): FitResult {
    const handle = fit_create(m.project);
    const began = performance.now();
    let finished = -1;
    return fit_run(handle, JSON.stringify(m.recipe), (e: FitEvent) => {
      if (e.kind === "step") {
        finished += 1;
        const eta_ms = finished ? ((performance.now() - began) / finished) * (e.of - e.index + 1) : undefined;
        post({ id: m.id, event: { ...e, eta_ms } });
      } else post({ id: m.id, event: e });
      // A stop that arrived through `post` (the page ends the worker instead) is seen here.
      if (cancelled.has(m.id)) fit_cancel(handle);
    }) as FitResult;
  }

  async function run(m: Extract<FitMessage, { kind: "fit" }>): Promise<FitResult> {
    if (!m.recipe.stages.length) return routine(m);
    const handle = fit_create(m.project);
    const rows: StageRow[] = [];
    let last: FitResult | null = null;
    const runs = grouped(m.recipe.stages);
    for (const [i, stages] of runs.entries()) {
      const final = i === runs.length - 1;
      const recipe = { ...m.recipe, stages, max_loops: final ? (m.recipe.max_loops ?? 12) : 1 };
      try {
        const result = fit_run(handle, JSON.stringify(recipe), (e: FitEvent) => post({ id: m.id, event: e })) as FitResult;
        rows.push(...result.stages);
        last = { ...result, stages: [...rows] };
        post({ id: m.id, event: { kind: "curves", result: last } });
      } catch (e) {
        // A stage without parameters of this project is skipped, as in a run of the whole recipe.
        if (String((e as Error)?.message ?? e) !== "nothing to refine") throw e;
      }
      await turn();
      if (cancelled.has(m.id)) {
        if (!last) throw new Error("cancelled before the first stage");
        return { ...last, cancelled: true, converged: false };
      }
    }
    if (!last) throw new Error("nothing to refine");
    return last;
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
  self.onmessage = async (e: MessageEvent<FitMessage>) => {
    try {
      await ready;
    } catch (err) {
      (self as unknown as Worker).postMessage({ id: e.data.id, ok: false, error: String(err), cancelled: false } satisfies FitReply);
      return;
    }
    await handle(e.data);
  };
}
