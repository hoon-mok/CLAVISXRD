// SPDX-License-Identifier: Apache-2.0
// The guest library as the page lists it: what can be placed comes from the engine, the literature record annotates.
// The logic is checked on a small made-up library (guests.testdata.ts); of guests.json only what holds for any list.
import { describe, expect, it } from "vitest";
import file from "../../fixtures/structures/guests.json?raw";
import type { Molecule } from "./engine";
import { doiUrl, filterGuests, groupGuests, groupOf, guestCount, guestEntries, guestLabel, guestRecord, loadBundled, matchesGuest, metaOf, parseBundled, structuresOf } from "./guests";
import { LONG_NOTE, SAMPLE, SAMPLE_BARE, SAMPLE_FILE } from "./guests.testdata";

const bundled = parseBundled(SAMPLE_FILE);
const names = (list: { name: string }[]) => list.map((g) => g.name);
const ALL = names(SAMPLE);

describe("guests.json", () => {
  const real = (JSON.parse(file) as { molecules: Molecule[] }).molecules;

  it("parses, with a name, atoms and coordinates for every molecule, unique names and the first eight among them", () => {
    expect(real.length).toBeGreaterThanOrEqual(8);
    for (const m of real) {
      expect(typeof m.name === "string" && m.name.length > 0, String(m.name)).toBe(true);
      expect(m.elements.length, m.name).toBeGreaterThan(0);
      expect(m.xyz.length, m.name).toBe(m.elements.length);
    }
    expect(new Set(names(real)).size).toBe(real.length);
    expect(names(real)).toEqual(expect.arrayContaining(["CH4", "CO2", "N2", "THF", "R22", "EtOH", "Xe", "NH"]));
  });

  it("gives the page a list for every molecule, with or without a record, under one of the headings", () => {
    const list = guestEntries(real);
    expect(names(list)).toEqual(names(real));
    for (const g of list) expect(g.formula, g.name).toMatch(/^[A-Z]/);
    expect(groupGuests(list).flatMap((x) => x.guests)).toHaveLength(real.length);
    for (const g of list) for (const d of g.meta?.doi ?? []) expect(doiUrl(d), g.name).toMatch(/^https:\/\/doi\.org\/10\.\d{4,9}\/\S+$/);
  });

  it("comes with the page as a part loaded on demand, with the same records as the file read here", async () => {
    expect(await loadBundled()).toEqual(parseBundled(file));
  });
});

describe("the record of a molecule", () => {
  it("is read from a guest file for every molecule that has one", () => {
    expect(bundled.size).toBe(SAMPLE.length - 1);
    expect(bundled.has("Bare")).toBe(false);
    expect(bundled.get("THF")).toEqual({ formula: "C4H8O", state: "liquid", boiling_point_C: 65.9, structure: "sII", cage: "LC", help_gas: false, tier: "full text", evidence: "Single-crystal X-ray diffraction, sII.", reference: "Crystal (1970)", doi: ["10.1000/thf"], lattice: "a = 17.2 A (250 K)", note: LONG_NOTE });
    expect(bundled.get("CP")).toEqual({ formula: "C5H10", structure: "sII", cage: "LC", help_gas: false, reference: "Ring (2001)", doi: ["10.1000/cp"] });
  });

  it("keeps only keys of the right kind, and is null when there is none", () => {
    expect(metaOf({ name: "CH4", elements: ["C"], xyz: [[0, 0, 0]], source: "a file" })).toBeNull();
    expect(metaOf(null)).toBeNull();
    expect(metaOf({ structure: 2, help_gas: "yes", doi: "10.1/x", lattice: "  ", boiling_point_C: "65.9" })).toBeNull();
    expect(metaOf({ boiling_point_C: null, state: null })).toBeNull();
    expect(metaOf({ structure: "sII", doi: ["10.1021/j100387a038", "javascript:alert(1)", 7] })).toEqual({ structure: "sII", doi: ["10.1021/j100387a038"] });
    expect(metaOf({ help_gas: false })).toEqual({ help_gas: false });
    expect(metaOf({ boiling_point_C: -162.1, tier: "abstract" })).toEqual({ boiling_point_C: -162.1, tier: "abstract" });
  });

  it("is empty for text that is not a guest file", () => {
    expect(parseBundled("not json").size).toBe(0);
    expect(parseBundled('{"molecules": 3}').size).toBe(0);
    expect(parseBundled("null").size).toBe(0);
  });
});

