// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import {
  arrayMax,
  buildMdRequest,
  buildRequest,
  clampUiso,
  strongTicks,
  CU_KA1,
  DEFAULT_RANGE,
  displayScale,
  qToTwoTheta,
  rangeFor,
  resample,
  twoThetaToQ,
  wavelengths,
} from "./physics";

describe("2θ ↔ Q", () => {
  it("matches Q = 4π sinθ/λ and round-trips", () => {
    expect(twoThetaToQ(60, 1)).toBeCloseTo(4 * Math.PI * 0.5, 12);
    for (const tth of [5, 27.3, 90, 150]) {
      expect(qToTwoTheta(twoThetaToQ(tth, CU_KA1), CU_KA1)).toBeCloseTo(tth, 10);
    }
  });
});

describe("controls → simulate request", () => {
  it("maps presets to wavelength lists", () => {
    expect(wavelengths("cuka1", NaN)).toEqual([[1.540598, 1]]);
    expect(wavelengths("cuka12", NaN)).toEqual([[1.540598, 1], [1.544426, 0.5]]);
    expect(wavelengths("custom", 0.65303)).toEqual([[0.65303, 1]]);
    expect(() => wavelengths("custom", 0)).toThrow();
    expect(() => wavelengths("custom", NaN)).toThrow();
  });

  it("passes slider values through unchanged", () => {
    const r = buildRequest("cuka1", NaN, DEFAULT_RANGE, 1.0123, -0.25);
    expect(r).toEqual({
      wavelengths: [[1.540598, 1]],
      two_theta_min: 5,
      two_theta_max: 60,
      step: 0.02,
      lattice_scale: 1.0123,
      zero_shift: -0.25,
    });
  });

  it("derives the grid from experimental 2θ", () => {
    expect(rangeFor(null)).toEqual(DEFAULT_RANGE);
    const tth = Array.from({ length: 101 }, (_, i) => 10 + 0.025 * i);
    const r = rangeFor(tth);
    expect(r.min).toBe(10);
    expect(r.max).toBeCloseTo(12.5, 12);
    expect(r.step).toBeCloseTo(0.025, 12);
  });
});

describe("controls → simulate_md request", () => {
  it("adds the hydrogen switch and a clamped Uiso to the reference request", () => {
    const r = buildMdRequest("cuka12", NaN, DEFAULT_RANGE, 1.004, 0.1, false, 0.02);
    expect(r).toEqual({ ...buildRequest("cuka12", NaN, DEFAULT_RANGE, 1.004, 0.1), include_h: false, uiso: 0.02 });
    expect(buildMdRequest("cuka1", NaN, DEFAULT_RANGE, 1, 0, true, 0).include_h).toBe(true);
    expect(buildMdRequest("cuka1", NaN, DEFAULT_RANGE, 1, 0, true, 5).uiso).toBe(0.1);
  });

  it("clamps Uiso to [0, 0.1] and maps junk to 0", () => {
    expect(clampUiso(-0.01)).toBe(0);
    expect(clampUiso(0.05)).toBe(0.05);
    expect(clampUiso(0.2)).toBe(0.1);
    expect(clampUiso(NaN)).toBe(0);
    expect(clampUiso(Infinity)).toBe(0);
  });

  it("keeps only ticks at least 1e-3 of the strongest", () => {
    const t = [{ i: 1000 }, { i: 1 }, { i: 0.999 }, { i: 50 }];
    expect(strongTicks(t)).toEqual([{ i: 1000 }, { i: 1 }, { i: 50 }]);
    expect(strongTicks(t, 0.04)).toEqual([{ i: 1000 }, { i: 50 }]);
    expect(strongTicks([])).toEqual([]);
    expect(strongTicks([{ i: 0 }])).toEqual([]);
  });
});

describe("display helpers", () => {
  it("resamples linearly and zero-fills outside", () => {
    expect(resample([0, 1, 2], [0, 10, 20], [-1, 0.5, 1.5, 3])).toEqual([0, 5, 15, 0]);
    expect(resample([0, 1, 2], [0, 10, 20], [2.4])).toEqual([20]);
    expect(resample([1], [5], [1])).toEqual([0]);
  });

  it("finds the maximum of large arrays", () => {
    const big = Array.from({ length: 300_000 }, (_, i) => i % 997);
    expect(arrayMax(big)).toBe(996);
    expect(displayScale(big, 1992)).toBe(2);
  });

  it("scales a reference to the experimental maximum", () => {
    expect(displayScale([1, 4, 2], 100)).toBe(25);
    expect(displayScale([1, 4, 2], null)).toBe(0.25);
    expect(displayScale([0, 0], 5)).toBe(1);
  });
});
