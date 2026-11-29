// SPDX-License-Identifier: Apache-2.0
// Refinements and series run here, off the page thread. The stages of a recipe run one by one on one
// fit and the patterns of a series one by one, so the page gets the curves of every stage, the row of
// every pattern, and a message to stop is seen between them; a stop inside a long stage is the page
// ending this worker, which is why every pattern of a series comes with the state to go on from.
import init, { fit_cancel, fit_create, fit_run, series_cancel, series_create, series_csv, series_free, series_resume, series_run, series_stamp, series_state } from "../pkg/clavisxrd.js";
import type { FitEvent, FitResult, SeriesEvent, SeriesOptions, SeriesPattern, SeriesResult, SeriesRow, StageRow } from "./engine";
import type { Recipe, Stage } from "./params";

export type FitMessage =
  | { kind: "fit"; id: number; project: string; recipe: Recipe }
  | { kind: "series"; id: number; template: string; patterns: SeriesPattern[]; options?: Partial<SeriesOptions>; state?: string | null }
  | { kind: "cancel"; id: number };
export type FitReply =
  | { id: number; event: FitEvent | SeriesEvent }
  | { id: number; ok: true; value: FitResult | SeriesResult }
  | { id: number; ok: false; error: string; cancelled: boolean };

/** The answer to a job that arrives while another one runs: they would share this thread. */
export const BUSY = "a refinement or a series is already running; stop it or wait for it";
/** Stages timed before the time left is given. */
export const ETA_AFTER = 3;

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

/**
 * The clock of one job: the engine has none. A `stage` event gets its number, the estimated number
 * of stages from `expect`, the seconds since the job began and, once `ETA_AFTER` stages are timed,
 * the seconds left: elapsed × stages left ÷ stages finished.
 */
export function clock(expect: (finished: number) => number | null, now: () => number = () => performance.now()): (e: FitEvent) => FitEvent {
  const began = now();
  let finished = 0;
  return (e) => {
    if (e.kind !== "stage") return e;
    finished += 1;
    const elapsed_s = Math.max(0, now() - began) / 1000;
    const guess = expect(finished);
    const of = guess === null ? undefined : Math.max(guess, finished);
    const eta_s = of !== undefined && finished >= ETA_AFTER ? (elapsed_s * (of - finished)) / finished : undefined;
    return { ...e, index: finished, of, elapsed_s, eta_s };
  };
}

/** A checked routine names its parts, not its stages: the stages of its finished parts stand for those of the others. */
export function byParts() {
  let [part, parts, before, seen] = [1, 1, 0, 0];
  return {
    step(index: number, of: number) {
      [part, parts, before] = [index, of, seen];
    },
    expect(finished: number): number | null {
      seen = finished;
      return part > 1 ? Math.round((before * parts) / (part - 1)) : null;
    },
  };
}

/**
 * Time left when part `index` of `of` of a checked routine starts: the mean time of the parts that are
 * finished, times the parts to go. A part that starts again (the loop) is still that one part: its
 * estimate runs down and then stops, since nothing says how often it will repeat.
 */
export function partClock(now: () => number = () => performance.now()) {
  const began = now();
  let [part, partStart, perPart] = [0, began, undefined as number | undefined];
  return (index: number, of: number): number | undefined => {
    const t = now();
    if (index !== part) {
      perPart = index > 1 ? (t - began) / (index - 1) : undefined;
      [part, partStart] = [index, t];
    }
    if (perPart === undefined) return undefined;
    const left = perPart * (of - index + 1) - (t - partStart);
    return left > 0 ? left : undefined;
  };
}

export function serve(post: (reply: FitReply) => void): (m: FitMessage) => Promise<void> {
  const cancelled = new Set<number>();
  let running: number | null = null;

  /** A checked routine is one call: it has its own order, and sends what it has accepted with every part. */
  function routine(m: Extract<FitMessage, { kind: "fit" }>): FitResult {
    const handle = fit_create(m.project);
    const left = partClock();
    const parts = byParts();
    const stamp = clock(parts.expect);
    return fit_run(handle, JSON.stringify(m.recipe), (e: FitEvent) => {
      if (e.kind === "step") {
        parts.step(e.index, e.of);
        post({ id: m.id, event: { ...e, eta_ms: left(e.index, e.of) } });
      } else post({ id: m.id, event: stamp(e) });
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
    // The cell scan is no stage of its own, and the last stage may run more than once.
    const stamp = clock(() => m.recipe.stages.filter((s) => s.name !== "lattice_scan").length);
    for (const [i, stages] of runs.entries()) {
      const final = i === runs.length - 1;
      const recipe = { ...m.recipe, stages, max_loops: final ? (m.recipe.max_loops ?? 12) : 1 };
      try {
        const result = fit_run(handle, JSON.stringify(recipe), (e: FitEvent) => post({ id: m.id, event: stamp(e) })) as FitResult;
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

  /** One pattern per call of the engine. A stop inside a pattern leaves it without a row, so it runs again. */
  async function series(m: Extract<FitMessage, { kind: "series" }>): Promise<SeriesResult> {
    const handle = m.state ? series_resume(m.state, m.template, m.patterns) : series_create(m.template, m.patterns, m.options);
    // The page keeps the state; the module gives the patterns back when the job ends.
    try {
      return await patterns(m, handle);
    } finally {
      series_free(handle);
    }
  }

  async function patterns(m: Extract<FitMessage, { kind: "series" }>, handle: number): Promise<SeriesResult> {
    const rows = () => (JSON.parse(series_state(handle)) as { rows: SeriesRow[] }).rows;
    const began = performance.now();
    const first = rows().length;
    const left = m.patterns.length - first;
    let [frames, before, stages] = [0, 0, 0];
    let parts = byParts();
    // The stages of the finished patterns stand for those of the others; in the first one, its parts do.
    const stamp = clock((finished) => {
      stages = finished;
      const one = parts.expect(finished - before);
      if (frames) return Math.round((before / frames) * left);
      return one === null ? null : one * left;
    });
    for (;;) {
      const at = performance.now();
      const step = series_run(handle, (e: FitEvent) => {
        if (e.kind === "step") parts.step(e.index, e.of);
        post({ id: m.id, event: { kind: "fit", frame: first + frames, event: stamp(e) } });
        if (cancelled.has(m.id)) series_cancel(handle);
      }) as { row?: SeriesRow; result?: FitResult; done: number; of: number; finished: boolean };
      if (step.row) {
        const seconds = Math.round((performance.now() - at) / 100) / 10;
        series_stamp(handle, step.row.index, seconds);
        [frames, before, parts] = [frames + 1, stages, byParts()];
        const elapsed_s = (performance.now() - began) / 1000;
        post({ id: m.id, event: { kind: "frame", row: { ...step.row, seconds }, result: step.result ?? null, done: step.done, of: step.of, state: series_state(handle), elapsed_s } });
      }
      if (step.finished || !step.row) break;
      await turn();
      if (cancelled.has(m.id)) break;
    }
    const all = rows();
    return { rows: all, done: all.length, of: m.patterns.length, state: series_state(handle), csv: series_csv(handle), cancelled: cancelled.has(m.id) };
  }

  return async (m) => {
    if (m.kind === "cancel") {
      if (running === m.id) cancelled.add(m.id);
      return;
    }
    if (running !== null) {
      post({ id: m.id, ok: false, error: BUSY, cancelled: false });
      return;
    }
    running = m.id;
    try {
      post({ id: m.id, ok: true, value: m.kind === "series" ? await series(m) : await run(m) });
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
