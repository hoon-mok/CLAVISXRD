// SPDX-License-Identifier: Apache-2.0
// The commands on the built WASM, with a page that records what it is asked for.
// @ts-expect-error the page code has no Node types
import { readFileSync } from "node:fs";
import { beforeAll, beforeEach, describe, expect, it } from "vitest";
import init, * as wasm from "../../pkg/clavisxrd.js";
import start from "../../../fixtures/golden/refine/syn_si_ch4/start.json?raw";
import tofStart from "../../../fixtures/golden/tof/fit/start.json?raw";
import tofData from "../../../fixtures/golden/tof/fit/data.csv?raw";
import data from "../../../fixtures/golden/refine/syn_si_ch4/data.csv?raw";
import cif from "../../../fixtures/structures/sI-CH4.cif?raw";
import thfCif from "../../../fixtures/structures/sII-THF.cif?raw";
import cu1 from "../../../fixtures/golden/instrument_cu1.instprm?raw";
import pnt from "../../../fixtures/golden/tof/instrument_pnt.instprm?raw";
import { App } from "../app";
import type { Engine, FitEvent, FitResult, SimResult } from "../engine";
import { serve, type FitReply } from "../fit-worker";
import { en, ko } from "../i18n";
import { engineNames, flaggedRecipe, guestAtoms, parameters, setParameter, type Recipe } from "../params";
import { parseProject, type Project } from "../project";
import type { Settings } from "../settings";
import { TOUR_RECIPE, tourActions } from "../tour-actions";
import { createCommands, paletteEntries, referenceOverlays, type Host } from "./core";

const engine = (): Engine => ({
  version: wasm.version(),
  references: () => wasm.list_references(),
  referenceCif: async (id) => (id === "sI-CH4" ? cif : id === "sII-THF" ? thfCif : Promise.reject(new Error(`no structure for ${id}`))),
  simulateReference: (id, req) => wasm.simulate(id, req) as SimResult,
  parseStructure: (c, block) => wasm.parse_structure(c, block),
  simulateStructure: (handle, req) => wasm.simulate_structure(handle, req) as SimResult,
  parseExperimental: (text) => wasm.parse_experimental(text),
  recipes: () => wasm.list_recipes() as Recipe[],
  parseImage: (d) => wasm.parse_image(d),
  parseImctrl: (text) => wasm.parse_imctrl(text),
  integrateImage: (tif, mask, controls) => wasm.integrate_image(tif, mask, controls),
  parseGpx: (d, h) => wasm.parse_gpx(d, h),
  normalize: (json) => JSON.parse(wasm.project_to_json(wasm.project_from_json(json))) as Project,
  toPseudo: (json, which) => JSON.parse(wasm.to_pseudo(json, which)) as Project,
  exportCif: wasm.export_cif,
  exportCsv: wasm.export_csv,
  exportInstprm: wasm.export_instprm,
  exportBundle: wasm.export_bundle,
  loadMd: async () => ({ frames: 1, atoms: 1, elements: {}, cell: [], dropped_virtual: 0 }),
  simulateMd: async () => ({ two_theta: [], y: [], ticks: [] }),
  fit: (project, recipe, on) => ({
    cancel() {},
    done: new Promise<FitResult>((resolve, reject) => {
      void serve((r: FitReply) => {
        if ("event" in r) on(r.event);
        else if (r.ok) resolve(r.value);
        else reject(new Error(r.error));
      })({ kind: "fit", id: 1, project, recipe });
    }),
  }),
  trajectory: () => ({ cancel() {}, done: Promise.reject(new Error("not here")) }),
});

const bytes = (path: string): Uint8Array => readFileSync(new URL(`../../../fixtures/${path}`, import.meta.url));
const settings: Settings = { theme: "system", lang: "en", motion: "auto", ticks: true, scene: true, lens: true, toured: true };

let app: App;
let cmds: ReturnType<typeof createCommands>;
let asked: string[];
let saved: string[];
let answer: boolean;
let small: boolean;

beforeAll(async () => {
  await init({ module_or_path: bytes("../web/pkg/clavisxrd_bg.wasm") });
});

beforeEach(() => {
  app = new App({ ...settings });
  asked = [];
  saved = [];
  answer = true;
  small = false;
  const host: Host = {
    pick: async () => null,
    download: (_b, name) => saved.push(name),
    sample: async (name) => new File([readFileSync(new URL(`../../public/samples/${name}`, import.meta.url))], name),
    applySettings: (p) => void (app.settings = { ...app.settings, ...p }),
    resetSettings: () => void (app.settings = { ...settings }),
    startTour: () => {},
    figure: async (format) => ({ blob: new Blob(["x"]), name: `plot.${format}` }),
    hasPlot: () => true,
    reducedScreen: () => small,
    signIn: () => null,
  };
  cmds = createCommands(app, host);
  cmds.reg.confirm = async (c) => {
    asked.push(c.id);
    return answer;
  };
  app.engine = engine();
  app.refs = referenceOverlays(app.engine);
});

