// SPDX-License-Identifier: Apache-2.0
// Time the checked routines in the release WASM build on the simulated sI CH4 + ice Ih pattern and
// show where the calls go: per part of a routine, the least-squares calls, their cycles and the
// refined values times cycles (each of those costs two pattern calculations when the derivative is
// numerical).
// Usage: node tools/routine_bench.mjs [--json <file>]   (after: wasm-pack build --target web --release --out-dir web/pkg)
// --json writes the three results without their timings, to compare two builds.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../", import.meta.url);
const path = (p) => fileURLToPath(new URL(p, root));
const mod = await import(new URL("web/pkg/clavisxrd.js", root).href);
await mod.default({ module_or_path: readFileSync(path("web/pkg/clavisxrd_bg.wasm")) });

const project = JSON.parse(readFileSync(path("fixtures/golden/robust/truth.json"), "utf8"));
project.histogram.data.points = mod.parse_experimental(readFileSync(path("fixtures/golden/robust/data.csv"), "utf8"));
const recipes = mod.list_recipes();
const results = {};
for (const name of ["identify", "quantify", "structure"]) {
  const parts = [];
  let part = null;
  let last = performance.now();
  const close = () => {
    const now = performance.now();
    if (part) part.seconds = (now - last) / 1000;
    last = now;
  };
  const t0 = performance.now();
  const r = mod.fit_run(mod.fit_create(JSON.stringify(project)), JSON.stringify(recipes.find((x) => x.name === name)), (e) => {
    if (e.kind === "step" && e.of > 0) {
      close();
      part = { name: `${e.name} ${e.index}/${e.of}`, calls: 0, cycles: 0, seconds: 0 };
      parts.push(part);
    } else if (e.kind === "stage" && part) {
      part.calls += 1;
      part.cycles += e.cycles;
    }
  });
  close();
  const seconds = (performance.now() - t0) / 1000;
  const work = r.stages.reduce((n, s) => n + s.vary.length * s.cycles, 0);
  console.log(`${name}: ${seconds.toFixed(1)} s, Rwp ${r.rwp.toFixed(3)} %, ${r.stages.length} least-squares calls, ${r.stages.reduce((n, s) => n + s.cycles, 0)} cycles, ${work} values x cycles`);
  for (const p of parts) console.log(`  ${p.name.padEnd(22)} ${p.seconds.toFixed(1).padStart(6)} s  ${String(p.calls).padStart(4)} calls  ${String(p.cycles).padStart(5)} cycles`);
  results[name] = r;
}
const out = process.argv.indexOf("--json");
if (out > 0) writeFileSync(process.argv[out + 1], JSON.stringify(results));
