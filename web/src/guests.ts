// SPDX-License-Identifier: Apache-2.0
// The guest library as the page lists it: the molecules the loaded engine can place, each with what the literature
// record says about its hydrate (docs/guest-library.md). What can be placed comes from the engine alone. The record
// comes from the engine's entry when that carries one, and otherwise from the copy of guests.json built into the page,
// which only annotates: a molecule the engine does not know is never listed.
import type { GuestMeta, Molecule } from "./engine";
import { formula } from "./molecule";

export const STRUCTURES = ["sI", "sII", "sH"] as const;
export type Structure = (typeof STRUCTURES)[number];
export type GuestGroup = Structure | "none" | "project";

export interface GuestEntry {
  name: string;
  title: string;
  /** The record's formula, or the one counted from the atoms. */
  formula: string;
  atoms: number;
  source: "built-in" | "project";
  /** The literature record; null for a molecule of the project and for a built-in one without a record. */
  meta: GuestMeta | null;
}

const TEXT = ["formula", "state", "structure", "cage", "tier", "evidence", "reference", "lattice", "note"] as const;
const DOI = /^10\.\d{4,9}\/\S+$/;

/** The record among the keys of a library entry: only keys of the right kind, null when there is none. */
export function metaOf(entry: unknown): GuestMeta | null {
  if (!entry || typeof entry !== "object") return null;
  const from = entry as Record<string, unknown>;
  const meta: GuestMeta = {};
  for (const k of TEXT) {
    const v = from[k];
    if (typeof v === "string" && v.trim()) meta[k] = v.trim();
  }
  if (typeof from.help_gas === "boolean") meta.help_gas = from.help_gas;
  if (typeof from.boiling_point_C === "number" && Number.isFinite(from.boiling_point_C)) meta.boiling_point_C = from.boiling_point_C;
  if (Array.isArray(from.doi)) {
    const doi = from.doi.filter((d): d is string => typeof d === "string" && DOI.test(d));
    if (doi.length) meta.doi = doi;
  }
  return Object.keys(meta).length ? meta : null;
}

/** The records of guests.json by molecule name. Text that is not such a file gives none. */
export function parseBundled(text: string): Map<string, GuestMeta> {
  const out = new Map<string, GuestMeta>();
  let file: unknown;
  try {
    file = JSON.parse(text);
  } catch {
    return out;
  }
  const list = (file as { molecules?: unknown } | null)?.molecules;
  if (!Array.isArray(list)) return out;
  for (const m of list) {
    const meta = metaOf(m);
    const name = (m as { name?: unknown } | null)?.name;
    if (meta && typeof name === "string") out.set(name, meta);
  }
  return out;
}

/** The records built into the page, loaded when asked for so that the page starts without them. */
export async function loadBundled(): Promise<Map<string, GuestMeta>> {
  return parseBundled((await import("../../fixtures/structures/guests.json?raw")).default);
}

/**
 * The molecules that can be placed: the engine's, then the project's. A record of the engine's entry stands as it is;
 * `bundled` fills in only for an engine molecule that has none.
 */
export function guestEntries(builtin: Molecule[], own: Molecule[] = [], bundled?: ReadonlyMap<string, GuestMeta> | null): GuestEntry[] {
  const entry = (m: Molecule, source: GuestEntry["source"], meta: GuestMeta | null): GuestEntry => ({
    name: m.name,
    title: m.title ?? "",
    formula: meta?.formula ?? formula({ elements: m.elements, xyz: m.xyz, bonds: [] }),
    atoms: m.elements.length,
    source,
    meta,
  });
  // A molecule of the project under a built-in name stands for it, as the engine reads such a project: listed once, as the project's.
  const shadowed = new Set(own.map((m) => m.name));
  return [...builtin.filter((m) => !shadowed.has(m.name)).map((m) => entry(m, "built-in", metaOf(m) ?? bundled?.get(m.name) ?? null)), ...own.map((m) => entry(m, "project", null))];
}