const file = (name: string, body: BlobPart) => app.shelf.set(name, new File([body], name));
async function ok(id: string, args = {}, source: "ui" | "agent" = "ui") {
  const r = await cmds.reg.run(id, args, source);
  if (!r.ok) throw new Error(`${id}: ${r.error.code} ${r.error.message}`);
  return r.value as Record<string, never>;
}
async function openSynthetic() {
  const p = JSON.parse(start);
  p.histogram.data.points = wasm.parse_experimental(data);
  file("syn.json", JSON.stringify(p));
  await ok("open_project", { file: "syn.json" });
}

describe("every command", () => {
  it("has a title in both languages, a description and an object schema", () => {
    expect(cmds.reg.list().length).toBeGreaterThan(50);
    for (const c of cmds.reg.list()) {
      expect(en[c.title], c.id).toBeTruthy();
      expect(ko[c.title], c.id).toBeTruthy();
      expect(c.description.length, c.id).toBeGreaterThan(10);
      expect(c.args, c.id).toMatchObject({ type: "object", additionalProperties: false });
    }
  });

  it("refuses an unknown argument and a missing one with a structured error", async () => {
    for (const c of cmds.reg.list()) {
      const r = await cmds.reg.run(c.id, { no_such_argument: 1 });
      expect(r, c.id).toMatchObject({ ok: false, error: { code: "invalid_args" } });
      expect(!r.ok && r.error.details?.some((d) => d.path === "no_such_argument"), c.id).toBe(true);
      for (const name of c.args.required ?? []) {
        const miss = await cmds.reg.run(c.id, {});
        expect(!miss.ok && miss.error.details?.some((d) => d.path === name), `${c.id} ${name}`).toBe(true);
      }
    }
  });

  it("refuses a value of the wrong kind", async () => {
    expect(await cmds.reg.run("set_parameter", { name: ":0:Zero", value: "0.1" })).toMatchObject({ ok: false, error: { code: "invalid_args", details: [{ path: "value", message: "must be a finite number" }] } });
    expect(await cmds.reg.run("set_histogram", { limits: [1] })).toMatchObject({ ok: false, error: { code: "invalid_args", details: [{ path: "limits" }] } });
    expect(await cmds.reg.run("set_axis", { axis: "x" })).toMatchObject({ ok: false, error: { code: "invalid_args" } });
    expect(await cmds.reg.run("nothing")).toMatchObject({ ok: false, error: { code: "unknown_command" } });
  });

  it("asks before it runs when it is destructive, for agents too, and only then", async () => {
    const destructive = cmds.reg.list().filter((c) => c.destructive).map((c) => c.id);
    expect(destructive).toEqual(["reset_settings", "clear"]);
    await openSynthetic();
    answer = false;
    expect(await cmds.reg.run("clear", {}, "agent")).toMatchObject({ ok: false, error: { code: "declined" } });
    expect(app.store.project.phases).toHaveLength(1);
    answer = true;
    await ok("clear", {}, "agent");
    expect(app.store.project.phases).toHaveLength(0);
    expect(asked).toEqual(["clear", "clear"]);
    asked = [];
    await ok("set_axis", { axis: "q" });
    expect(asked).toEqual([]);
  });

  it("is in the palette when it can run, with valid arguments", async () => {
    await openSynthetic();
    const entries = paletteEntries(cmds.reg, app);
    expect(entries.length).toBeGreaterThan(50);
    expect(new Set(entries.map((e) => e.id)).size).toBe(entries.length);
    const { validate } = await import("./schema");
    for (const e of entries) expect(validate(cmds.reg.get(e.command)!.args, e.args), e.id).toEqual([]);
    expect(entries.some((e) => e.command === "stop_fit")).toBe(false);
  });
});