describe("what can be placed", () => {
  it("is what the engine lists: an engine with five molecules shows five, whatever the page's own copy of the file holds", () => {
    const list = guestEntries(SAMPLE_BARE.slice(0, 5), [], bundled);
    expect(names(list)).toEqual(ALL.slice(0, 5));
    expect(list.every((g) => g.source === "built-in")).toBe(true);
    for (const absent of ["CP", "THP", "MCH", "Bare"]) expect(names(list)).not.toContain(absent);
  });

  it("takes the record from the page's copy for an engine molecule that has none", () => {
    const list = guestEntries(SAMPLE_BARE, [], bundled);
    expect(names(list)).toEqual(ALL);
    for (const g of list) expect(g.meta, g.name).toEqual(bundled.get(g.name) ?? null);
    expect(list.find((g) => g.name === "Bare")!.meta).toBeNull();
    expect(guestEntries(SAMPLE_BARE, [], null).every((g) => g.meta === null)).toBe(true);
    expect(guestEntries(SAMPLE_BARE).every((g) => g.meta === null)).toBe(true);
  });

  it("takes the engine's record whole when there is one, and nothing from the copy beside it", () => {
    const stale = new Map([["CP", { structure: "sH", cage: "SC", note: "an old note", lattice: "a = 1 A", tier: "abstract" }]]);
    const cp = guestEntries(SAMPLE, [], stale).find((g) => g.name === "CP")!;
    expect(cp.meta).toEqual({ formula: "C5H10", structure: "sII", cage: "LC", help_gas: false, reference: "Ring (2001)", doi: ["10.1000/cp"] });
    expect(cp.meta!.note).toBeUndefined();
    expect(cp.meta!.lattice).toBeUndefined();
    expect(cp.meta!.tier).toBeUndefined();
    expect(guestEntries(SAMPLE, [], bundled)).toEqual(guestEntries(SAMPLE));
    // A molecule the engine gives without a record still takes the copy's.
    const bare = new Map([["Bare", { structure: "sI" }]]);
    expect(guestEntries(SAMPLE, [], bare).find((g) => g.name === "Bare")!.meta).toEqual({ structure: "sI" });
  });

  it("gives a molecule without a record its title, the formula of its atoms and nothing else", () => {
    const [ch4, co2] = guestEntries(SAMPLE_BARE.slice(0, 2));
    expect(ch4).toEqual({ name: "CH4", title: "methane", formula: "CH4", atoms: 5, source: "built-in", meta: null });
    expect(co2.formula).toBe("CO2");
    expect(guestRecord(ch4)).toEqual({ name: "CH4", title: "methane", formula: "CH4", atoms: 5, source: "built-in" });
    expect(guestRecord(ch4, true)).toEqual(guestRecord(ch4));
    expect(guestLabel(ch4, "with help gas")).toBe("CH4 · methane");
    const bare = guestEntries(SAMPLE).at(-1)!;
    expect(bare).toMatchObject({ name: "Bare", formula: "CS2", meta: null });
    expect(guestLabel(bare, "with help gas")).toBe("Bare · a molecule without a record · CS2");
  });

  it("lists the project's molecules after the built-in ones, without a record, and once when one has a built-in name", () => {
    const own: Molecule = { name: "EtOHuff", title: "ethanol, UFF", elements: ["C", "C", "O", "H", "H", "H", "H", "H", "H"], xyz: [] };
    const list = guestEntries(SAMPLE, [own], bundled);
    expect(list.at(-1)).toMatchObject({ name: "EtOHuff", formula: "C2H6O", source: "project", meta: null });
    expect(groupOf(list.at(-1)!)).toBe("project");
    const shadow = guestEntries(SAMPLE, [{ ...own, name: "CP" }], bundled);
    expect(shadow.filter((g) => g.name === "CP")).toEqual([expect.objectContaining({ source: "project", meta: null })]);
    expect(shadow).toHaveLength(SAMPLE.length);
  });
});

describe("grouping by reported structure", () => {
  const list = guestEntries(SAMPLE, [{ name: "Mine", elements: ["C"], xyz: [[0, 0, 0]] }]);

  it("reads the frameworks a structure text names, in its order", () => {
    expect(structuresOf("sII")).toEqual(["sII"]);
    expect(structuresOf("sI and sII")).toEqual(["sI", "sII"]);
    expect(structuresOf("sI (sII after weeks)")).toEqual(["sI", "sII"]);
    expect(structuresOf("sH")).toEqual(["sH"]);
    expect(structuresOf("not stated")).toEqual([]);
    expect(structuresOf(undefined)).toEqual([]);
  });

  it("puts every molecule under one heading, in the engine's order: sI, sII, sH, no record, the project", () => {
    const groups = groupGuests(list);
    expect(groups.map((x) => [x.group, names(x.guests)])).toEqual([
      ["sI", ["CH4", "CO2", "CO", "TMO"]],
      ["sII", ["N2", "THF", "CP", "THP"]],
      ["sH", ["NH", "MCP", "MCH"]],
      ["none", ["Bare"]],
      ["project", ["Mine"]],
    ]);
  });

  it("lists the molecules reported in a known framework first and keeps all the others", () => {
    // Those that name sI before sII are reported in sII too.
    expect(groupGuests(list, "sII").map((x) => [x.group, names(x.guests)])).toEqual([
      ["sII", ["N2", "THF", "CO", "TMO", "CP", "THP"]],
      ["sI", ["CH4", "CO2"]],
      ["sH", ["NH", "MCP", "MCH"]],
      ["none", ["Bare"]],
      ["project", ["Mine"]],
    ]);
    expect(groupGuests(list, "sH").map((x) => x.group)).toEqual(["sH", "sI", "sII", "none", "project"]);
    expect(groupGuests(list, "sI")).toEqual(groupGuests(list));
    // A framework without cages of its own to report in changes nothing.
    expect(groupGuests(list, "TBAB")).toEqual(groupGuests(list));
  });

  it("starts each framework with the molecule the engine lists first for it", () => {
    const first = (framework?: string) => groupGuests(list, framework)[0].guests[0].name;
    expect([first(), first("sI"), first("sII"), first("sH")]).toEqual(["CH4", "CH4", "N2", "NH"]);
  });

  it("leaves an empty heading out: a library without records has one", () => {
    expect(groupGuests(guestEntries(SAMPLE_BARE), "sII").map((x) => x.group)).toEqual(["none"]);
    expect(groupGuests(guestEntries(SAMPLE.slice(0, 4))).map((x) => x.group)).toEqual(["sI", "sII"]);
  });
});

