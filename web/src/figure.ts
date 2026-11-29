// SPDX-License-Identifier: Apache-2.0
// Publication figure export: an SVG built from the plotted data (not a screenshot of the canvas),
// a 300 dpi PNG rendered from that SVG, and a CSV of every plotted point plus the reflection list.

export interface FigTick {
  x: number;
  hkl: number[];
  d: number;
  i: number;
}
export interface FigSeries {
  label: string;
  kind: "exp" | "calc";
  /** Index among the calculated curves, for the journal palette. */
  slot: number;
  y: (number | null)[];
  ticks: FigTick[];
  themeColor: string;
  dash: number[];
  /** Factor the calculated curve was multiplied by for display. */
  scale?: number;
}
export type Axis = "tth" | "q" | "d" | "tof";
export const AXES: Record<Axis, { label: string; csv: string; unit: string }> = {
  tth: { label: "2θ (°)", csv: "2theta", unit: "deg" },
  q: { label: "Q (Å⁻¹)", csv: "Q", unit: "1/Angstrom" },
  d: { label: "d (Å)", csv: "d", unit: "Angstrom" },
  tof: { label: "TOF (µs)", csv: "TOF", unit: "us" },
};

export interface FigData {
  axis: Axis;
  lambda: number;
  x: number[];
  series: FigSeries[];
  xmin: number;
  xmax: number;
  /** What the y values are when they are not intensities as measured, for the CSV header. */
  yNote?: string;
}
export interface FigOpts {
  width: "single" | "double";
  layout: "overlay" | "stack";
  style: "journal" | "theme";
}
export interface FigTheme {
  bg: string;
  ink: string;
  font: string;
}

/** Okabe–Ito colours, which stay distinct under the common colour-vision deficiencies. */
const JOURNAL = ["#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9"];
const MM_TO_PT = 72 / 25.4;
const FONT = 8;
const SMALL = 7;

const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const f = (v: number) => (Math.round(v * 100) / 100).toString();

function niceStep(span: number, target: number) {
  const raw = span / target;
  const p = 10 ** Math.floor(Math.log10(raw));
  const m = raw / p;
  return (m < 1.5 ? 1 : m < 3.5 ? 2 : m < 7.5 ? 5 : 10) * p;
}