describe("the project", () => {
  it("round-trips through its JSON and through the engine", async () => {
    await openSynthetic();
    const again = parseProject(app.store.toJson());
    expect(again).toEqual(app.store.project);
    const engineForm = app.engine!.normalize(app.store.toJson());
    expect(app.engine!.normalize(JSON.stringify(engineForm))).toEqual(engineForm);
    expect(engineForm.phases[0].atoms.map((a) => a.label)).toEqual(app.store.project.phases[0].atoms.map((a) => a.label));
    await ok("export_project");
    await ok("export_bundle");
    await ok("export_cif", { phase: 0 });
    await ok("export_csv");
    expect(saved).toHaveLength(4);
  });

  it("undoes and redoes", async () => {
    await openSynthetic();
    const before = app.store.project;
    await ok("set_parameter", { name: ":0:Zero", value: 0.02 });
    expect(app.store.project.histogram.instrument.Zero).toBe(0.02);
    expect(before.histogram.instrument.Zero).not.toBe(0.02);
    await ok("undo");
    expect(app.store.project).toBe(before);
    await ok("redo");
    expect(app.store.project.histogram.instrument.Zero).toBe(0.02);
    expect(await cmds.reg.run("redo")).toMatchObject({ ok: false, error: { code: "unavailable" } });
  });

  it("is refused when it is not a project", () => {
    expect(() => parseProject("{}")).toThrow("clavisxrd.project/v1");
    expect(() => parseProject("null")).toThrow("clavisxrd.project/v1");
  });

  it("sets every listed parameter to its own value without a change", async () => {
    await openSynthetic();
    const p = app.store.project;
    const draft = structuredClone(p);
    for (const q of parameters(p)) setParameter(draft, q.name, q.value);
    expect(parameters(draft)).toEqual(parameters(p));
    expect(() => setParameter(draft, "0::Afrac:99", 1)).toThrow("no parameter");
    expect(() => setParameter(draft, ":0:Nope", 1)).toThrow("no parameter");
    setParameter(draft, "0::a", 12);
    expect(draft.phases[0].cell.slice(0, 3)).toEqual([12, 12, 12]);
  });

  it("names its parameters as the engine does", async () => {
    await openSynthetic();
    const p = app.store.project;
    const known = new Set(parameters(p).flatMap((q) => [q.name, ...engineNames(q.name)]));
    for (const v of p.constraints.flatMap((c) => c.vars)) expect(known.has(v), v).toBe(true);
    for (const v of JSON.parse(start).refine ?? []) expect(known.has(v), v).toBe(true);
  });
});

describe("starting over", () => {
  /** A job that answers late: after it was cancelled, as a worker may. */
  function late<T>() {
    let finish!: (v: T) => void;
    const done = new Promise<T>((ok) => (finish = ok));
    return { job: { done, cancel: () => {} }, finish };
  }

  it("keeps a late fit out of the cleared project", async () => {
    await openSynthetic();
    const result = { project: structuredClone(app.store.project), rwp: 5, warnings: [], occupancy: { cages: [], hydration: [], warnings: [] }, curves: { two_theta: [1], y_obs: [1], y_calc: [1], y_bkg: [0], diff: [0] }, ticks: [] } as unknown as FitResult;
    const l = late<FitResult>();
    let send!: (e: FitEvent) => void;
    app.engine = { ...engine(), fit: (_p, _r, on) => ((send = on), l.job) };
    const run = cmds.reg.run("run_fit");
    await ok("clear");
    const empty = app.store.project;
    send({ kind: "curves", result } as FitEvent);
    expect(app.calculated).toBeNull();
    l.finish(result);
    expect(await run).toMatchObject({ ok: true, value: { cancelled: true } });
    expect(app.store.project).toBe(empty);
    expect(app.store.canUndo).toBe(false);
    expect(app.fit.result).toBeNull();
  });

  it("keeps late MD results out of the cleared project", async () => {
    await openSynthetic();
    const l = late<unknown>();
    app.engine = { ...engine(), trajectory: () => l.job };
    app.uiso = { table: { rows: [], warnings: [] }, cuts: [], runs: [] } as unknown as typeof app.uiso;
    const run = cmds.reg.run("apply_md_uiso");
    const project = structuredClone(app.store.project);
    await ok("clear");
    const empty = app.store.project;
    l.finish({ project, applied: { phase: "", sites: [], followers: [], warnings: [] } });
    expect(await run).toMatchObject({ ok: false });
    expect(app.store.project).toBe(empty);

    file("a.gro", "");
    file("a.xtc", "");
    app.trajectories.push({ id: "t1", file: new File([""], "a.xtc"), topology: new File([""], "a.gro"), index: null } as unknown as (typeof app.trajectories)[number]);
    await openSynthetic();
    const m = late<unknown>();
    app.engine = { ...engine(), trajectory: () => m.job };
    const uiso = cmds.reg.run("md_uiso", { trajectories: ["t1"] });
    await ok("clear");
    m.finish({ table: { rows: [], frames: 0, warnings: [] }, replicates: [], cuts: [] });
    expect(await uiso).toMatchObject({ ok: false });
    expect(app.uiso).toBeNull();
    expect(app.mdRun).toBeNull();

    const i = late<unknown>();
    app.engine = { ...engine(), trajectory: () => i.job };
    file("b.xtc", "");
    const load = cmds.reg.run("load_trajectory", { file: "b.xtc" });
    await new Promise((r) => setTimeout(r));
    expect(app.mdRun).not.toBeNull();
    await ok("clear");
    i.finish([{ frames: [], cut: null }]);
    expect(await load).toMatchObject({ ok: false });
    expect(app.trajectories).toEqual([]);
  });
});

