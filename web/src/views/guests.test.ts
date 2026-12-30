// SPDX-License-Identifier: Apache-2.0
// The lists of guest molecules of the page and the record they show, on an engine that lists a library with its
// records (what a rebuilt engine gives) and on one that lists fewer molecules without any. The library is the small
// made-up one of guests.testdata.ts, so that nothing here depends on which molecules guests.json holds.
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "../app";
import { createCommands, type Host } from "../commands/core";
import type { Engine, Molecule } from "../engine";
import { parseBundled } from "../guests";
import { LONG_NOTE, SAMPLE, SAMPLE_BARE, SAMPLE_FILE } from "../guests.testdata";
import { en, ko, setLang } from "../i18n";
import type { Settings } from "../settings";
import { textOf, type Child, type VNode } from "../ui/vdom";
import { h } from "../ui/vdom";
import { GUEST_FILTER_FROM, guestChoice, guestEvidence, guestFilter, guestSelect, type GuestList } from "./guests";
import { inspectView } from "./inspect";

const settings: Settings = { theme: "system", lang: "en", motion: "auto", ticks: true, scene: true, lens: true, preset: "brand", toured: true };
const host: Host = {
  pick: async () => null,
  pickMany: async () => [],
  download: () => {},
  sample: async (name) => new File([""], name),
  applySettings: () => {},
  resetSettings: () => {},
  resetLayout: () => {},
  startTour: () => {},
  figure: async (format) => ({ blob: new Blob(["x"]), name: `plot.${format}` }),
  hasPlot: () => true,
  reducedScreen: () => false,
};
const full = SAMPLE;
const N = full.length;
/** An engine that knows fewer molecules than the page's own copy of the file, and gives no record. */
const few = SAMPLE_BARE.slice(0, 5);

let app: App;
let cmds: ReturnType<typeof createCommands>;
const ctx = () => ({ app, reg: cmds.reg });
function start(library: Molecule[]) {
  app = new App({ ...settings });
  cmds = createCommands(app, host);
  app.engine = { guestMolecules: () => library } as unknown as Engine;
}
const all = (node: VNode): VNode[] => [node, ...node.kids.flatMap((k) => (typeof k === "string" ? [] : all(k)))];
const wrap = (kid: Child) => h("div", null, kid);
const options = (node: VNode) => all(node).filter((n) => n.tag === "option");
const groups = (node: VNode) => all(node).filter((n) => n.tag === "optgroup").map((n) => n.props.label);
async function run(id: string, args: object) {
  const r = await cmds.reg.run(id, { ...args });
  if (!r.ok) throw new Error(r.error.message);
  return r.value as { count: number; built_in: number; project: number; by_structure: Record<string, number>; guests: Record<string, unknown>[] };
}
const place = (framework?: string): GuestList => ({ slot: "place", scope: "place", name: "molecule", framework });

beforeEach(() => {
  setLang("en");
  start(full);
});

