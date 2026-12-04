// SPDX-License-Identifier: Apache-2.0
// The molecule builder's picture: orthographic ball-and-stick on a 2D canvas, turned with an arcball.
// The math is pure and tested; `drawMolecule` is the only part that touches a canvas.
import type { MolStructure } from "./engine";

export type Vec3 = [number, number, number];
/** Row-major 3×3 rotation. */
export type Mat3 = [number, number, number, number, number, number, number, number, number];

export interface View3 {
  rot: Mat3;
  /** Pixels per Å. */
  zoom: number;
  /** Shift of the picture in pixels. */
  pan: [number, number];
  /** The point the picture turns about; the molecule's middle when left out. Fixed, new atoms do not move the picture. */
  centre?: Vec3;
}

export const IDENTITY: Mat3 = [1, 0, 0, 0, 1, 0, 0, 0, 1];

export function mul(a: Mat3, b: Mat3): Mat3 {
  const m = [0, 0, 0, 0, 0, 0, 0, 0, 0] as Mat3;
  for (let i = 0; i < 3; i++) for (let j = 0; j < 3; j++) m[3 * i + j] = a[3 * i] * b[j] + a[3 * i + 1] * b[3 + j] + a[3 * i + 2] * b[6 + j];
  return m;
}
const apply = (m: Mat3, v: Vec3): Vec3 => [m[0] * v[0] + m[1] * v[1] + m[2] * v[2], m[3] * v[0] + m[4] * v[1] + m[5] * v[2], m[6] * v[0] + m[7] * v[1] + m[8] * v[2]];
const transpose = (m: Mat3): Mat3 => [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]];
const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Vec3, b: Vec3): Vec3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = (a: Vec3) => Math.hypot(...a);

/** The mean position of the atoms: the point the picture turns about. */
export function centre(s: MolStructure): Vec3 {
  const n = s.xyz.length;
  if (!n) return [0, 0, 0];
  const c: Vec3 = [0, 0, 0];
  for (const p of s.xyz) for (let k = 0; k < 3; k++) c[k] += p[k] / n;
  return c;
}

/** Screen x, y (pixels, y down) and depth (Å, larger is nearer) of a point. */
export function project(p: Vec3, c: Vec3, v: View3, w: number, h: number): Vec3 {
  const r = apply(v.rot, sub(p, c));
  return [w / 2 + v.pan[0] + r[0] * v.zoom, h / 2 + v.pan[1] - r[1] * v.zoom, r[2]];
}

/** The point at screen x, y and depth `depth` (Å along the view axis), back in molecule coordinates. */
export function unproject(x: number, y: number, depth: number, c: Vec3, v: View3, w: number, h: number): Vec3 {
  const r: Vec3 = [(x - w / 2 - v.pan[0]) / v.zoom, -(y - h / 2 - v.pan[1]) / v.zoom, depth];
  const p = apply(transpose(v.rot), r);
  return [p[0] + c[0], p[1] + c[1], p[2] + c[2]];
}

/** A screen point on the arcball sphere of the canvas. */
function onSphere(x: number, y: number, w: number, h: number): Vec3 {
  const r = Math.min(w, h) / 2;
  const px = (x - w / 2) / r;
  const py = -(y - h / 2) / r;
  const d = px * px + py * py;
  return d <= 1 ? [px, py, Math.sqrt(1 - d)] : [px / Math.sqrt(d), py / Math.sqrt(d), 0];
}

/** The rotation that a drag from `from` to `to` gives, to put in front of the view's. */
export function arcball(from: [number, number], to: [number, number], w: number, h: number): Mat3 {
  const a = onSphere(from[0], from[1], w, h);
  const b = onSphere(to[0], to[1], w, h);
  const axis = cross(a, b);
  const s = norm(axis);
  if (s < 1e-9) return IDENTITY;
  const angle = Math.atan2(s, dot(a, b));
  const [x, y, z] = axis.map((k) => k / s);
  const cs = Math.cos(angle);
  const sn = Math.sin(angle);
  const t = 1 - cs;
  return [t * x * x + cs, t * x * y - sn * z, t * x * z + sn * y, t * x * y + sn * z, t * y * y + cs, t * y * z - sn * x, t * x * z - sn * y, t * y * z + sn * x, t * z * z + cs];
}

/** The zoom that fits the molecule into the canvas with a margin. */
export function fitZoom(s: MolStructure, w: number, h: number): number {
  const c = centre(s);
  const r = Math.max(1.5, ...s.xyz.map((p) => norm(sub(p, c))));
  return (Math.min(w, h) / 2 - 24) / (r + 0.8);
}

const RADIUS: Record<string, number> = { H: 0.25, C: 0.38, N: 0.36, O: 0.35, F: 0.33, S: 0.45, P: 0.45, Cl: 0.45, Br: 0.5, I: 0.55 };
/** Drawn radius of an atom in Å. */
export const radiusOf = (el: string) => RADIUS[el] ?? 0.45;

export type Pick = { atom: number } | { bond: number } | null;

