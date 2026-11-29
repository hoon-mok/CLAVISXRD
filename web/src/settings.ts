// SPDX-License-Identifier: Apache-2.0
// Viewer settings, kept in one localStorage entry. Storage can be absent (private mode); the page then
// keeps the choices for this visit only.
import type { Lang } from "./i18n";

export type Theme = "system" | "dark" | "light";
export type Motion = "auto" | "on" | "off";

import { PRESETS, type Preset } from "./prefs";

export interface Settings {
  theme: Theme;
  lang: Lang;
  motion: Motion;
  ticks: boolean;
  scene: boolean;
  lens: boolean;
  preset: Preset;
  /** The first-visit tour offer was answered (started or dismissed). */
  toured: boolean;
}

const KEY = "clavisxrd-settings";
const THEMES: Theme[] = ["system", "dark", "light"];
const MOTIONS: Motion[] = ["auto", "on", "off"];

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function defaults(): Settings {
  const root = document.documentElement;
  // A theme already on <html> (a forced render) wins over the system setting.
  const preset = (root.dataset.theme ?? "system") as Theme;
  return {
    theme: THEMES.includes(preset) ? preset : "system",
    lang: navigator.language?.toLowerCase().startsWith("ko") ? "ko" : "en",
    motion: "auto",
    ticks: true,
    scene: true,
    lens: true,
    preset: "brand",
    toured: false,
  };
}

export function load(): Settings {
  const base = defaults();
  try {
    const raw = JSON.parse(read(KEY) ?? "{}") as Partial<Settings>;
    return {
      theme: THEMES.includes(raw.theme as Theme) ? (raw.theme as Theme) : base.theme,
      lang: raw.lang === "ko" || raw.lang === "en" ? raw.lang : base.lang,
      motion: MOTIONS.includes(raw.motion as Motion) ? (raw.motion as Motion) : base.motion,
      ticks: typeof raw.ticks === "boolean" ? raw.ticks : base.ticks,
      scene: typeof raw.scene === "boolean" ? raw.scene : base.scene,
      lens: typeof raw.lens === "boolean" ? raw.lens : base.lens,
      preset: PRESETS.includes(raw.preset as Preset) ? (raw.preset as Preset) : base.preset,
      toured: raw.toured === true,
    };
  } catch {
    return base;
  }
}

export function save(s: Settings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* storage unavailable: the setting lasts for this visit */
  }
}

const reduceMql = matchMedia("(prefers-reduced-motion: reduce)");
export const onSystemMotion = (fn: () => void) => reduceMql.addEventListener("change", fn);

/** Whether animation should stop: an explicit Off, or Auto with the system asking for reduced motion. */
export function motionReduced(s: Settings) {
  return s.motion === "off" || (s.motion === "auto" && reduceMql.matches);
}
