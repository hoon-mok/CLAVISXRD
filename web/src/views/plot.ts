// SPDX-License-Identifier: Apache-2.0
// The plot: measured points, fit curves with the difference below them, overlays and tick rows.
import uPlot from "uplot";
import type { App, PlotScale } from "../app";
import type { SimResult } from "../engine";
import { AXES, type Axis, type FigData } from "../figure";
import { t } from "../i18n";
import { arrayMax, displayScale, resample, strongTicks, twoThetaToQ } from "../physics";
import { isTof, points } from "../project";
import type { Preset } from "../prefs";

const TICK_ROW = 14;
const AXIS_FONT = '13px "Meslo LGS NF", ui-monospace, monospace';
const LABEL_FONT = 'bold 13px "Meslo LGS NF", ui-monospace, monospace';

interface PlotTick {
  x: number;
  hkl: number[];
  d: number;
  i: number;
}
export interface PlotSeries {
  id: string;
  label: string;
  kind: "obs" | "calc" | "bkg" | "diff" | "overlay";
  y: (number | null)[];
  color: string;
  dash: number[];
  width: number;
  ticks: PlotTick[];
  scale: number;
}
export interface PlotModel {
  axis: Axis;
  lambda: number;
  x: number[];
  sigma: (number[] | null)[];
  series: PlotSeries[];
  rows: { label: string; color: string; dash: number[]; ticks: number[]; hkl?: { x: number; hkl: number[]; d: number }[] }[];
  /** Lowest and highest intensity shown, when that is not the range of the curves. */
  yRange?: [number, number];
  /** The intensity axis, and the intensity that a logarithmic axis starts at. */
  yScale: PlotScale;
  yFloor: number;
  /** The difference curve is (obs − calc) / σ. */
  weighted: boolean;
  /** Σ ((obs − calc) / σ)² up to each point, as a share of the whole, when it is shown. */
  cumulative: (number | null)[] | null;
  /** Untransformed values under the cursor: observed, calculated and their difference. */
  raw: { obs: (number | null)[]; calc: (number | null)[]; diff: (number | null)[] } | null;
}

/** An intensity on the chosen axis, and back. Square roots keep the sign so a difference stays readable. */
export function toScale(scale: PlotScale, floor: number): (v: number) => number {
  if (scale === "sqrt") return (v) => Math.sign(v) * Math.sqrt(Math.abs(v));
  if (scale === "log") return (v) => Math.log10(Math.max(v, floor));
  return (v) => v;
}
export function fromScale(scale: PlotScale): (v: number) => number {
  if (scale === "sqrt") return (v) => v * Math.abs(v);
  if (scale === "log") return (v) => 10 ** v;
  return (v) => v;
}

