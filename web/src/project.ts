// SPDX-License-Identifier: Apache-2.0
// The project in work (`clavisxrd.project/v1`, src/refine/model.rs) and its history.
import type { Molecule } from "./engine";

export interface Points {
  two_theta: number[];
  intensity: number[];
  sigma?: number[] | null;
}
export interface TofParams {
  fltPath: number;
  "2-theta": number;
  difC: number;
  [key: string]: number;
}
export interface Instrument {
  type: string;
  tof?: TofParams;
  lam?: number;
  lam2?: number;
  i2_i1?: number;
  [key: string]: number | string | TofParams | undefined;
}
export interface Histogram {
  data: { path?: string; points?: Points; [key: string]: unknown };
  limits: [number, number];
  scale: number;
  instrument: Instrument;
  geometry: "Bragg-Brentano" | "Debye-Scherrer";
  gonio_radius: number;
  displacement: Record<string, number>;
  absorption: Record<string, number>;
  background: { type: string; coeffs: number[]; peaks?: BackgroundPeak[] };
  /** Where U, V, W, X and Y come from: an instrument file, or this sample itself (no calibration). */
  profile_source?: ProfileSource;
  /** What the instrument profile was calibrated on, and when. */
  calibration?: string;
}
export type ProfileSource = "instrument" | "sample-derived" | "standard";
/** A broad peak of the background: position (°), integrated intensity, Gaussian variance (centideg²), Lorentzian width (centideg). */
export interface BackgroundPeak {
  pos: number;
  int: number;
  sig: number;
  gam: number;
}
/** A range a refined value has to stay in, and the level above which the result warns. */
export interface Limit {
  min?: number;
  max?: number;
  warn?: number;
}
/** Limits of the checked routines (src/refine/model.rs `Limits`); absent means the defaults. */
export interface Limits {
  guest_uiso?: Limit;
  host_o_uiso?: Limit;
  host_h_uiso?: Limit;
  microstrain?: Limit;
  size?: Limit;
  host_shift_max?: number;
  guest_shift_max?: number;
  params?: Record<string, Limit>;
}
/** The defaults of `Limits`, as the engine applies them. */
export const DEFAULT_LIMITS = {
  guest_uiso: { min: 0, max: 0.2, warn: 0.15 },
  host_o_uiso: { min: 0, max: 1, warn: 0.1 },
  host_h_uiso: {},
  microstrain: { min: 0, max: 30000, warn: 10000 },
  size: { min: 0.0101, max: 9.99 },
  host_shift_max: 0.5,
  guest_shift_max: 1,
} satisfies Limits;
export interface Atom {
  label: string;
  type: string;
  xyz: [number, number, number];
  occ: number;
  mult: number;
  adp: "I" | "A";
  uiso?: number;
  uij?: number[];
}
export interface Phase {
  name: string;
  space_group: string;
  cell: [number, number, number, number, number, number];
  framework?: string;
  scale: number;
  size: { model: string; value: number; mix: number };
  mustrain: { model: string; value: number; mix: number };
  atoms: Atom[];
  bodies?: unknown[];
}
export interface Constraint {
  kind: string;
  vars: string[];
  mults: number[];
  total?: number | null;
}
export interface CageGroup {
  phase: string;
  cage: string;
  /** The molecule of a placed guest; two guests may share a cage. */
  guest?: string | null;
  atoms: string[];
  cages_per_cell: number;
  /** The guests of the cage fill it: Σθ = 1. */
  full?: boolean;
}
export interface RefinedValue {
  name: string;
  value: number;
  sigma: number;
}
export interface LastFit {
  rwp: number;
  gof?: number | null;
  chisq?: number | null;
  nobs?: number | null;
  converged: boolean;
  parameters: RefinedValue[];
}
export interface Project {
  schema: string;
  name: string;
  histogram: Histogram;
  phases: Phase[];
  cages: CageGroup[];
  constraints: Constraint[];
  limits?: Limits;
  /** Names of the flagged parameters. */
  refine?: string[];
  last_fit?: LastFit;
  /** Guest molecules made for this project, beside the built-in ones. */
  molecules?: Molecule[];
  [key: string]: unknown;
}

export const SCHEMA = "clavisxrd.project/v1";
const HISTORY = 50;

