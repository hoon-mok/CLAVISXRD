// SPDX-License-Identifier: Apache-2.0
// The plot: measured points, fit curves with the difference below them, overlays and tick rows.
import uPlot from "uplot";
import type { App } from "../app";
import type { SimResult } from "../engine";
import { AXES, type Axis, type FigData } from "../figure";
import { t } from "../i18n";
import { arrayMax, displayScale, resample, strongTicks, twoThetaToQ } from "../physics";
import { isTof, points } from "../project";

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
  rows: { label: string; color: string; dash: number[]; ticks: number[] }[];
  /** Lowest and highest intensity shown, when that is not the range of the curves. */
  yRange?: [number, number];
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

  if (pts) add({ id: "obs", label: app.shownPattern?.name ?? (p.histogram.data.path?.split("/").pop() || t("experimental")), kind: "obs", y: pts.intensity, color: "--c-ink" });
  if (calc && base.length && calc.x.length) {
    const lo = calc.x[0];
    const hi = calc.x[calc.x.length - 1];
    const on = (y: number[]) => resample(calc.x, y, base).map((v, i) => (base[i] < lo || base[i] > hi ? null : v));
    const diff = on(calc.diff);
    const finite = (a: (number | null)[]) => a.filter((v): v is number => v !== null);
    const floor = Math.min(...[pts ? arrayMin(pts.intensity) : 0, arrayMin(calc.bkg)]);
    const span = (top ?? arrayMax(calc.calc)) - floor || 1;
    const shift = floor - arrayMax(finite(diff)) - 0.03 * span;
    if (app.plotMode === "background" && pts) {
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
      add({ id: "calc", label: t("plCalc"), kind: "calc", y: on(calc.calc), color: "--c-accent", width: 2 });
      add({ id: "bkg", label: t("plBkg"), kind: "bkg", y: on(calc.bkg), color: "--c-ink-3", dash: [4, 4] });
      add({ id: "diff", label: t("plResidual"), kind: "diff", y: diff.map((v) => (v === null ? null : v + shift)), color: "--c-ink-2" });
    }
    calc.ticks.forEach((ph, i) => rows.push({ label: ph.phase, color: i % 2 ? "--c-support-ink" : "--c-accent", dash: [], ticks: ph.ticks.map((k) => toX(k.two_theta)) }));
    if (calc.unexplained?.length) rows.push({ label: t("plUnexplained"), color: "--c-negative", dash: [], ticks: calc.unexplained.map(toX) });
  }
  for (const o of overlays) {
    const k = displayScale(o.sim.y, top);
    const y = (o.sim.two_theta !== base ? resample(o.sim.two_theta, o.sim.y, base) : o.sim.y).map((v) => v * k);
    const ticks = ticksOf(o.strong ? strongTicks(o.sim.ticks) : o.sim.ticks);
    add({ id: o.id, label: o.label, kind: "overlay", y, color: o.color, dash: o.dash, width: 2, ticks, scale: k });
    rows.push({ label: o.label, color: o.color, dash: o.dash, ticks: ticks.map((v) => v.x) });
  }
  const x = base.map(toX);
  const sigma = pts?.sigma ? [pts.intensity.map((v, i) => v + pts.sigma![i]), pts.intensity.map((v, i) => v - pts.sigma![i])] : [];
  // The plot library needs a rising x axis; d falls with 2θ and Q falls with the time of flight.
  if (x.length > 1 && x[0] > x[x.length - 1]) {
    x.reverse();
    for (const s of series) s.y = [...s.y].reverse();
    for (const s of sigma) s.reverse();
  }
  return { axis, lambda, x, sigma, series, rows, yRange };
}

function arrayMin(a: number[]): number {
  return -arrayMax(a.map((v) => -v));
}

export const cssVar = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** The figure export's input for the same curves. */
export function figureOf(m: PlotModel, xmin: number, xmax: number): FigData {
  let slot = 0;
  return {
    axis: m.axis, lambda: m.lambda, x: m.x, xmin, xmax,
    series: m.series.map((s) => ({ label: s.label, kind: s.kind === "obs" ? "exp" : "calc", slot: s.kind === "obs" ? 0 : slot++, y: s.y, themeColor: cssVar(s.color), dash: s.dash, ticks: s.ticks, ...(s.kind === "overlay" && { scale: s.scale }) })),
  };
}

