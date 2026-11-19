// SPDX-License-Identifier: Apache-2.0
// Load the wasm-pack `--target web` build in Node and exercise every export once.
// Usage: node tools/wasm_smoke.mjs   (after: wasm-pack build --target web --release --out-dir web/pkg)
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const pkg = new URL("../web/pkg/", import.meta.url);
const mod = await import(new URL("clavisxrd.js", pkg).href);
await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL("clavisxrd_bg.wasm", pkg))) });

const refs = mod.list_references();
const sim = mod.simulate("sII-THF", {
  wavelengths: [[1.540598, 1.0]],
  two_theta_min: 5,
  two_theta_max: 60,
  step: 0.02,
  lattice_scale: 1.0,
  zero_shift: 0.0,
});
if (sim.y.length !== sim.two_theta.length || sim.ticks.length === 0) throw new Error("bad simulation");
const base = { two_theta_min: 5, two_theta_max: 60, step: 0.02, lattice_scale: 1.0, zero_shift: 0.0 };
const doublet = mod.simulate("sI-CH4", { ...base, wavelengths: [[1.540598, 1.0], [1.544426, 0.5]] });
if (doublet.y.length !== doublet.two_theta.length) throw new Error("bad Kα1+Kα2 simulation");
for (const bad of [
  { ...base, wavelengths: [[0.05, 1.0]] },
  { ...base, wavelengths: [[1.540598, 1.0]], step: 1e-10 },
]) {
  let threw = false;
  try {
    mod.simulate("sI-CH4", bad);
  } catch {
    threw = true;
  }
  if (!threw) throw new Error(`simulate accepted ${JSON.stringify(bad)}`);
}
let rejected = false;
try {
  mod.parse_experimental("a b c");
} catch {
  rejected = true;
}
if (!rejected) throw new Error("parse_experimental accepted garbage");
const exp = mod.parse_experimental("10 5 1\n10.5 6 2\n");
if (exp.two_theta.length !== 2) throw new Error("bad experimental parse");
console.log(`version ${mod.version()}, ${sim.two_theta.length} points, ${sim.ticks.length} ticks`);
console.log(`OK ${refs.length} references`);