describe("pseudo atoms", () => {
  it("replace the guests, keep the pattern, drop flags of renumbered atoms, and undo", async () => {
    app.engine = engine();
    app.store.replace("open", parseProject(start));
    const was = app.store.project;
    Object.defineProperty(app, "fresh", { value: true });
    app.fit.result = { rwp: 5, occupancy: { cages: [{ phase: "sI-CH4", cage: "SC", theta: 0.8, sigma: 0.01 }] } } as unknown as FitResult;
    await ok("set_refine", { name: "0::a", on: true });
    await ok("set_refine", { name: "0::AUiso:0", on: true });
    await ok("use_pseudo_atoms", { which: "guests" });
    const now = app.store.project;
    expect(now.phases[0].atoms.filter((a) => a.type === "Me")).toHaveLength(2);
    expect(now.phases[0].atoms.length).toBeLessThan(was.phases[0].atoms.length);
    expect(now.histogram.data).toEqual(was.histogram.data);
    expect(now.refine).toEqual(["0::a"]);
    expect(now.constraints.length).toBeGreaterThan(0);
    expect(app.baseline).toMatchObject({ rwp: 5 });
    expect(await cmds.reg.run("use_pseudo_atoms", { which: "guests" })).toMatchObject({ ok: false });
    await ok("undo");
    expect(app.store.project.phases[0].atoms).toEqual(was.phases[0].atoms);
  });
});

describe("a phone", () => {
  it("shows and compares, and refuses fits and the agent", async () => {
    small = true;
    app.engine = engine();
    app.store.replace("open", parseProject(start));
    expect(cmds.reg.available("run_fit")).toBe("phoneNotice");
    expect(await cmds.reg.run("run_fit", {})).toMatchObject({ ok: false, error: { code: "unavailable" } });
    expect(cmds.reg.available("agent_send")).toBe("phoneNotice");
    expect(cmds.reg.available("set_overlay")).toBeNull();
  });
});