/** What the plot shows; colours are names of CSS variables. */
export function plotModel(app: App, pattern: (id: string) => SimResult | null): PlotModel {
  const p = app.store.project;
  const pts = app.shownPattern ?? points(p);
  const inst = p.histogram.instrument;
  const lambda = inst.lam ?? NaN;
  const difC = inst.tof?.difC ?? NaN;
  const axis: Axis = app.axis === "tth" ? (isTof(p) ? "tof" : "tth") : app.axis;
  const toX = (v: number): number => {
    if (axis === "tth" || axis === "tof") return v;
    const d = isTof(p) ? v / difC : (2 * Math.PI) / twoThetaToQ(v, lambda);
    return axis === "d" ? d : (2 * Math.PI) / d;
  };

  const overlays: { id: string; label: string; color: string; dash: number[]; sim: SimResult; strong?: boolean }[] = [];
  for (const o of [...app.refs, ...app.cifs]) {
    const sim = o.on ? pattern(o.id) : null;
    if (sim) overlays.push({ id: o.id, label: "label" in o ? o.label : o.name, color: o.color, dash: o.dash, sim });
  }
  if (app.md?.on && app.mdSim && !isTof(p)) overlays.push({ id: "md", label: `MD: ${app.md.name}`, color: "--c-support-ink", dash: [4, 2, 1, 2], sim: app.mdSim, strong: true });
  if (app.boxPattern && !isTof(p)) overlays.push({ id: "box", label: `MD ⟨${app.boxPattern.name}⟩`, color: "--c-support-ink", dash: [1, 2], sim: app.boxPattern.sim, strong: true });

  const calc = app.calculated;
  const base = pts?.two_theta ?? overlays[0]?.sim.two_theta ?? [];
  const top = pts ? arrayMax(pts.intensity) : null;
  const series: PlotSeries[] = [];
  const add = (s: Omit<PlotSeries, "ticks" | "scale" | "dash" | "width"> & Partial<PlotSeries>) => series.push({ ticks: [], scale: 1, dash: [], width: 1.5, ...s });
  const ticksOf = (list: { hkl: number[]; two_theta: number; d: number; i: number }[]): PlotTick[] => list.map((k) => ({ x: toX(k.two_theta), hkl: k.hkl, d: k.d, i: k.i }));
  const rows: PlotModel["rows"] = [];
  let yRange: [number, number] | undefined;

  // The background view keeps a linear axis: it is read at the foot of the pattern.
  const background = app.plotMode === "background" && !!pts && !!calc;
  const yScale: PlotScale = background ? "linear" : app.plotScale;
  const positive = pts ? pts.intensity.filter((v) => v > 0) : [];
  const yFloor = positive.length ? Math.max(arrayMin(positive), 1e-6 * (top ?? 1)) : 1;
  const T = toScale(yScale, yFloor);
  const Tn = (a: (number | null)[]) => a.map((v) => (v === null ? null : T(v)));
  let weighted = false;
  let cumulative: PlotModel["cumulative"] = null;
  let raw: PlotModel["raw"] = null;

  if (pts) add({ id: "obs", label: app.shownPattern?.name ?? (p.histogram.data.path?.split("/").pop() || t("experimental")), kind: "obs", y: Tn(pts.intensity), color: "--c-ink" });
  if (calc && base.length && calc.x.length) {
    const lo = calc.x[0];
    const hi = calc.x[calc.x.length - 1];
    const on = (y: number[]) => resample(calc.x, y, base).map((v, i) => (base[i] < lo || base[i] > hi ? null : v));
    const plain = on(calc.diff);
    const yc = on(calc.calc);
    const finite = (a: (number | null)[]) => a.filter((v): v is number => v !== null);
    if (background && pts) {
      const floor = Math.min(arrayMin(pts.intensity), arrayMin(calc.bkg));
      const span = (top ?? arrayMax(calc.calc)) - floor || 1;
      // The background against the pattern: what was taken off, and what is left.
      const bkg = on(calc.bkg);
      const left = bkg.map((v, i) => (v === null ? null : pts.intensity[i] - v));
      if (calc.bkg0?.length === calc.x.length) add({ id: "bkg0", label: t("plBkg0"), kind: "bkg", y: on(calc.bkg0), color: "--c-support-ink", dash: [4, 4], width: 2 });
      add({ id: "bkg", label: t("plBkgFinal"), kind: "bkg", y: bkg, color: "--c-accent", width: 2 });
      add({ id: "obs_bkg", label: t("plObsBkg"), kind: "diff", y: left, color: "--c-ink-2" });
      // The foot of the pattern, where a background is judged; the peaks run off the top.
      const high = Math.max(arrayMax(calc.bkg), calc.bkg0?.length ? arrayMax(calc.bkg0) : 0);
      yRange = [Math.min(0, arrayMin(finite(left))), Math.max(3 * high, high + 0.1 * span)];
    } else {
      const sig = pts ? (pts.sigma ?? pts.intensity.map((v) => Math.sqrt(Math.abs(v)))) : null;
      const perSigma = sig && pts ? yc.map((c, i) => (c === null || !(sig[i] > 0) ? null : (pts.intensity[i] - c) / sig[i])) : null;
      weighted = app.plotDiff === "weighted" && !!perSigma;
      const floor = Math.min(pts ? T(arrayMin(pts.intensity)) : 0, T(arrayMin(calc.bkg)));
      const span = (top !== null ? T(top) : T(arrayMax(calc.calc))) - floor || 1;
      // On a square-root or logarithmic axis the difference is taken between the drawn curves.
      const unweighted = yScale === "linear" || !pts ? plain : yc.map((c, i) => (c === null ? null : T(pts.intensity[i]) - T(c)));
      const k = weighted ? (0.12 * span) / (arrayMax(finite(perSigma!).map(Math.abs)) || 1) : 1;
      const diff = weighted ? perSigma!.map((v) => (v === null ? null : v * k)) : unweighted;
      const shift = floor - (finite(diff).length ? arrayMax(finite(diff)) : 0) - 0.03 * span;
      add({ id: "calc", label: t("plCalc"), kind: "calc", y: Tn(yc), color: "--c-accent", width: 2 });
      add({ id: "bkg", label: t("plBkg"), kind: "bkg", y: Tn(on(calc.bkg)), color: "--c-ink-3", dash: [4, 4] });
      add({ id: "diff", label: weighted ? t("plWeighted") : t("plResidual"), kind: "diff", y: diff.map((v) => (v === null ? null : v + shift)), color: "--c-ink-2", scale: k });
      if (pts) raw = { obs: pts.intensity, calc: yc, diff: plain };
      if (app.cumulative && perSigma) {
        let sum = 0;
        // A point without a weight adds nothing and keeps the line whole.
        const run = perSigma.map((v) => (sum += v === null ? 0 : v * v));
        cumulative = run.map((v) => v / (sum || 1));
      }
    }
    calc.ticks.forEach((ph, i) =>
      rows.push({ label: ph.phase, color: i % 2 ? "--c-support-ink" : "--c-accent", dash: [], ticks: ph.ticks.map((k) => toX(k.two_theta)), hkl: ph.ticks.map((k) => ({ x: toX(k.two_theta), hkl: k.hkl, d: k.d })) }),
    );
    if (calc.unexplained?.length) rows.push({ label: t("plUnexplained"), color: "--c-negative", dash: [], ticks: calc.unexplained.map(toX) });
  }
  // Before a fit the readout still gives the measured value.
  if (!raw && pts && pts.intensity.length === base.length) {
    const none = pts.intensity.map(() => null);
    raw = { obs: pts.intensity, calc: none, diff: none };
  }
  for (const o of overlays) {
    const k = displayScale(o.sim.y, top);
    const y = (o.sim.two_theta !== base ? resample(o.sim.two_theta, o.sim.y, base) : o.sim.y).map((v) => T(v * k));
    const ticks = ticksOf(o.strong ? strongTicks(o.sim.ticks) : o.sim.ticks);
    add({ id: o.id, label: o.label, kind: "overlay", y, color: o.color, dash: o.dash, width: 2, ticks, scale: k });
    rows.push({ label: o.label, color: o.color, dash: o.dash, ticks: ticks.map((v) => v.x), hkl: ticks.map((v) => ({ x: v.x, hkl: v.hkl, d: v.d })) });
  }
  const x = base.map(toX);
  const sigma = pts?.sigma ? [pts.intensity.map((v, i) => T(v + pts.sigma![i])), pts.intensity.map((v, i) => T(v - pts.sigma![i]))] : [];
  // The plot library needs a rising x axis; d falls with 2θ and Q falls with the time of flight.
  if (x.length > 1 && x[0] > x[x.length - 1]) {
    x.reverse();
    for (const s of series) s.y = [...s.y].reverse();
    for (const s of sigma) s.reverse();
    if (cumulative) cumulative = [...cumulative].reverse();
    if (raw) raw = { obs: [...raw.obs].reverse(), calc: [...raw.calc].reverse(), diff: [...raw.diff].reverse() };
  }
  return { axis, lambda, x, sigma, series, rows, yRange, yScale, yFloor, weighted, cumulative, raw };
}

