// SPDX-License-Identifier: Apache-2.0
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import "./brand/css/tokens.css";
import "./brand/css/components.css";
import "./brand/css/fonts.css";
import "./brand/css/terminal.css";
import "./brand/css/scene.css";
import "./style.css";
import { initTerminalcore } from "./brand/js/kinetic.js";
import { startScene } from "./scene";
import { applyStatic, setLang, t } from "./i18n";
import { load as loadSettings, motionReduced, onSystemMotion, save as saveSettings, defaults as defaultSettings, type Settings } from "./settings";
import { initPalette, type Command } from "./palette";
import { startTour, type Step } from "./tour";
import { fetchSample, SAMPLES } from "./samples";
import { download, figureCsv, figureSvg, svgToPng, type FigData, type FigOpts } from "./figure";
import init, { list_references, parse_experimental, simulate } from "../pkg/clavisxrd.js";
import type { MdJob, MdMessage, MdReply } from "./md-worker";
import {
  arrayMax,
  buildMdRequest,
  buildRequest,
  clampUiso,
  displayScale,
  type Preset,
  rangeFor,
  resample,
  strongTicks,
  twoThetaToQ,
  wavelengths,
} from "./physics";

interface RefInfo {
  id: string;
  label: string;
  cell: number[];
}
interface Tick {
  hkl: number[];
  two_theta: number;
  d: number;
  i: number;
}
interface SimResult {
  two_theta: number[];
  y: number[];
  ticks: Tick[];
}
interface ExpData {
  two_theta: number[];
  intensity: number[];
  sigma: number[] | null;
  columns: number;
}
interface RefState {
  info: RefInfo;
  enabled: boolean;
  scale: number;
  color: string;
  dash: number[];
}
interface MdInfo {
  frames: number;
  atoms: number;
  elements: Record<string, number>;
  cell: number[];
  dropped_virtual: number;
}
interface MdState {
  name: string;
  info: MdInfo;
  /** Bumped on every successful load, so results of an older file are ignored. */
  load: number;
  frame: number;
  includeH: boolean;
  uiso: number;
  scale: number;
}
/** One calculated curve on the plot with its tick row. */
interface Overlay {
  id: string;
  label: string;
  color: string;
  dash: number[];
  sim: SimResult;
  ticks: Tick[];
}

/** Brand chart tokens (night and day); dashes separate tick rows without colour. */
const COLORS = ["--c-chart-2", "--c-chart-3", "--c-chart-4", "--c-chart-5"];
const DASHES = [[], [6, 3], [2, 2], [8, 3, 2, 3]];
const MD_COLOR = "--c-support-ink";
const MD_DASH = [4, 2, 1, 2];
const TICK_ROW = 14;
const AXIS_FONT = '13px "Meslo LGS NF", ui-monospace, monospace';
const LABEL_FONT = 'bold 13px "Meslo LGS NF", ui-monospace, monospace';
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

let settings: Settings = loadSettings();
/** The data behind the last drawn plot, for the figure and CSV export. */
let lastFig: FigData | null = null;

const state = {
  exp: null as ExpData | null,
  fileName: "",
  preset: "cuka1" as Preset,
  custom: 0.65303,
  axis: "tth" as "tth" | "q",
  zero: 0,
  refs: [] as RefState[],
};

let plot: uPlot | null = null;
let pending = false;
let lastAxisKey = "";
const simCache = new Map<string, SimResult>();

let md: MdState | null = null;
let mdLoads = 0;
/** Latest MD result and the request key it answers; the curve stays up while a newer one runs. */
let mdSim: SimResult | null = null;
let mdSimKey = "";
let mdError: string | null = null;
let mdWanted: { key: string; frame: number; req: unknown } | null = null;
let mdBusy = false;
const worker = new Worker(new URL("./md-worker.ts", import.meta.url), { type: "module" });
const replies = new Map<number, (r: MdReply) => void>();
let nextId = 1;
worker.onmessage = (e: MessageEvent<MdReply>) => {
  replies.get(e.data.id)?.(e.data);
  replies.delete(e.data.id);
};
/** A worker that fails to load or to post would leave every request pending; fail them instead. */
function failAll() {
  for (const settle of replies.values()) settle({ id: 0, ok: false, error: "the MD worker stopped" } as MdReply);
  replies.clear();
}
worker.onerror = failAll;
worker.onmessageerror = failAll;

function callWorker(msg: MdJob): Promise<unknown> {
  const id = nextId++;
  return new Promise((resolve, reject) => {
    replies.set(id, (r) => (r.ok ? resolve(r.value) : reject(new Error(r.error))));
    worker.postMessage({ ...msg, id } as MdMessage);
  });
}

/** Ask the worker for the MD pattern of the current controls; only the newest request runs next. */
function requestMd(range: ReturnType<typeof rangeFor>) {
  if (!md) return;
  const req = buildMdRequest(state.preset, state.custom, range, md.scale, state.zero, md.includeH, md.uiso);
  const key = JSON.stringify([md.load, md.frame, req]);
  if (key === mdSimKey || key === mdWanted?.key) return;
  mdWanted = { key, frame: md.frame, req };
  if (!mdBusy) void pumpMd();
}

