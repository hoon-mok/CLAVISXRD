// SPDX-License-Identifier: Apache-2.0
// The tutorial fetches these two files from public/samples/ at run time; the names come from SAMPLES.
import { describe, expect, it } from "vitest";
import { SAMPLES } from "./samples";
import pattern from "../public/samples/pure_THF_0026.dat?raw";
import gro from "../public/samples/sII_222.gro?raw";

describe("tutorial samples", () => {
  it("names the files that ship", () => {
    expect(SAMPLES.pattern).toBe("pure_THF_0026.dat");
    expect(SAMPLES.gro).toBe("sII_222.gro");
  });

  it("ships a measured pattern of two numeric columns over a rising 2θ range", () => {
    const rows = pattern
      .split(/\r?\n/)
      .map((l: string) => l.trim().split(/[\s,]+/).map(Number))
      .filter((r: number[]) => r.length >= 2 && r.every(Number.isFinite));
    expect(rows.length).toBeGreaterThan(2000);
    expect(rows[0][0]).toBeLessThan(rows[rows.length - 1][0]);
  });

  it("ships a .gro frame whose atom count matches its lines", () => {
    const lines = gro.trimEnd().split(/\r?\n/);
    const atoms = Number(lines[1].trim());
    expect(atoms).toBe(3264);
    expect(lines.length).toBe(atoms + 3);
  });
});
