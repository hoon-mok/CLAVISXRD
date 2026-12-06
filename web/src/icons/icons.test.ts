// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import { icon } from "../views/common";
import { ICONS, type IconName } from "./icons";

describe("icons", () => {
  // The tests run without a DOM; the browser QA checks the namespace of the drawn elements.
  it("draws an svg of the icon's shapes, hidden from screen readers", () => {
    const svg = icon("play");
    expect([svg.tag, svg.props["aria-hidden"], svg.props.viewBox, svg.props.stroke]).toEqual(["svg", "true", "0 0 24 24", "currentColor"]);
    expect(svg.kids.map((k) => (typeof k === "string" ? k : k.tag))).toEqual(ICONS.play.map(([tag]) => tag));
  });

  it("holds shapes only: no script, no handler, no link, and every shape has its geometry", () => {
    for (const [name, shapes] of Object.entries(ICONS)) {
      for (const [tag, attrs] of shapes) {
        expect(["path", "circle", "rect", "line", "polyline", "polygon", "ellipse"], name).toContain(tag);
        expect(Object.keys(attrs).filter((a) => /^on|href/i.test(a)), name).toEqual([]);
        expect(Object.keys(attrs).length, `${name} <${tag}>`).toBeGreaterThan(0);
        expect(JSON.stringify(attrs), name).not.toMatch(/<script|javascript:/i);
      }
    }
  });

  it("knows only the icons it holds", () => {
    // @ts-expect-error an icon that is not in the set is a type error
    const missing: IconName = "no-such-icon";
    expect(ICONS[missing]).toBeUndefined();
  });
});
