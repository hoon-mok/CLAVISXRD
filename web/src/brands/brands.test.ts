// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import sources from "./SOURCES.md?raw";

const svgs = import.meta.glob<string>("./*.svg", { query: "?raw", import: "default", eager: true });
const files = Object.keys(svgs).map((p) => p.slice(2)).sort();

describe("provider logos", () => {
  it("holds every mark the guide names, in its light and dark forms", () => {
    expect(files).toEqual(["antigravity.svg", "claude-code.svg", "openai-dark.svg", "openai-light.svg", "opencode-dark.svg", "opencode-light.svg"]);
  });

  it("are plain svg: no script, handler, foreign object or outside link", () => {
    for (const f of files) {
      const svg = svgs[`./${f}`];
      expect(svg.trimStart(), f).toMatch(/^<svg[\s>]/);
      expect(svg, f).not.toMatch(/<script|<foreignObject|javascript:|\son[a-z]+\s*=/i);
      expect(svg, f).not.toMatch(/(xlink:)?href\s*=\s*["'](?!#)/i);
    }
  });

  it("list the source of every file", () => {
    for (const f of files) expect(sources, f).toContain(`\`${f}\``);
  });
});
