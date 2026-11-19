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

const gro = readFileSync(fileURLToPath(new URL("../fixtures/md/222_S1_inputH2O.gro", import.meta.url)), "utf8");
const info = mod.parse_md(gro);
if (info.atoms !== 1104 || info.dropped_virtual !== 368 || info.frames !== 1 || info.elements.O !== 368) throw new Error(`bad parse_md ${JSON.stringify(info)}`);
const md = mod.simulate_md(gro, 0, { ...base, two_theta_max: 40, wavelengths: [[1.540598, 1.0]] });
if (md.y.length !== md.two_theta.length || md.ticks.length === 0) throw new Error("bad simulate_md");
const noH = mod.simulate_md(gro, 0, { ...base, two_theta_max: 40, wavelengths: [[1.540598, 1.0]], include_h: false, uiso: 0.01 });
if (noH.y.every((v, i) => v === md.y[i])) throw new Error("include_h/uiso ignored");
let unknown = "";
try {
  mod.parse_md("t\n 1\n    1XXX    QQ1    1   0.100   0.200   0.300\n   1.0 1.0 1.0\n");
} catch (e) {
  unknown = String(e.message ?? e);
}
if (!unknown.includes("QQ1")) throw new Error(`unknown atom name not reported: ${unknown}`);
console.log(`OK md (${info.atoms} atoms, ${md.ticks.length} ticks)`);