describe("a fit", () => {
  it("needs data and a phase, and says which", async () => {
    expect(await cmds.reg.run("run_fit")).toMatchObject({ ok: false, error: { code: "unavailable", message: en.whyNoData } });
    file("syn.csv", data);
    await ok("load_data", { file: "syn.csv" });
    expect(await cmds.reg.run("run_fit")).toMatchObject({ ok: false, error: { code: "unavailable", message: en.whyNoPhase } });
  });

  it("recovers the occupancies of the synthetic pattern and keeps the pattern", async () => {
    await openSynthetic();
    const pts = app.store.project.histogram.data.points;
    const r = (await ok("run_fit", {}, "agent")) as unknown as { rwp: number; converged: boolean };
    expect(r.converged).toBe(true);
    expect(r.rwp).toBeLessThan(5);
    const theta = app.fit.result!.occupancy.cages.map((c) => [c.cage, c.theta]);
    expect(theta[0][1]).toBeCloseTo(0.8, 1);
    expect(theta[1][1]).toBeCloseTo(0.95, 1);
    expect(app.store.project.histogram.data.points).toBe(pts);
    expect(app.store.project.last_fit?.rwp).toBe(r.rwp);
    expect(app.fresh).toBe(true);
    expect(app.calculated!.x.length).toBeGreaterThan(100);
    expect((app.store.project.refine ?? []).length).toBeGreaterThan(0);
    const sigmas = (await ok("get_parameters", { filter: "0::a" }) as unknown as { name: string; sigma: number }[]).find((q) => q.name === "0::a");
    expect(sigmas!.sigma).toBeGreaterThan(0);
    await ok("set_parameter", { name: ":0:Scale", value: 2 });
    expect(app.fresh).toBe(false);
  }, 60_000);

  it("keeps the limits and the profile source in the project", async () => {
    await openSynthetic();
    expect(await ok("set_limit", { name: "guest_uiso", max: 0.035 })).toMatchObject({ limits: { guest_uiso: { min: 0, max: 0.035, warn: 0.15 }, size: { max: 9.99 } } });
    await ok("set_limit", { name: "host_shift_max", max: 0.3 });
    expect(app.store.project.limits).toEqual({ guest_uiso: { min: 0, max: 0.035, warn: 0.15 }, host_shift_max: 0.3 });
    expect(await cmds.reg.run("set_limit", { name: "size", min: 20 })).toMatchObject({ ok: false, error: { message: "min 20 must be below max 9.99" } });
    expect(await cmds.reg.run("set_limit", { name: "size" })).toMatchObject({ ok: false });
    for (const bad of [{ name: "host_shift_max", max: -1 }, { name: "host_h_uiso", max: 0 }, { name: "guest_uiso", warn: -0.1 }, { name: "size", min: -1 }, { name: "host_shift_max", max: 0.3, warn: 1 }])
      expect(await cmds.reg.run("set_limit", bad), JSON.stringify(bad)).toMatchObject({ ok: false });
    expect(app.store.project.limits).toEqual({ guest_uiso: { min: 0, max: 0.035, warn: 0.15 }, host_shift_max: 0.3 });
    expect(await cmds.reg.run("set_limit", { name: "nothing", max: 1 })).toMatchObject({ ok: false, error: { code: "invalid_args" } });
    // The engine reads what the page wrote.
    expect(app.engine!.normalize(app.store.toJson()).limits).toMatchObject({ guest_uiso: { max: 0.035 }, host_shift_max: 0.3 });
    await ok("set_limit", { reset: true });
    expect(app.store.project.limits).toBeUndefined();

    await ok("set_profile_source", { source: "sample-derived" });
    expect(app.store.project.histogram.profile_source).toBe("sample-derived");
    expect(app.engine!.normalize(app.store.toJson()).histogram.profile_source).toBe("sample-derived");
    await ok("export_instprm");
    expect(saved).toEqual(["syn_si_ch4_sample-derived.instprm"]);
    expect(wasm.export_instprm(app.store.toJson())).toContain("NOT a calibrated instrument profile");
    await ok("set_profile_source", { source: "instrument" });
    expect(wasm.export_instprm(app.store.toJson())).not.toContain("NOT a calibrated");

    small = true;
    for (const id of ["set_limit", "set_profile_source", "set_recipe", "run_fit"]) expect(cmds.reg.available(id), id).toBe("phoneNotice");
  });

  it("runs a checked routine and shows its status, held blocks and background", async () => {
    await openSynthetic();
    // The profile the pattern was simulated with; the start file's is off on purpose.
    app.store.edit("profile", (p) => void Object.assign(p.histogram.instrument, { U: 3, V: -3, W: 5, X: 0.5, Y: 4 }));
    await ok("set_limit", { name: "guest_uiso", max: 0.035 });
    await ok("set_recipe", { recipe: "structure" });
    const r = (await ok("run_fit", {}, "agent")) as unknown as { status: string; held: { code: string }[]; warnings: string[]; background: { flags: string[] } };
    expect(r.status).toBe("needs_review");
    expect(r.held.map((h) => h.code)).toContain("guest_uiso_max");
    expect(Array.isArray(r.warnings) && Array.isArray(r.background.flags)).toBe(true);
    const guests = app.store.project.phases[0].atoms.filter((a) => a.type === "C");
    expect(Math.max(...guests.map((a) => a.uiso ?? 0))).toBeLessThanOrEqual(0.035);
    expect(app.store.project.histogram.background.coeffs).toHaveLength(36);
    expect(app.calculated!.bkg0).toHaveLength(app.calculated!.x.length);
    expect(app.log.some((l) => l.level === "warn" && l.text.startsWith("Held "))).toBe(true);
    expect(app.fit.events.some((e) => e.kind === "step")).toBe(true);

    const { textOf } = await import("../ui/vdom");
    const { fitView, resultsView } = await import("../views/fit");
    const { inspectView } = await import("../views/inspect");
    const { plotModel } = await import("../views/plot");
    const ctx = { app, reg: cmds.reg };
    const results = textOf(resultsView(ctx));
    for (const text of [en.stReview, en.reHeld, "guest_uiso_max", en.reCheck, en.psInstrument, "U 3, V -3, W 5, X 0.5, Y 4", en.reShowBkg]) expect(results).toContain(text);
    for (const text of [en.recipeIdentify, en.fiQuantifyNote, en.fiStructureNote, en.fiRoutineNote]) expect(textOf(fitView(ctx))).toContain(text);
    app.selected = "project";
    expect(textOf(inspectView(ctx))).toContain(en.inLimits);
    expect(plotModel(app, () => null).series.map((s) => s.id)).toEqual(["obs", "calc", "bkg", "diff"]);
    await ok("show_view", { plot: "background" });
    expect(plotModel(app, () => null).series.map((s) => s.id)).toEqual(["obs", "bkg0", "bkg", "obs_bkg"]);
    small = true;
    expect(textOf(inspectView(ctx))).not.toContain(en.inLimits);
  }, 240_000);

  it("marks the peaks a missing phase leaves", async () => {
    const p = JSON.parse(readFileSync(new URL("../../../fixtures/golden/refine/syn_two_phase/start.json", import.meta.url), "utf8"));
    Object.assign(p.histogram.instrument, { U: 3, V: -3, W: 5, X: 0.5, Y: 4 });
    p.histogram.data.points = wasm.parse_experimental(readFileSync(new URL("../../../fixtures/golden/refine/syn_two_phase/data.csv", import.meta.url), "utf8"));
    file("two.json", JSON.stringify(p));
    await ok("open_project", { file: "two.json" });
    const r = (await ok("run_fit", { recipe: "quantify" }, "agent")) as unknown as { weight_fractions: { phase: string; fraction: number }[]; unexplained: unknown[] };
    expect(r.weight_fractions.map((w) => w.phase)).toEqual(["sI-CH4", "Ih"]);
    expect(r.weight_fractions[0].fraction).toBeCloseTo(0.97, 1);
    expect(r.unexplained).toEqual([]);
    const { plotModel } = await import("../views/plot");
    expect(plotModel(app, () => null).rows.map((x) => x.label)).toEqual(["sI-CH4", "Ih"]);
    app.calculated!.unexplained = [22.8];
    expect(plotModel(app, () => null).rows.map((x) => x.label)).toEqual(["sI-CH4", "Ih", en.plUnexplained]);
  }, 240_000);

  it("varies only the flagged parameters", async () => {
    await openSynthetic();
    const start = structuredClone(app.store.project);
    app.store.edit("no flags", (p) => void (p.refine = []));
    expect(await cmds.reg.run("run_fit", { recipe: "flagged" })).toMatchObject({ ok: false, error: { code: "failed", message: "no parameter is flagged for refinement" } });
    await ok("set_refine", { name: ":0:Back;0", on: true });
    await ok("set_refine", { name: ":0:Back;1", on: true });
    await ok("set_refine", { name: "0::a", on: true });
    expect(flaggedRecipe(app.store.project, 5).hold).toContain(":0:Back;2");
    await ok("run_fit", { recipe: "flagged" });
    const p = app.store.project;
    expect(p.histogram.background.coeffs[0]).not.toBe(start.histogram.background.coeffs[0]);
    expect(p.histogram.background.coeffs[2]).toBe(start.histogram.background.coeffs[2]);
    expect(p.phases[0].cell[0]).not.toBe(start.phases[0].cell[0]);
    expect(p.constraints).toEqual(start.constraints);
    expect(p.refine).toEqual([":0:Back;0", ":0:Back;1", "0::a"]);
    // A parameter with no recipe block (a guest's position) cannot be flagged; size and strain can.
    const guest = [...guestAtoms(p, 0)][0];
    expect(await cmds.reg.run("set_refine", { name: `0::Ax:${guest}`, on: true })).toMatchObject({ ok: false, error: { code: "failed" } });
    await ok("set_refine", { name: "0:0:Size;i", on: true });
    expect(flaggedRecipe(app.store.project, 5).recipe.stages[0].blocks).toContain("size");
  }, 60_000);

  it("runs the staged recipe on a time-of-flight pattern", async () => {
    const p = JSON.parse(tofStart);
    const rows = tofData.trim().split("\n").slice(1).map((l) => l.split(",").map(Number)).filter((r) => r[0] > 6000 && r[0] < 9000);
    p.histogram.data.points = { two_theta: rows.map((r) => r[0]), intensity: rows.map((r) => r[1]), sigma: rows.map((r) => r[2]) };
    p.histogram.limits = [6000, 9000];
    file("tof.json", JSON.stringify(p));
    await ok("open_project", { file: "tof.json" });
    await ok("run_fit");
    expect(app.fit.result!.stages.map((s) => s.stage)).toEqual(expect.arrayContaining(["lattice_scan", "sig-1", "final"]));
    expect(app.fit.result!.gof).toBeLessThan(1.5);
  }, 120_000);

  it("calculates without fitting", async () => {
    await openSynthetic();
    const r = (await ok("calculate")) as unknown as { rwp: number; points: number };
    expect(r.rwp).toBeGreaterThan(5);
    expect(app.calculated!.ticks[0].ticks.length).toBeGreaterThan(20);
  });

  it("starts from a pattern and a reference with its cages and constraints", async () => {
    file("syn.csv", data);
    await ok("load_data", { file: "syn.csv" });
    await ok("add_phase", { structure: "sI-CH4" });
    const p = app.store.project;
    expect(p.cages.map((g) => [g.cage, g.cages_per_cell, g.atoms.length])).toEqual([["SC", 2, 5], ["LC", 6, 5]]);
    expect(p.constraints.length).toBeGreaterThan(8);
    const r = (await ok("run_fit")) as unknown as { rwp: number };
    expect(r.rwp).toBeLessThan(30);
    expect(app.fit.result!.occupancy.cages.map((c) => c.cage)).toEqual(["SC", "LC"]);
    await ok("remove_phase", { phase: 0 });
    expect(app.store.project.constraints).toEqual([]);
    expect(app.store.project.cages).toEqual([]);
  }, 60_000);
});

