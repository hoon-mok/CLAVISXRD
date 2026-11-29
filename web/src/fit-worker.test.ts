// SPDX-License-Identifier: Apache-2.0
// The fit worker's protocol with the built WASM, on the synthetic sI methane case.
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import init, { fit_create, fit_run, list_recipes, parse_experimental, series_create, series_csv, series_resume, series_run } from "../pkg/clavisxrd.js";
import start from "../../fixtures/golden/refine/syn_si_ch4/start.json?raw";
import data from "../../fixtures/golden/refine/syn_si_ch4/data.csv?raw";
import robustTruth from "../../fixtures/golden/robust/truth.json?raw";
import robustData from "../../fixtures/golden/robust/data.csv?raw";
import { BUSY, ETA_AFTER, byParts, clock, partClock, serve, type FitMessage, type FitReply } from "./fit-worker";
import type { FitEvent, FitResult, SeriesPattern, SeriesResult, SeriesRow } from "./engine";
import type { Recipe } from "./params";

let project = "";
let recipe: Recipe;

beforeAll(async () => {
  await init({ module_or_path: readFileSync(new URL("../pkg/clavisxrd_bg.wasm", import.meta.url)) });
  const p = JSON.parse(start);
  p.histogram.data.points = parse_experimental(data);
  project = JSON.stringify(p);
  recipe = (list_recipes() as Recipe[])[0];
});

async function send(message: FitMessage, on?: (r: FitReply, handle: (m: FitMessage) => Promise<void>) => void) {
  const posted: FitReply[] = [];
  const handle = serve((r) => {
    posted.push(r);
    on?.(r, handle);
  });
  await handle(message);
  return { last: posted[posted.length - 1] as Sent, posted };
}
/** The last reply as that of a fit; the series tests read theirs through `value`. */
type Sent = Exclude<FitReply, { ok: true }> | { id: number; ok: true; value: FitResult };