async function pumpMd() {
  mdBusy = true;
  $("md-busy").hidden = false;
  while (mdWanted && mdWanted.key !== mdSimKey) {
    const job = mdWanted;
    const load = md?.load;
    try {
      const sim = (await callWorker({ kind: "simulate", frame: job.frame, req: job.req })) as SimResult;
      if (md && md.load === load) {
        mdSim = sim;
        mdError = null;
      }
    } catch (e) {
      if (md && md.load === load) {
        mdSim = null;
        mdError = errText(e);
      }
    }
    mdSimKey = job.key;
  }
  mdBusy = false;
  $("md-busy").hidden = true;
  schedule();
}

function mdCellText(m: MdState) {
  const [a, b, c, al, be, ga] = m.info.cell;
  const s = m.scale;
  const cubic = Math.abs(a - b) < 1e-4 && Math.abs(a - c) < 1e-4 && [al, be, ga].every((v) => Math.abs(v - 90) < 1e-4);
  return cubic ? `box a = ${(a * s).toFixed(4)} Å` : `box ${(a * s).toFixed(3)} × ${(b * s).toFixed(3)} × ${(c * s).toFixed(3)} Å`;
}

function syncMdControls() {
  const box = $("md-controls");
  box.hidden = !md;
  if (!md) {
    $("md-info").textContent = t("mdNone");
    $("md-coord").textContent = t("mdCoordNone");
    return;
  }
  $("md-coord").textContent = t("mdCoord", { n: md.info.atoms });
  const i = md.info;
  const els = Object.entries(i.elements)
    .map(([e, n]) => `${e} ${n}`)
    .join(", ");
  const [, , , al, be, ga] = i.cell;
  $("md-info").textContent =
    t("mdInfo", {
      name: md.name,
      n: i.atoms,
      els,
      cell: mdCellText({ ...md, scale: 1 }),
      angles: `${al.toFixed(2)}/${be.toFixed(2)}/${ga.toFixed(2)}`,
      frames: i.frames === 1 ? t("mdFrames1") : t("mdFramesN", { n: i.frames }),
    }) + (i.dropped_virtual ? t("mdVirtual", { n: i.dropped_virtual }) : "");
  $("md-cell").textContent = mdCellText(md);
  $("md-scale-out").textContent = `×${md.scale.toFixed(4)}`;
  $("md-scale").setAttribute("aria-valuetext", `${mdCellText(md)}, scale ${md.scale.toFixed(4)}`);
}

function clearMd() {
  md = null;
  mdSim = null;
  mdSimKey = "";
  mdWanted = null;
  mdError = null;
  syncMdControls();
}

async function loadMdFile(file: File): Promise<boolean> {
  try {
    const text = await file.text();
    const info = (await callWorker({ kind: "load", text })) as MdInfo;
    clearMd();
    md = { name: file.name, info, load: ++mdLoads, frame: 0, includeH: $<HTMLInputElement>("md-h").checked, uiso: 0, scale: 1 };
    const frame = $<HTMLSelectElement>("md-frame");
    frame.replaceChildren(
      ...Array.from({ length: Math.min(info.frames, 2000) }, (_, k) => new Option(String(k), String(k))),
    );
    $<HTMLInputElement>("md-uiso").value = "0";
    $<HTMLInputElement>("md-scale").value = "1";
    syncMdControls();
    schedule();
    return true;
  } catch (e) {
    clearMd();
    mdError = t("mdReadFail", { name: file.name, err: errText(e) });
    schedule();
    return false;
  }
}

function showError(msg: string | null) {
  const el = $("status");
  el.hidden = !msg;
  el.textContent = msg ?? "";
}

function errText(e: unknown) {
  return String((e as Error)?.message ?? e);
}

