// SPDX-License-Identifier: Apache-2.0
// Time `integrate_image` on a 2880 x 2880 float image in the release WASM build.
// Usage: node tools/image_bench.mjs   (after: wasm-pack build --target web --release --out-dir web/pkg)
import { readFileSync } from "node:fs";

const root = new URL("../", import.meta.url);
const mod = await import(new URL("web/pkg/clavisxrd.js", root).href);
const wasm = await mod.default({ module_or_path: readFileSync(new URL("web/pkg/clavisxrd_bg.wasm", root)) });

const BUDGET_S = 15;
const BUDGET_MB = 300;
const N = 2880;
const HEAD = 256;
const tif = new Uint8Array(HEAD + 4 * N * N);
const view = new DataView(tif.buffer);
const tags = [[256, N], [257, N], [258, 32], [259, 1], [273, HEAD], [278, N], [339, 3]];
tif.set([0x49, 0x49, 42, 0, 8, 0, 0, 0]);
view.setUint16(8, tags.length, true);
tags.forEach(([tag, value], i) => {
  const at = 10 + 12 * i;
  view.setUint16(at, tag, true);
  view.setUint16(at + 2, 4, true);
  view.setUint32(at + 4, 1, true);
  view.setUint32(at + 8, value, true);
});
for (let i = 0; i < N * N; i++) {
  const r = Math.hypot((i % N) - 1436, Math.floor(i / N) - 2209);
  view.setFloat32(HEAD + 4 * i, Math.round(60 + 900 * Math.exp(-(((r % 180) - 90) ** 2) / 12)), true);
}
const controls = {
  pixelSize: [78.125, 78.125], distance: 401.16, center: [112.169, 172.59], tilt: 0.063, rotation: -65.17,
  PolaVal: [0.981, false], IOtth: [3, 27], LRazimuth: [0, 360], outChannels: 10000, outAzimuths: 1,
};

const t0 = performance.now();
const r = mod.integrate_image(tif, undefined, JSON.stringify(controls));
const s = (performance.now() - t0) / 1000;
const mb = (tif.byteLength + wasm.memory.buffer.byteLength) / 1e6;
const ok = s <= BUDGET_S && mb <= BUDGET_MB && r.pixels_used > 7e6 && r.two_theta.length === 10000;
console.log(
  `image ${N} x ${N}: ${s.toFixed(2)} s (budget ${BUDGET_S} s), file + wasm memory ${mb.toFixed(0)} MB (budget ${BUDGET_MB} MB), ${r.pixels_used} pixels used  ${ok ? "PASS" : "FAIL"}`,
);
if (!ok) process.exit(1);
