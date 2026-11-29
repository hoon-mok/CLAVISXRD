// SPDX-License-Identifier: Apache-2.0
// The worker protocol with the built WASM, on a synthetic TRR: sI methane whose carbons oscillate.
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import init from "../pkg/clavisxrd.js";
import gro from "../../fixtures/md/sI_CH4_222.gro?raw";
import start from "../../fixtures/golden/refine/syn_si_ch4/start.json?raw";
import type { MdPose } from "./engine";
import { serve, type FrameRef, type TrajIndex, type TrajJob, type TrajMessage, type TrajReply } from "./traj-worker";

const AMPLITUDE = 0.02; // nm, so Uiso = 0.2²/2 Å²
const FRAMES = 24;

/** A TRR of `n` frames in which `shift` moves the atoms of the .gro. */
function trr(n: number, shift: (line: string, frame: number) => number[]): Uint8Array {
  const lines = gro.split("\n");
  const atoms = Number(lines[1]);
  const box = lines[2 + atoms].trim().split(/\s+/).map(Number);
  const frame = 84 + 36 + 12 * atoms;
  const out = new DataView(new ArrayBuffer(n * frame));
  for (let k = 0; k < n; k++) {
    let at = k * frame;
    const int = (v: number) => (out.setInt32(at, v), (at += 4));
    const real = (v: number) => (out.setFloat32(at, v), (at += 4));
    [1993, 13, 12].forEach(int);
    for (const c of "GMX_trn_file") out.setUint8(at++, c.charCodeAt(0));
    [0, 0, 36, 0, 0, 0, 0, 12 * atoms, 0, 0, atoms, k, 0].forEach(int);
    real(k);
    real(0);
    [box[0], 0, 0, 0, box[1], 0, 0, 0, box[2]].forEach(real);
    for (let a = 0; a < atoms; a++) {
      const line = lines[2 + a];
      const d = shift(line, k);
      for (let c = 0; c < 3; c++) real(Number(line.slice(20 + 8 * c, 28 + 8 * c)) + d[c]);
    }
  }
  return new Uint8Array(out.buffer);
}

const oscillate = (line: string, k: number) => {
  if (!line.slice(5, 10).includes("CH4")) return [0, 0, 0];
  return [0, 1, 2].map((c) => AMPLITUDE * Math.sin(2 * Math.PI * (k / 8 + c / 3 + Number(line.slice(0, 5)) / 7)));
};

const file = (name: string, data: Uint8Array | string) => new File([data as BlobPart], name);
const topology = file("box.gro", gro);
const trajectory = file("run.trr", trr(FRAMES, oscillate));
const replicate = { trajectory, topology };

/** Send one job and collect what the worker posts. */
async function send(job: TrajJob, on?: (r: TrajReply, handle: (m: TrajMessage) => Promise<void>) => void) {
  const posted: TrajReply[] = [];
  const handle = serve((r) => {
    posted.push(r);
    on?.(r, handle);
  });
  await handle({ ...job, id: 7 });
  const last = posted[posted.length - 1];
  if (!("ok" in last)) throw new Error("no reply");
  return { last, posted };
}

async function value<T>(job: TrajJob): Promise<T> {
  const { last } = await send(job);
  if (!last.ok) throw new Error(last.error);
  return last.value as T;
}

type Table = { rows: { site: string; uiso: number; molecules: number }[]; frames: number[] };
const uiso = (replicates = [replicate]): TrajJob => ({ kind: "uiso", project: start, phase: 0, replicates });

beforeAll(async () => {
  await init({ module_or_path: readFileSync(new URL("../pkg/clavisxrd_bg.wasm", import.meta.url)) });
});

