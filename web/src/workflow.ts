// SPDX-License-Identifier: Apache-2.0
// What the series tab and the phase builder work out without the engine.
import type { BuildRequest, GuestRequest, SeriesRow } from "./engine";

/** A quantity of the series rows that can be drawn over time: its key and what it is. */
export interface Quantity {
  key: string;
  kind: "rwp" | "gof" | "fraction" | "theta" | "a" | "b" | "c";
  /** Phase, or `phase/cage/guest`. */
  of: string;
}

/** The quantities the finished rows hold, in the order of the summary table. */
export function quantities(rows: (SeriesRow | null)[]): Quantity[] {
  const first = rows.find((r) => r && r.status !== "failed");
  if (!first) return [];
  return [
    { key: "rwp", kind: "rwp", of: "" },
    { key: "gof", kind: "gof", of: "" },
    ...first.fractions.map(([of]): Quantity => ({ key: `wfrac:${of}`, kind: "fraction", of })),
    // A phase that is minor in the first pattern has no θ there, but may have one later.
    ...[...new Set(rows.flatMap((r) => (r && r.status !== "failed" ? r.theta.map(([of]) => of) : [])))].map((of): Quantity => ({ key: `theta:${of}`, kind: "theta", of })),
    ...first.cells.flatMap(([of]) => (["a", "b", "c"] as const).map((kind): Quantity => ({ key: `${kind}:${of}`, kind, of }))),
  ];
}

/** The value of a quantity in a row; null for a failed row or one without it. */
export function valueOf(row: SeriesRow | null, key: string): number | null {
  if (!row || row.status === "failed") return null;
  if (key === "rwp" || key === "gof") return row[key] ?? null;
  const at = key.indexOf(":");
  const [kind, of] = [key.slice(0, at), key.slice(at + 1)];
  const named = (list: [string, number][]) => list.find(([name]) => name === of)?.[1] ?? null;
  if (kind === "wfrac") return named(row.fractions);
  if (kind === "theta") return named(row.theta);
  const cell = row.cells.find(([name]) => name === of)?.[1];
  const axis = ["a", "b", "c"].indexOf(kind);
  return cell && axis >= 0 ? cell[axis] : null;
}

/** Times from pasted text: numbers apart by spaces, commas, semicolons or line ends. */
export function parseTimes(text: string): number[] {
  return text.split(/[\s,;]+/).filter(Boolean).map(Number);
}

/** Guest rows of the builder form. */
export const GUEST_ROWS = 4;
/** The form row of every guest of the request sent last, so that an error finds its line. */
export const formRows: number[] = [];

/** The request of the builder form. A row without a molecule is left out; a model template stands in place of the rows. */
export function builderArgs(f: Record<string, string>): BuildRequest {
  formRows.length = 0;
  const guests: GuestRequest[] = [];
  for (let k = 0; k < GUEST_ROWS; k++) {
    if (!f[`molecule${k}`]) continue;
    formRows.push(k);
    guests.push({ molecule: f[`molecule${k}`], cage: f[`cage${k}`], theta: Number(f[`theta${k}`]), ...(f[`full${k}`] === "on" && { full: true }) });
  }
  const cell = f.cell?.trim() ? f.cell.trim().split(/[\s,;]+/).map(Number) : null;
  return { framework: f.framework, ...(f.name?.trim() && { name: f.name.trim() }), ...(cell && { cell }), ...(f.hypothesis ? { hypothesis: f.hypothesis } : { guests }) };
}

export interface BuilderError {
  field: "framework" | "name" | "cell" | "guest" | "form";
  /** For a guest: its number in the request. */
  row: number | null;
  message: string;
}

/** The line of the builder form a refusal of the engine belongs to, from what the sentence names. */
export function builderError(message: string, guests: { molecule: string; cage: string }[] = []): BuilderError {
  const at = (field: BuilderError["field"], row: number | null = null): BuilderError => ({ field, row, message });
  if (/^cell\b/.test(message)) return at("cell");
  if (message.includes("no framework")) return at("framework");
  if (message.includes("has a phase")) return at("name");
  const cage = /\bcage "?([A-Z]{2})\b|\bthe ([A-Z]{2}) cage\b/.exec(message);
  const inCage = cage?.[1] ?? cage?.[2];
  const names = (g: { molecule: string }) => new RegExp(`(^|[^A-Za-z0-9])${g.molecule.replace(/[^A-Za-z0-9]/g, "\\$&")}([^A-Za-z0-9]|$)`).test(message);
  const last = (test: (g: { molecule: string; cage: string }) => boolean) => guests.map(test).lastIndexOf(true);
  for (const test of [(g: { molecule: string; cage: string }) => g.cage === inCage && names(g), (g: { molecule: string; cage: string }) => g.cage === inCage, names]) {
    const row = last(test);
    if (row >= 0) return at("guest", row);
  }
  return at("form");
}
