// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import type { MolStructure } from "./engine";
import { arcball, centre, IDENTITY, measure, mul, pick, project, unproject, type View3 } from "./mol3d";

const water: MolStructure = {
  elements: ["O", "H", "H"],
  xyz: [
    [0, 0, 0],
    [0.9572, 0, 0],
    [-0.24, 0.9266, 0],
  ],
  bonds: [
    { a: 0, b: 1, order: 1 },
    { a: 0, b: 2, order: 1 },
  ],
};
const view = (rot = IDENTITY): View3 => ({ rot, zoom: 50, pan: [0, 0] });

describe("molecule picture", () => {
  it("projects a known point and takes it back", () => {
    const c = centre(water);
    const p = project([1, 2, 3], [0, 0, 0], view(), 400, 300);
    expect(p).toEqual([250, 50, 3]);
    const q = project(water.xyz[1], c, { ...view(), pan: [10, -5] }, 400, 300);
    const back = unproject(q[0], q[1], q[2], c, { ...view(), pan: [10, -5] }, 400, 300);
    back.forEach((x, k) => expect(x).toBeCloseTo(water.xyz[1][k], 12));
  });

  it("turns without changing distances, and the identity for no drag", () => {
    expect(arcball([200, 150], [200, 150], 400, 300)).toEqual(IDENTITY);
    const r = mul(arcball([200, 150], [260, 120], 400, 300), arcball([100, 100], [150, 200], 400, 300));
    const v = view(r);
    const c = centre(water);
    const a = project(water.xyz[0], c, v, 400, 300);
    const b = project(water.xyz[1], c, v, 400, 300);
    expect(Math.hypot(a[0] - b[0], a[1] - b[1], (a[2] - b[2]) * v.zoom) / v.zoom).toBeCloseTo(0.9572, 10);
    const rrt = mul(r, [r[0], r[3], r[6], r[1], r[4], r[7], r[2], r[5], r[8]]);
    rrt.forEach((x, k) => expect(x).toBeCloseTo(IDENTITY[k], 12));
  });

  it("picks the nearest atom, then a bond by its middle, else nothing", () => {
    const c = centre(water);
    const v = view();
    const o = project(water.xyz[0], c, v, 400, 300);
    expect(pick(water, v, 400, 300, o[0] + 3, o[1] - 2)).toEqual({ atom: 0 });
    const h = project(water.xyz[1], c, v, 400, 300);
    expect(pick(water, v, 400, 300, (o[0] + h[0]) / 2, (o[1] + h[1]) / 2 + 3)).toEqual({ bond: 0 });
    expect(pick(water, v, 400, 300, 5, 5)).toBeNull();
    // The nearer of two atoms on one line of sight.
    const stacked: MolStructure = { elements: ["C", "C"], xyz: [[0, 0, -1], [0, 0, 1]], bonds: [] };
    const s = project(stacked.xyz[0], centre(stacked), v, 400, 300);
    expect(pick(stacked, v, 400, 300, s[0], s[1])).toEqual({ atom: 1 });
  });

  it("measures a distance, an angle and a dihedral", () => {
    expect(measure(water, [0, 1])).toBeCloseTo(0.9572, 10);
    expect(measure(water, [1, 0, 2])).toBeCloseTo(104.52, 1);
    const chain: MolStructure = { elements: ["C", "C", "C", "C"], xyz: [[1, 0, 0], [0, 0, 0], [0, 1, 0], [-1, 1, 0]], bonds: [] };
    expect(Math.abs(measure(chain, [0, 1, 2, 3])!)).toBeCloseTo(180, 9);
    const gauche: MolStructure = { ...chain, xyz: [[1, 0, 0], [0, 0, 0], [0, 1, 0], [0, 1, 1]] };
    expect(Math.abs(measure(gauche, [0, 1, 2, 3])!)).toBeCloseTo(90, 9);
    expect(measure(water, [0])).toBeNull();
  });
});
