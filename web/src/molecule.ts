// SPDX-License-Identifier: Apache-2.0
// The state of the molecule builder: the molecule, its selection and frozen atoms, and its history.
// No engine and no DOM here; the commands change it.
import type { ForceFieldName, Job, MolEdit, MolStructure } from "./engine";

export const KJ_PER_KCAL = 4.184;
/** The force fields of the builder, in the order the page offers them. */
export const FORCE_FIELDS: readonly ForceFieldName[] = ["uff", "mmff94", "mmff94s"];
/** How each force field is written for people. */
export const FORCE_FIELD_LABEL: Record<ForceFieldName, string> = { uff: "UFF", mmff94: "MMFF94", mmff94s: "MMFF94s" };
/** Steps of one optimization unless fewer are asked for. */
export const MOL_STEPS = 2000;
/** Minimum milliseconds between optimization redraws on the page. */
export const MOL_FRAME_MS = 48;
/** Guest-sized molecules keep animating at least this long when they converge. */
export const MOL_GUEST_WATCH_MS = 1500;
/** Atoms at or below this count get the minimum watch time. */
export const MOL_GUEST_ATOMS = 40;

/** Whether an optimization animation frame may be shown at `now` after `lastAt`. */
export function optimizeFrameDue(lastAt: number, now: number): boolean {
  return now - lastAt >= MOL_FRAME_MS;
}

/** Frames drawn per optimization slice of a guest-sized molecule: the slice's geometry and the ones leading to it. */
export const MOL_TWEEN = 4;

/** `k` geometries from `a` to `b`, the last one `b` itself; just `b` when the two are different molecules. */
export function between(a: MolStructure, b: MolStructure, k: number): MolStructure[] {
  if (k <= 1 || a.xyz.length !== b.xyz.length) return [b];
  const out: MolStructure[] = [];
  for (let i = 1; i < k; i++) {
    const f = i / k;
    out.push({ ...b, xyz: b.xyz.map((p, j) => p.map((v, c) => a.xyz[j][c] + (v - a.xyz[j][c]) * f) as [number, number, number]) });
  }
  out.push(b);
  return out;
}

/** Frames waiting to be shown at most; about 1.4 s of playback at MOL_FRAME_MS. */
export const MOL_FRAME_BACKLOG = 30;

/** Drops the oldest waiting frames, so a long run on a large molecule is shown in step with the worker. */
export function catchUp<T>(pending: T[]): void {
  if (pending.length > MOL_FRAME_BACKLOG) pending.splice(0, pending.length - MOL_FRAME_BACKLOG);
}

/** One animation frame; falls back when the host has no `requestAnimationFrame` (tests). */
export function nextMolFrame(cb: (now: number) => void): void {
  if (typeof requestAnimationFrame === "function") requestAnimationFrame(cb);
  else setTimeout(() => cb(performance.now()), 16);
}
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
  /** Energy (kcal/mol), in `forceField`, of the molecule as it is; null while an atom has a free valence or MMFF has no type for an atom. */
  energy: number | null;
  /** The force field of the energy and of every optimization. */
  forceField: ForceFieldName;
  /** The last optimization: its steps and whether it reached the minimum. */
  last: { steps: number; converged: boolean } | null;
  /** Atoms (0-based) of each MMFF term the last optimization estimated; empty for UFF and after any change. */
  estimated: number[][];
  /** Auto-optimize: every change starts an optimization. */
  auto: boolean;
  running: Job<unknown> | null;
  /** Energies (kcal/mol) shown during the current optimization, for the sparkline. */
  energyTrail: number[];
}

export function newEditor(structure: MolStructure, title = ""): MolEditor {
  return { structure, title, frozen: structure.elements.map(() => false), selection: [], past: [], future: [], energy: null, forceField: "uff", last: null, estimated: [], auto: false, running: null, energyTrail: [] };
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