/** The frameworks a reported structure names, in its order: "sI and sII" gives both. */
export function structuresOf(structure: string | undefined): Structure[] {
  const found = [...(structure ?? "").matchAll(/\bs(?:II|I|H)\b/g)].map((m) => m[0] as Structure);
  return [...new Set(found)];
}

/** The heading a molecule stands under: the structure its record names first. */
export function groupOf(g: GuestEntry): GuestGroup {
  if (g.source === "project") return "project";
  return structuresOf(g.meta?.structure)[0] ?? "none";
}

/**
 * The list under its headings: sI, sII, sH, the built-in molecules without a record, the project's. With a
 * `framework` of these, the molecules reported in it come first, also those that name another structure before it.
 * Every molecule stands once and an empty heading is left out.
 */
export function groupGuests(guests: GuestEntry[], framework?: string): { group: GuestGroup; guests: GuestEntry[] }[] {
  const first = STRUCTURES.find((s) => s === framework);
  const order: GuestGroup[] = [...(first ? [first] : []), ...STRUCTURES.filter((s) => s !== first), "none", "project"];
  const at = (g: GuestEntry): GuestGroup => (first && g.source === "built-in" && structuresOf(g.meta?.structure).includes(first) ? first : groupOf(g));
  return order.map((group) => ({ group, guests: guests.filter((g) => at(g) === group) })).filter((x) => x.guests.length);
}

/** Whether typed text finds a molecule: every word in its name, title or formula, in any case. */
export function matchesGuest(g: GuestEntry, text: string): boolean {
  const hay = `${g.name}\n${g.title}\n${g.formula}`.toLowerCase();
  return text.toLowerCase().split(/\s+/).filter(Boolean).every((w) => hay.includes(w));
}

/** The molecules typed text finds; those named in `keep` stay, so that a choice made does not leave the list. */
export function filterGuests(guests: GuestEntry[], text: string, keep: string[] = []): GuestEntry[] {
  return text.trim() ? guests.filter((g) => keep.includes(g.name) || matchesGuest(g, text)) : guests;
}

/** One line of a list: name, title and formula, and `helpGas` (a word of the page's language) when the record asks for one. */
export function guestLabel(g: GuestEntry, helpGas: string): string {
  return [g.name, g.title, g.formula !== g.name && g.formula, g.meta?.help_gas && helpGas].filter(Boolean).join(" · ");
}

/** Where a DOI opens. */
export function doiUrl(doi: string): string {
  return `https://doi.org/${doi.split("/").map(encodeURIComponent).join("/")}`;
}

/** A molecule as list_guests gives it; `full` adds the long keys. A key the record lacks is absent. */
export function guestRecord(g: GuestEntry, full = false): Record<string, unknown> {
  const m = g.meta ?? {};
  return {
    name: g.name,
    ...(g.title && { title: g.title }),
    formula: g.formula,
    atoms: g.atoms,
    source: g.source,
    ...(m.structure && { structure: m.structure }),
    ...(m.cage && { cage: m.cage }),
    ...(m.help_gas !== undefined && { help_gas: m.help_gas }),
    ...(m.lattice && { lattice: m.lattice }),
    ...(m.reference && { reference: m.reference }),
    ...(m.doi && { doi: m.doi }),
    ...(full && m.state && { state: m.state }),
    ...(full && m.boiling_point_C !== undefined && { boiling_point_C: m.boiling_point_C }),
    ...(full && m.tier && { tier: m.tier }),
    ...(full && m.evidence && { evidence: m.evidence }),
    ...(full && m.note && { note: m.note }),
  };
}

/** How many molecules there are and where their names stand, for a description or a refusal: never the names. */
export function guestCount(guests: GuestEntry[]): string {
  const own = guests.filter((g) => g.source === "project").length;
  const builtin = guests.length - own;
  return `${builtin} built-in guest${builtin === 1 ? "" : "s"}${own ? ` and ${own} of the project` : ""}; list_guests names them`;
}
