// SPDX-License-Identifier: Apache-2.0
// The correlation matrix of a fit as a list of its strongest pairs and as a CSV file.
import type { Correlation } from "./engine";

export interface Pair {
  a: string;
  b: string;
  r: number;
}

/** Pairs of values with |r| of at least `min`, the strongest first. */
export function strongest(c: Correlation, min = 0.5, limit = 50): Pair[] {
  const out: Pair[] = [];
  for (let i = 0; i < c.names.length; i++) for (let j = i + 1; j < c.names.length; j++) if (Math.abs(c.matrix[i][j]) >= min) out.push({ a: c.names[i], b: c.names[j], r: c.matrix[i][j] });
  return out.sort((x, y) => Math.abs(y.r) - Math.abs(x.r)).slice(0, limit);
}

/** Values a drawn matrix holds at most: 60 by 60 cells stay readable and quick to draw. */
export const MATRIX_MAX = 60;

/** The first `max` values of a matrix for drawing, and how many are left to the CSV file. */
export function capped(c: Correlation, max = MATRIX_MAX): Correlation & { left: number } {
  if (c.names.length <= max) return { ...c, left: 0 };
  return { names: c.names.slice(0, max), values: c.values.slice(0, max), sigma: c.sigma.slice(0, max), matrix: c.matrix.slice(0, max).map((r) => r.slice(0, max)), total: c.total, left: c.names.length - max };
}

/** A name as a CSV cell; one a spreadsheet would read as a formula gets a leading apostrophe. */
const cell = (name: string) => {
  const s = /^[=+\-@\t\r]/.test(name) ? `'${name}` : name;
  return /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

/** Name, value and σ of every value, then its row of the matrix. */
export function correlationCsv(c: Correlation): string {
  const head = ["name", "value", "sigma", ...c.names].map(cell).join(",");
  const rows = c.names.map((n, i) => [cell(n), c.values[i], c.sigma[i], ...c.matrix[i].map((v) => v.toFixed(6))].join(","));
  return `${[head, ...rows].join("\n")}\n`;
}