describe("fit worker", () => {
  it("gives what one run of the whole recipe gives, with the curves of every stage", async () => {
    const { last, posted } = await send({ kind: "fit", id: 3, project, recipe });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    const whole = fit_run(fit_create(project), JSON.stringify(recipe)) as FitResult;
    expect(last.value.rwp).toBe(whole.rwp);
    expect(last.value.converged).toBe(true);
    expect(last.value.stages.map((s) => s.stage)).toEqual(whole.stages.map((s) => s.stage));
    expect(last.value.occupancy.cages.map((c) => c.theta)).toEqual(whole.occupancy.cages.map((c) => c.theta));
    const kinds = posted.flatMap((r) => ("event" in r ? [r.event.kind] : []));
    expect(kinds.filter((k) => k === "curves")).toHaveLength(recipe.stages.length - 1);
    expect(last.value.stages.map((s) => s.scan)).toEqual(whole.stages.map((s) => s.scan));
    expect(new Set(kinds)).toEqual(new Set(["cycle", "scan", "stage", "curves"]));
    const rwp = posted.flatMap((r) => ("event" in r && r.event.kind === "curves" ? [r.event.result.rwp] : []));
    expect(rwp[0]).toBeGreaterThan(rwp[rwp.length - 1]);
  }, 60_000);

  it("stops between stages when cancelled and keeps the last stage's values", async () => {
    let at = 0;
    const { last, posted } = await send({ kind: "fit", id: 4, project, recipe }, (r, handle) => {
      if ("event" in r && r.event.kind === "curves" && at === 0) {
        at = performance.now();
        void handle({ kind: "cancel", id: 4 });
      }
    });
    expect(performance.now() - at).toBeLessThan(1000);
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.cancelled).toBe(true);
    expect(last.value.stages).toHaveLength(1);
    expect(posted.filter((r) => "event" in r && r.event.kind === "curves")).toHaveLength(1);
  });

  it("reports an error and is ready for the next fit", async () => {
    const bad = JSON.parse(project);
    bad.phases[0].cell = [1];
    const { last } = await send({ kind: "fit", id: 5, project: JSON.stringify(bad), recipe });
    expect(last).toMatchObject({ ok: false, cancelled: false });
    expect("error" in last && last.error).toContain("cell");
    const short = { ...recipe, stages: recipe.stages.slice(0, 2), max_loops: 1 };
    expect((await send({ kind: "fit", id: 6, project, recipe: short })).last).toMatchObject({ ok: true });
  });

  /** The pattern's own profile and a guest Uiso limit below the simulated value. */
  function limited(): string {
    const p = JSON.parse(project);
    Object.assign(p.histogram.instrument, { U: 3, V: -3, W: 5, X: 0.5, Y: 4 });
    p.limits = { guest_uiso: { min: 0, max: 0.035 } };
    return JSON.stringify(p);
  }
  const structure = () => (list_recipes() as Recipe[]).find((r) => r.name === "structure")!;

  it("runs a checked routine and reports its status, held blocks and warnings", async () => {
    expect((list_recipes() as Recipe[]).map((r) => r.name)).toEqual(["hydrate_default", "identify", "quantify", "structure", "irf"]);
    const { last, posted } = await send({ kind: "fit", id: 8, project: limited(), recipe: structure() });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    const c = last.value.checked!;
    expect(c.status).toBe("needs_review");
    expect(c.held.map((h) => h.code)).toContain("guest_uiso_max");
    expect(Array.isArray(c.warnings)).toBe(true);
    expect(c.background.initial).toHaveLength(last.value.nobs);
    expect(last.value.curves.y_bkg).toHaveLength(last.value.nobs);
    const guests = last.value.project.phases[0].atoms.filter((a) => a.type === "C");
    expect(Math.max(...guests.map((a) => a.uiso ?? 0))).toBeLessThanOrEqual(0.035);
    const steps = posted.flatMap((r) => ("event" in r && r.event.kind === "step" ? [r.event] : []));
    expect(steps.slice(0, 4).map((s) => `${s.name} ${s.index}/${s.of}`)).toEqual(["lebail 1/4", "scales 2/4", "structure 3/4", "loop 4/4"]);
    expect(steps[0].eta_ms).toBeUndefined();
    expect(steps[1].eta_ms).toBeGreaterThan(0);
    expect(posted.some((r) => "event" in r && r.event.kind === "stage" && r.event.check?.accepted === false)).toBe(true);
  }, 240_000);

  it("stops a routine in its loop with the values accepted so far", async () => {
    let seen: FitResult | null = null;
    let stopped = false;
    const { last } = await send({ kind: "fit", id: 9, project: limited(), recipe: structure() }, (r, handle) => {
      if (!("event" in r)) return;
      // The snapshot of a part comes after its `step`.
      if (r.event.kind === "curves") seen = r.event.result;
      if (r.event.kind === "step" && r.event.name === "loop" && !stopped) {
        stopped = true;
        void handle({ kind: "cancel", id: 9 });
      }
    });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.cancelled).toBe(true);
    expect(last.value.checked!.loops).toBe(0);
    expect(last.value.checked!.status).toBe("needs_review");
    // The page ends the worker instead; what it then keeps is the last snapshot, the same values.
    expect(seen!.stages).toHaveLength(last.value.stages.length);
    expect(seen!.project.phases[0].cell).toEqual(last.value.project.phases[0].cell);
    expect(seen!.project.phases[0].atoms).toEqual(last.value.project.phases[0].atoms);
  }, 240_000);

  it("skips stages that have nothing to refine", async () => {
    const p = JSON.parse(project);
    p.cages = [];
    p.constraints = [];
    const two = { ...recipe, max_loops: 1, stages: [{ name: "guest_occ", blocks: ["guest_occ"] }, { name: "background", blocks: ["background"] }] };
    const { last } = await send({ kind: "fit", id: 7, project: JSON.stringify(p), recipe: two });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.stages.map((s) => s.stage)).toEqual(["background"]);
  });
});

describe("the time left of a routine", () => {
  it("counts parts, so that a loop that starts again does not shorten it", () => {
    let t = 0;
    const left = partClock(() => t);
    const at = (ms: number, index: number, of: number) => ((t = ms), left(index, of));
    expect(at(0, 1, 4)).toBeUndefined();
    // One part took 10 s: three to go.
    expect(at(10_000, 2, 4)).toBe(30_000);
    expect(at(30_000, 3, 4)).toBe(30_000);
    // Three parts took 45 s, 15 s each: the loop is one part however often it starts.
    expect(at(45_000, 4, 4)).toBe(15_000);
    expect(at(50_000, 4, 4)).toBe(10_000);
    expect(at(58_000, 4, 4)).toBe(2_000);
    expect(at(70_000, 4, 4)).toBeUndefined();
  });
});

