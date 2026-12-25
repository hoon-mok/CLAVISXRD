// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import { BOTTOMS, RIBBONS, SIDES, VIEWS } from "./app";
import { en } from "./i18n";
import { capped, correlationCsv, strongest } from "./correlation";
import { cleanLayout, deskTabs, layoutToStore } from "./prefs";
import { emptyProject, ProjectStore, type Project } from "./project";
import { plotKeyCommand, type PlotState } from "./ui/plot-keys";
import { btn, describe as describeWhy, reasonOf, segmented, stageLine, whyLine, type Ctx } from "./views/common";
import { curveColor, fromScale, intensityLabels, logSplits, panRange, PRESETS, shareLabels, tickAt, toScale } from "./views/plot";

const tabs = { view: VIEWS, sideTab: SIDES, bottomTab: BOTTOMS, ribbon: RIBBONS };

describe("the stored layout", () => {
  it("restores sizes and tabs", () => {
    expect(cleanLayout({ v: 1, tree: 300, side: 400, bottom: 250, view: "structure", sideTab: "fit", bottomTab: "covariance" }, tabs)).toEqual({ tree: 300, side: 400, bottom: 250, view: "structure", sideTab: "fit", bottomTab: "covariance" });
  });
  it("restores the ribbon tab and whether it is folded", () => {
    expect(cleanLayout({ v: 1, ribbon: "fit", ribbonOpen: false }, tabs)).toEqual({ ribbon: "fit", ribbonOpen: false });
    expect(cleanLayout({ v: 1, ribbon: "nowhere", ribbonOpen: "yes" }, tabs)).toEqual({});
  });
  it("clamps a size to the range of its splitter", () => {
    expect(cleanLayout({ v: 1, tree: 5, side: 9000, bottom: 120.4 }, tabs)).toEqual({ tree: 180, side: 620, bottom: 120 });
  });
  it("falls back to the defaults on a broken value", () => {
    for (const broken of [null, "x", 3, [], { v: 2, tree: 300 }, { tree: 300 }]) expect(cleanLayout(broken, tabs)).toEqual({});
    expect(cleanLayout({ v: 1, tree: "wide", side: NaN, view: "nowhere", sideTab: 4, bottomTab: "results" }, tabs)).toEqual({ bottomTab: "results" });
  });
});

describe("the layout across a phone visit", () => {
  it("stores nothing under 768 px", () => {
    const layout = { tree: 300, view: "plot", sideTab: "inspect", bottomTab: "results" };
    expect(layoutToStore(true, layout)).toBeNull();
    expect(layoutToStore(false, layout)).toEqual(layout);
  });
  it("gives the desk its tabs back after the phone forced its own", () => {
    const desk = { side: "fit", bottom: "series" };
    const onPhone = deskTabs(true, desk, null);
    expect(onPhone).toEqual({ show: desk, kept: desk });
    // The phone then shows its one side tab; a later draw keeps what the desk had.
    const later = deskTabs(true, { side: "inspect", bottom: "results" }, onPhone.kept);
    expect(later.kept).toEqual(desk);
    expect(deskTabs(false, { side: "inspect", bottom: "results" }, later.kept)).toEqual({ show: desk, kept: null });
    expect(deskTabs(false, desk, null)).toEqual({ show: desk, kept: null });
  });
});