export function figureSvg(d: FigData, o: FigOpts, theme: FigTheme) {
  const journal = o.style === "journal";
  const bg = journal ? "#ffffff" : theme.bg;
  const ink = journal ? "#000000" : theme.ink;
  const font = journal ? "Arial, Helvetica, sans-serif" : theme.font;
  const color = (s: FigSeries) => (journal ? (s.kind === "exp" ? "#000000" : JOURNAL[s.slot % JOURNAL.length]) : s.themeColor);

  const W = (o.width === "single" ? 85 : 180) * MM_TO_PT;
  const calc = d.series.filter((s) => s.kind === "calc");
  const stack = o.layout === "stack";
  const baseH = W * (o.width === "single" ? 0.68 : 0.42);
  const H = stack ? Math.max(baseH, 34 + d.series.length * 46) : baseH;
  const m = { l: 16, r: 6, t: 6, b: 26 };
  const pw = W - m.l - m.r;
  const ph = H - m.t - m.b;
  const { xmin, xmax } = d;
  const X = (v: number) => m.l + ((v - xmin) / (xmax - xmin)) * pw;
  const inView = d.x.map((v) => v >= xmin && v <= xmax);

  const lw = o.width === "single" ? 0.75 : 0.9;
  const out: string[] = [];
  out.push(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${f(W / MM_TO_PT)}mm" height="${f(H / MM_TO_PT)}mm" viewBox="0 0 ${f(W)} ${f(H)}" font-family="${esc(font)}" font-size="${FONT}">`,
    `<rect width="100%" height="100%" fill="${bg}"/>`,
    `<defs><clipPath id="plot"><rect x="${f(m.l)}" y="${f(m.t)}" width="${f(pw)}" height="${f(ph)}"/></clipPath></defs>`,
  );

  const path = (s: FigSeries, Y: (v: number) => number) => {
    let dstr = "";
    let pen = false;
    for (let k = 0; k < d.x.length; k++) {
      const v = s.y[k];
      // Keep one point beyond each edge so the line reaches the frame; the clip trims it.
      const near = inView[k] || inView[k - 1] || inView[k + 1];
      if (v == null || !Number.isFinite(v) || !near) {
        pen = false;
        continue;
      }
      dstr += `${pen ? "L" : "M"}${f(X(d.x[k]))} ${f(Y(v))}`;
      pen = true;
    }
    const dash = s.dash.length ? ` stroke-dasharray="${s.dash.map((v) => f(v * 0.5)).join(" ")}"` : "";
    return `<path d="${dstr}" fill="none" stroke="${color(s)}" stroke-width="${s.kind === "exp" ? lw : lw * 0.9}" stroke-linejoin="round"${dash}/>`;
  };
  const tickRow = (s: FigSeries, y0: number, h: number) => {
    const marks = s.ticks
      .filter((t) => t.x >= xmin && t.x <= xmax)
      .map((t) => `M${f(X(t.x))} ${f(y0)}v${f(h)}`)
      .join("");
    return marks ? `<path d="${marks}" stroke="${color(s)}" stroke-width="${f(lw * 0.8)}"/>` : "";
  };
  const visibleMax = (s: FigSeries) => {
    let hi = -Infinity;
    let lo = Infinity;
    s.y.forEach((v, k) => {
      if (v != null && inView[k]) {
        if (v > hi) hi = v;
        if (v < lo) lo = v;
      }
    });
    return Number.isFinite(hi) ? { lo, hi } : { lo: 0, hi: 1 };
  };

  out.push(`<g clip-path="url(#plot)">`);
  if (stack) {
    const band = ph / d.series.length;
    d.series.forEach((s, n) => {
      const top = m.t + n * band;
      const rows = s.kind === "calc" ? 7 : 0;
      const { lo, hi } = visibleMax(s);
      const span = hi - lo || 1;
      const yb = top + band - rows - 3;
      const Y = (v: number) => yb - ((v - lo) / span) * (band - rows - 12);
      out.push(path(s, Y));
      if (rows) out.push(tickRow(s, top + band - rows - 1, 5));
    });
  } else {
    const rows = calc.length * 6;
    let lo = Infinity;
    let hi = -Infinity;
    for (const s of d.series) {
      const r = visibleMax(s);
      lo = Math.min(lo, r.lo);
      hi = Math.max(hi, r.hi);
    }
    const span = hi - lo || 1;
    const yb = m.t + ph - rows - 4;
    const Y = (v: number) => yb - ((v - lo) / span) * (ph - rows - 4 - 14);
    for (const s of d.series) out.push(path(s, Y));
    calc.forEach((s, n) => out.push(tickRow(s, m.t + ph - rows + n * 6, 4.5)));
  }
  out.push(`</g>`);

  // Frame with inward ticks on the x axis, top and bottom; intensity carries no numbers (a.u.).
  out.push(`<rect x="${f(m.l)}" y="${f(m.t)}" width="${f(pw)}" height="${f(ph)}" fill="none" stroke="${ink}" stroke-width="${f(lw * 0.8)}"/>`);
  const step = niceStep(xmax - xmin, o.width === "single" ? 5 : 9);
  const minor = step / (Math.round(step / 10 ** Math.floor(Math.log10(step))) === 2 ? 4 : 5);
  const digits = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  let ticks = "";
  let labels = "";
  for (let v = Math.ceil(xmin / minor) * minor; v <= xmax + 1e-9; v += minor) {
    const major = Math.abs(v / step - Math.round(v / step)) < 1e-6;
    const x = f(X(v));
    const len = major ? 3 : 1.6;
    ticks += `M${x} ${f(m.t + ph)}v${-len}M${x} ${f(m.t)}v${len}`;
    if (major) labels += `<text x="${x}" y="${f(m.t + ph + 9)}" text-anchor="middle">${(Math.round(v / step) * step).toFixed(digits)}</text>`;
  }
  out.push(`<path d="${ticks}" stroke="${ink}" stroke-width="${f(lw * 0.8)}"/>`);
  out.push(`<g fill="${ink}" font-size="${SMALL}">${labels}</g>`);
  const xLabel = AXES[d.axis].label;
  out.push(`<text x="${f(m.l + pw / 2)}" y="${f(H - 5)}" text-anchor="middle" fill="${ink}">${xLabel}</text>`);
  out.push(
    `<text transform="translate(${f(m.l - 5)} ${f(m.t + ph / 2)}) rotate(-90)" text-anchor="middle" fill="${ink}">Intensity (a.u.)</text>`,
  );

  // Labels: one per trace when stacked, a legend in the top right when overlaid.
  if (stack) {
    const band = ph / d.series.length;
    d.series.forEach((s, n) => {
      out.push(`<text x="${f(m.l + pw - 4)}" y="${f(m.t + n * band + 9)}" text-anchor="end" font-size="${SMALL}" fill="${color(s)}">${esc(s.label)}</text>`);
    });
  } else {
    const rowH = 9;
    const lx = m.l + pw - 4;
    d.series.forEach((s, n) => {
      const y = m.t + 8 + n * rowH;
      const dash = s.dash.length ? ` stroke-dasharray="${s.dash.map((v) => f(v * 0.5)).join(" ")}"` : "";
      out.push(
        `<path d="M${f(lx - 14)} ${f(y - 2.4)}h12" stroke="${color(s)}" stroke-width="${f(lw * 1.4)}"${dash}/>`,
        `<text x="${f(lx - 17)}" y="${f(y)}" text-anchor="end" font-size="${SMALL}" fill="${ink}">${esc(s.label)}</text>`,
      );
    });
  }
  out.push(`</svg>`);
  return { svg: out.join(""), widthPt: W, heightPt: H };
}