describe("the worker's clock", () => {
  it("numbers the stages and gives the time left from the third on, never below zero", () => {
    let t = 0;
    const stamp = clock((finished) => (finished < 2 ? null : 5), () => t);
    const stage = (): FitEvent => ({ kind: "stage", stage: "s", rwp: 1, gof: 1, cycles: 1, converged: true });
    const seen = [2, 4, 9, 10, 20, 30, 29].map((ms) => ((t = ms * 1000), stamp(stage()))) as Extract<FitEvent, { kind: "stage" }>[];
    expect(seen.map((e) => e.index)).toEqual([1, 2, 3, 4, 5, 6, 7]);
    expect(seen.map((e) => e.of)).toEqual([undefined, 5, 5, 5, 5, 6, 7]);
    expect(seen.map((e) => e.elapsed_s)).toEqual([2, 4, 9, 10, 20, 30, 29]);
    // elapsed × stages left ÷ stages finished; more stages than expected leave nothing, not less than nothing.
    expect(seen.map((e) => e.eta_s)).toEqual([undefined, undefined, 6, 2.5, 0, 0, 0]);
    expect(stamp({ kind: "scan", phase: "p", factor: 1, rwp: 2 })).toEqual({ kind: "scan", phase: "p", factor: 1, rwp: 2 });
    const parts = byParts();
    expect(parts.expect(4)).toBeNull();
    parts.step(2, 4);
    expect(parts.expect(6)).toBe(16);
    parts.step(3, 4);
    expect(parts.expect(7)).toBe(12);
  });

  it("stamps the stages of a staged fit", async () => {
    const short = { ...recipe, stages: recipe.stages.slice(0, 5), max_loops: 1 };
    const { posted } = await send({ kind: "fit", id: 11, project, recipe: short });
    const stages = posted.flatMap((r) => ("event" in r && r.event.kind === "stage" ? [r.event] : []));
    expect(stages.length).toBeGreaterThanOrEqual(ETA_AFTER);
    expect(stages.map((s) => s.index)).toEqual(stages.map((_, i) => i + 1));
    expect(stages.every((s) => s.of! >= s.index! && s.elapsed_s! >= 0)).toBe(true);
    expect(stages.findIndex((s) => s.eta_s !== undefined)).toBe(ETA_AFTER - 1);
    expect(stages.every((s) => s.eta_s === undefined || s.eta_s >= 0)).toBe(true);
  }, 60_000);
});

