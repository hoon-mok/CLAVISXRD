// SPDX-License-Identifier: Apache-2.0
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import "./style.css";
import init, { list_references, parse_experimental, simulate } from "../pkg/clavisxrd.js";
import {
  arrayMax,
  buildRequest,
  displayScale,
  type Preset,
  rangeFor,
  resample,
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

/** Colours keep ≥3:1 contrast on light backgrounds; dashes separate tick rows without colour. */
const COLORS = ["#c0392b", "#1f6fa3", "#9a6b00", "#2e7d4f"];
const DASHES = [[], [6, 3], [2, 2], [8, 3, 2, 3]];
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
  const sims: { r: RefState; sim: SimResult }[] = [];
  if (lams.length) {
    for (const r of state.refs.filter((x) => x.enabled)) {
      try {
        sims.push({ r, sim: simulateCached(r, lams, range) });
      } catch (e) {
        errors.push(`${r.info.label}: ${errText(e)}`);
      }
    }
  }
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
  for (const { r, sim } of sims) {
    const k = displayScale(sim.y, expMax);
    const y = (exp ? resample(sim.two_theta, sim.y, base) : sim.y).map((v) => v * k);
    data.push(y);
    series.push({ label: r.info.label, stroke: r.color, width: 1.25, dash: r.dash });
    debug[r.info.id] = { y, ticks: sim.ticks, scale: k };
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
  const names = [exp ? state.fileName : null, ...sims.map((s) => s.r.info.label)].filter(Boolean);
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
          sims.forEach(({ r, sim }, row) => {
            const y0 = bottom - (sims.length - row) * TICK_ROW * px + 2 * px;
            ctx.strokeStyle = r.color;
            ctx.lineWidth = px;
            ctx.setLineDash(r.dash.map((d) => (d * px) / 3));
            ctx.beginPath();
            for (const t of sim.ticks) {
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