export function figureCsv(d: FigData) {
  const q = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
  const lines = [
    "# CLAVISXRD export",
    `# x axis: ${AXES[d.axis].csv} (${AXES[d.axis].unit})${Number.isFinite(d.lambda) ? `; wavelength ${d.lambda.toFixed(6)} Angstrom` : ""}`,
    ...(d.yNote ? [`# y values: ${d.yNote}`] : []),
    ...d.series.filter((s) => s.scale != null).map((s) => `# ${s.label}: calculated intensity multiplied by ${s.scale!.toPrecision(6)} for display`),
    [AXES[d.axis].csv, ...d.series.map((s) => q(s.label))].join(","),
  ];
  d.x.forEach((x, k) => lines.push([x.toPrecision(8), ...d.series.map((s) => (s.y[k] == null ? "" : (s.y[k] as number).toPrecision(8)))].join(",")));
  lines.push("", "# reflections", `curve,${AXES[d.axis].csv},h,k,l,d (Angstrom),intensity`);
  for (const s of d.series)
    for (const t of s.ticks) lines.push([q(s.label), t.x.toPrecision(8), ...t.hkl.slice(0, 3), t.d.toPrecision(8), t.i.toPrecision(6)].join(","));
  return lines.join("\n") + "\n";
}

export async function svgToPng(svg: string, widthPt: number, heightPt: number, dpi = 300) {
  const img = new Image();
  img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await img.decode();
  const canvas = document.createElement("canvas");
  canvas.width = Math.round((widthPt / 72) * dpi);
  canvas.height = Math.round((heightPt / 72) * dpi);
  canvas.getContext("2d")!.drawImage(img, 0, 0, canvas.width, canvas.height);
  return new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("PNG encoding failed"))), "image/png"));
}

export function download(blob: Blob, name: string) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
