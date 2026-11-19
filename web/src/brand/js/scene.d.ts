// Types for the brand kit's scene.js (plain ES module).
export interface SceneBox {
  l: number;
  r: number;
  t: number;
  b: number;
}
export interface SceneState {
  frame: number;
  frames: number;
  p: number;
  stage: number;
  stages: number;
  local: number;
  t: number;
  w: number;
  h: number;
  live: boolean;
  narrow: boolean;
  box: SceneBox;
  color(name: string): string;
}
export interface SceneOptions {
  draw(ctx: CanvasRenderingContext2D, s: SceneState): void;
  readout?(s: SceneState): [string, string];
  reduced?: () => boolean;
}
export function initScene(root: Element | null, opts: SceneOptions): () => void;
export function dot(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, color: string): void;
export function dottedLine(
  ctx: CanvasRenderingContext2D,
  ax: number,
  ay: number,
  bx: number,
  by: number,
  opts?: { gap?: number; size?: number; color?: string; t?: number },
): void;
export function bracket(
  ctx: CanvasRenderingContext2D,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  L: number,
  color: string,
): void;
export function rng(seed?: number): () => number;
export function clamp(v: number, a?: number, b?: number): number;
export function lerp(a: number, b: number, u: number): number;