function cssVar(name: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function cellText(r: RefState) {
  const [a, b, c] = r.info.cell;
  const s = r.scale;
  const same = (x: number, y: number) => Math.abs(x - y) < 1e-6;
  const f = (v: number) => (v * s).toFixed(4);
  if (same(a, b) && same(b, c)) return `a = ${f(a)} Å`;
  if (same(a, b)) return `a = ${f(a)} Å, c = ${f(c)} Å`;
  return `a = ${f(a)} Å, b = ${f(b)} Å, c = ${f(c)} Å`;
}

function buildRefControls() {
  const box = $("refs");
  box.replaceChildren();
  for (const r of state.refs) {
    const row = document.createElement("div");
    row.className = "ref";
    row.innerHTML = `
      <label class="ref-head"><input type="checkbox" /> <span class="swatch"></span><span></span></label>
      <div class="ref-body">
        <input class="xrd-range" type="range" min="0.97" max="1.03" step="0.0001" value="1" />
        <div class="ref-cell"><span class="cell"></span><span class="scale"></span></div>
      </div>`;
    const [check, slider] = row.querySelectorAll("input");
    (row.querySelector(".swatch") as HTMLElement).style.background = `var(${r.color})`;
    (row.querySelector(".ref-head span:last-child") as HTMLElement).textContent = r.info.label;
    check.setAttribute("aria-label", t("refShow", { name: r.info.label }));
    slider.setAttribute("aria-label", t("refScale", { name: r.info.label }));
    const cell = row.querySelector(".cell") as HTMLElement;
    const scale = row.querySelector(".scale") as HTMLElement;
    const sync = () => {
      cell.textContent = cellText(r);
      scale.textContent = `×${r.scale.toFixed(4)}`;
      slider.setAttribute("aria-valuetext", `${cellText(r)}, scale ${r.scale.toFixed(4)}`);
      row.toggleAttribute("data-off", !r.enabled);
      slider.disabled = !r.enabled;
    };
    check.checked = r.enabled;
    check.addEventListener("change", () => {
      r.enabled = check.checked;
      sync();
      schedule();
    });
    slider.addEventListener("input", () => {
      r.scale = Number(slider.value);
      sync();
      schedule();
    });
    row.dataset.ref = r.info.id;
    sync();
    box.append(row);
  }
}

function schedule() {
  if (pending) return;
  pending = true;
  requestAnimationFrame(() => {
    pending = false;
    try {
      render();
    } catch (e) {
      showError(errText(e));
    }
  });
}

/** One wasm call per distinct (reference, lattice, zero, λ, grid); axis, resize and theme changes reuse it. */
function simulateCached(r: RefState, lams: [number, number][], range: ReturnType<typeof rangeFor>) {
  const key = JSON.stringify([r.info.id, r.scale, state.zero, lams, range]);
  let sim = simCache.get(key);
  if (!sim) {
    const req = buildRequest(state.preset, state.custom, range, r.scale, state.zero);
    sim = simulate(r.info.id, req) as SimResult;
    if (simCache.size > 64) simCache.clear();
    simCache.set(key, sim);
  }
  return sim;
}

function render() {
  const errors: string[] = [];
  const exp = state.exp;
  const range = rangeFor(exp?.two_theta ?? null);
  let lams: [number, number][];
  try {
    lams = wavelengths(state.preset, state.custom);
  } catch (e) {
    lams = [];
    errors.push(errText(e));
  }
  const lambda = lams[0]?.[0] ?? NaN;
  const sims: Overlay[] = [];
  if (lams.length) {
    for (const r of state.refs.filter((x) => x.enabled)) {
      try {
        const sim = simulateCached(r, lams, range);
        sims.push({ id: r.info.id, label: r.info.label, color: cssVar(r.color), dash: r.dash, sim, ticks: sim.ticks });
      } catch (e) {
        errors.push(`${r.info.label}: ${errText(e)}`);
      }
    }
    requestMd(range);
  }
  if (md && mdSim) {
    sims.push({ id: "md", label: `MD: ${md.name}`, color: cssVar(MD_COLOR), dash: MD_DASH, sim: mdSim, ticks: strongTicks(mdSim.ticks) });
  }
  if (mdError) errors.push(`MD: ${mdError}`);
  const useQ = state.axis === "q" && Number.isFinite(lambda);
  const toX = (t: number) => (useQ ? twoThetaToQ(t, lambda) : t);
  const xLabel = useQ ? `Q (Å⁻¹), λ = ${lambda.toFixed(5)} Å` : "2θ (°)";
  const showTicks = settings.ticks;
  const base = exp ? exp.two_theta : sims[0]?.sim.two_theta ?? [];
  const expMax = exp ? arrayMax(exp.intensity) : null;

  const data: (number | null)[][] = [base.map(toX)];
  const series: uPlot.Series[] = [{ label: xLabel }];
  const bands: uPlot.Band[] = [];
  if (exp) {
    if (exp.sigma) {
      const s = exp.sigma;
      data.push(exp.intensity.map((v, i) => v + s[i]), exp.intensity.map((v, i) => v - s[i]));
      series.push({ label: "I + σ", stroke: "transparent" }, { label: "I − σ", stroke: "transparent" });
      bands.push({ series: [1, 2], fill: cssVar("--sigma") });
    }
    data.push(exp.intensity);
    series.push({ label: t("experimental"), stroke: cssVar("--c-ink"), width: 1.5 });
  }
  const debug: Record<string, { y: number[]; ticks: Tick[]; scale: number }> = {};
  const figCalc: FigData["series"] = [];
  for (const o of sims) {
    const k = displayScale(o.sim.y, expMax);
    const y = (exp || o.sim.two_theta.length !== base.length ? resample(o.sim.two_theta, o.sim.y, base) : o.sim.y).map(
      (v) => v * k,
    );
    data.push(y);
    series.push({ label: o.label, stroke: o.color, width: 2, dash: o.dash });
    debug[o.id] = { y, ticks: o.ticks, scale: k };
    figCalc.push({ label: o.label, kind: "calc", slot: o.id === "md" ? state.refs.length : state.refs.findIndex((r) => r.info.id === o.id), y, themeColor: o.color, dash: o.dash, scale: k, ticks: o.ticks.map((tk) => ({ x: toX(tk.two_theta), hkl: tk.hkl, d: tk.d, i: tk.i })) });
  }
  (window as unknown as { __clavisxrd: unknown }).__clavisxrd = {
    axis: useQ ? "q" : "tth",
    lambda,
    x: data[0],
    exp: exp?.intensity ?? null,
    refs: debug,
  };
  showError(errors.length ? errors.join(" · ") : null);

  const box = $("plot");
  const names = [exp ? state.fileName : null, ...sims.map((s) => s.label)].filter(Boolean);
  box.setAttribute("aria-label", t("plotAriaFull", { axis: xLabel, names: names.join(", ") || t("plotEmpty") }));
  const axisKey = `${useQ}|${lambda}|${state.fileName}`;
  const keepX = plot && axisKey === lastAxisKey ? { min: plot.scales.x.min, max: plot.scales.x.max } : null;
  lastAxisKey = axisKey;
  plot?.destroy();
  plot = null;
  box.replaceChildren();
  const empty = data[0].length === 0;
  setEmpty(empty);
  box.hidden = empty;
  $<HTMLButtonElement>("open-export").disabled = empty;
  const curves = (exp ? 1 : 0) + sims.length;
  const axisName = useQ ? "Q" : "2θ";
  $("plot-coord").textContent = empty ? t("plotEmpty") : curves === 1 ? t("plotCurves1", { axis: axisName }) : t("plotCurvesN", { n: curves, axis: axisName });
  $("refs-coord").textContent = t("refsCoord", { n: state.refs.filter((r) => r.enabled).length, m: state.refs.length });
  $("inst-coord").textContent =
    state.preset === "cuka1" ? "cu kα1" : state.preset === "cuka12" ? "cu kα1+kα2" : `λ ${state.custom} å`;
  if (empty) {
    lastFig = null;
    return;
  }
  const figSeries: FigData["series"] = exp
    ? [{ label: state.fileName, kind: "exp", slot: 0, y: exp.intensity, themeColor: cssVar("--c-ink"), dash: [], ticks: [] }, ...figCalc]
    : figCalc;
  lastFig = { axis: useQ ? "q" : "tth", lambda, x: data[0] as number[], series: figSeries, xmin: 0, xmax: 0 };

  const width = Math.max(box.clientWidth, 280);
  const height = Math.max(Math.min(window.innerHeight - 200, 720), 420);
  const tickBand = showTicks ? sims.length * TICK_ROW : 0;
  /** Fraction of the plot height kept free below the data for the tick rows (axis + legend ≈ 90 px). */
  const bandFrac = Math.min(0.45, tickBand / Math.max(height - 90, 100));
  const opts: uPlot.Options = {
    width,
    height,
    series,
    bands,
    scales: {
      x: { time: false },
      y: {
        range: (_u, min, max) => {
          const span = max - min || Math.abs(max) || 1;
          const top = max + span * 0.05;
          return [min - ((top - min) * bandFrac) / (1 - bandFrac), top];
        },
      },
    },
    axes: [
      { label: xLabel, stroke: cssVar("--c-ink-2"), grid: { stroke: cssVar("--c-line"), width: 1 }, ticks: { stroke: cssVar("--c-line-strong"), width: 1 }, font: AXIS_FONT, labelFont: LABEL_FONT, labelSize: 28 },
      { label: t("intensity"), stroke: cssVar("--c-ink-2"), grid: { stroke: cssVar("--c-line"), width: 1 }, ticks: { stroke: cssVar("--c-line-strong"), width: 1 }, size: 84, font: AXIS_FONT, labelFont: LABEL_FONT, labelSize: 28 },
    ],
    cursor: { drag: { x: true, y: false } },
    hooks: {
      draw: [
        (u) => {
          if (!showTicks) return;
          const ctx = u.ctx;
          const px = devicePixelRatio;
          const bottom = u.bbox.top + u.bbox.height;
          const left = u.bbox.left;
          const right = left + u.bbox.width;
          ctx.save();
          sims.forEach((o, row) => {
            const y0 = bottom - (sims.length - row) * TICK_ROW * px + 2 * px;
            ctx.strokeStyle = o.color;
            ctx.lineWidth = 1.5 * px;
            ctx.setLineDash(o.dash.map((d) => (d * px) / 3));
            ctx.beginPath();
            for (const t of o.ticks) {
              const x = u.valToPos(toX(t.two_theta), "x", true);
              if (x < left || x > right) continue;
              ctx.moveTo(x, y0);
              ctx.lineTo(x, y0 + (TICK_ROW - 4) * px);
            }
            ctx.stroke();
          });
          ctx.restore();
        },
      ],
    },
  };
  plot = new uPlot(opts, data as uPlot.AlignedData, box);
  if (keepX && keepX.min != null && keepX.max != null) plot.setScale("x", { min: keepX.min, max: keepX.max });
}

function syncExpInfo() {
  const exp = state.exp;
  if (!exp) {
    $("exp-coord").textContent = t("expCoordNone");
    $("file-info").textContent = t("expNone");
    return;
  }
  const n = exp.two_theta.length;
  $("exp-coord").textContent = t("expCoord", { n });
  $("file-info").textContent =
    t("expInfo", { name: state.fileName, n, min: exp.two_theta[0].toFixed(2), max: exp.two_theta[n - 1].toFixed(2) }) +
    (exp.sigma ? t("expSigma") : t("expNoSigma"));
}

async function loadFile(file: File): Promise<boolean> {
  try {
    const text = await file.text();
    const exp = parse_experimental(text) as ExpData;
    state.exp = exp;
    state.fileName = file.name;
    syncExpInfo();
    showError(null);
    schedule();
    return true;
  } catch (e) {
    showError(t("readFail", { name: file.name, err: errText(e) }));
    return false;
  }
}

function wire() {
  const input = $<HTMLInputElement>("file");
  input.addEventListener("change", () => {
    const f = input.files?.[0];
    input.value = "";
    if (f) loadFile(f);
  });
  const drop = input.parentElement as HTMLElement;
  for (const ev of ["dragover", "drop"]) window.addEventListener(ev, (e) => e.preventDefault());
  drop.addEventListener("dragover", () => drop.classList.add("drag"));
  drop.addEventListener("dragleave", () => drop.classList.remove("drag"));
  drop.addEventListener("drop", (e) => {
    drop.classList.remove("drag");
    const f = e.dataTransfer?.files[0];
    if (f) loadFile(f);
  });
  const mdInput = $<HTMLInputElement>("md-file");
  mdInput.addEventListener("change", () => {
    const f = mdInput.files?.[0];
    mdInput.value = "";
    if (f) loadMdFile(f);
  });
  const mdDrop = mdInput.parentElement as HTMLElement;
  mdDrop.addEventListener("dragover", () => mdDrop.classList.add("drag"));
  mdDrop.addEventListener("dragleave", () => mdDrop.classList.remove("drag"));
  mdDrop.addEventListener("drop", (e) => {
    mdDrop.classList.remove("drag");
    const f = e.dataTransfer?.files[0];
    if (f) loadMdFile(f);
  });
  $<HTMLSelectElement>("md-frame").addEventListener("change", (e) => {
    if (md) md.frame = Number((e.target as HTMLSelectElement).value);
    schedule();
  });
  $<HTMLInputElement>("md-h").addEventListener("change", (e) => {
    if (md) md.includeH = (e.target as HTMLInputElement).checked;
    schedule();
  });
  const uiso = $<HTMLInputElement>("md-uiso");
  uiso.addEventListener("change", () => {
    const u = clampUiso(Number(uiso.value));
    uiso.value = String(u);
    if (md) md.uiso = u;
    schedule();
  });
  const mdScale = $<HTMLInputElement>("md-scale");
  mdScale.addEventListener("input", () => {
    if (!md) return;
    md.scale = Number(mdScale.value);
    syncMdControls();
    schedule();
  });
  $("md-clear").addEventListener("click", () => {
    clearMd();
    schedule();
  });
  const preset = $<HTMLSelectElement>("preset");
  const custom = $<HTMLInputElement>("custom");
  preset.addEventListener("change", () => {
    state.preset = preset.value as Preset;
    $("custom-row").hidden = state.preset !== "custom";
    schedule();
  });
  custom.addEventListener("change", () => {
    state.custom = Number(custom.value);
    schedule();
  });
  document.querySelectorAll<HTMLInputElement>('input[name="axis"]').forEach((r) =>
    r.addEventListener("change", () => {
      state.axis = r.value as "tth" | "q";
      schedule();
    }),
  );
  const zero = $<HTMLInputElement>("zero");
  zero.addEventListener("input", () => {
    state.zero = Number(zero.value);
    $("zero-out").textContent = `${state.zero >= 0 ? "+" : ""}${state.zero.toFixed(3)}°`;
    schedule();
  });
  new ResizeObserver(() => schedule()).observe($("plot"));
  window.addEventListener("resize", () => schedule());
}

let stopScene: (() => void) | null = null;
let stopLens: (() => void) | null = null;
let scenePeaks: { two_theta: number; i: number }[] = [];
let engineReady: boolean | null = null;
const reduced = () => motionReduced(settings);

/** The signature scene fills the plot panel while nothing is plotted; it restarts when it reappears so it measures its box. */
function setEmpty(empty: boolean) {
  const scene = $("scene");
  const want = empty && settings.scene && scenePeaks.length > 0;
  const wasHidden = scene.hidden;
  scene.hidden = !want;
  $("empty-hint").hidden = !empty;
  if (!want) {
    stopScene?.();
    stopScene = null;
    return;
  }
  if (stopScene && !wasHidden) return;
  stopScene?.();
  stopScene = startScene(scene, scenePeaks, reduced);
}

/* ---------- Settings ---------- */

function applySettings() {
  const root = document.documentElement;
  if (settings.theme === "system") delete root.dataset.theme;
  else root.dataset.theme = settings.theme;
  setLang(settings.lang);
  root.lang = settings.lang;
  root.dataset.lang = settings.lang;
  const still = reduced();
  root.dataset.motion = still ? "reduce" : "full";
  const lens = settings.lens && !still;
  if (lens && !stopLens) stopLens = initTerminalcore();
  if (!lens && stopLens) {
    stopLens();
    stopLens = null;
  }
  applyStatic();
  $("engine").textContent = engineReady === null ? t("engineLoading") : engineReady ? t("engineReady") : t("engineFailed");
  const radio = (name: string, value: string) =>
    document.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`).forEach((r) => (r.checked = r.value === value));
  radio("set-theme", settings.theme);
  radio("set-lang", settings.lang);
  radio("set-motion", settings.motion);
  $<HTMLInputElement>("set-ticks").checked = settings.ticks;
  $<HTMLInputElement>("set-scene").checked = settings.scene;
  $<HTMLInputElement>("set-lens").checked = settings.lens;
  syncExpInfo();
  syncMdControls();
  if (state.refs.length) buildRefControls();
  schedule();
}

function update(patch: Partial<Settings>) {
  settings = { ...settings, ...patch };
  saveSettings(settings);
  applySettings();
}

function wireSettings() {
  const radios = (name: string, apply: (v: string) => void) =>
    document.querySelectorAll<HTMLInputElement>(`input[name="${name}"]`).forEach((r) => r.addEventListener("change", () => apply(r.value)));
  radios("set-theme", (v) => update({ theme: v as Settings["theme"] }));
  radios("set-lang", (v) => update({ lang: v as Settings["lang"] }));
  radios("set-motion", (v) => update({ motion: v as Settings["motion"] }));
  for (const key of ["ticks", "scene", "lens"] as const)
    $<HTMLInputElement>(`set-${key}`).addEventListener("change", (e) => update({ [key]: (e.target as HTMLInputElement).checked }));
  $("set-tour").addEventListener("click", () => runTour());
  $("set-reset").addEventListener("click", () => update({ ...defaultSettings(), theme: "system", toured: settings.toured }));
  onSystemMotion(applySettings);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applySettings);
}

/* ---------- Tabs ---------- */

type Tab = "work" | "settings";
function selectTab(which: Tab, focus = false) {
  const tabs: Record<Tab, HTMLElement> = { work: $("tab-work"), settings: $("tab-settings") };
  (Object.keys(tabs) as Tab[]).forEach((k) => {
    tabs[k].setAttribute("aria-selected", String(k === which));
    tabs[k].tabIndex = k === which ? 0 : -1;
  });
  const wasHidden = $("panel-work").hidden;
  $("panel-work").hidden = which !== "work";
  $("panel-settings").hidden = which !== "settings";
  if (focus) tabs[which].focus();
  if (which === "work" && wasHidden) {
    // The scene and the plot measured a hidden (zero-width) box; draw both again at the real width.
    stopScene?.();
    stopScene = null;
    schedule();
  }
}

function wireTabs() {
  const order: Tab[] = ["work", "settings"];
  $("tab-work").addEventListener("click", () => selectTab("work"));
  $("tab-settings").addEventListener("click", () => selectTab("settings"));
  document.querySelector(".xrd-tabs")!.addEventListener("keydown", (e) => {
    const ev = e as KeyboardEvent;
    const now = order.findIndex((k) => $(`tab-${k}`).getAttribute("aria-selected") === "true");
    const to =
      ev.key === "ArrowRight" ? (now + 1) % order.length
      : ev.key === "ArrowLeft" ? (now + order.length - 1) % order.length
      : ev.key === "Home" ? 0
      : ev.key === "End" ? order.length - 1
      : -1;
    if (to < 0) return;
    ev.preventDefault();
    selectTab(order[to], true);
  });
}

/* ---------- Tutorial ---------- */

let tourEnd: (() => void) | null = null;
function runTour() {
  if (tourEnd) return;
  palette?.close();
  const work = () => selectTab("work");
  const steps: Step[] = [
    { title: "t0Title", body: "t0Body", before: work },
    {
      title: "t1Title",
      body: "t1Body",
      target: () => $("exp-panel"),
      before: work,
      actions: [
        { label: "tourSamplePattern", primary: true, run: () => tourPattern() },
        { label: "tourOwnFile", accept: $<HTMLInputElement>("file").accept, run: (f) => tourPattern(f) },
      ],
    },
    {
      title: "t2Title",
      body: "t2Body",
      target: () => $("md-panel"),
      before: work,
      actions: [
        { label: "tourSampleGro", primary: true, run: () => tourGro() },
        { label: "tourOwnFile", accept: $<HTMLInputElement>("md-file").accept, run: (f) => tourGro(f) },
      ],
    },
    { title: "t3Title", body: "t3Body", target: () => $("inst-panel"), before: work },
    {
      title: "t4Title",
      body: "t4Body",
      target: () => $("refs-panel"),
      before: work,
      actions: [{ label: "tourRefOn", primary: true, run: async () => tourRef("sII-THF") }],
    },
    { title: "t5Title", body: "t5Body", target: () => $("plot-panel"), before: work },
    { title: "t6Title", body: "t6Body", target: () => $("open-palette"), before: work },
    { title: "t7Title", body: "t7Body", target: () => document.querySelector<HTMLElement>("#panel-settings .xrd-panel"), before: () => selectTab("settings") },
  ];
  $("welcome").hidden = true;
  tourEnd = startTour(steps, {
    reduced,
    onEnd: () => {
      tourEnd = null;
      if (!settings.toured) update({ toured: true });
    },
  });
}

/** Tutorial actions: each loads through the same path as the page's own inputs and reports what it loaded. */
async function tourPattern(file?: File) {
  const f = file ?? (await fetchSample(SAMPLES.pattern));
  if (!(await loadFile(f))) throw new Error($("status").textContent ?? f.name);
  return $("file-info").textContent ?? f.name;
}

async function tourGro(file?: File) {
  const f = file ?? (await fetchSample(SAMPLES.gro));
  if (!(await loadMdFile(f)) || !md) throw new Error(mdError ?? f.name);
  return t("tourMdDone", { name: md.name, n: md.info.atoms });
}

function tourRef(id: string) {
  const r = state.refs.find((x) => x.info.id === id);
  if (!r) throw new Error(id);
  r.enabled = true;
  buildRefControls();
  schedule();
  return t("tourRefDone");
}

/* ---------- Export ---------- */

function exportChoice() {
  const pick = (name: string) => document.querySelector<HTMLInputElement>(`input[name="${name}"]:checked`)!.value;
  return {
    format: pick("ex-format") as "png" | "svg" | "csv",
    opts: { width: pick("ex-width"), layout: pick("ex-layout"), style: pick("ex-style") } as FigOpts,
  };
}

function figNow(): FigData | null {
  if (!lastFig || !plot) return null;
  const xs = lastFig.x;
  const lo = plot.scales.x.min ?? xs[0];
  const hi = plot.scales.x.max ?? xs[xs.length - 1];
  return { ...lastFig, xmin: Math.max(lo, Math.min(...xs)), xmax: Math.min(hi, Math.max(...xs)) };
}

function buildFigure() {
  const d = figNow();
  if (!d) return null;
  const { format, opts } = exportChoice();
  const fig = figureSvg(d, opts, { bg: cssVar("--c-surface"), ink: cssVar("--c-ink"), font: '"Meslo LGS NF", ui-monospace, monospace' });
  return { d, format, fig };
}

function previewExport() {
  const b = buildFigure();
  if (!b) return;
  const { d, format, fig } = b;
  const box = $("export-preview");
  let img = box.querySelector("img");
  if (!img) {
    img = document.createElement("img");
    box.append(img);
  }
  img.alt = t("exPreview");
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(fig.svg)}`;
  const mm = (pt: number) => Math.round((pt * 25.4) / 72);
  const px = (pt: number) => Math.round((pt / 72) * 300);
  $("export-size").textContent =
    format === "csv"
      ? `${d.x.length} × ${d.series.length + 1}`
      : format === "png"
        ? `${px(fig.widthPt)} × ${px(fig.heightPt)} px`
        : `${mm(fig.widthPt)} × ${mm(fig.heightPt)} mm`;
}

function openExport() {
  if (!lastFig) {
    showError(t("exEmpty"));
    return;
  }
  selectTab("work");
  const dlg = $<HTMLDialogElement>("export");
  previewExport();
  dlg.showModal();
}

function wireExport() {
  const dlg = $<HTMLDialogElement>("export");
  $("open-export").addEventListener("click", openExport);
  $("export-form").addEventListener("change", previewExport);
  $("export-cancel").addEventListener("click", () => dlg.close());
  dlg.addEventListener("click", (e) => e.target === dlg && dlg.close());
  $("export-go").addEventListener("click", async () => {
    const b = buildFigure();
    if (!b) return;
    const base = (state.fileName || md?.name || "clavisxrd").replace(/\.[^.]+$/, "") + "_pxrd";
    try {
      if (b.format === "csv") download(new Blob([figureCsv(b.d)], { type: "text/csv" }), `${base}.csv`);
      else if (b.format === "svg") download(new Blob([b.fig.svg], { type: "image/svg+xml" }), `${base}.svg`);
      else download(await svgToPng(b.fig.svg, b.fig.widthPt, b.fig.heightPt, 300), `${base}.png`);
      dlg.close();
    } catch (e) {
      dlg.close();
      showError(errText(e));
    }
  });
}

/* ---------- Command palette ---------- */

let palette: ReturnType<typeof initPalette> | null = null;

function commands(): Command[] {
  const work = (fn: () => void) => () => {
    selectTab("work");
    fn();
  };
  const onOff = (v: boolean) => (v ? t("on") : t("off"));
  const cur = (v: boolean) => (v ? t("current") : undefined);
  const setRadio = (name: string, value: string) => {
    const r = document.querySelector<HTMLInputElement>(`input[name="${name}"][value="${value}"]`)!;
    r.checked = true;
    r.dispatchEvent(new Event("change", { bubbles: true }));
  };
  const setPreset = (v: Preset) => {
    const sel = $<HTMLSelectElement>("preset");
    sel.value = v;
    sel.dispatchEvent(new Event("change"));
    if (v === "custom") $("custom").focus();
  };
  const list: Command[] = [
    { id: "load-exp", group: t("gFiles"), title: t("cmdLoadExp"), keywords: "open file upload xy xye dat measured 파일 열기 측정 불러오기", run: work(() => $("file").click()) },
    { id: "load-md", group: t("gFiles"), title: t("cmdLoadMd"), keywords: "open gro gromacs md structure 구조 불러오기", run: work(() => $("md-file").click()) },
  ];
  if (md) list.push({ id: "clear-md", group: t("gFiles"), title: t("cmdClearMd"), keywords: "remove delete 삭제 지우기", run: work(() => $("md-clear").click()) });
  state.refs.forEach((r) =>
    list.push({
      id: `ref-${r.info.id}`,
      group: t("gRefs"),
      title: t("cmdRef", { name: r.info.label }),
      hint: onOff(r.enabled),
      keywords: `${r.info.id} reference toggle 기준 켜기 끄기`,
      run: work(() => {
        r.enabled = !r.enabled;
        buildRefControls();
        schedule();
      }),
    }),
  );
  const presets: [Preset, string][] = [
    ["cuka1", "Cu Kα1"],
    ["cuka12", "Cu Kα1 + Kα2"],
    ["custom", t("presetCustom")],
  ];
  for (const [v, name] of presets)
    list.push({ id: `preset-${v}`, group: t("gInst"), title: t("cmdPreset", { name }), hint: cur(state.preset === v), keywords: "wavelength lambda copper 파장", run: work(() => setPreset(v)) });
  for (const [v, name] of [["tth", "2θ"], ["q", "Q"]] as const)
    list.push({ id: `axis-${v}`, group: t("gInst"), title: t("cmdAxis", { name }), hint: cur(state.axis === v), keywords: "axis two theta 축", run: work(() => setRadio("axis", v)) });
  list.push({
    id: "zero",
    group: t("gInst"),
    title: t("cmdZero"),
    hint: `${state.zero >= 0 ? "+" : ""}${state.zero.toFixed(3)}°`,
    keywords: "zero shift offset 영점",
    run: work(() => {
      const z = $<HTMLInputElement>("zero");
      z.value = "0";
      z.dispatchEvent(new Event("input"));
    }),
  });
  if (lastFig) {
    list.push({ id: "export", group: t("gView"), title: t("cmdExport"), keywords: "export save png svg csv figure download 저장 그림 내보내기", run: openExport });
    list.push({
      id: "zoom",
      group: t("gView"),
      title: t("cmdZoom"),
      keywords: "zoom reset 확대",
      run: work(() => {
        lastAxisKey = "";
        schedule();
      }),
    });
  }
  list.push(
    { id: "tab-work", group: t("gView"), title: t("cmdWork"), keywords: "workbench plot 작업대", run: () => selectTab("work", true) },
    { id: "tab-settings", group: t("gView"), title: t("cmdSettings"), keywords: "settings preferences options 설정", run: () => selectTab("settings", true) },
  );
  const themes: [Settings["theme"], string, string][] = [
    ["system", t("themeAuto"), "auto system 자동"],
    ["dark", t("themeNight"), "dark night 다크 밤"],
    ["light", t("themeDay"), "light day 라이트 낮"],
  ];
  for (const [v, name, words] of themes)
    list.push({ id: `theme-${v}`, group: t("gSettings"), title: t("cmdTheme", { name }), hint: cur(settings.theme === v), keywords: `theme 테마 ${words}`, run: () => update({ theme: v }) });
  const langs: [Settings["lang"], string, string][] = [
    ["ko", "한국어", "korean 한국어 한글"],
    ["en", "English", "english 영어"],
  ];
  for (const [v, name, words] of langs)
    list.push({ id: `lang-${v}`, group: t("gSettings"), title: t("cmdLang", { name }), hint: cur(settings.lang === v), keywords: `language 언어 ${words}`, run: () => update({ lang: v }) });
  const motions: [Settings["motion"], string, string][] = [
    ["auto", t("motionAuto"), "auto system 자동"],
    ["on", t("motionOn"), "on animate 켜기"],
    ["off", t("motionOff"), "off reduce still 끄기"],
  ];
  for (const [v, name, words] of motions)
    list.push({ id: `motion-${v}`, group: t("gSettings"), title: t("cmdMotion", { name }), hint: cur(settings.motion === v), keywords: `motion animation 움직임 애니메이션 ${words}`, run: () => update({ motion: v }) });
  list.push(
    { id: "ticks", group: t("gSettings"), title: t("cmdTicks"), hint: onOff(settings.ticks), keywords: "ticks reflections hkl 눈금 반사", run: () => update({ ticks: !settings.ticks }) },
    { id: "scene", group: t("gSettings"), title: t("cmdScene"), hint: onOff(settings.scene), keywords: "animation scene 애니메이션", run: () => update({ scene: !settings.scene }) },
    { id: "lens", group: t("gSettings"), title: t("cmdLens"), hint: onOff(settings.lens), keywords: "lens grid effect 렌즈 격자 효과", run: () => update({ lens: !settings.lens }) },
    { id: "tour", group: t("gHelp"), title: t("cmdTour"), keywords: "tutorial guide tour help 튜토리얼 가이드 도움말", run: runTour },
  );
  return list;
}

/* ---------- Page chrome ---------- */

function initChrome() {
  applySettings();
  wireSettings();
  wireTabs();
  wireExport();
  palette = initPalette(commands);
  const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
  for (const id of ["kbd-hint", "kbd-hint-2"]) $(id).textContent = mac ? "⌘K" : "Ctrl K";
  $("open-palette").addEventListener("click", () => palette?.open());
  $("open-tour").addEventListener("click", runTour);
  $("welcome").hidden = settings.toured;
  $("welcome-start").addEventListener("click", runTour);
  $("welcome-dismiss").addEventListener("click", () => {
    $("welcome").hidden = true;
    update({ toured: true });
  });
  const clock = $("clock");
  const tick = () => {
    clock.textContent = new Date().toTimeString().slice(0, 8);
  };
  tick();
  setInterval(tick, 1000);
}

async function main() {
  initChrome();
  await init();
  engineReady = true;
  $("engine").textContent = t("engineReady");
  $("engine-dot").dataset.ok = "true";
  state.refs = (list_references() as RefInfo[]).map((info, i) => ({
    info,
    enabled: false,
    scale: 1,
    color: COLORS[i % COLORS.length],
    dash: DASHES[(i + Math.floor(i / COLORS.length)) % DASHES.length],
  }));
  try {
    const req = buildRequest("cuka1", 0, { min: 5, max: 60, step: 0.02 }, 1, 0);
    const ticks = (simulate("sI-CH4", req) as SimResult).ticks;
    const top = Math.max(...ticks.map((tk) => tk.i));
    scenePeaks = ticks.filter((tk) => tk.i >= 0.01 * top).map((tk) => ({ two_theta: tk.two_theta, i: tk.i }));
  } catch {
    scenePeaks = [];
  }
  buildRefControls();
  wire();
  schedule();
}

main().catch((e) => {
  engineReady = false;
  $("engine").textContent = t("engineFailed");
  showError(t("startFail", { err: errText(e) }));
});