describe("a list of guest molecules", () => {
  it("stands under the structure each molecule is reported in, with title, formula and the help-gas mark", () => {
    const select = guestSelect(ctx(), place());
    expect(groups(select)).toEqual(["Reported in sI", "Reported in sII", "Reported in sH", "No structure on record"]);
    expect(options(select).map((o) => o.props.value)).toEqual(["CH4", "CO2", "CO", "TMO", "N2", "THF", "CP", "THP", "NH", "MCP", "MCH", "Bare"]);
    const text = options(select).map(textOf);
    expect(text).toContain("CP · cyclopentane · C5H10");
    expect(text).toContain("MCH · methylcyclohexane · C7H14 · with help gas");
    expect(text).toContain("CH4 · methane");
    expect(text).toContain("Bare · a molecule without a record · CS2");
    expect(select.props).toMatchObject({ name: "molecule", cmd: { id: "guest_pick" } });
  });

  it("lists what is reported in the framework of the phase first, and still every molecule", () => {
    const select = guestSelect(ctx(), place("sII"));
    expect(groups(select)).toEqual(["Reported in sII", "Reported in sI", "Reported in sH", "No structure on record"]);
    expect(options(select).map((o) => o.props.value)).toEqual(["N2", "THF", "CO", "TMO", "CP", "THP", "CH4", "CO2", "NH", "MCP", "MCH", "Bare"]);
  });

  it("starts at the molecule the engine lists first for the framework, until the user chooses", () => {
    const first = (framework?: string) => [guestSelect(ctx(), place(framework)).props.value, guestChoice(ctx(), place(framework)).chosen!.name];
    expect(first()).toEqual(["CH4", "CH4"]);
    expect(first("sI")).toEqual(["CH4", "CH4"]);
    expect(first("sII")).toEqual(["N2", "N2"]);
    expect(first("sH")).toEqual(["NH", "NH"]);
    expect(first("TBAB")).toEqual(["CH4", "CH4"]);
  });

  it("is narrowed by typing, in name, title or formula, and keeps the molecule chosen", async () => {
    await run("guest_filter", { scope: "place", text: "cyclopent" });
    expect(app.guestFilter).toEqual({ place: "cyclopent" });
    const names = () => options(guestSelect(ctx(), place("sII"))).map((o) => o.props.value);
    expect(names()).toEqual(["CP", "MCP"]);
    // The first line found is the one chosen now.
    expect(guestSelect(ctx(), place("sII")).props.value).toBe("CP");
    // Another list of the page keeps its own text.
    expect(options(guestSelect(ctx(), { slot: "molecule", scope: "molecule", name: "guest" }))).toHaveLength(N);
    await run("guest_pick", { slot: "place", name: "CP" });
    await run("guest_filter", { scope: "place", text: "C5H10O" });
    expect(names()).toEqual(["CP", "THP"]);
    expect(guestSelect(ctx(), place("sII")).props.value).toBe("CP");
    // The count is of what the text finds; the molecule kept beside it is not counted.
    expect(textOf(wrap(guestFilter(ctx(), place("sII"))))).toContain(`1 of ${N} molecules`);
    await run("guest_filter", { scope: "place", text: "zzz" });
    expect(names()).toEqual(["CP"]);
    expect(textOf(wrap(guestFilter(ctx(), place("sII"))))).toContain(`None of the ${N} molecules matches.`);
    await run("guest_filter", { scope: "place", text: "" });
    expect(names()).toHaveLength(N);
    expect(textOf(wrap(guestFilter(ctx(), place("sII"))))).toContain(`${N} molecules`);
  });

  it("has a field to find a molecule that runs as it is typed in and belongs to no form", () => {
    expect(N).toBeGreaterThanOrEqual(GUEST_FILTER_FROM);
    const input = all(wrap(guestFilter(ctx(), place()))).find((n) => n.tag === "input")!;
    expect(input.props).toMatchObject({ type: "search", "data-live": true, cmd: { id: "guest_filter" } });
    expect(input.props.form).toBeTruthy();
    expect((input.props.cmd!.args as (v: string) => object)("thf")).toEqual({ scope: "place", text: "thf" });
  });

  it("lists only what the engine knows, and is the plain list of before when nothing has a record", () => {
    start(few);
    expect(few.length).toBeLessThan(GUEST_FILTER_FROM);
    const select = guestSelect(ctx(), place("sII"));
    expect(groups(select)).toEqual([]);
    expect(options(select).map(textOf)).toEqual(["CH4 · methane", "CO2 · carbon dioxide", "N2 · nitrogen", "THF · tetrahydrofuran · C4H8O", "NH · neohexane (2,2-dimethylbutane) · C6H14"]);
    expect(guestFilter(ctx(), place("sII"))).toBeNull();
    expect(textOf(wrap(guestEvidence(guestChoice(ctx(), place("sII")).chosen, "sII")))).toContain(en.glNoRecord);
  });

  it("annotates what the engine knows from the page's copy of the file, and lists no molecule the engine lacks", () => {
    start(few);
    app.guestMeta = parseBundled(SAMPLE_FILE);
    const select = guestSelect(ctx(), place("sII"));
    expect(groups(select)).toEqual(["Reported in sII", "Reported in sI", "Reported in sH"]);
    expect(options(select).map((o) => o.props.value)).toEqual(["N2", "THF", "CH4", "CO2", "NH"]);
    expect(textOf(wrap(guestEvidence(guestChoice(ctx(), place("sII")).chosen, "sII")))).toContain("abstract only");
  });

  it("lets a row of the builder stay empty", () => {
    const row: GuestList = { slot: "build0", scope: "build", name: "molecule0", none: "No guest" };
    expect(guestChoice(ctx(), row)).toMatchObject({ value: "", chosen: null });
    expect(options(guestSelect(ctx(), row))[0].props.value).toBe("");
    expect(guestEvidence(guestChoice(ctx(), row).chosen)).toBeNull();
  });
});

