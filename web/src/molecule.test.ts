// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import type { MolStructure } from "./engine";
import { between, catchUp, formula, frozenAfter, MOL_FRAME_BACKLOG, MOL_FRAME_MS, MOL_HISTORY, newEditor, optimizeFrameDue, redo, remember, undo } from "./molecule";

const mol = (elements: string[]): MolStructure => ({ elements, xyz: elements.map((_, i) => [i, 0, 0] as [number, number, number]), bonds: [] });

describe("molecule builder state", () => {
  it("paces optimization frames at a minimum interval", () => {
    expect(optimizeFrameDue(0, MOL_FRAME_MS - 1)).toBe(false);
    expect(optimizeFrameDue(0, MOL_FRAME_MS)).toBe(true);
    expect(optimizeFrameDue(100, 100 + MOL_FRAME_MS - 1)).toBe(false);
  });

  it("fills in frames between two geometries, ending on the second", () => {
    const a = mol(["C", "O"]);
    const b = { ...a, xyz: [[0, 0, 0], [2, 0, 0]] as [number, number, number][] };
    const f = between(a, b, 4);
    expect(f.map((s) => s.xyz[1][0])).toEqual([1.25, 1.5, 1.75, 2]);
    expect(f.at(-1)).toBe(b);
    expect(between(a, mol(["C", "O", "H"]), 4)).toEqual([mol(["C", "O", "H"])]);
  });

  it("drops the oldest frames so playback never lags a long run by more than the backlog", () => {
    const q = Array.from({ length: 400 }, (_, i) => i);
    catchUp(q);
    expect(q).toHaveLength(MOL_FRAME_BACKLOG);
    expect(q.at(-1)).toBe(399);
    const short = [1, 2, 3];
    catchUp(short);
    expect(short).toEqual([1, 2, 3]);
  });

  it("writes formulas in Hill order", () => {
    expect(formula(mol(["O", "C", "H", "H", "C", "H", "H", "H", "H"]))).toBe("C2H6O");
    expect(formula(mol(["Cl", "H"]))).toBe("ClH");
    expect(formula(mol(["O", "C", "O"]))).toBe("CO2");
    expect(formula(mol(["Xe"]))).toBe("Xe");
  });

  it("undoes and redoes, forgets the undone on a new change and keeps a hundred steps", () => {
    const e = newEditor(mol(["C"]), "one");
    remember(e);
    Object.assign(e, { structure: mol(["C", "O"]), frozen: [false, false], selection: [1] });
    expect(undo(e)).toBe(true);
    expect(e.structure.elements).toEqual(["C"]);
    expect(e.selection).toEqual([]);
    expect(redo(e)).toBe(true);
    expect(e.structure.elements).toEqual(["C", "O"]);
    expect(redo(e)).toBe(false);
    undo(e);
    remember(e);
    expect(e.future).toEqual([]);
    for (let k = 0; k < MOL_HISTORY + 20; k++) remember(e);
    expect(e.past).toHaveLength(MOL_HISTORY);
  });

  it("carries frozen flags through additions and deletions", () => {
    const before = { structure: mol(["C", "H", "O", "H"]), frozen: [true, false, false, true], title: "" };
    expect(frozenAfter(before, { op: "add_bonded", element: "H", to: 0, order: 1 }, mol(["C", "H", "O", "H", "H"]))).toEqual([true, false, false, true, false]);
    expect(frozenAfter(before, { op: "delete", atoms: [0, 2] }, mol(["H", "H"]))).toEqual([false, true]);
    expect(frozenAfter(before, { op: "remove_hydrogens" }, mol(["C", "O"]))).toEqual([true, false]);
    expect(frozenAfter(before, { op: "set_element", atom: 2, element: "S" }, mol(["C", "H", "S", "H"]))).toEqual(before.frozen);
  });
});