function arrayMin(a: number[]): number {
  return -arrayMax(a.map((v) => -v));
}

export const cssVar = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** Colours of a preset by curve id, for a light and a dark page: [light, dark]. `plus` draws the pattern as crosses. */
export const PRESETS: Record<Exclude<Preset, "brand">, { plus: boolean; ticks?: [string, string]; curves: Record<string, [string, string]> }> = {
  gsas: {
    plus: true,
    curves: { obs: ["#0b3fd6", "#8fb0ff"], calc: ["#0a7d27", "#5fd97a"], bkg: ["#c62020", "#ff7b7b"], diff: ["#00838f", "#4dd0e1"] },
  },
  fullprof: {
    plus: false,
    ticks: ["#0a7d27", "#5fd97a"],
    curves: { obs: ["#d11919", "#ff7b7b"], calc: ["#111111", "#f0f0f0"], bkg: ["#5a5a5a", "#a8a8a8"], diff: ["#1a44d6", "#8fb0ff"] },
  },
};

const darkPage = () => {
  const forced = document.documentElement.dataset.theme;
  return forced === "dark" || (forced !== "light" && matchMedia("(prefers-color-scheme: dark)").matches);
};

/** The colour of a curve: the preset's when it names the curve, the theme's otherwise. */
export function curveColor(preset: Preset, id: string, themed: string, dark: boolean): string {
  const set = preset === "brand" ? null : PRESETS[preset].curves[id];
  return set ? set[dark ? 1 : 0] : themed;
}

