// SPDX-License-Identifier: Apache-2.0
// Plot presets and the stored layout. Nothing here touches the page when the module loads.

/** Colours of the plot: the page's own, or the ones GSAS-II and FullProf users are used to. */
export const PRESETS = ["brand", "gsas", "fullprof"] as const;
export type Preset = (typeof PRESETS)[number];

/** Panel sizes in pixels and the chosen tabs. A size that is absent is the stylesheet's. */
export interface Layout {
  tree?: number;
  side?: number;
  bottom?: number;
  view?: string;
  sideTab?: string;
  bottomTab?: string;
  ribbon?: string;
  ribbonOpen?: boolean;
}
/** The ranges of the three splitters. */
export const SIZES = { tree: [180, 480], side: [260, 620], bottom: [120, 640] } as const;
const LAYOUT_VERSION = 1;
const LAYOUT_KEY = "clavisxrd-layout";

/** A stored layout with every size inside its range and every tab one of the known ones. */
export function cleanLayout(raw: unknown, tabs: { view: readonly string[]; sideTab: readonly string[]; bottomTab: readonly string[]; ribbon: readonly string[] }): Layout {
  if (typeof raw !== "object" || raw === null) return {};
  const r = raw as Record<string, unknown>;
  if (r.v !== LAYOUT_VERSION) return {};
  const out: Layout = {};
  for (const k of ["tree", "side", "bottom"] as const) {
    const v = r[k];
    if (typeof v === "number" && Number.isFinite(v)) out[k] = Math.round(Math.max(SIZES[k][0], Math.min(SIZES[k][1], v)));
  }
  for (const k of ["view", "sideTab", "bottomTab", "ribbon"] as const) {
    const v = r[k];
    if (typeof v === "string" && tabs[k].includes(v)) out[k] = v;
  }
  if (typeof r.ribbonOpen === "boolean") out.ribbonOpen = r.ribbonOpen;
  return out;
}

/** What a visit may store: nothing under 768 px, where the page has one side tab and no splitters. */
export function layoutToStore(phone: boolean, l: Layout): Layout | null {
  return phone ? null : l;
}

/**
 * The tabs across a change of screen. A phone forces its own tabs; `kept` holds what the desk had
 * when the phone layout began, and the desk gets it back.
 */
export function deskTabs<T>(phone: boolean, current: T, kept: T | null): { show: T; kept: T | null } {
  return phone ? { show: current, kept: kept ?? current } : { show: kept ?? current, kept: null };
}

export function loadLayout(tabs: Parameters<typeof cleanLayout>[1]): Layout {
  try {
    return cleanLayout(JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "{}"), tabs);
  } catch {
    return {};
  }
}

/** Keep the layout, or forget it with null. */
export function saveLayout(l: Layout | null) {
  try {
    if (l) localStorage.setItem(LAYOUT_KEY, JSON.stringify({ v: LAYOUT_VERSION, ...l }));
    else localStorage.removeItem(LAYOUT_KEY);
  } catch {
    /* storage unavailable: the layout lasts for this visit */
  }
}