describe("finding a molecule by typing", () => {
  const list = guestEntries(SAMPLE);
  const found = (text: string, keep: string[] = []) => names(filterGuests(list, text, keep));

  it("matches name, title or formula, in any case, every word", () => {
    expect(found("cp")).toEqual(["CP", "MCP"]);
    expect(found("cyclopentane")).toEqual(["CP", "MCP"]);
    expect(found("C5H10")).toEqual(["CP", "THP"]);
    expect(found("c5h10o")).toEqual(["THP"]);
    expect(found("methyl cyclo")).toEqual(["MCP", "MCH"]);
    expect(found("methane")).toEqual(["CH4"]);
    expect(found("record")).toEqual(["Bare"]);
    expect(found("cs2")).toEqual(["Bare"]);
    expect(found("zzz")).toEqual([]);
    expect(matchesGuest(list[0], "")).toBe(true);
  });

  it("does not match the evidence, the reference, the note or the structure", () => {
    expect(found("diffraction")).toEqual([]);
    expect(found("Crystal")).toEqual([]);
    expect(found("conditions")).toEqual([]);
    expect(found("sII")).toEqual([]);
  });

  it("gives the whole list for no text, and keeps a molecule already chosen", () => {
    expect(found("  ")).toEqual(ALL);
    expect(found("nitrogen")).toEqual(["N2"]);
    expect(found("nitrogen", ["CP"])).toEqual(["N2", "CP"]);
  });
});

describe("a line and a link", () => {
  const list = guestEntries(SAMPLE);
  const of = (name: string) => list.find((g) => g.name === name)!;

  it("shows name, title and formula, and marks a molecule reported with a help gas", () => {
    expect(guestLabel(of("CP"), "with help gas")).toBe("CP · cyclopentane · C5H10");
    expect(guestLabel(of("MCH"), "with help gas")).toBe("MCH · methylcyclohexane · C7H14 · with help gas");
    expect(guestLabel(of("N2"), "with help gas")).toBe("N2 · nitrogen");
    expect(names(list.filter((g) => guestLabel(g, "MARK").endsWith("MARK")))).toEqual(["NH", "MCP", "MCH"]);
  });

  it("opens a DOI at doi.org", () => {
    expect(doiUrl("10.1201/9781420008494")).toBe("https://doi.org/10.1201/9781420008494");
    expect(doiUrl("10.1016/S0022-3697(07)00661-0")).toBe("https://doi.org/10.1016/S0022-3697(07)00661-0");
    expect(doiUrl("10.1000/a b#c?d")).toBe("https://doi.org/10.1000/a%20b%23c%3Fd");
  });

  it("gives the short keys in a list and the long ones for one molecule", () => {
    expect(guestRecord(of("THF"))).toEqual({ name: "THF", title: "tetrahydrofuran", formula: "C4H8O", atoms: 13, source: "built-in", structure: "sII", cage: "LC", help_gas: false, lattice: "a = 17.2 A (250 K)", reference: "Crystal (1970)", doi: ["10.1000/thf"] });
    expect(guestRecord(of("THF"), true)).toEqual({ ...guestRecord(of("THF")), state: "liquid", boiling_point_C: 65.9, tier: "full text", evidence: "Single-crystal X-ray diffraction, sII.", note: LONG_NOTE });
    expect(guestRecord(of("CP"))).not.toHaveProperty("lattice");
    expect(guestRecord(of("TMO"), true)).toEqual({ name: "TMO", title: "trimethylene oxide (oxetane)", formula: "C3H6O", atoms: 10, source: "built-in", structure: "sI and sII", cage: "LC", help_gas: false });
  });

  it("counts the molecules in place of naming them", () => {
    const text = guestCount(guestEntries(SAMPLE, [{ name: "Mine", elements: ["C"], xyz: [] }]));
    expect(text).toBe(`${SAMPLE.length} built-in guests and 1 of the project; list_guests names them`);
    expect(guestCount(guestEntries(SAMPLE_BARE.slice(0, 8)))).toBe("8 built-in guests; list_guests names them");
    expect(guestCount(guestEntries(SAMPLE.slice(0, 1)))).toBe("1 built-in guest; list_guests names them");
    for (const name of ["CO2", "THF", "MCH"]) expect(text).not.toContain(name);
  });
});
