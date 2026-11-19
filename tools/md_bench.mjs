// SPDX-License-Identifier: Apache-2.0
// Time `simulate_md` in the release WASM build for MD boxes of several sizes.
// Usage: node tools/md_bench.mjs [large.gro]   (after: wasm-pack build --target web --release --out-dir web/pkg)
// The optional argument is a large stress box, e.g. ClavisCage's tests/fixtures/crystals/444_S1.gro.
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const pkg = new URL("../web/pkg/", import.meta.url);
const mod = await import(new URL("clavisxrd.js", pkg).href);
await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL("clavisxrd_bg.wasm", pkg))) });

const md = (n) => fileURLToPath(new URL(`../fixtures/md/${n}`, import.meta.url));
const inputs = [
  ["sI_222", md("sI_222.gro")],
  ["sI_CH4_222", md("sI_CH4_222.gro")],
  ["sH_222", md("sH_222.gro")],
  ["sII_222", md("sII_222.gro")],
  ...(process.argv[2] ? [["large", process.argv[2]]] : []),
];

const req = (hi, scale) => ({
  wavelengths: [[1.540598, 1.0]],
  two_theta_min: 5,
  two_theta_max: hi,
  step: 0.02,
  lattice_scale: scale,
  zero_shift: 0,
});

console.log("case        atoms  2θmax  first(ms)  slider step median(ms)  ticks  result");
for (const [name, path] of inputs) {
  if (!existsSync(path)) {
    console.log(`${name.padEnd(11)} missing ${path}`);
    continue;
  }
  const text = readFileSync(path, "utf8");
  const info = mod.parse_md(text);
  for (const hi of [60, 80]) {
    let t0 = performance.now();
    let out;
    try {
      out = mod.simulate_md(text, 0, req(hi, 1.0));
    } catch (e) {
      console.log(`${name.padEnd(11)} ${String(info.atoms).padStart(6)} ${String(hi).padStart(5)}  refused: ${e.message ?? e}`);
      continue;
    }
    const first = performance.now() - t0;
    const steps = [];
    for (let i = 1; i <= 10; i++) {
      t0 = performance.now();
      mod.simulate_md(text, 0, req(hi, 1.0 + 0.001 * i));
      steps.push(performance.now() - t0);
    }
    steps.sort((a, b) => a - b);
    const med = (steps[4] + steps[5]) / 2;
    console.log(
      `${name.padEnd(11)} ${String(info.atoms).padStart(6)} ${String(hi).padStart(5)} ${first.toFixed(0).padStart(10)} ${med.toFixed(0).padStart(24)} ${String(out.ticks.length).padStart(6)}  ok`,
    );
  }
}