/** No data, no phases; the instrument is the profile of the golden tests with Cu Kα1. */
export function emptyProject(): Project {
  return {
    schema: SCHEMA,
    name: "untitled",
    histogram: {
      data: {},
      limits: [5, 60],
      scale: 1,
      instrument: { type: "PXC", lam: 1.540598, polariz: 0.99, azimuth: 0, Zero: 0, U: 2, V: -2, W: 5, X: 0, Y: 8, Z: 0, "SH/L": 0.002 },
      geometry: "Debye-Scherrer",
      gonio_radius: 200,
      displacement: {},
      absorption: {},
      background: { type: "chebyschev-1", coeffs: Array<number>(12).fill(0) },
    },
    phases: [],
    cages: [],
    constraints: [],
    refine: [],
  };
}

export const isTof = (p: Project) => p.histogram.instrument.type === "PNT";
export const points = (p: Project): Points | null => p.histogram.data.points ?? null;

/** The project without its pattern, which is long and shown elsewhere. */
export function withoutPoints(p: Project): Project {
  const { points: pts, ...data } = p.histogram.data;
  const summary = pts ? { points_summary: { n: pts.two_theta.length, first: pts.two_theta[0], last: pts.two_theta[pts.two_theta.length - 1], sigma: !!pts.sigma } } : {};
  return { ...p, histogram: { ...p.histogram, data: { ...data, ...summary } } };
}

/** Holds the project as a value that is never changed in place, so that undo is a list of projects. */
export class ProjectStore {
  private past: { project: Project; what: string }[] = [];
  private future: { project: Project; what: string }[] = [];
  private listeners = new Set<() => void>();
  /** Counts every change, undo and redo. */
  revision = 0;
  /** The project as a file of the user last held it. */
  private kept: Project;

  constructor(private current: Project = emptyProject()) {
    this.kept = current;
  }

  get project(): Project {
    return this.current;
  }

  /** Whether leaving the page would lose work: a pattern or a phase that no file holds as it is now. */
  get unsaved(): boolean {
    return this.current !== this.kept && (!!points(this.current) || this.current.phases.length > 0);
  }

  /** The project was just written to a file, or read from one. */
  markSaved() {
    this.kept = this.current;
  }

  onChange(f: () => void): () => void {
    this.listeners.add(f);
    return () => this.listeners.delete(f);
  }

  private set(project: Project) {
    this.current = project;
    this.revision++;
    for (const f of this.listeners) f();
  }

  /** Change a copy. `what` names the step; an edit that throws changes nothing. */
  edit(what: string, change: (draft: Project) => void) {
    // The pattern is long and never changed in place, so the copies share it.
    const { points: pts, ...data } = this.current.histogram.data;
    const draft = structuredClone({ ...this.current, histogram: { ...this.current.histogram, data } }) as Project;
    if (pts) draft.histogram.data.points = pts;
    change(draft);
    this.replace(what, draft);
  }

  /** Another project as one step that undo takes back. */
  replace(what: string, project: Project) {
    this.past.push({ project: this.current, what });
    if (this.past.length > HISTORY) this.past.shift();
    this.future = [];
    this.set(project);
  }

  /** Start over without a history. */
  reset(project: Project = emptyProject()) {
    this.past = [];
    this.future = [];
    this.kept = project;
    this.set(project);
  }

  get canUndo() {
    return this.past.length > 0;
  }
  get canRedo() {
    return this.future.length > 0;
  }

  undo(): string {
    const step = this.past.pop();
    if (!step) throw new Error("nothing to undo");
    this.future.push({ project: this.current, what: step.what });
    this.set(step.project);
    return step.what;
  }

  redo(): string {
    const step = this.future.pop();
    if (!step) throw new Error("nothing to redo");
    this.past.push({ project: this.current, what: step.what });
    this.set(step.project);
    return step.what;
  }

  toJson(): string {
    return JSON.stringify(this.current, null, 1);
  }
}

/** Parse and check the shape of a project JSON; the engine checks its values. */
export function parseProject(text: string): Project {
  const v = JSON.parse(text) as Partial<Project> | null;
  if (!v || typeof v !== "object" || v.schema !== SCHEMA) throw new Error(`not a ${SCHEMA} file`);
  if (!v.histogram || typeof v.histogram !== "object" || !Array.isArray(v.phases)) throw new Error("the project has no histogram or phases");
  return { ...(v as Project), name: String(v.name ?? "untitled"), cages: v.cages ?? [], constraints: v.constraints ?? [], refine: v.refine ?? [] };
}