describe("series in the fit worker", () => {
  let template = "";
  let patterns: SeriesPattern[] = [];
  /** Rwp of the three patterns from the native test `series_session_runs_stops_and_resumes`. */
  const NATIVE = [5.635814354520038, 5.653449718050896, 7.209170315141381];

  beforeAll(() => {
    template = robustTruth;
    const d = parse_experimental(robustData) as { two_theta: number[]; intensity: number[] };
    const half = (v: number[]) => v.filter((_, i) => i % 2 === 0);
    patterns = [1, 0.8, 1.25].map((f, k) => ({ name: `f${k + 1}`, time: k, x: half(d.two_theta), y: half(d.intensity).map((y) => y * f) }));
  });

  const frames = (posted: FitReply[]) => posted.flatMap((r) => ("event" in r && r.event.kind === "frame" ? [r.event] : []));
  const stagesOf = (posted: FitReply[]) => posted.flatMap((r) => ("event" in r && r.event.kind === "fit" && r.event.event.kind === "stage" ? [{ frame: r.event.frame, ...r.event.event }] : []));
  const value = (last: FitReply | Sent) => {
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    return last.value as unknown as SeriesResult;
  };

  it("gives the rows of the engine, one pattern at a time, with the time left after the third stage", async () => {
    const { last, posted } = await send({ kind: "series", id: 20, template, patterns, options: { routine: "quantify" } });
    const out = value(last);
    const direct = series_create(template, patterns, { routine: "quantify" });
    const rows = [0, 1, 2].map(() => (series_run(direct) as { row: SeriesRow }).row);
    // The rows of the result come from the state, where an absent value is null; the worker adds the seconds.
    const plain = (r: SeriesRow) => Object.fromEntries(Object.entries(r).filter(([k, v]) => v != null && k !== "seconds"));
    expect(out.rows.map(plain)).toEqual(rows.map(plain));
    out.rows.forEach((r, k) => expect(r.rwp).toBeCloseTo(NATIVE[k], 6));
    expect([out.done, out.of, out.cancelled]).toEqual([3, 3, false]);
    expect(out.rows.every((r) => r.seconds! > 0)).toBe(true);
    const done = frames(posted);
    expect(done.map((f) => [f.row.index, f.done, f.of])).toEqual([[0, 1, 3], [1, 2, 3], [2, 3, 3]]);
    expect(done.every((f) => f.result!.rwp === f.row.rwp && f.result!.curves.y_calc.length === patterns[0].x.length)).toBe(true);
    expect(done.map((f) => (JSON.parse(f.state) as { rows: unknown[] }).rows.length)).toEqual([1, 2, 3]);
    expect(out.csv.trim().split("\n")).toHaveLength(4);
    expect(out.csv).toBe(series_csv(series_resume(out.state, template, patterns)));
    const stages = stagesOf(posted);
    expect(new Set(stages.map((s) => s.frame))).toEqual(new Set([0, 1, 2]));
    expect(stages.map((s) => s.index)).toEqual(stages.map((_, i) => i + 1));
    const first = stages.findIndex((s) => s.eta_s !== undefined);
    expect(first).toBeGreaterThanOrEqual(ETA_AFTER - 1);
    expect(stages.slice(0, first).every((s) => s.eta_s === undefined)).toBe(true);
    expect(stages.every((s) => (s.eta_s ?? 0) >= 0 && (s.of ?? s.index!) >= s.index!)).toBe(true);
    expect(stages.every((s, i) => i === 0 || s.elapsed_s! >= stages[i - 1].elapsed_s!)).toBe(true);
    // From the second pattern on, the stages of the finished ones stand for the rest.
    const perFrame = stages.filter((s) => s.frame === 0).length;
    expect(stages.find((s) => s.frame === 1)!.of).toBe(perFrame * 3);
  }, 240_000);

  it("stops inside a pattern within one stage, keeps the finished rows and goes on from the state", async () => {
    const two = patterns.slice(0, 2);
    // The stop goes in at the fourth stage of the second pattern: the rows before it are the scale and
    // the two extractions, which refine nothing and report even after a stop.
    let [inSecond, after] = [0, -1];
    const { last, posted } = await send({ kind: "series", id: 21, template, patterns: two }, (r, handle) => {
      if (!("event" in r) || r.event.kind !== "fit" || r.event.event.kind !== "stage") return;
      if (after >= 0) after += 1;
      else if (r.event.frame === 1 && ++inSecond === 4) {
        after = 0;
        void handle({ kind: "cancel", id: 21 });
      }
    });
    const out = value(last);
    expect([out.done, out.of, out.cancelled]).toEqual([1, 2, true]);
    expect(after).toBeLessThanOrEqual(1);
    expect(frames(posted)).toHaveLength(1);
    expect(out.state).toBe(frames(posted)[0].state);
    const rest = value((await send({ kind: "series", id: 22, template, patterns: two, state: out.state })).last);
    expect([rest.done, rest.cancelled]).toEqual([2, false]);
    expect(rest.rows[0]).toEqual(out.rows[0]);
    expect(rest.rows[1].rwp).toBeCloseTo(NATIVE[1], 6);
  }, 240_000);

  it("refuses a second job while one runs, and names what it cannot start", async () => {
    let refused: FitReply | null = null;
    let asked = false;
    const { last, posted } = await send({ kind: "series", id: 23, template, patterns: patterns.slice(0, 1) }, (r, handle) => {
      if (r.id === 24) refused = r;
      else if (!asked) {
        asked = true;
        void handle({ kind: "fit", id: 24, project, recipe });
      }
    });
    expect(refused).toEqual({ id: 24, ok: false, error: BUSY, cancelled: false });
    expect(value(posted.find((r) => r.id === 23 && "ok" in r) ?? last).done).toBe(1);
    const errors: string[] = [];
    for (const m of [
      { kind: "series", id: 25, template, patterns: [] },
      { kind: "series", id: 26, template, patterns, options: { routine: "identify" } },
      { kind: "series", id: 27, template, patterns, state: "{" },
      { kind: "series", id: 28, template: "{", patterns },
    ] as unknown as FitMessage[]) {
      const reply = (await send(m)).last;
      errors.push("error" in reply ? reply.error : "");
    }
    expect(errors[0]).toContain("at least one pattern");
    expect(errors[1]).toContain("quantify or structure");
    expect(errors[2]).toContain("series state:");
    expect(errors[3]).toContain("project JSON:");
  }, 240_000);
});
