// SPDX-License-Identifier: Apache-2.0
// Time `fit_run` (hydrate_default) in the release WASM build and check it against GSAS-II's final Rwp.
// Usage: node tools/fit_bench.mjs   (after: wasm-pack build --target web --release --out-dir web/pkg)
// ra01_ch4 needs its local pattern and is skipped without it.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("../", import.meta.url);
const path = (p) => fileURLToPath(new URL(p, root));
const mod = await import(new URL("web/pkg/clavisxrd.js", root).href);
await mod.default({ module_or_path: readFileSync(path("web/pkg/clavisxrd_bg.wasm")) });

const BUDGET = { syn_si_ch4: 30, ra01_ch4: 120 };
const recipe = JSON.stringify(mod.list_recipes().find((r) => r.name === "hydrate_default"));
let bad = false;
for (const [name, budget] of Object.entries(BUDGET)) {
  const dir = `fixtures/golden/refine/${name}/`;
  const project = JSON.parse(readFileSync(path(`${dir}start.json`), "utf8"));
  const { path: data, weight_mode } = project.histogram.data;
  if (!existsSync(path(data))) {
    console.log(`${name}: skipped, ${data} not present`);
    continue;
  }
  const points = mod.parse_experimental(readFileSync(path(data), "utf8"));
  if (weight_mode === "poisson") points.sigma = null;
  project.histogram.data.points = points;
  const handle = mod.fit_create(JSON.stringify(project));
  let cycles = 0;
  const t0 = performance.now();
  const r = mod.fit_run(handle, recipe, (e) => {
    if (e.kind === "cycle") cycles += 1;
  });
  const s = (performance.now() - t0) / 1000;
  const gsas = JSON.parse(readFileSync(path(`${dir}final.json`), "utf8")).Rwp;
  const ok = s <= budget && r.converged && Math.abs(r.rwp - gsas) <= 0.3;
  bad ||= !ok;
  const theta = r.occupancy.cages.map((c) => `${c.cage} ${c.theta.toFixed(4)} ± ${c.sigma.toFixed(4)}`).join(", ");
  console.log(
    `${name}: ${s.toFixed(2)} s (budget ${budget} s), ${r.nobs} points, ${r.stages.length} stages, ${cycles} cycles, Rwp ${r.rwp.toFixed(4)} (GSAS-II ${gsas.toFixed(4)}), θ ${theta}  ${ok ? "PASS" : "FAIL"}`,
  );
}
if (bad) process.exit(1);
