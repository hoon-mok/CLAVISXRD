// SPDX-License-Identifier: Apache-2.0
import { describe, expect, it } from "vitest";
import type { SeriesRow } from "./engine";
import { quantities, valueOf } from "./workflow";

const row = (theta: [string, number][], status = "needs_review") =>
  ({ index: 0, name: "", time: null, status, rwp: 5, gof: 1, held: 0, message: null, fractions: [["sI", 1]], theta, cells: [["sI", [12, 12, 12, 90, 90, 90]]], seconds: null }) as unknown as SeriesRow;

describe("the quantities of a series", () => {
  it("offers θ of a phase that was minor in the first pattern, with a gap there", () => {
    const rows = [row([]), null, row([["failed/LC/", 1]], "failed"), row([["sI/LC/", 0.9], ["sI/SC/", 0.7]]), row([["sI/LC/", 0.95], ["sI/SC/", 0.8]])];
    expect(quantities(rows).filter((q) => q.kind === "theta").map((q) => q.key)).toEqual(["theta:sI/LC/", "theta:sI/SC/"]);
    expect(rows.map((r) => valueOf(r, "theta:sI/LC/"))).toEqual([null, null, null, 0.9, 0.95]);
  });
});