/** The figure export's input for the same curves. */
export function figureOf(m: PlotModel, xmin: number, xmax: number, preset: Preset = "brand"): FigData {
  let slot = 0;
  const dark = darkPage();
  const notes = [m.yScale === "sqrt" && "square root of the intensity", m.yScale === "log" && "log10 of the intensity", m.weighted && "difference divided by sigma, scaled for display", m.yScale !== "linear" && !m.weighted && "difference taken between the transformed curves"].filter(Boolean);
  return {
    axis: m.axis, lambda: m.lambda, x: m.x, xmin, xmax, ...(notes.length ? { yNote: notes.join("; ") } : {}),
    series: m.series.map((s) => ({ label: s.label, kind: s.kind === "obs" ? "exp" : "calc", slot: s.kind === "obs" ? 0 : slot++, y: s.y, themeColor: curveColor(preset, s.id, cssVar(s.color), dark), dash: s.dash, ticks: s.ticks, ...(s.kind === "overlay" && { scale: s.scale }) })),
  };
}

const short = (v: number) => (Math.abs(v) >= 1e5 || (v !== 0 && Math.abs(v) < 1e-2) ? v.toExponential(1) : String(Number(v.toPrecision(3))));

/**
 * Labels of the intensity axis on a square-root or log axis. On a log axis a tick below the
 * smallest intensity lies in the band of the difference curve, which has no intensity to name.
 */
export function intensityLabels(scale: PlotScale, floor: number): (splits: number[]) => string[] {
  const back = fromScale(scale);
  const lowest = scale === "log" ? Math.log10(floor) - 1e-9 : -Infinity;
  return (splits) => splits.map((v) => (v < lowest ? "" : short(back(v))));
}

/**
 * Tick positions of a log axis, as log10 values: 1, 2 and 5 times each power of ten from the
 * smallest intensity up. A pattern often spans less than two decades, where whole decades alone
 * would leave one label.
 */
export function logSplits(min: number, max: number, floor: number): number[] {
  const from = Math.max(min, Math.log10(floor));
  const out: number[] = [];
  for (let k = Math.floor(from); k <= Math.ceil(max); k++) {
    for (const m of [1, 2, 5]) {
      const v = k + Math.log10(m);
      if (v >= from - 1e-9 && v <= max + 1e-9) out.push(v);
    }
  }
  // A pattern within one step of the 1-2-5 series gets its two ends.
  return out.length < 2 && max > from ? [from, max] : out;
}

/** Labels of the cumulative share: the axis runs below 0 only to clear the tick rows. */
export function shareLabels(splits: number[]): string[] {
  return splits.map((v) => (v < 0 ? "" : String(Number(v.toFixed(2)))));
}

/** The shown range moved by `by`, kept inside the data from `lo` to `hi`. */
export function panRange(min: number, max: number, by: number, lo: number, hi: number): [number, number] {
  if (max - min >= hi - lo) return [min, max];
  const shift = Math.max(max - hi, Math.min(min - lo, by));
  return [min - shift, max - shift];
}