describe("the keys of the plot", () => {
  const state: PlotState = { scale: "linear", diff: "plain", axis: "tth", mode: "fit", fitted: true };
  const plot = { inPlot: true, typing: false };
  it("maps each key to its command and back again", () => {
    expect(plotKeyCommand({ key: "n" }, plot, state)).toEqual({ id: "set_plot_scale", args: { scale: "log" } });
    expect(plotKeyCommand({ key: "n" }, plot, { ...state, scale: "log" })).toEqual({ id: "set_plot_scale", args: { scale: "linear" } });
    expect(plotKeyCommand({ key: "s" }, plot, state)).toEqual({ id: "set_plot_scale", args: { scale: "sqrt" } });
    expect(plotKeyCommand({ key: "q" }, plot, state)).toEqual({ id: "set_axis", args: { axis: "q" } });
    expect(plotKeyCommand({ key: "t" }, plot, { ...state, axis: "d" })).toEqual({ id: "set_axis", args: { axis: "tth" } });
    expect(plotKeyCommand({ key: "w" }, plot, state)).toEqual({ id: "set_plot_diff", args: { diff: "weighted" } });
    expect(plotKeyCommand({ key: "X" }, plot, state)).toEqual({ id: "toggle_cumulative_chi2", args: {} });
    expect(plotKeyCommand({ key: "b" }, plot, state)).toEqual({ id: "show_view", args: { plot: "background" } });
  });
  it("does nothing while a field has the focus, outside the plot, or with a modifier", () => {
    for (const key of ["n", "s", "q", "t", "w", "X", "b"]) {
      expect(plotKeyCommand({ key }, { inPlot: true, typing: true }, state)).toBeNull();
      expect(plotKeyCommand({ key }, { inPlot: false, typing: false }, state)).toBeNull();
      expect(plotKeyCommand({ key, ctrlKey: true }, plot, state)).toBeNull();
      expect(plotKeyCommand({ key, metaKey: true }, plot, state)).toBeNull();
    }
    expect(plotKeyCommand({ key: "x" }, plot, state)).toBeNull();
  });
  it("leaves the keys of the difference, the cumulative curve and the background alone until a fit exists", () => {
    const before = { ...state, fitted: false };
    for (const key of ["w", "X", "b"]) expect(plotKeyCommand({ key }, plot, before)).toBeNull();
    expect(plotKeyCommand({ key: "n" }, plot, before)).toEqual({ id: "set_plot_scale", args: { scale: "log" } });
    expect(plotKeyCommand({ key: "q" }, plot, before)).toEqual({ id: "set_axis", args: { axis: "q" } });
  });
  it("leaves the scale alone in the background view, which is always linear", () => {
    const background = { ...state, mode: "background" as const };
    for (const key of ["n", "s", "w", "X"]) expect(plotKeyCommand({ key }, plot, background)).toBeNull();
    expect(plotKeyCommand({ key: "b" }, plot, background)).toEqual({ id: "show_view", args: { plot: "fit" } });
  });
});