describe("the tour", () => {
  const actions = () => tourActions(app, (id, args) => ok(id, args));

  it("goes from an empty page to a finished fit with its three actions", async () => {
    const a = actions();
    expect(await a.pattern()).toContain("pure_THF_0026.dat");
    expect(await a.phase()).toContain("THF");
    expect(app.store.project.phases).toHaveLength(1);
    const t0 = performance.now();
    const line = await a.fit();
    console.log(`tour fit (${TOUR_RECIPE}): ${line}, ${((performance.now() - t0) / 1000).toFixed(1)} s`);
    expect(line).toMatch(/Rwp \d+\.\d\d %/);
    expect(app.fit.result!.rwp).toBeLessThan(15);
    expect(app.fit.result!.stages.length).toBeGreaterThan(3);
  }, 120_000);

  it("runs the fit from an empty page, loading what is missing, and adds nothing twice", async () => {
    const a = actions();
    await a.fit();
    expect(app.store.project.phases).toHaveLength(1);
    await a.phase();
    await a.pattern();
    expect(app.store.project.phases).toHaveLength(1);
  }, 120_000);
});

describe("files", () => {
  it("are named by agents, not chosen", async () => {
    expect(await cmds.reg.run("load_data", {}, "agent")).toMatchObject({ ok: false, error: { code: "failed" } });
    expect(await cmds.reg.run("load_data", { file: "none.xy" }, "agent")).toMatchObject({ ok: false, error: { message: expect.stringContaining("none.xy") } });
    expect(await ok("load_data")).toEqual({ loaded: null });
  });

  it("open by what their names end with", async () => {
    file("a.cif", cif);
    await ok("open_file", { file: "a.cif" });
    expect(app.cifs).toHaveLength(1);
    expect(cmds.pattern("cif:0")!.two_theta.length).toBeGreaterThan(100);
    file("a.instprm", cu1);
    await ok("open_file", { file: "a.instprm" });
    expect(app.store.project.histogram.instrument.type).toBe("PXC");
    file("t.instprm", pnt);
    await ok("open_file", { file: "t.instprm" });
    expect(app.store.project.histogram.instrument.tof!.difC).toBeGreaterThan(0);
    file("syn.gpx", bytes("golden/gpx/syn.gpx") as BlobPart);
    await ok("open_file", { file: "syn.gpx" });
    expect(app.store.project.phases).toHaveLength(2);
    file("x.docx", "");
    expect(await cmds.reg.run("open_file", { file: "x.docx" })).toMatchObject({ ok: false, error: { message: expect.stringContaining("x.docx") } });
  });

  it("a detector image is integrated into the project", async () => {
    file("syn.tif", bytes("golden/image/syn.tif") as BlobPart);
    await ok("open_file", { file: "syn.tif" });
    expect(app.images[0].preview).toMatchObject({ width: 512, height: 512 });
    expect(await cmds.reg.run("integrate_image")).toMatchObject({ ok: false, error: { code: "unavailable", message: en.whyNoGeometry } });
    const cases = JSON.parse(readFileSync(new URL("../../../fixtures/golden/image/cases.json", import.meta.url), "utf8"));
    app.images[0].controls = cases.cases.syn_tilt.controls;
    await ok("set_image_controls", { outChannels: 1000 });
    const r = (await ok("integrate_image")) as unknown as { points: number };
    expect(r.points).toBeGreaterThan(500);
    const p = app.store.project.histogram;
    const top = p.data.points!.intensity.indexOf(Math.max(...p.data.points!.intensity));
    expect(p.data.points!.two_theta[top]).toBeCloseTo(9.5, 1);
    expect(p.instrument.lam).toBe(0.65);
    expect(app.store.project.histogram.data.points!.two_theta).toHaveLength(r.points);
  });

  it("samples open", async () => {
    await ok("load_sample", { name: "pure_THF_0026.dat" });
    expect(app.store.project.histogram.data.points!.two_theta.length).toBeGreaterThan(1000);
  });
});