/** The atom under a screen point, nearest first by depth; else a bond whose middle is within 8 px. */
export function pick(s: MolStructure, v: View3, w: number, h: number, x: number, y: number): Pick {
  const c = v.centre ?? centre(s);
  const at = s.xyz.map((p) => project(p, c, v, w, h));
  let best: { k: number; z: number } | null = null;
  at.forEach((q, k) => {
    const r = Math.max(6, radiusOf(s.elements[k]) * v.zoom);
    if (Math.hypot(q[0] - x, q[1] - y) <= r && (!best || q[2] > best.z)) best = { k, z: q[2] };
  });
  if (best) return { atom: (best as { k: number }).k };
  let bond: { k: number; d: number } | null = null;
  s.bonds.forEach((b, k) => {
    const d = Math.hypot((at[b.a][0] + at[b.b][0]) / 2 - x, (at[b.a][1] + at[b.b][1]) / 2 - y);
    if (d <= 8 && (!bond || d < bond.d)) bond = { k, d };
  });
  return bond ? { bond: (bond as { k: number }).k } : null;
}

/** Distance (Å) of two atoms, angle of three or dihedral of four (degrees); null for other counts. */
export function measure(s: MolStructure, atoms: number[]): number | null {
  const p = atoms.map((i) => s.xyz[i] as Vec3);
  if (p.some((x) => !x)) return null;
  if (p.length === 2) return norm(sub(p[0], p[1]));
  if (p.length === 3) {
    const a = sub(p[0], p[1]);
    const b = sub(p[2], p[1]);
    return (Math.acos(Math.max(-1, Math.min(1, dot(a, b) / (norm(a) * norm(b))))) * 180) / Math.PI;
  }
  if (p.length === 4) {
    const b1 = sub(p[1], p[0]);
    const b2 = sub(p[2], p[1]);
    const b3 = sub(p[3], p[2]);
    const n1 = cross(b1, b2);
    const n2 = cross(b2, b3);
    const m = cross(n1, b2.map((k) => k / norm(b2)) as Vec3);
    return (Math.atan2(dot(m, n2), dot(n1, n2)) * 180) / Math.PI;
  }
  return null;
}

/** Colours of the picture, read from the page's tokens. */
export interface Palette {
  element: (el: string) => string;
  bond: string;
  outline: string;
  selected: string;
  frozen: string;
  label: string;
}

/** Element colours from the brand tokens, after the CPK scheme where the palette has the colour. */
export const ELEMENT_TOKEN: Record<string, string> = {
  C: "--c-chart-1",
  H: "--c-ink-3",
  O: "--c-negative",
  N: "--c-accent",
  S: "--c-warning",
  P: "--c-chart-5",
  F: "--c-accent-2",
  Cl: "--c-accent-2",
  Br: "--c-chart-5",
  I: "--c-chart-4",
};

/** Ball-and-stick, far atoms first; flat fills and lines only. */
export function drawMolecule(g: CanvasRenderingContext2D, s: MolStructure, v: View3, w: number, h: number, colors: Palette, selection: number[], frozen: boolean[]) {
  g.clearRect(0, 0, w, h);
  const c = v.centre ?? centre(s);
  const at = s.xyz.map((p) => project(p, c, v, w, h));
  type Item = { z: number; paint: () => void };
  const items: Item[] = [];
  for (const b of s.bonds) {
    const [p, q] = [at[b.a], at[b.b]];
    items.push({
      z: (p[2] + q[2]) / 2 - 0.01,
      paint: () => {
        const dx = q[0] - p[0];
        const dy = q[1] - p[1];
        const len = Math.hypot(dx, dy) || 1;
        const off = 3.5;
        g.strokeStyle = colors.bond;
        g.lineWidth = 2.5;
        for (let k = 0; k < b.order; k++) {
          const shift = (k - (b.order - 1) / 2) * off * 2;
          const ox = (-dy / len) * shift;
          const oy = (dx / len) * shift;
          g.beginPath();
          g.moveTo(p[0] + ox, p[1] + oy);
          g.lineTo(q[0] + ox, q[1] + oy);
          g.stroke();
        }
      },
    });
  }
  at.forEach((p, k) => {
    items.push({
      z: p[2],
      paint: () => {
        const r = Math.max(4, radiusOf(s.elements[k]) * v.zoom);
        g.beginPath();
        g.arc(p[0], p[1], r, 0, 2 * Math.PI);
        g.fillStyle = colors.element(s.elements[k]);
        g.fill();
        g.lineWidth = 1.5;
        g.strokeStyle = colors.outline;
        g.stroke();
        if (frozen[k]) {
          g.setLineDash([3, 3]);
          g.strokeStyle = colors.frozen;
          g.lineWidth = 2;
          g.beginPath();
          g.arc(p[0], p[1], r + 4, 0, 2 * Math.PI);
          g.stroke();
          g.setLineDash([]);
        }
        const order = selection.indexOf(k);
        if (order >= 0) {
          g.strokeStyle = colors.selected;
          g.lineWidth = 3;
          g.beginPath();
          g.arc(p[0], p[1], r + 2, 0, 2 * Math.PI);
          g.stroke();
          g.fillStyle = colors.label;
          g.font = "12px ui-monospace, monospace";
          g.fillText(String(order + 1), p[0] + r + 3, p[1] - r - 2);
        }
      },
    });
  });
  items.sort((a, b) => a.z - b.z);
  for (const it of items) it.paint();
}
