// SPDX-License-Identifier: Apache-2.0
// Pure helpers shared by the page and its tests: axis conversion, request building,
// display scaling and resampling. No DOM access here.

export type Preset = "cuka1" | "cuka12" | "custom";

/** Cu Kα1 and Kα2 (Å) and the Kα2/Kα1 intensity ratio, as in the GSAS-II golden profile. */
export const CU_KA1 = 1.540598;
export const CU_KA2 = 1.544426;
export const KA2_RATIO = 0.5;

export function wavelengths(preset: Preset, custom: number): [number, number][] {
  if (preset === "cuka1") return [[CU_KA1, 1]];
  if (preset === "cuka12") return [[CU_KA1, 1], [CU_KA2, KA2_RATIO]];
  if (!(Number.isFinite(custom) && custom > 0.1 && custom < 5)) {
    throw new Error("Custom wavelength must be between 0.1 and 5 Å");
  }
  return [[custom, 1]];
}

/** Q = 4π sin θ / λ (Å⁻¹) for 2θ in degrees. */
export function twoThetaToQ(tth: number, lambda: number): number {
  return (4 * Math.PI * Math.sin(((tth / 2) * Math.PI) / 180)) / lambda;
}

export function qToTwoTheta(q: number, lambda: number): number {
  return ((2 * Math.asin((q * lambda) / (4 * Math.PI))) * 180) / Math.PI;
}

export interface Range {
  min: number;
  max: number;
  step: number;
}

export const DEFAULT_RANGE: Range = { min: 5, max: 60, step: 0.02 };

/** Simulation grid covering the experimental 2θ values, at their median step. */
export function rangeFor(tth: number[] | null): Range {
  if (!tth || tth.length < 2) return DEFAULT_RANGE;
  const steps = tth.slice(1).map((v, i) => v - tth[i]).sort((a, b) => a - b);
  const median = steps[Math.floor(steps.length / 2)];
  const step = Math.min(Math.max(median, 0.002), 0.1);
  return { min: Math.max(tth[0], 0.5), max: Math.min(tth[tth.length - 1], 179), step };
}

export interface SimRequest {
  wavelengths: [number, number][];
  two_theta_min: number;
  two_theta_max: number;
  step: number;
  lattice_scale: number;
  zero_shift: number;
}

/** Map the page controls to one `simulate` call. */
export function buildRequest(
  preset: Preset,
  customLambda: number,
  range: Range,
  latticeScale: number,
  zeroShift: number,
): SimRequest {
  return {
    wavelengths: wavelengths(preset, customLambda),
    two_theta_min: range.min,
    two_theta_max: range.max,
    step: range.step,
    lattice_scale: latticeScale,
    zero_shift: zeroShift,
  };
}

export interface MdRequest extends SimRequest {
  include_h: boolean;
  uiso: number;
}

/** Largest Uiso (Å²) the engine accepts for MD atoms. */
export const MAX_UISO = 0.1;

/** Clamp a Uiso entry to [0, MAX_UISO]; anything not a finite number becomes 0. */
export function clampUiso(u: number): number {
  return Number.isFinite(u) ? Math.min(Math.max(u, 0), MAX_UISO) : 0;
}

/** Map the page controls to one `simulate_md` call. */
export function buildMdRequest(
  preset: Preset,
  customLambda: number,
  range: Range,
  latticeScale: number,
  zeroShift: number,
  includeH: boolean,
  uiso: number,
): MdRequest {
  return {
    ...buildRequest(preset, customLambda, range, latticeScale, zeroShift),
    include_h: includeH,
    uiso: clampUiso(uiso),
  };
}

/** Ticks at least `floor` × the strongest one (an MD supercell has thousands of weak ones). */
export function strongTicks<T extends { i: number }>(ticks: T[], floor = 1e-3): T[] {
  let m = 0;
  for (const t of ticks) if (t.i > m) m = t.i;
  return m > 0 ? ticks.filter((t) => t.i >= floor * m) : [];
}

/**
 * Linear interpolation of (xs, ys) at `at` (xs ascending); 0 outside. Points up to half a
 * grid step past the last node take its value, since the grid's floor() can drop the end point.
 */
export function resample(xs: number[], ys: number[], at: number[]): number[] {
  const out = new Array<number>(at.length).fill(0);
  if (xs.length < 2) return out;
  const last = xs.length - 1;
  const tail = (xs[last] - xs[last - 1]) / 2;
  let j = 0;
  for (let i = 0; i < at.length; i++) {
    const x = at[i];
    if (x < xs[0] || x > xs[last] + tail) continue;
    while (j < last - 1 && xs[j + 1] < x) j++;
    const t = Math.min((x - xs[j]) / (xs[j + 1] - xs[j]), 1);
    out[i] = ys[j] + t * (ys[j + 1] - ys[j]);
  }
  return out;
}

/** Maximum of an array of any length (spread into Math.max overflows the stack past ~100k). */
export function arrayMax(a: number[]): number {
  let m = -Infinity;
  for (const v of a) if (v > m) m = v;
  return m;
}

/** Display-only factor that brings a reference's maximum to the experimental maximum. */
export function displayScale(ref: number[], target: number | null): number {
  const m = arrayMax(ref);
  if (!(m > 0)) return 1;
  return target && target > 0 ? target / m : 1 / m;
}