describe("trajectory worker", () => {
  it("indexes several files and decodes chosen frames", async () => {
    const indices = await value<TrajIndex[]>({ kind: "index", files: [trajectory, topology] });
    expect(indices.map((i) => i.frames.length)).toEqual([FRAMES, 1]);
    const chosen: FrameRef[] = [indices[0].frames[3], indices[0].frames[20]];
    expect(chosen.map((f) => f.time)).toEqual([3, 20]);
    const frames = await value<{ time: number; x: Float32Array; cell: number[][] }[]>({ kind: "frames", file: trajectory, frames: chosen });
    expect(frames.map((f) => f.time)).toEqual([3, 20]);
    const lines = gro.split("\n");
    expect(frames[0].x).toHaveLength(3 * Number(lines[1]));
    expect(frames[0].x[0]).toBeCloseTo(Number(lines[2].slice(20, 28)), 6);
  });

  it("reduces replicates to a Uiso table and holds it in a project", async () => {
    const one = await value<{ table: Table }>(uiso());
    const want = (10 * AMPLITUDE) ** 2 / 2;
    expect(one.table.rows.map((r) => r.site).sort()).toEqual(["LMC", "SMC"]);
    for (const r of one.table.rows) expect(Math.abs(r.uiso / want - 1)).toBeLessThan(0.02);
    const two = await value<{ table: Table }>(uiso([replicate, { ...replicate, trajectory: file("b.trr", trr(16, oscillate)) }]));
    expect(two.table.frames).toEqual([FRAMES, 16]);
    const held = await value<{ project: { phases: { atoms: { label: string; uiso: number }[] }[] }; applied: { sites: string[] } }>({
      kind: "apply",
      project: start,
      table: one.table,
    });
    expect(held.applied.sites.sort()).toEqual(["LMC", "SMC"]);
    const row = one.table.rows.find((r) => r.site === "LMC");
    expect(held.project.phases[0].atoms.find((a) => a.label === "LMC")?.uiso).toBe(row?.uiso);
  });

  it("averages a whole box, and the guests on their host", async () => {
    const request = {
      wavelengths: [[1.540598, 1]], two_theta_min: 5, two_theta_max: 30, step: 0.02, lattice_scale: 1, zero_shift: 0,
    };
    const box = await value<{ average: { y: number[]; frames: number } }>({
      kind: "average", phase: 0, options: { request, stride: 8 }, replicates: [replicate],
    });
    expect(box.average.frames).toBe(FRAMES / 8);
    expect(Math.max(...box.average.y)).toBeGreaterThan(0);
    const host = await value<{ average: { factors: { frames: number; f2: number[] }; warnings: string[] } }>({
      kind: "average", project: start, phase: 0, replicates: [replicate],
    });
    expect(host.average.factors.frames).toBe(FRAMES);
    expect(host.average.factors.f2.every((f) => f >= 0)).toBe(true);
  });

  it("gives the typical pose of each guest in its cage", async () => {
    const r = await value<{ poses: MdPose[]; cuts: string[] }>({ kind: "pose", project: start, phase: 0, replicates: [replicate] });
    expect(r.poses.map((p) => p.cage).sort()).toEqual(["LC", "SC"]);
    for (const p of r.poses) {
      expect(p.n).toBeGreaterThan(0);
      expect(Math.hypot(...p.pose.offset)).toBeLessThan(0.3);
      expect(p.spread).toBeLessThan(0.3);
    }
    const none = await send({ kind: "pose", project: start, phase: 0, guests: ["XYZ"], replicates: [replicate] });
    expect(none.last).toMatchObject({ ok: false, cancelled: false });
    expect("error" in none.last && none.last.error).toContain("XYZ");
  });

  it("posts progress and stops within a second when cancelled", async () => {
    const long = { ...replicate, trajectory: file("long.trr", trr(1200, oscillate)) };
    let at = 0;
    const { last, posted } = await send(uiso([long]), (r, handle) => {
      if ("stage" in r && r.stage === "frames" && at === 0) {
        at = performance.now();
        void handle({ kind: "cancel", id: 7 });
      }
    });
    expect(last).toMatchObject({ ok: false, cancelled: true });
    expect(performance.now() - at).toBeLessThan(1000);
    expect(posted.filter((r) => "stage" in r).every((r) => "total" in r && r.done <= r.total)).toBe(true);
    expect((await send(uiso())).last.ok).toBe(true);
  });

  it("reports errors with their file", async () => {
    const bad = async (job: TrajJob) => {
      const { last } = await send(job);
      return last.ok ? "" : last.error;
    };
    expect(await bad({ kind: "index", files: [file("a.dcd", "x")] })).toContain("a.dcd");
    expect(await bad({ kind: "index", files: [file("a.trr", new Uint8Array(300))] })).not.toBe("");
    const cut = file("cut.trr", trr(4, oscillate).slice(0, -100));
    const kept = await value<{ table: Table; cuts: string[] }>(uiso([{ ...replicate, trajectory: cut }]));
    expect(kept.table.frames).toEqual([3]);
    expect(kept.cuts[0]).toContain("cut.trr");
  });
});