/** The tick under the pointer: the nearest one of the row at height `top`, within five pixels. */
export function tickAt(rows: PlotModel["rows"], height: number, left: number, top: number, pos: (x: number) => number): { label: string; hkl: number[]; d: number } | null {
  const i = Math.floor((top - (height - rows.length * TICK_ROW)) / TICK_ROW);
  const row = rows[i];
  if (i < 0 || !row?.hkl) return null;
  let best: { x: number; hkl: number[]; d: number } | null = null;
  let near = 5;
  for (const k of row.hkl) {
    const far = Math.abs(pos(k.x) - left);
    if (far <= near) {
      near = far;
      best = k;
    }
  }
  return best && { label: row.label, hkl: best.hkl, d: best.d };
}

export class Plot {
  private plot: uPlot | null = null;
  private lastAxis = "";
  private lastReset = 0;
  private drawn = "";
  private preset: Preset = "brand";
  model: PlotModel | null = null;

  constructor(private box: HTMLElement) {}

  get empty() {
    return !this.model?.x.length;
  }

  /** The curves in the shown range, for the figure. */
  figure(): FigData | null {
    if (!this.model?.x.length) return null;
    const { x } = this.model;
    const lo = this.plot?.scales.x.min ?? x[0];
    const hi = this.plot?.scales.x.max ?? x[x.length - 1];
    return figureOf(this.model, Math.max(lo, x[0]), Math.min(hi, x[x.length - 1]), this.preset);
  }