describe("the views", () => {
  const sources = import.meta.glob(["../main.ts", "../views/*.ts", "../ui/*.ts", "../palette.ts", "../agent/*.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;

  it("reach the engine through commands only", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(8);
    const calls = Object.keys(wasm).filter((k) => k !== "default" && typeof (wasm as Record<string, unknown>)[k] === "function");
    for (const [path, text] of Object.entries(sources)) {
      expect(text, path).not.toMatch(/pkg\/clavisxrd/);
      expect(text, path).not.toMatch(/engine\??\.\w+\(/);
      for (const name of calls.filter((k) => k.includes("_"))) expect(text.includes(`${name}(`), `${path} ${name}`).toBe(false);
      for (const m of text.matchAll(/addEventListener\([^\n]*/g)) expect(m[0], path).not.toMatch(/simulate|parseStructure|integrate|\.fit\(/);
    }
  });

  it("show B = 8π²·Uiso beside every Uiso, with its σ", async () => {
    await openSynthetic();
    const { textOf } = await import("../ui/vdom");
    const { paramsView } = await import("../views/fit");
    const { structureView, mdView } = await import("../views/data");
    const ctx = { app, reg: cmds.reg };
    const ph = app.store.project.phases[0];
    const i = ph.atoms.findIndex((a) => a.adp === "I");
    ph.atoms[i].uiso = 0.025;
    app.selected = "phase:0";
    app.filter = `AUiso:${i}`;
    const B = (u: number) => String(Number((8 * Math.PI ** 2 * u).toPrecision(6)));
    expect(textOf(paramsView(ctx))).toContain("B (Å²)");
    expect(textOf(paramsView(ctx))).toContain(B(0.025));
    expect(textOf(structureView(ctx))).toMatch(/Uiso \(Å²\)\s+B \(Å²\)/);
    expect(textOf(structureView(ctx))).toContain(B(0.025).slice(0, 5));
    app.uiso = { table: { rows: [{ site: "SMC", cage: "S", element: "C", uiso: 0.0238, biso: 0, n: 4, replicates: [0.02] }], warnings: [], notes: [] }, cuts: [], runs: [] } as unknown as typeof app.uiso;
    app.trajectories = [{ id: "t1", file: new File([], "run.trr"), topology: null, index: null }] as unknown as typeof app.trajectories;
    expect(textOf(mdView(ctx))).toContain((8 * Math.PI ** 2 * 0.0238).toFixed(3));
    app.filter = "";
    app.uiso = null;
    app.trajectories = [];
  });

  it("name commands that exist, with arguments that fit", async () => {
    await openSynthetic();
    file("a.cif", cif);
    await ok("load_cif", { file: "a.cif" });
    file("syn.tif", bytes("golden/image/syn.tif") as BlobPart);
    await ok("load_image", { file: "syn.tif" });
    const { commandsIn } = await import("../ui/vdom");
    const { validate } = await import("./schema");
    const { treeView } = await import("../views/tree");
    const { inspectView, settingsView } = await import("../views/inspect");
    const { fitView, paramsView, resultsView } = await import("../views/fit");
    const { imageView, logView, mdView, structureView } = await import("../views/data");
    const { agentView } = await import("../views/agent");
    const ctx = { app, reg: cmds.reg };
    const seen = new Set<string>();
    for (const select of ["project", "histogram", "phase:0", "sI-CH4", "cif:0", "image:1", "results"]) {
      app.selected = select;
      for (const view of [treeView, inspectView, settingsView, fitView, paramsView, resultsView, imageView, logView, mdView, structureView, agentView])
        for (const cmd of commandsIn(view(ctx))) {
          const c = cmds.reg.get(cmd.id);
          expect(c, cmd.id).toBeTruthy();
          seen.add(cmd.id);
          if (typeof cmd.args !== "function") expect(validate(c!.args, cmd.args ?? {}), JSON.stringify(cmd)).toEqual([]);
        }
    }
    expect(seen.size).toBeGreaterThan(25);
  });
});
