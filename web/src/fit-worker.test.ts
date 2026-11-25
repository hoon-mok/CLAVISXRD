// SPDX-License-Identifier: Apache-2.0
// The fit worker's protocol with the built WASM, on the synthetic sI methane case.
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import init, { fit_create, fit_run, list_recipes, parse_experimental } from "../pkg/clavisxrd.js";
import start from "../../fixtures/golden/refine/syn_si_ch4/start.json?raw";
import data from "../../fixtures/golden/refine/syn_si_ch4/data.csv?raw";
import { serve, type FitMessage, type FitReply } from "./fit-worker";
import type { FitResult } from "./engine";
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
  return { last: posted[posted.length - 1], posted };
}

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