  /** Draw when `key` or the size changed. */
  draw(model: PlotModel, opts: { ticks: boolean; reset: number; key: string; preset?: Preset }) {
    const { box } = this;
    const width = Math.max(box.clientWidth - 16, 240);
    const height = Math.max(box.clientHeight - 48, 260);
    const preset = opts.preset ?? "brand";
    const key = `${opts.key}|${width}|${height}|${opts.reset}|${preset}`;
    if (key === this.drawn) return;
    this.drawn = key;
    this.model = model;
    this.preset = preset;
    (window as unknown as { __clavisxrd: unknown }).__clavisxrd = {
      axis: model.axis,
      lambda: model.lambda,
      x: model.x,
      series: Object.fromEntries(model.series.map((s) => [s.id, { y: s.y, ticks: s.ticks.length, scale: s.scale }])),
      yScale: model.yScale,
      weighted: model.weighted,
      cumulative: !!model.cumulative,
      preset,
      rows: model.rows.map((r) => ({ label: r.label, ticks: r.ticks })),
      yFloor: model.yFloor,
      range: () => [this.plot?.scales.x.min, this.plot?.scales.x.max],
      // The labels the axes drew last, bottom, left and (with the cumulative curve) right.
      labels: () => (this.plot?.axes ?? []).map((a) => (a as unknown as { _values?: string[] })._values ?? []),
    };
    const axisKey = `${model.axis}|${model.lambda}|${model.x[0]}|${model.x.length}`;
    const keep = this.plot && axisKey === this.lastAxis && opts.reset === this.lastReset ? { min: this.plot.scales.x.min, max: this.plot.scales.x.max } : null;
    this.lastAxis = axisKey;
    this.lastReset = opts.reset;
    this.plot?.destroy();
    this.plot = null;
    box.replaceChildren();
    const xLabel = AXES[model.axis].label + (model.axis === "q" && Number.isFinite(model.lambda) ? `, λ = ${model.lambda.toFixed(5)} Å` : "");
    box.setAttribute("aria-label", t("plotAriaFull", { axis: xLabel, names: model.series.map((s) => s.label).join(", ") || t("plotEmpty") }));
    if (!model.x.length) return;

    const dark = darkPage();
    const fitted = model.series.some((s) => s.kind === "calc");
    const marks = preset !== "brand" && PRESETS[preset].plus && fitted;
    const data: (number | null)[][] = [model.x];
    const series: uPlot.Series[] = [{ label: xLabel }];
    const bands: uPlot.Band[] = [];
    if (model.sigma.length) {
      data.push(...(model.sigma as number[][]));
      series.push({ label: "I + σ", stroke: "transparent", auto: false, class: "xrd-band" }, { label: "I − σ", stroke: "transparent", auto: false, class: "xrd-band" });
      bands.push({ series: [1, 2], fill: cssVar("--sigma") });
    }
    let obsAt = -1;
    let obsStroke = "";
    for (const s of model.series) {
      data.push(s.y);
      const stroke = curveColor(preset, s.id, cssVar(s.color), dark);
      if (s.kind === "obs") {
        obsAt = data.length - 1;
        obsStroke = stroke;
      }
      series.push(
        s.kind === "obs" && fitted
          ? { label: s.label, stroke, paths: () => null, points: marks ? { show: false } : { show: true, size: 4, width: 1, stroke, fill: "transparent" } }
          : { label: s.label, stroke, width: s.width, dash: s.dash },
      );
    }
    const rows = opts.ticks ? model.rows : [];
    const bandFrac = Math.min(0.45, (rows.length * TICK_ROW) / Math.max(height - 90, 100));
    const axis = { stroke: cssVar("--c-ink-2"), grid: { stroke: cssVar("--c-line"), width: 1 }, ticks: { stroke: cssVar("--c-line-strong"), width: 1 }, font: AXIS_FONT, labelFont: LABEL_FONT, labelSize: 28 };
    const yLabel = model.yScale === "sqrt" ? `${t("intensity")} (√)` : model.yScale === "log" ? `${t("intensity")} (log)` : t("intensity");
    const axes: uPlot.Axis[] = [
      { ...axis, label: xLabel },
      { ...axis, label: yLabel, size: width < 500 ? 64 : 84, ...(model.yScale !== "linear" && { values: (_u: uPlot, splits: number[]) => intensityLabels(model.yScale, model.yFloor)(splits) }), ...(model.yScale === "log" && { splits: (_u: uPlot, _i: number, min: number, max: number) => logSplits(min, max, model.yFloor) }) },
    ];
    const scales: uPlot.Scales = {
      x: { time: false },
      y: {
        range: (_u, lo, hi) => {
          const [min, max] = model.yRange ?? [lo, hi];
          const span = max - min || Math.abs(max) || 1;
          const top = max + span * 0.05;
          return [min - ((top - min) * bandFrac) / (1 - bandFrac), top];
        },
      },
    };
    if (model.cumulative) {
      data.push(model.cumulative);
      series.push({ label: t("plCumulative"), scale: "c", stroke: cssVar("--c-negative"), width: 1.5 });
      scales.c = { range: () => [-(1.05 * bandFrac) / (1 - bandFrac), 1.05] };
      axes.push({ ...axis, scale: "c", side: 1, label: t("plCumulative"), size: 56, grid: { show: false }, values: (_u: uPlot, splits: number[]) => shareLabels(splits) });
    }
    const readout = document.createElement("div");
    readout.className = "ui-coord xrd-plot__readout";
    readout.id = "plot-readout";
    readout.setAttribute("aria-live", "off");
    const name = { tth: "2θ", q: "Q", d: "d", tof: "TOF" }[model.axis];
    const say = (u: uPlot) => {
      const i = u.cursor.idx;
      const left = u.cursor.left ?? -1;
      const top = u.cursor.top ?? -1;
      if (i == null || left < 0) {
        readout.textContent = t("plReadoutHint");
        return;
      }
      const parts = [`${name} ${model.x[i].toFixed(model.axis === "tof" ? 1 : 4)}`];
      const r = model.raw;
      const num = (v: number | null | undefined) => (v == null ? "–" : short(v));
      if (r) parts.push(`${t("plObsShort")} ${num(r.obs[i])}`, `${t("plCalcShort")} ${num(r.calc[i])}`, `${t("plDiffShort")} ${num(r.diff[i])}`);
      const tick = tickAt(rows, u.bbox.height / devicePixelRatio, left, top, (v) => u.valToPos(v, "x"));
      if (tick) parts.push(`${tick.label} (${tick.hkl.join(" ")}) d ${tick.d.toFixed(4)} Å`);
      readout.textContent = parts.join(" · ");
    };
    this.plot = new uPlot(
      {
        width,
        height,
        series,
        bands,
        scales,
        axes,
        cursor: {
          drag: { x: true, y: false },
          bind: {
            // Shift and drag moves the range; a plain drag selects one, as before.
            mousedown: (u, _target, handler) => (e) => {
              if (!e.shiftKey || e.button !== 0) return handler(e);
              pan(u, e);
              return null;
            },
          },
        },
        hooks: {
          draw: [(u) => drawRows(u, rows, preset === "brand" ? null : (PRESETS[preset].ticks?.[dark ? 1 : 0] ?? null)), (u) => marks && obsAt > 0 && drawPlus(u, obsAt, obsStroke)],
          setCursor: [say],
        },
      },
      data as uPlot.AlignedData,
      box,
    );
    readout.textContent = t("plReadoutHint");
    box.appendChild(readout);
    if (keep && keep.min != null && keep.max != null) this.plot.setScale("x", { min: keep.min, max: keep.max });
    // The legend wraps once the plot has its width.
    const plot = this.plot;
    requestAnimationFrame(() => {
      if (this.plot !== plot) return;
      const legend = box.querySelector<HTMLElement>(".u-legend")?.offsetHeight ?? 0;
      const fit = Math.max(box.clientHeight - legend - readout.offsetHeight - 4, 180);
      if (fit !== height) plot.setSize({ width, height: fit });
    });
  }
}