describe("the plot's scales, ticks and colours", () => {
  it("turns an intensity into its axis value and back", () => {
    for (const scale of ["linear", "sqrt", "log"] as const) {
      const there = toScale(scale, 1);
      const back = fromScale(scale);
      for (const v of [1, 4, 250, 1e5]) expect(back(there(v))).toBeCloseTo(v, 6);
    }
    expect(toScale("sqrt", 1)(-9)).toBe(-3);
    expect(toScale("log", 2)(0)).toBeCloseTo(Math.log10(2), 12);
  });
  it("labels a log axis from the smallest intensity up, and a share from 0 up", () => {
    // Below the floor of the pattern lies the difference curve, which has no intensity to name.
    expect(intensityLabels("log", 10)([-1, 0.5, 1, 2, 3])).toEqual(["", "", "10", "100", "1000"]);
    expect(intensityLabels("sqrt", 10)([-10, 0, 10])).toEqual(["-100", "0", "100"]);
    expect(shareLabels([-0.5, -0.25, 0, 0.25, 0.5, 1])).toEqual(["", "", "0", "0.25", "0.5", "1"]);
    // A pattern from 227 to 3000 counts: the band below it gets no tick, and the axis more than one.
    expect(logSplits(1.6, Math.log10(3000), 227).map((v) => Math.round(10 ** v))).toEqual([500, 1000, 2000]);
    // 210 to 480 counts hold neither 200 nor 500: the axis names its two ends.
    expect(logSplits(Math.log10(210), Math.log10(480), 210).map((v) => Math.round(10 ** v))).toEqual([210, 480]);
    expect(logSplits(0, 3, 1).map((v) => Math.round(10 ** v))).toEqual([1, 2, 5, 10, 20, 50, 100, 200, 500, 1000]);
  });
  it("moves the shown range inside the data and no further", () => {
    expect(panRange(20, 30, 5, 10, 80)).toEqual([15, 25]);
    expect(panRange(20, 30, 50, 10, 80)).toEqual([10, 20]);
    expect(panRange(20, 30, -500, 10, 80)).toEqual([70, 80]);
    // A range wider than the data stays where it is.
    expect(panRange(0, 100, 5, 10, 80)).toEqual([0, 100]);
  });
  it("finds the tick under the pointer in its own row only", () => {
    const rows = [
      { label: "sI", color: "", dash: [], ticks: [10, 20], hkl: [{ x: 10, hkl: [1, 1, 0], d: 8.4 }, { x: 20, hkl: [2, 0, 0], d: 5.9 }] },
      { label: "unexplained", color: "", dash: [], ticks: [15] },
    ];
    const pos = (x: number) => x * 10;
    expect(tickAt(rows, 400, 203, 400 - 28 + 5, pos)).toEqual({ label: "sI", hkl: [2, 0, 0], d: 5.9 });
    expect(tickAt(rows, 400, 150, 400 - 28 + 5, pos)).toBeNull();
    expect(tickAt(rows, 400, 150, 400 - 14 + 5, pos)).toBeNull();
    expect(tickAt(rows, 400, 200, 100, pos)).toBeNull();
  });
  it("keeps every preset colour readable on the light and the dark surface", () => {
    const channel = (v: number) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    const luminance = (hex: string) => {
      const [r, g, b] = [1, 3, 5].map((i) => channel(parseInt(hex.slice(i, i + 2), 16) / 255));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const contrast = (a: string, b: string) => {
      const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
      return (hi + 0.05) / (lo + 0.05);
    };
    // --c-surface of the brand tokens, light and dark.
    const surface = ["#eceef3", "#1a1b26"];
    for (const preset of Object.values(PRESETS)) {
      for (const pair of [...Object.values(preset.curves), ...(preset.ticks ? [preset.ticks] : [])]) {
        pair.forEach((colour, i) => expect(contrast(colour, surface[i]), `${colour} on ${surface[i]}`).toBeGreaterThanOrEqual(3));
      }
    }
    expect(curveColor("brand", "obs", "#123456", false)).toBe("#123456");
    expect(curveColor("gsas", "obs", "#123456", true)).toBe(PRESETS.gsas.curves.obs[1]);
    expect(curveColor("gsas", "md", "#123456", true)).toBe("#123456");
  });
});

describe("a disabled control", () => {
  it("points to its reason, and an open one points to nothing", () => {
    const off = segmented("scale", "Scale", "linear", [["linear", "lin"], ["log", "log"]], (scale) => ({ id: "set_plot_scale", args: { scale } }), "", "Drawn on a linear axis.");
    const id = off.props["aria-describedby"] as string;
    expect(id).toMatch(/^why-/);
    expect(reasonOf(id)).toBe("Drawn on a linear axis.");
    expect(off.props.disabled).toBe(true);
    expect(describeWhy("Drawn on a linear axis.")).toBe(id);
    expect(describeWhy("Another reason.")).not.toBe(id);
    const open = segmented("scale", "Scale", "linear", [["linear", "lin"]], (scale) => ({ id: "set_plot_scale", args: { scale } }));
    expect(open.props["aria-describedby"]).toBeUndefined();
    expect(whyLine("plot-why", "").props.id).toBe("plot-why");
    const reg = (why: string | null) => ({ reg: { available: () => why, get: () => ({ title: "runFit" }) } }) as unknown as Ctx;
    const shut = btn(reg("whyNoData"), "run_fit");
    expect(shut.props.disabled).toBe(true);
    expect(reasonOf(shut.props["aria-describedby"] as string)).toBe(shut.props.title);
    expect((shut.props.title as string).length).toBeGreaterThan(10);
    expect(btn(reg(null), "run_fit").props["aria-describedby"]).toBeNull();
  });
});

describe("the line of a finished stage", () => {
  it("gives the numbers of a kept stage, and says so when none was kept", () => {
    expect(stageLine({ stage: "W", rwp: 5.1234, gof: 1.5 })).toBe("W · Rwp 5.123 % · GOF 1.50");
    // The engine sends NaN for a stage it undid; a JSON copy of the event has null.
    for (const none of [NaN, null as unknown as number]) expect(stageLine({ stage: "W", rwp: none, gof: none, elapsed_s: 4 })).toBe(`W · ${en.reUndone} · 4 s`);
  });
});

describe("the correlation matrix as pairs and as CSV", () => {
  const c = { names: ["a", "b,c", "d"], values: [1, 2, 3], sigma: [0.1, 0.2, 0.3], matrix: [[1, 0.9, -0.2], [0.9, 1, -0.7], [-0.2, -0.7, 1]], total: 3 };
  it("lists the strongest pairs first", () => {
    expect(strongest(c)).toEqual([{ a: "a", b: "b,c", r: 0.9 }, { a: "b,c", b: "d", r: -0.7 }]);
  });
  it("draws at most 60 values of a large matrix and leaves the rest to the CSV", () => {
    const n = 200;
    const big = { names: Array.from({ length: n }, (_, i) => `v${i}`), values: Array.from({ length: n }, (_, i) => i), sigma: Array.from({ length: n }, () => 0.1), matrix: Array.from({ length: n }, (_, i) => Array.from({ length: n }, (_, j) => (i === j ? 1 : 0.01))), total: n };
    const cut = capped(big);
    expect(cut.left).toBe(140);
    expect(cut.names).toHaveLength(60);
    expect(cut.matrix).toHaveLength(60);
    expect(cut.matrix.every((r) => r.length === 60)).toBe(true);
    expect(cut.names[59]).toBe("v59");
    expect(correlationCsv(big).trim().split("\n")).toHaveLength(201);
    const small = capped(c);
    expect(small.left).toBe(0);
    expect(small.matrix).toBe(c.matrix);
  });
  it("writes one row per value with its name quoted when needed", () => {
    const lines = correlationCsv(c).trim().split("\n");
    expect(lines[0]).toBe('name,value,sigma,a,"b,c",d');
    expect(lines[2]).toBe('"b,c",2,0.2,0.900000,1.000000,-0.700000');
    expect(lines).toHaveLength(4);
  });
  it("writes a name a spreadsheet would run as a formula with a leading apostrophe, and leaves numbers alone", () => {
    const lines = correlationCsv({ names: ['=HYPERLINK("x")', "-a"], values: [-1, 2], sigma: [0.1, 0.2], matrix: [[1, -0.5], [-0.5, 1]], total: 2 }).trim().split("\n");
    expect(lines[0]).toBe('name,value,sigma,"\'=HYPERLINK(""x"")",\'-a');
    expect(lines[2]).toBe("'-a,2,0.2,-0.500000,1.000000");
  });
});

describe("unsaved work", () => {
  const phase = { name: "Ih" } as Project["phases"][number];

  it("is what no file holds: after an edit, a fit and an undo, and not after a save, an open or a reset", () => {
    const store = new ProjectStore();
    expect(store.unsaved).toBe(false);
    store.edit("rename", (p) => void (p.name = "a"));
    expect(store.unsaved, "a project without a pattern or a phase is nothing to lose").toBe(false);
    store.edit("add phase", (p) => void p.phases.push(phase));
    expect(store.unsaved).toBe(true);
    store.markSaved();
    expect(store.unsaved).toBe(false);
    store.replace("fit", { ...store.project, name: "fitted" });
    expect(store.unsaved).toBe(true);
    store.undo();
    expect(store.unsaved, "back at what the file holds").toBe(false);
    store.redo();
    store.markSaved();
    store.undo();
    expect(store.unsaved, "the file holds the fit").toBe(true);
    store.replace("open", { ...emptyProject(), phases: [phase] });
    store.markSaved();
    expect(store.unsaved).toBe(false);
    store.edit("set", (p) => void (p.name = "b"));
    store.reset();
    expect(store.unsaved).toBe(false);
  });
});
