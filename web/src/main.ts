// SPDX-License-Identifier: Apache-2.0
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import "./style.css";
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

/** Colours keep ≥3:1 contrast on light backgrounds; dashes separate tick rows without colour. */
const COLORS = ["#c0392b", "#1f6fa3", "#9a6b00", "#2e7d4f"];
const DASHES = [[], [6, 3], [2, 2], [8, 3, 2, 3]];
const MD_COLOR = "#9b59b6";
const MD_DASH = [4, 2, 1, 2];
const TICK_ROW = 12;
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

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
    $("md-info").textContent = "No structure loaded.";
    return;
  }
  const i = md.info;
  const els = Object.entries(i.elements)
    .map(([e, n]) => `${e} ${n}`)
    .join(", ");
  const [, , , al, be, ga] = i.cell;
  $("md-info").textContent =
    `${md.name}: ${i.atoms} atoms (${els}), ${mdCellText({ ...md, scale: 1 })}, ` +
    `angles ${al.toFixed(2)}/${be.toFixed(2)}/${ga.toFixed(2)}°, ${i.frames} frame${i.frames === 1 ? "" : "s"}` +
    (i.dropped_virtual ? `, ${i.dropped_virtual} virtual sites dropped` : "");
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

async function loadMdFile(file: File) {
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
  } catch (e) {
    clearMd();
    mdError = `Could not read ${file.name}: ${errText(e)}`;
  }
  schedule();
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
  const [a, , c, , , gamma] = r.info.cell;
  const s = r.scale;
  return Math.abs(gamma - 120) < 1e-6
    ? `a = ${(a * s).toFixed(4)} Å, c = ${(c * s).toFixed(4)} Å`
    : `a = ${(a * s).toFixed(4)} Å`;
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
        <input type="range" min="0.97" max="1.03" step="0.0001" value="1" />
        <div class="ref-cell"><span class="cell"></span><span class="scale"></span></div>
      </div>`;
    const [check, slider] = row.querySelectorAll("input");
    (row.querySelector(".swatch") as HTMLElement).style.background = r.color;
    (row.querySelector(".ref-head span:last-child") as HTMLElement).textContent = r.info.label;
    check.setAttribute("aria-label", `Show ${r.info.label}`);
    slider.setAttribute("aria-label", `${r.info.label} lattice scale`);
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
        sims.push({ id: r.info.id, label: r.info.label, color: r.color, dash: r.dash, sim, ticks: sim.ticks });
      } catch (e) {
        errors.push(`${r.info.label}: ${errText(e)}`);
      }
    }
    requestMd(range);
  }
  if (md && mdSim) {
    sims.push({ id: "md", label: `MD: ${md.name}`, color: MD_COLOR, dash: MD_DASH, sim: mdSim, ticks: strongTicks(mdSim.ticks) });
  }
  if (mdError) errors.push(`MD: ${mdError}`);
  const useQ = state.axis === "q" && Number.isFinite(lambda);
  const toX = (t: number) => (useQ ? twoThetaToQ(t, lambda) : t);
  const xLabel = useQ ? `Q (Å⁻¹), λ = ${lambda.toFixed(5)} Å` : "2θ (°)";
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
    series.push({ label: "Experimental", stroke: cssVar("--exp"), width: 1 });
  }
  const debug: Record<string, { y: number[]; ticks: Tick[]; scale: number }> = {};
  for (const o of sims) {
    const k = displayScale(o.sim.y, expMax);
    const y = (exp || o.sim.two_theta.length !== base.length ? resample(o.sim.two_theta, o.sim.y, base) : o.sim.y).map(
      (v) => v * k,
    );
    data.push(y);
    series.push({ label: o.label, stroke: o.color, width: 1.25, dash: o.dash });
    debug[o.id] = { y, ticks: o.ticks, scale: k };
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
  box.setAttribute("aria-label", `PXRD plot against ${xLabel}: ${names.join(", ") || "empty"}`);
  const axisKey = `${useQ}|${lambda}|${state.fileName}`;
  const keepX = plot && axisKey === lastAxisKey ? { min: plot.scales.x.min, max: plot.scales.x.max } : null;
  lastAxisKey = axisKey;
  plot?.destroy();
  plot = null;
  box.replaceChildren();
  if (data[0].length === 0) {
    const p = document.createElement("p");
    p.className = "muted";
    p.textContent = "Load a pattern or enable a reference to plot.";
    box.append(p);
    return;
  }

  const width = Math.max(box.clientWidth, 280);
  const height = Math.max(Math.min(window.innerHeight - 140, 640), 320);
  const tickBand = sims.length * TICK_ROW;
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
      { label: xLabel, stroke: cssVar("--muted"), grid: { stroke: cssVar("--line") } },
      { label: "Intensity", stroke: cssVar("--muted"), grid: { stroke: cssVar("--line") }, size: 70 },
    ],
    cursor: { drag: { x: true, y: false } },
    hooks: {
      draw: [
        (u) => {
          const ctx = u.ctx;
          const px = devicePixelRatio;
          const bottom = u.bbox.top + u.bbox.height;
          const left = u.bbox.left;
          const right = left + u.bbox.width;
          ctx.save();
          sims.forEach((o, row) => {
            const y0 = bottom - (sims.length - row) * TICK_ROW * px + 2 * px;
            ctx.strokeStyle = o.color;
            ctx.lineWidth = px;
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

async function loadFile(file: File) {
  try {
    const text = await file.text();
    const exp = parse_experimental(text) as ExpData;
    state.exp = exp;
    state.fileName = file.name;
    const n = exp.two_theta.length;
    $("file-info").textContent =
      `${file.name}: ${n} points, ${exp.two_theta[0].toFixed(2)}–${exp.two_theta[n - 1].toFixed(2)}°` +
      (exp.sigma ? ", with σ" : ", no σ column");
    showError(null);
    schedule();
  } catch (e) {
    showError(`Could not read ${file.name}: ${errText(e)}`);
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
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => schedule());
}

async function main() {
  await init();
  state.refs = (list_references() as RefInfo[]).map((info, i) => ({
    info,
    enabled: false,
    scale: 1,
    color: COLORS[i % COLORS.length],
    dash: DASHES[i % DASHES.length],
  }));
  buildRefControls();
  wire();
  schedule();
}

main().catch((e) => showError(`Failed to start: ${errText(e)}`));
