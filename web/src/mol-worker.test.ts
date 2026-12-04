// SPDX-License-Identifier: Apache-2.0
// The molecule worker's protocol with the built WASM: optimization in slices, a stop between
// slices, SMILES, and errors.
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, describe, expect, it } from "vitest";
import init, { mol_embed_smiles, mol_energy, mol_from_smiles, mol_optimize } from "../pkg/clavisxrd.js";
import type { MolStructure, OptimizeResult } from "./engine";
import { serve, SLICE, type MolMessage, type MolReply } from "./mol-worker";

let ethanol: MolStructure;
let stretched: MolStructure;

beforeAll(async () => {
  await init({ module_or_path: readFileSync(new URL("../pkg/clavisxrd_bg.wasm", import.meta.url)) });
  ethanol = (mol_from_smiles("CCO") as OptimizeResult).structure;
  stretched = { ...ethanol, xyz: ethanol.xyz.map((p) => p.map((v) => v * 1.1) as [number, number, number]) };
});

async function send(message: MolMessage, on?: (r: MolReply, handle: (m: MolMessage) => Promise<void>) => void) {
  const posted: MolReply[] = [];
  const handle = serve((r) => {
    posted.push(r);
    on?.(r, handle);
  });
  await handle(message);
  return { last: posted[posted.length - 1], posted };
}

describe("molecule worker", () => {
  it("optimizes in slices, each going on from the last, to the minimum of one whole run", async () => {
    const { last, posted } = await send({ kind: "optimize", id: 1, structure: stretched });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    const events = posted.flatMap((r) => ("event" in r ? [r.event] : []));
    expect(events.length).toBeGreaterThan(0);
    expect(events.every((e) => e.steps === SLICE)).toBe(true);
    expect(events.map((e) => e.total)).toEqual(events.map((_, k) => SLICE * (k + 1)));
    const energies = [mol_energy(stretched), ...events.map((e) => e.energy), last.value.energy];
    expect(energies).toEqual([...energies].sort((a, b) => b - a));
    expect(last.value.converged).toBe(true);
    const whole = mol_optimize(stretched, { max_steps: 2000 }) as OptimizeResult;
    expect(last.value.energy).toBeCloseTo(whole.energy, 5);
  });

  it("keeps the descent's memory across slices: THF from its raw embedding takes the steps of one run", async () => {
    const thf = (mol_embed_smiles("C1CCOC1") as OptimizeResult).structure;
    const whole = mol_optimize(thf, { max_steps: 2000 }) as OptimizeResult;
    const { last, posted } = await send({ kind: "optimize", id: 10, structure: thf });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(posted.filter((r) => "event" in r).length).toBeGreaterThan(10);
    expect(last.value.converged).toBe(true);
    expect(last.value.total).toBe(whole.steps);
    expect(last.value.energy).toBe(whole.energy);
  });

  it("stops between two slices when cancelled and returns where it got to", async () => {
    let seen = 0;
    const { last, posted } = await send({ kind: "optimize", id: 2, structure: stretched }, (r, handle) => {
      if ("event" in r && ++seen === 1) void handle({ kind: "cancel", id: 2 });
    });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.cancelled).toBe(true);
    expect(last.value.converged).toBe(false);
    expect(last.value.total).toBe(SLICE);
    expect(posted.filter((r) => "event" in r).length).toBe(1);
  });

  it("still stops an optimization after a SMILES job came in between its slices", async () => {
    let seen = 0;
    const { posted } = await send({ kind: "optimize", id: 8, structure: stretched }, (r, handle) => {
      if ("event" in r && ++seen === 1) void handle({ kind: "smiles", id: 9, smiles: "CO" }).then(() => handle({ kind: "cancel", id: 8 }));
    });
    const mine = posted.filter((r) => r.id === 8 && "ok" in r).at(-1);
    if (!mine || !("ok" in mine) || !mine.ok) throw new Error(JSON.stringify(mine).slice(0, 300));
    expect(mine.value.cancelled).toBe(true);
    expect(posted.some((r) => r.id === 9 && "ok" in r && r.ok)).toBe(true);
  });

  it("keeps to a smaller budget and frozen atoms", async () => {
    const frozen = ethanol.elements.map((_, i) => i === 0);
    const { last } = await send({ kind: "optimize", id: 3, structure: stretched, options: { max_steps: 30, frozen } });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value.total).toBe(30);
    expect(last.value.structure.xyz[0]).toEqual(stretched.xyz[0]);
  });

  it("embeds SMILES without minimizing so a later optimize can run", async () => {
    const { last } = await send({ kind: "smiles", id: 10, smiles: "CCO" });
    if (!("ok" in last) || !last.ok) throw new Error(JSON.stringify(last).slice(0, 300));
    expect(last.value).toMatchObject({ converged: false, steps: 0, total: 0 });
    const minimized = mol_from_smiles("CCO") as OptimizeResult;
    expect(last.value.energy).toBeGreaterThan(minimized.energy - 1e-6);
  });

  it("builds from SMILES and reports errors, then takes the next job", async () => {
    const { last } = await send({ kind: "smiles", id: 4, smiles: "c1ccccc1" });
    expect(last).toMatchObject({ ok: true, value: { converged: false, steps: 0 } });
    const bad = await send({ kind: "smiles", id: 5, smiles: "C1CC" });
    expect(bad.last).toMatchObject({ ok: false, cancelled: false });
    expect("error" in bad.last && bad.last.error).toContain("ring 1");
    const open = await send({ kind: "optimize", id: 6, structure: { elements: ["C"], xyz: [[0, 0, 0]], bonds: [] } });
    expect("error" in open.last && open.last.error).toContain("add hydrogens");
    expect((await send({ kind: "optimize", id: 7, structure: ethanol })).last).toMatchObject({ ok: true });
  });
});
