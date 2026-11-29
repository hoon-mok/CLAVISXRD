// SPDX-License-Identifier: Apache-2.0
// The search worker's protocol with the built WASM, on the pattern of a known pose (R22 in the large
// cage of sI, `fixtures/golden/guests/a_*`).
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import init, { guest_search_create, guest_search_result, guest_search_run, parse_experimental } from "../pkg/clavisxrd.js";
import truth from "../../fixtures/golden/guests/a_truth.json?raw";
import data from "../../fixtures/golden/guests/a_data.csv?raw";
import type { SearchResult } from "./engine";
import { CHUNK, serve, type SearchMessage, type SearchReply } from "./search-worker";

let project = "";
const targets = [{ phase: "sI", guest: "R22", cage: "LC" }];
const options = { seed: 11, steps: 60, restarts: 2 };
/** Rwp of the best pose of this seed in the native build (`tests/guests_search.rs`, `one_seed_gives_one_list`). */
const NATIVE_RWP = 7.160067834024;

beforeAll(async () => {
  await init({ module_or_path: readFileSync(new URL("../pkg/clavisxrd_bg.wasm", import.meta.url)) });
  const p = JSON.parse(truth);
  p.histogram.data.points = parse_experimental(data);
  project = JSON.stringify(p);
});

async function send(message: SearchMessage, on?: (r: SearchReply, handle: (m: SearchMessage) => Promise<void>) => void) {
  const posted: SearchReply[] = [];
  const handle = serve((r) => {
    posted.push(r);
    on?.(r, handle);
  });
  await handle(message);
  return { last: posted[posted.length - 1], posted };
}

describe("search worker", () => {
  it("gives the ranked list of one whole run, and of the native build, with its progress", async () => {
    const { last, posted } = await send({ kind: "search", id: 1, project, targets, options });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    const handle = guest_search_create(project, targets, options);
    guest_search_run(handle, 0);
    const whole = guest_search_result(handle) as SearchResult;
    expect(last.value.ranked).toEqual(whole.ranked);
    expect(last.value).toMatchObject({ done: 120, of: 120, seed: 11, cancelled: false });
    expect(last.value.ranked[0].rwp).toBeCloseTo(NATIVE_RWP, 9);
    expect(last.value.ranked.reduce((n, r) => n + r.reached, 0)).toBe(2);
    const steps = posted.flatMap((r) => ("event" in r && r.event.type === "step" ? [r.event] : []));
    expect(steps.map((s) => s.done)).toEqual(Array.from({ length: 12 }, (_, k) => 10 * (k + 1)));
    expect(steps[steps.length - 1]).toMatchObject({ of: 120, best_rwp: last.value.ranked[0].rwp });
    const best = posted.flatMap((r) => ("event" in r && r.event.type === "best" ? [r.event.rwp] : []));
    expect(best.length).toBeGreaterThan(0);
    expect(best).toEqual([...best].sort((a, b) => b - a));
    expect(best[best.length - 1]).toBe(last.value.ranked[0].rwp);
  }, 120_000);

  it("stops within one chunk when cancelled and keeps its best pose", async () => {
    let at = -1;
    let best = Infinity;
    const { last, posted } = await send({ kind: "search", id: 2, project, targets, options }, (r, handle) => {
      if (!("event" in r)) return;
      if (r.event.type === "best" && at < 0) best = r.event.rwp;
      if (r.event.type === "step" && r.event.done === 30 && at < 0) {
        at = r.event.done;
        void handle({ kind: "cancel", id: 2 });
      }
    });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.cancelled).toBe(true);
    expect(last.value.done - at).toBeLessThanOrEqual(CHUNK);
    expect(last.value.ranked[0].rwp).toBe(best);
    expect(posted.filter((r) => "event" in r && r.event.type === "step").length).toBeLessThanOrEqual(4);
  }, 120_000);

  it("reports an error and is ready for the next search", async () => {
    const { last } = await send({ kind: "search", id: 3, project, targets: [{ phase: "sI", guest: "CO2", cage: "LC" }], options });
    expect(last).toMatchObject({ ok: false, cancelled: false });
    expect("error" in last && last.error).toContain("CO2");
    const short = { seed: 3, steps: 10, restarts: 1 };
    expect((await send({ kind: "search", id: 4, project, targets, options: short })).last).toMatchObject({ ok: true });
  }, 120_000);

  it("refuses a second run of a search that is running", async () => {
    const handle = guest_search_create(project, targets, { seed: 3, steps: 10, restarts: 1 });
    let error = "";
    guest_search_run(handle, 0, () => {
      try {
        guest_search_run(handle, 1);
      } catch (e) {
        error = String((e as Error).message);
      }
    });
    expect(error).toContain("already running");
  }, 120_000);
});
