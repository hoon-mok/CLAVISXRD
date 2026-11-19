// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import { figureCsv, figureSvg, type FigData } from "./figure";

const data: FigData = {
  axis: "tth",
  lambda: 1.540598,
  x: [10, 20, 30, 40],
  xmin: 10,
  xmax: 40,
  series: [
    { label: "pure_THF.dat", kind: "exp", slot: 0, y: [1, 5, 2, 1], ticks: [], themeColor: "#fff", dash: [] },
    {
      label: "sII <THF>",
      kind: "calc",
      slot: 1,
      y: [0, 4, 1, 0],
      ticks: [{ x: 20, hkl: [3, 1, 1], d: 4.43, i: 100 }],
      themeColor: "#7aa2f7",
      dash: [6, 3],
      scale: 0.5,
    },
  ],
};
const theme = { bg: "#16161e", ink: "#c0caf5", font: "monospace" };

describe("figureSvg", () => {
  it("sizes a single-column figure at 85 mm and escapes labels", () => {
    const { svg, widthPt } = figureSvg(data, { width: "single", layout: "overlay", style: "journal" }, theme);
    expect(svg).toMatch(/^<svg [^>]*width="85mm"/);
    expect(widthPt).toBeCloseTo((85 * 72) / 25.4, 3);
    expect(svg).toContain("sII &lt;THF&gt;");
    expect(svg).not.toContain("sII <THF>");
    expect(svg).toContain('fill="#ffffff"');
    expect(svg).toContain("#D55E00");
  });

  it("uses the theme colours when asked and grows the stacked layout per trace", () => {
    const overlay = figureSvg(data, { width: "double", layout: "overlay", style: "theme" }, theme);
    expect(overlay.svg).toContain('fill="#16161e"');
    expect(overlay.svg).toContain('stroke="#7aa2f7"');
    const many = { ...data, series: [...data.series, ...data.series, ...data.series, ...data.series] };
    const stacked = figureSvg(many, { width: "single", layout: "stack", style: "journal" }, theme);
    const plain = figureSvg(many, { width: "single", layout: "overlay", style: "journal" }, theme);
    expect(stacked.heightPt).toBeGreaterThan(plain.heightPt);
  });

  it("labels the Q axis in Q", () => {
    const { svg } = figureSvg({ ...data, axis: "q" }, { width: "single", layout: "overlay", style: "journal" }, theme);
    expect(svg).toContain("Q (Å⁻¹)");
  });
});

describe("figureCsv", () => {
  it("writes the scale factor, one row per point and the reflection list", () => {
    const csv = figureCsv(data).split("\n");
    expect(csv).toContain("# sII <THF>: calculated intensity multiplied by 0.500000 for display");
    expect(csv).toContain("2theta,pure_THF.dat,sII <THF>");
    expect(csv.filter((l) => /^\d+\.\d/.test(l))).toHaveLength(4);
    expect(csv).toContain("sII <THF>,20.000000,3,1,1,4.4300000,100.000");
  });
});