/** Move the shown range with the pointer until the button is released. */
function pan(u: uPlot, e: MouseEvent) {
  const from = e.clientX;
  const min = u.scales.x.min ?? 0;
  const max = u.scales.x.max ?? 1;
  const perPixel = (max - min) / (u.bbox.width / devicePixelRatio || 1);
  const xs = u.data[0];
  const up = () => {
    document.removeEventListener("mousemove", move);
    document.removeEventListener("mouseup", up);
    window.removeEventListener("blur", up);
  };
  const move = (m: MouseEvent) => {
    // The button came up outside the window: the move that follows ends the pan.
    // So does a redraw, which leaves this plot out of the page.
    if (!(m.buttons & 1) || !u.root.isConnected) return up();
    const [lo, hi] = panRange(min, max, (m.clientX - from) * perPixel, xs[0], xs[xs.length - 1]);
    u.setScale("x", { min: lo, max: hi });
  };
  document.addEventListener("mousemove", move);
  document.addEventListener("mouseup", up);
  window.addEventListener("blur", up);
}

/** The pattern as crosses, one per point in the shown range. */
function drawPlus(u: uPlot, at: number, stroke: string) {
  const { ctx } = u;
  const px = devicePixelRatio;
  const xs = u.data[0];
  const ys = u.data[at] as (number | null)[];
  const arm = 3 * px;
  ctx.save();
  ctx.beginPath();
  ctx.rect(u.bbox.left, u.bbox.top, u.bbox.width, u.bbox.height);
  ctx.clip();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = px;
  ctx.setLineDash([]);
  ctx.beginPath();
  const lo = u.scales.x.min ?? -Infinity;
  const hi = u.scales.x.max ?? Infinity;
  for (let i = 0; i < xs.length; i++) {
    const v = ys[i];
    if (v == null || xs[i] < lo || xs[i] > hi) continue;
    const x = u.valToPos(xs[i], "x", true);
    const y = u.valToPos(v, "y", true);
    ctx.moveTo(x - arm, y);
    ctx.lineTo(x + arm, y);
    ctx.moveTo(x, y - arm);
    ctx.lineTo(x, y + arm);
  }
  ctx.stroke();
  ctx.restore();
}

/** Reflection positions, one row per phase or overlay, under the curves. */
function drawRows(u: uPlot, rows: PlotModel["rows"], color: string | null) {
  const { ctx } = u;
  const px = devicePixelRatio;
  const bottom = u.bbox.top + u.bbox.height;
  const left = u.bbox.left;
  const right = left + u.bbox.width;
  ctx.save();
  rows.forEach((r, i) => {
    const y0 = bottom - (rows.length - i) * TICK_ROW * px + 2 * px;
    ctx.strokeStyle = color ?? cssVar(r.color);
    ctx.lineWidth = 1.5 * px;
    ctx.setLineDash(r.dash.map((d) => (d * px) / 3));
    ctx.beginPath();
    for (const v of r.ticks) {
      const x = u.valToPos(v, "x", true);
      if (x < left || x > right) continue;
      ctx.moveTo(x, y0);
      ctx.lineTo(x, y0 + (TICK_ROW - 4) * px);
    }
    ctx.stroke();
  });
  ctx.restore();
}
