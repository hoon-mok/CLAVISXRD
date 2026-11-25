// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import page from "../index.html?raw";
import { en, ko } from "./i18n";

/** What is missing or odd in a translation. */
function gaps(from: Record<string, string>, to: Record<string, string>): string[] {
  const holes = (s: string) => [...s.matchAll(/\{\w+\}/g)].map((m) => m[0]).sort().join();
  return Object.keys(from).filter((k) => !to[k]?.trim() || holes(from[k]) !== holes(to[k]));
}

const sources = import.meta.glob(["./**/*.ts", "!./**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;

describe("strings", () => {
  it("exist in English and Korean with the same placeholders", () => {
    expect(Object.keys(en).length).toBeGreaterThan(400);
    expect(gaps(en, ko)).toEqual([]);
    expect(gaps(ko, en)).toEqual([]);
  });

  it("are found missing when one is", () => {
    const { undoBtn: _, ...less } = ko as Record<string, string>;
    expect(gaps(en, less)).toEqual(["undoBtn"]);
    expect(gaps({ a: "{n} files" }, { a: "files" })).toEqual(["a"]);
  });

  it("cover the page's markup", () => {
    const keys = [...page.matchAll(/data-i18n(?:-aria|-placeholder)?="(\w+)"/g)].map((m) => m[1]);
    expect(keys.length).toBeGreaterThan(40);
    expect(keys.filter((k) => !(k in en))).toEqual([]);
  });

  it("are Korean in Korean, without em dashes or another product's name", () => {
    // Names, units and symbols read the same in both.
    const same = Object.keys(en).filter((k) => en[k as keyof typeof en] === ko[k as keyof typeof ko] && /[a-z]{4}/.test(en[k as keyof typeof en]));
    expect(same.filter((k) => !["geoBB", "geoDS", "cmdRef"].includes(k))).toEqual([]);
    for (const text of [...Object.values(en), ...Object.values(ko)]) expect(text).not.toMatch(/—|Claude Code/);
    for (const [path, text] of Object.entries(sources)) expect(text, path).not.toContain("Claude Code");
    expect(page).not.toContain("Claude Code");
  });
});
