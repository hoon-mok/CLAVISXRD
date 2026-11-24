// SPDX-License-Identifier: Apache-2.0
// Time the trajectory worker in Node with the release WASM build: index, method A and cancel.
// Usage: node tools/traj_bench.mjs <project.gpx|json> <job.json> <run.trr> <topology.gro> [align.gro]
//   (after: wasm-pack build --target web --release --out-dir web/pkg)
// job.json: {phase: 0, options: {...}} for the worker's `uiso` job.
import { openAsBlob, readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "../web/node_modules/esbuild/lib/main.js";

const web = fileURLToPath(new URL("../web/", import.meta.url));
const out = await build({
  stdin: { contents: 'export { serve } from "./src/traj-worker.ts"; export { default as init, parse_gpx, project_to_json } from "./pkg/clavisxrd.js";', resolveDir: web },
  bundle: true,
  format: "esm",
  write: false,
  logLevel: "error",
});
const mod = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].contents).toString("base64")}`);
const { memory } = await mod.init({ module_or_path: readFileSync(new URL("../web/pkg/clavisxrd_bg.wasm", import.meta.url)) });

const [projectPath, jobPath, trr, topology, align] = process.argv.slice(2);
if (!topology) throw new Error("project, job, trajectory and topology are expected");
const project = projectPath.endsWith(".gpx") ? mod.project_to_json(mod.parse_gpx(readFileSync(projectPath)).project) : readFileSync(projectPath, "utf8");
const job = JSON.parse(readFileSync(jobPath, "utf8"));

// The worker reads one slice after another, so the largest is all the file data it holds.
let largest = 0;
const file = async (path) => {
  const blob = await openAsBlob(path);
  return {
    name: basename(path),
    size: blob.size,
    slice(a, b) {
      largest = Math.max(largest, b - a);
      return blob.slice(a, b);
    },
  };
};
const trajectory = await file(trr);
const replicate = { trajectory, topology: await file(topology), align: align && (await file(align)) };
const mb = (n) => (n / 2 ** 20).toFixed(1);

async function send(message, on) {
  let last;
  const handle = mod.serve((r) => {
    last = r;
    on?.(r, handle);
  });
  largest = 0;
  const t0 = performance.now();
  await handle({ ...message, id: 1 });
  const seconds = (performance.now() - t0) / 1000;
  if (!last.ok && !last.cancelled) throw new Error(last.error);
  return { last, seconds };
}

let failed = false;
const report = (what, ok) => {
  failed ||= !ok;
  console.log(`${ok ? "PASS" : "FAIL"} ${what}`);
};
const held = () => `largest read ${mb(largest)} MB, WASM memory ${mb(memory.buffer.byteLength)} MB`;

const ix = await send({ kind: "index", files: [trajectory] });
const { frames } = ix.last.value[0];
report(`index: ${frames.length} frames, ${mb(trajectory.size)} MB in ${ix.seconds.toFixed(2)} s (≤ 10), ${held()} (≤ 64)`, ix.seconds <= 10 && largest + memory.buffer.byteLength <= 64 * 2 ** 20);

const a = await send({ kind: "uiso", project, replicates: [replicate], ...job });
const { table } = a.last.value;
report(`method A: ${table.frames[0]} frames in ${a.seconds.toFixed(2)} s (≤ 120), ${held()} (file data ≤ 64)`, a.seconds <= 120 && largest <= 64 * 2 ** 20);
for (const r of table.rows) console.log(`  ${r.residue} ${r.site} ${r.cage} Uiso ${r.uiso.toFixed(5)}`);

let at = 0;
const c = await send({ kind: "uiso", project, replicates: [replicate], ...job }, (r, handle) => {
  if (!at && r.stage === "frames" && r.done > r.total / 4) {
    at = performance.now();
    handle({ kind: "cancel", id: 1 });
  }
});
const stopped = (performance.now() - at) / 1000;
report(`cancel: stopped after ${stopped.toFixed(3)} s (≤ 1)`, c.last.cancelled && stopped <= 1);
process.exitCode = failed ? 1 : 0;