describe("the record of the molecule chosen", () => {
  const evidence = (name: string, framework?: string) => wrap(guestEvidence(app.guests.find((g) => g.name === name)!, framework));
  /** The rows of the record: heading and what stands beside it. */
  const rows = (name: string, framework?: string) => {
    const dl = all(evidence(name, framework)).find((n) => n.tag === "dl")!;
    const cells = dl.kids.filter((k): k is VNode => typeof k !== "string");
    return Object.fromEntries(cells.filter((n) => n.tag === "dt").map((dt, k) => [textOf(dt), textOf(cells.filter((n) => n.tag === "dd")[k]).replace(/\s+/g, " ").trim()]));
  };

  it("says where it is reported, the cage, the help gas, the state, the lattice constant, the note, the reference and how far the paper was read", () => {
    expect(rows("THF", "sII")).toEqual({
      "Reported in": "sII",
      "Reported cage": "LC",
      "Help gas": "reported without one",
      State: "liquid (boils at 65.9 °C)",
      "Reported lattice constant": "a = 17.2 A (250 K) (for reference; nothing is set from it)",
      Note: LONG_NOTE,
      Reference: "Crystal (1970)",
      "Paper read": "full text",
      DOI: "10.1000/thf",
    });
    const text = textOf(evidence("THF", "sII"));
    expect(text).toContain("What the sources report");
    expect(text).toContain("Single-crystal X-ray diffraction, sII.");
    expect(text).toContain(en.glNoRule);
    expect(text).not.toContain("It can be placed all the same");
    expect(rows("NH")["Help gas"]).toBe("reported with a second, small guest");
  });

  it("says when the paper was read only as an abstract", () => {
    expect(rows("N2")["Paper read"]).toBe("abstract only");
    expect(rows("MCH")["Paper read"]).toBe("abstract only");
    expect(rows("CH4")["Paper read"]).toBe("full text");
    expect(rows("CP")).not.toHaveProperty("Paper read");
    // Another word than the two known is shown as it is.
    start([{ ...SAMPLE[0], tier: "supplement" }]);
    expect(rows("CH4")["Paper read"]).toBe("supplement");
  });

  it("shows the state with the boiling point when there is one, and either alone", () => {
    expect(rows("CH4").State).toBe("gas (boils at -162.1 °C)");
    expect(rows("CO2").State).toBe("gas");
    expect(rows("N2")).not.toHaveProperty("State");
    start([{ ...SAMPLE[2], boiling_point_C: -195.8 }]);
    expect(rows("N2").State).toBe("boils at -195.8 °C");
  });

  it("shows a long note and the evidence whole", () => {
    expect(LONG_NOTE.length).toBeGreaterThan(450);
    expect(rows("THF").Note).toBe(LONG_NOTE);
    const long = "Evidence sentence. ".repeat(80).trim();
    start([{ ...SAMPLE[3], evidence: long }]);
    const more = all(evidence("THF")).find((n) => n.tag === "details")!;
    expect(textOf(more)).toContain(long);
  });

  it("links every DOI to doi.org as a plain link that opens in a new tab", () => {
    const links = all(evidence("CH4")).filter((n) => n.tag === "a");
    expect(links.map((a) => a.props.href)).toEqual(["https://doi.org/10.1000/ch4.a", "https://doi.org/10.1000/ch4.b"]);
    for (const a of links) expect(a.props).toMatchObject({ target: "_blank", rel: "noopener noreferrer" });
    expect(links.map(textOf)).toEqual(["10.1000/ch4.a", "10.1000/ch4.b"]);
  });

  it("says so when the molecule is reported in another structure than the phase, as a report and not a refusal", () => {
    expect(textOf(evidence("CP", "sI"))).toContain("CP is reported in sII, not in sI. It can be placed all the same.");
    expect(textOf(evidence("TMO", "sII"))).not.toContain("all the same");
    expect(textOf(evidence("CO", "sII"))).not.toContain("all the same");
    expect(textOf(evidence("CP"))).not.toContain("all the same");
  });

  it("leaves out what the record lacks", () => {
    expect(rows("CP", "sII")).toEqual({ "Reported in": "sII", "Reported cage": "LC", "Help gas": "reported without one", Reference: "Ring (2001)", DOI: "10.1000/cp" });
    expect(all(evidence("CP")).some((n) => n.tag === "details")).toBe(false);
    expect(textOf(evidence("Bare"))).toContain(en.glNoRecord);
    expect(all(evidence("Bare")).some((n) => n.tag === "a" || n.tag === "dl")).toBe(false);
  });

  it("reads in Korean", () => {
    setLang("ko");
    expect(groups(guestSelect(ctx(), place("sII")))).toEqual(["sII로 보고됨", "sI로 보고됨", "sH로 보고됨", ko.glNoStructure]);
    expect(rows("THF", "sII")).toMatchObject({ [ko.glStructure]: "sII", [ko.glCage]: "LC", [ko.glHelp]: ko.glHelpNo, [ko.glState]: "liquid (끓는점 65.9 °C)", [ko.glTier]: "전문", [ko.glReference]: "Crystal (1970)" });
    expect(rows("N2")[ko.glTier]).toBe("초록만");
    const text = textOf(evidence("THF", "sII"));
    for (const key of ["glLattice", "glLatticeNote", "glEvidence", "glNoRule"] as const) expect(text, key).toContain(ko[key]);
    expect(options(guestSelect(ctx(), place())).map(textOf)).toContain(`MCH · methylcyclohexane · C7H14 · ${ko.glHelpGas}`);
  });
});

