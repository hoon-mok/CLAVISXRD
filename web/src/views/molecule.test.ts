// SPDX-License-Identifier: Apache-2.0
// The force-field picker of the molecule builder panel: what it shows and which command it runs.
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "../app";
import { createCommands, type Host } from "../commands/core";
import { en, ko, setLang, type Key } from "../i18n";
import type { Engine, MolStructure } from "../engine";
import { newEditor } from "../molecule";
import type { Settings } from "../settings";
import type { Cmd, VNode } from "../ui/vdom";
import { commandsIn, textOf } from "../ui/vdom";
import { moleculePanel } from "./molecule";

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
  signIn: () => null,
};

// CO2 has no free valence, so the panel offers every control.
const co2: MolStructure = { elements: ["C", "O", "O"], xyz: [[0, 0, 0], [1.16, 0, 0], [-1.16, 0, 0]], bonds: [{ a: 0, b: 1, order: 2 }, { a: 0, b: 2, order: 2 }] };

let app: App;
let cmds: ReturnType<typeof createCommands>;
const panel = (): VNode => moleculePanel({ app, reg: cmds.reg });

function all(node: VNode): VNode[] {
  return [node, ...node.kids.flatMap((k) => (typeof k === "string" ? [] : all(k)))];
}
const picker = (): VNode[] => all(panel()).filter((n) => n.tag === "input" && n.props.name === "mol-force-field");

beforeEach(() => {
  setLang("en");
  app = new App({ ...settings });
  cmds = createCommands(app, host);
  // Only the energy matters to the panel; the engine's own numbers are checked in mol-worker.test.ts.
  app.engine = { guestMolecules: () => [], molEnergy: (_s: MolStructure, ff?: string) => (ff === "mmff94" ? 5 : 10) } as unknown as Engine;
  app.editor = newEditor(co2, "CO2");
  app.editor.energy = 10;
});

describe("force-field picker", () => {
  it("offers UFF, MMFF94 and MMFF94s with UFF selected until another is chosen", () => {
    const radios = picker();
    expect(radios.map((r) => r.props.value)).toEqual(["uff", "mmff94", "mmff94s"]);
    expect(radios.map((r) => r.props.checked)).toEqual([true, false, false]);
    const labels = all(panel()).filter((n) => n.tag === "label" && n.kids.some((k) => typeof k !== "string" && k.tag === "input" && k.props.name === "mol-force-field"));
    expect(labels.map(textOf).map((s) => s.trim())).toEqual(["UFF", "MMFF94", "MMFF94s"]);
  });

  it("runs molecule_force_field when MMFF94 is selected, and the panel then names the field", async () => {
    const mmff = picker()[1].props.cmd as Cmd;
    expect(mmff).toEqual({ id: "molecule_force_field", args: { force_field: "mmff94" } });
    expect(await cmds.reg.run(mmff.id, mmff.args as Record<string, unknown>)).toMatchObject({ ok: true, value: { force_field: "mmff94" } });
    expect(picker().map((r) => r.props.checked)).toEqual([false, true, false]);
    const text = textOf(panel());
    expect(text).toContain("MMFF94 energy");
    expect(text).toContain("20.92 kJ/mol");
    expect(text).toContain("CO2");
    expect(text).toMatch(/organic guests/);
    expect(text).not.toMatch(/UFF geometries are approximate/);
  });

  it("keeps the UFF note and energy label for UFF", () => {
    const text = textOf(panel());
    expect(text).toContain("UFF energy");
    expect(text).toContain(en.moUffNote);
    expect(commandsIn(panel()).filter((c) => c.id === "molecule_force_field").map((c) => (c.args as { force_field: string }).force_field)).toEqual(["uff", "mmff94", "mmff94s"]);
  });

  it("warns, with element and 1-based atom numbers, when parameters were estimated", () => {
    expect(textOf(panel())).not.toContain("Estimated");
    Object.assign(app.editor!, { forceField: "mmff94", estimated: [[0, 1], [0, 2], [0, 1], [1, 0, 2]] });
    const text = textOf(panel());
    expect(text).toContain("Estimated MMFF94 parameters for C1–O2, C1–O3, O2–C1–O3");
    expect(text).toContain("UFF is safer");
    expect(all(panel()).some((n) => n.props.role === "status" && /ui-callout--warning/.test(String(n.props.class)))).toBe(true);
  });

  it("says what a missing MMFF energy may mean, and keeps the short text for UFF", () => {
    Object.assign(app.editor!, { energy: null });
    expect(textOf(panel())).toContain(en.moEnergyNone);
    expect(textOf(panel())).not.toContain(en.moEnergyNoneMmff);
    Object.assign(app.editor!, { forceField: "mmff94" });
    expect(textOf(panel())).toContain(en.moEnergyNoneMmff);
  });

  it("hides the warning while an optimization runs", () => {
    Object.assign(app.editor!, { forceField: "mmff94", estimated: [[0, 1]], running: { cancel() {}, done: new Promise(() => {}) } });
    expect(textOf(panel())).not.toContain("Estimated");
  });

  it("clears the estimated list when the field changes", async () => {
    const e = app.editor!;
    Object.assign(e, { forceField: "mmff94", estimated: [[0, 1]] });
    await cmds.reg.run("molecule_force_field", { force_field: "uff" });
    expect(e.estimated).toEqual([]);
  });
});

describe("force-field strings", () => {
  const added: Key[] = ["moForceField", "moMmffNote", "moEstimated", "moEnergyNoneMmff"];
  const templated: Key[] = ["moEnergy", "moEnergyLive", "moEnergyTrace"];

  it("exist in Korean for every new key, with the same placeholders", () => {
    for (const k of added) {
      expect(ko[k]?.trim(), k).toBeTruthy();
      expect(ko[k], k).not.toBe(en[k]);
    }
    for (const k of [...added, ...templated]) expect((ko[k].match(/\{\w+\}/g) ?? []).sort(), k).toEqual((en[k].match(/\{\w+\}/g) ?? []).sort());
  });

  it("take the force field's name in both languages", () => {
    for (const k of templated) {
      expect(en[k], k).toContain("{ff}");
      expect(ko[k], k).toContain("{ff}");
    }
  });

  it("show in the Korean panel", () => {
    setLang("ko");
    Object.assign(app.editor!, { forceField: "mmff94s", estimated: [[0, 1]] });
    const text = textOf(panel());
    expect(text).toContain(ko.moForceField);
    expect(text).toContain("MMFF94s 에너지");
    expect(text).toContain("C1–O2");
    setLang("en");
  });
});
