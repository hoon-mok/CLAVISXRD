// SPDX-License-Identifier: Apache-2.0
// The state of the molecule builder: the molecule, its selection and frozen atoms, and its history.
// No engine and no DOM here; the commands change it.
import type { Job, MolEdit, MolStructure } from "./engine";

export const KJ_PER_KCAL = 4.184;
/** Steps of one optimization unless fewer are asked for. */
export const MOL_STEPS = 2000;
/** Steps of undo the builder keeps. */
export const MOL_HISTORY = 100;

export interface MolSnapshot {
  structure: MolStructure;
  /** One flag per atom; frozen atoms keep their place in an optimization. */
  frozen: boolean[];
  title: string;
}

export interface MolEditor extends MolSnapshot {
  /** Picked atoms, in the order they were picked. */
  selection: number[];
  past: MolSnapshot[];
  future: MolSnapshot[];
  /** UFF energy (kcal/mol) of the molecule as it is; null while an atom has a free valence. */
  energy: number | null;
  /** The last optimization: its steps and whether it reached the minimum. */
  last: { steps: number; converged: boolean } | null;
  /** Auto-optimize: every change starts an optimization. */
  auto: boolean;
  running: Job<unknown> | null;
}

export function newEditor(structure: MolStructure, title = ""): MolEditor {
  return { structure, title, frozen: structure.elements.map(() => false), selection: [], past: [], future: [], energy: null, last: null, auto: false, running: null };
}

const snapshot = (e: MolEditor): MolSnapshot => ({ structure: e.structure, frozen: e.frozen, title: e.title });

/** Keep the molecule as it is now for undo; a new change forgets what was undone. */
export function remember(e: MolEditor) {
  e.past.push(snapshot(e));
  if (e.past.length > MOL_HISTORY) e.past.shift();
  e.future = [];
}

/** A new molecule takes over the history of the one it replaces, which undo then brings back. */
export function carry(from: MolEditor, to: MolEditor) {
  to.past = [...from.past, snapshot(from)].slice(-MOL_HISTORY);
}

function step(e: MolEditor, from: MolSnapshot[], to: MolSnapshot[]): boolean {
  const s = from.pop();
  if (!s) return false;
  to.push(snapshot(e));
  Object.assign(e, s);
  e.selection = e.selection.filter((i) => i < s.structure.elements.length);
  e.last = null;
  return true;
}
export const undo = (e: MolEditor) => step(e, e.past, e.future);
export const redo = (e: MolEditor) => step(e, e.future, e.past);

/** The frozen flags after an edit: added atoms are free, removed atoms take their flags along. */
export function frozenAfter(before: MolSnapshot, edit: MolEdit, after: MolStructure): boolean[] {
  const kept =
    edit.op === "delete" ? before.frozen.filter((_, i) => !edit.atoms.includes(i)) : edit.op === "remove_hydrogens" ? before.frozen.filter((_, i) => before.structure.elements[i] !== "H") : before.frozen;
  return after.elements.map((_, i) => kept[i] ?? false);
}

/** Hill order: C, then H, then the others by symbol; without carbon all by symbol. */
export function formula(s: MolStructure): string {
  const count = new Map<string, number>();
  for (const el of s.elements) count.set(el, (count.get(el) ?? 0) + 1);
  const first = count.has("C") ? ["C", "H"].filter((x) => count.has(x)) : [];
  const rest = [...count.keys()].filter((x) => !first.includes(x)).sort();
  return [...first, ...rest].map((x) => (count.get(x)! > 1 ? `${x}${count.get(x)}` : x)).join("");
}