describe("the forms of the page", () => {
  it("of a new hydrate phase and of the molecule builder choose from the list and show the record", async () => {
    await run("show_view", { select: "builder" });
    await run("guest_pick", { slot: "build1", name: "THP" });
    const view = inspectView(ctx());
    const selects = all(view).filter((n) => n.tag === "select" && /^molecule\d$/.test(String(n.props.name)));
    expect(selects.map((s) => s.props.value)).toEqual(["", "THP", "", ""]);
    expect(options(selects[0])).toHaveLength(N + 1);
    expect(textOf(view)).toContain("a = 17.316 A");
    expect(all(view).filter((n) => n.tag === "input" && n.props.type === "search")).toHaveLength(1);

    await run("show_view", { select: "molecule" });
    const panel = inspectView(ctx());
    const guest = all(panel).find((n) => n.tag === "select" && n.props.name === "guest")!;
    expect(options(guest)).toHaveLength(N);
    expect(groups(guest)).toHaveLength(4);
    expect(guest.props.value).toBe("CH4");
  });
});

describe("list_guests", () => {
  it("returns the library with the short keys of each record, and changes nothing", async () => {
    const before = app.store.project;
    const r = await run("list_guests", {});
    expect(r).toMatchObject({ count: N, built_in: N, project: 0, by_structure: { sI: 4, sII: 4, sH: 3, none: 1 } });
    expect(r.guests.map((g) => g.name)).toEqual(full.map((m) => m.name));
    expect(r.guests.find((g) => g.name === "CP")).toEqual({ name: "CP", title: "cyclopentane", formula: "C5H10", atoms: 15, source: "built-in", structure: "sII", cage: "LC", help_gas: false, reference: "Ring (2001)", doi: ["10.1000/cp"] });
    expect(r.guests.find((g) => g.name === "Bare")).toEqual({ name: "Bare", title: "a molecule without a record", formula: "CS2", atoms: 3, source: "built-in" });
    expect(r.guests.some((g) => "evidence" in g || "note" in g || "tier" in g || "xyz" in g || "elements" in g)).toBe(false);
    expect(app.store.project).toBe(before);
  });

  it("keeps the molecules reported in a structure or found by a query, and gives one molecule whole", async () => {
    const names = async (args: object) => (await run("list_guests", args)).guests.map((g) => g.name);
    expect(await names({ structure: "sH" })).toEqual(["NH", "MCP", "MCH"]);
    // Reported in sII: also the molecules that name sI first.
    expect(await names({ structure: "sII" })).toEqual(["N2", "THF", "CO", "TMO", "CP", "THP"]);
    expect(await names({ structure: "sI" })).toEqual(["CH4", "CO2", "CO", "TMO"]);
    expect(await names({ query: "c5h10" })).toEqual(["CP", "THP"]);
    expect(await names({ query: "cyclo", structure: "sH" })).toEqual(["MCP", "MCH"]);
    expect((await run("list_guests", { query: "cyclo", structure: "sH" })).count).toBe(2);
    const one = await run("list_guests", { name: "THF" });
    expect(one.count).toBe(1);
    expect(one.guests).toEqual([{ name: "THF", title: "tetrahydrofuran", formula: "C4H8O", atoms: 13, source: "built-in", structure: "sII", cage: "LC", help_gas: false, lattice: "a = 17.2 A (250 K)", reference: "Crystal (1970)", doi: ["10.1000/thf"], state: "liquid", boiling_point_C: 65.9, tier: "full text", evidence: "Single-crystal X-ray diffraction, sII.", note: LONG_NOTE }]);
    expect((await run("list_guests", { name: "N2" })).guests[0]).toMatchObject({ tier: "abstract" });
  });

  it("refuses an unknown name with the count of the library, not its names", async () => {
    const r = await cmds.reg.run("list_guests", { name: "C60" });
    expect(r).toMatchObject({ ok: false, error: { code: "failed", message: `no molecule C60; there are ${N} built-in guests; list_guests names them` } });
  });

  it("is a tool of the agent and a line of the palette; the list's own commands are neither", async () => {
    const tools = cmds.reg.tools();
    expect(tools.map((x) => x.name)).toContain("list_guests");
    for (const own of ["guest_filter", "guest_pick"]) expect(tools.map((x) => x.name)).not.toContain(own);
    const { paletteEntries } = await import("../commands/core");
    const lines = paletteEntries(cmds.reg, app);
    expect(lines.filter((e) => e.command === "list_guests")).toEqual([expect.objectContaining({ title: en.c_list_guests, args: {} })]);
    expect(lines.some((e) => e.command === "guest_filter" || e.command === "guest_pick")).toBe(false);
    // From the page it says in the log how many there are.
    await run("list_guests", {});
    expect(app.log.at(-1)!.text).toBe(`Guest library: ${N} built-in (4 reported in sI, 4 in sII, 3 in sH, 1 without a record) and 0 of the project.`);
    for (const id of ["list_guests", "guest_filter", "guest_pick"] as const) expect([en[`c_${id}`], ko[`c_${id}`]].every(Boolean)).toBe(true);
  });

  it("is described to the agent with the count of the loaded engine, and no command description names every guest", () => {
    const tools = cmds.reg.tools();
    const of = (name: string) => tools.find((x) => x.name === name)!.description;
    for (const name of ["place_guest", "build_phase"]) {
      expect(of(name), name).toContain(`${N} built-in guests; list_guests names them`);
      expect(of(name), name).not.toContain("EtOH, Xe");
    }
    expect(of("molecule_new")).toContain("list_guests");
    expect(of("place_guest")).toContain("no rule");
    for (const x of tools) for (const name of ["MCH", "THP", "Bare"]) expect(x.description, x.name).not.toContain(name);
    start(few);
    expect(cmds.reg.tools().find((x) => x.name === "place_guest")!.description).toContain(`${few.length} built-in guests; list_guests names them`);
    app.engine = null;
    expect(cmds.reg.get("place_guest")!.description).toContain("(list_guests names them,");
  });
});