export class Plot {
  private plot: uPlot | null = null;
  private lastAxis = "";
  private lastReset = 0;
  private drawn = "";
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
    return figureOf(this.model, Math.max(lo, x[0]), Math.min(hi, x[x.length - 1]));
  }

  /** Draw when `key` or the size changed. */
  draw(model: PlotModel, opts: { ticks: boolean; reset: number; key: string }) {
    const { box } = this;
    const width = Math.max(box.clientWidth - 16, 240);
    const height = Math.max(box.clientHeight - 48, 260);
    const key = `${opts.key}|${width}|${height}|${opts.reset}`;
    if (key === this.drawn) return;
    this.drawn = key;
    this.model = model;
    (window as unknown as { __clavisxrd: unknown }).__clavisxrd = {
      axis: model.axis,
      lambda: model.lambda,
      x: model.x,
      series: Object.fromEntries(model.series.map((s) => [s.id, { y: s.y, ticks: s.ticks.length, scale: s.scale }])),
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

    const data: (number | null)[][] = [model.x];
    const series: uPlot.Series[] = [{ label: xLabel }];
    const bands: uPlot.Band[] = [];
    if (model.sigma.length) {
      data.push(...(model.sigma as number[][]));
      series.push({ label: "I + σ", stroke: "transparent", auto: false, class: "xrd-band" }, { label: "I − σ", stroke: "transparent", auto: false, class: "xrd-band" });
      bands.push({ series: [1, 2], fill: cssVar("--sigma") });
    }
    const fitted = model.series.some((s) => s.kind === "calc");
    for (const s of model.series) {
      data.push(s.y);
      const stroke = cssVar(s.color);
      series.push(
        s.kind === "obs" && fitted
          ? { label: s.label, stroke, paths: () => null, points: { show: true, size: 4, width: 1, stroke, fill: "transparent" } }
          : { label: s.label, stroke, width: s.width, dash: s.dash },
      );
    }
    const rows = opts.ticks ? model.rows : [];
    const bandFrac = Math.min(0.45, (rows.length * TICK_ROW) / Math.max(height - 90, 100));
    const axis = { stroke: cssVar("--c-ink-2"), grid: { stroke: cssVar("--c-line"), width: 1 }, ticks: { stroke: cssVar("--c-line-strong"), width: 1 }, font: AXIS_FONT, labelFont: LABEL_FONT, labelSize: 28 };
    this.plot = new uPlot(
      {
        width,
        height,
        series,
        bands,
        scales: {
          x: { time: false },
          y: {
            range: (_u, lo, hi) => {
              const [min, max] = model.yRange ?? [lo, hi];
              const span = max - min || Math.abs(max) || 1;
              const top = max + span * 0.05;
              return [min - ((top - min) * bandFrac) / (1 - bandFrac), top];
            },
          },
        },
        axes: [{ ...axis, label: xLabel }, { ...axis, label: t("intensity"), size: width < 500 ? 64 : 84 }],
        cursor: { drag: { x: true, y: false } },
        hooks: {
          draw: [(u) => drawRows(u, rows)],
        },
      },
      data as uPlot.AlignedData,
      box,
    );
    if (keep && keep.min != null && keep.max != null) this.plot.setScale("x", { min: keep.min, max: keep.max });
    // The legend wraps once the plot has its width.
    const plot = this.plot;
    requestAnimationFrame(() => {
      if (this.plot !== plot) return;
      const legend = box.querySelector<HTMLElement>(".u-legend")?.offsetHeight ?? 0;
      const fit = Math.max(box.clientHeight - legend - 4, 180);
      if (fit !== height) plot.setSize({ width, height: fit });
    });
  }
}

/** Reflection positions, one row per phase or overlay, under the curves. */
function drawRows(u: uPlot, rows: PlotModel["rows"]) {
  const { ctx } = u;
  const px = devicePixelRatio;
  const bottom = u.bbox.top + u.bbox.height;
  const left = u.bbox.left;
  const right = left + u.bbox.width;
  ctx.save();
  rows.forEach((r, i) => {
    const y0 = bottom - (rows.length - i) * TICK_ROW * px + 2 * px;
    ctx.strokeStyle = cssVar(r.color);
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
