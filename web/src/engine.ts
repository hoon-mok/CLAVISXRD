// SPDX-License-Identifier: Apache-2.0
// What the commands need from the engine. The page uses `engine-wasm.ts`; tests use fakes.
import type { Recipe } from "./params";
import type { MdRequest, SimRequest } from "./physics";
import type { Project } from "./project";
import type { TrajJob } from "./traj-worker";

export interface RefInfo {
  id: string;
  label: string;
  cell: number[];
}
export interface Tick {
  hkl: number[];
  two_theta: number;
  d: number;
  i: number;
}
/** `two_theta` is in µs for time-of-flight patterns. */
export interface SimResult {
  two_theta: number[];
  y: number[];
  ticks: Tick[];
  warnings?: string[];
}
export interface ExpData {
  two_theta: number[];
  intensity: number[];
  sigma: number[] | null;
}
export interface SiteInfo {
  label: string;
  species: string;
  xyz: [number, number, number];
  occ: number;
  uiso: number;
  uij: number[] | null;
  mult: number;
}
export interface StructureInfo {
  handle: number;
  block: string;
  cell: number[];
  space_group: string | null;
  laue: string | null;
  atoms: SiteInfo[];
  warnings: string[];
}
export interface MdInfo {
  frames: number;
  atoms: number;
  elements: Record<string, number>;
  cell: number[];
  dropped_virtual: number;
}
export interface ImageInfo {
  width: number;
  height: number;
  description?: string | null;
  min: number;
  max: number;
  sum: number;
}
export interface Integrated {
  two_theta: number[];
  patterns: { azimuth: [number, number]; intensity: number[]; sigma: number[] }[];
  pixels_used: number;
}
export interface StageRow {
  stage: string;
  blocks: string[];
  vary: string[];
  rwp: number;
  gof: number;
  chisq: number;
  cycles: number;
  converged: boolean;
  aborted: boolean;
  no_effect: string[];
  singular: string[];
  /** Factors and Rwp of the cell scan before the stage. */
  scan?: { phase: string; best: number; factors: number[]; rwp: number[] }[];
}
export interface Curves {
  two_theta: number[];
  y_obs: number[];
  y_calc: number[];
  y_bkg: number[];
  diff: number[];
}
export interface FitResult {
  project: Project;
  parameters: { name: string; value: number; sigma: number; refined: boolean }[];
  rwp: number;
  rp: number;
  gof: number;
  chisq: number;
  nobs: number;
  converged: boolean;
  cancelled: boolean;
  warnings: string[];
  stages: StageRow[];
  occupancy: {
    cages: { phase: string; cage: string; theta: number; sigma: number | null; population: number; cages_per_cell: number }[];
    hydration: { phase: string; number: number; sigma: number | null; waters_per_cell: number; guests_per_cell: number }[];
    warnings: string[];
  };
  weight_fractions: { phase: string; fraction: number; sigma: number | null }[];
  curves: Curves;
  ticks: { phase: string; ticks: { hkl: number[]; two_theta: number; d: number; mult: number }[] }[];
}
export type FitEvent =
  | { kind: "cycle"; stage: string; cycle: number; rwp: number; gof: number }
  | { kind: "scan"; phase: string; factor: number; rwp: number }
  | { kind: "stage"; stage: string; rwp: number; gof: number; cycles: number; converged: boolean }
  /** The curves after a stage, for the plot. */
  | { kind: "curves"; result: FitResult };

export interface UisoRow {
  site: string;
  cage: string;
  residue: string;
  element: string;
  uiso: number;
  uij: number[];
  biso: number;
  n: number;
  molecules: number;
  replicates: (number | null)[];
  mapped: boolean;
}
export interface UisoTable {
  space_group: string;
  cell: number[];
  md_cell: number[];
  rows: UisoRow[];
  frames: number[];
  site_moves: number[];
  cage_changes: number[];
  warnings: string[];
  notes: string[];
}
export interface HostAverage {
  factors: { phase: number; hkl: number[][]; f2: number[]; diffuse: number[]; frames: number; poses: number; warnings: string[] };
  pattern: { x: number[]; ycalc: number[]; ybkg: number[]; yobs: number[]; rwp: number } | null;
  warnings: string[];
}

export interface Progress {
  stage: string;
  replicate: number;
  done: number;
  total: number;
}
/** Work in another thread that can be stopped. */
export interface Job<T> {
  done: Promise<T>;
  cancel(): void;
}

export interface Engine {
  version: string;
  references(): RefInfo[];
  referenceCif(id: string): Promise<string>;
  simulateReference(id: string, req: SimRequest): SimResult;
  parseStructure(cif: string, block?: string): StructureInfo;
  simulateStructure(handle: number, req: object): SimResult;
  parseExperimental(text: string): ExpData;
  recipes(): Recipe[];
  parseImage(data: Uint8Array): ImageInfo;
  parseImctrl(text: string): Record<string, unknown>;
  integrateImage(tif: Uint8Array, mask: Uint8Array | undefined, controls: string): Integrated;
  parseGpx(data: Uint8Array, histogram?: string): { project: Project; histograms: string[]; warnings: string[] };
  /** Read, check and write again in the engine's own form. */
  normalize(json: string): Project;
  /** The project with guests and/or water as pseudo atoms. */
  toPseudo(json: string, which: "guests" | "water" | "both"): Project;
  exportCif(json: string, phase: number): string;
  exportCsv(json: string): string;
  exportBundle(json: string): Uint8Array;
  loadMd(text: string): Promise<MdInfo>;
  simulateMd(frame: number, req: MdRequest): Promise<SimResult>;
  fit(projectJson: string, recipe: Recipe, on: (e: FitEvent) => void): Job<FitResult>;
  trajectory(job: TrajJob, on: (p: Progress) => void): Job<unknown>;
}

export class Cancelled extends Error {
  constructor() {
    super("cancelled");
  }
}
