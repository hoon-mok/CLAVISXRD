// SPDX-License-Identifier: Apache-2.0
// Parameter table, fit panel and results.
import { RECIPE_NAME, RECIPES, ROUTINES, type RecipeKind } from "../app";
import { capped, strongest } from "../correlation";
import type { Checked, StageCheck } from "../engine";
import { t, type Key } from "../i18n";
import { hasPseudo, parameters, sigmas, type Param } from "../params";
import { points } from "../project";
import { h, type Child, type VNode } from "../ui/vdom";
import { block, bOf, btn, empty, facts, field, fmt, num, number, pm, row, select, span, stageLine, stageNumber, table, type Ctx } from "./common";

/** Rows of the parameter table that are drawn at once. */
const MAX_ROWS = 400;

export function paramsView(c: Ctx): VNode {
  const p = c.app.store.project;
  if (!points(p) && !p.phases.length) return empty(t("paEmpty"));
  const flags = new Set(p.refine ?? []);
  const sigma = sigmas(p);
  const tied = new Map<string, number>();
  for (const x of p.constraints) for (const v of x.vars) tied.set(v, (tied.get(v) ?? 0) + 1);
  const words = c.app.filter.toLowerCase().split(/\s+/).filter(Boolean);
  const all = parameters(p).filter((q) => words.every((w) => `${q.name} ${q.label}`.toLowerCase().includes(w)));
  const shown = all.slice(0, MAX_ROWS);
  const line = (q: Param): VNode => {
    const n = tied.get(q.name) ?? 0;
    const name = q.phase < 0 ? q.label : `${p.phases[q.phase].name} ${q.label}`;
    return h(
      "tr",
      { key: q.name },
      h("td", null, h("input", { type: "checkbox", checked: flags.has(q.name), disabled: !q.block, title: q.block ? null : t("paHand"), "aria-label": t("paRefineOf", { name }), cmd: { id: "set_refine", args: (on: boolean) => ({ name: q.name, on }) } })),
      h("th", { scope: "row" }, q.label, h("small", null, q.name), n > 0 && h("span", { class: "xrd-tied", title: t("paTied", { n }) }, `⛓ ${n}`)),
      num(number(q.value, { id: "set_parameter", args: (value: number) => ({ name: q.name, value }) }, { "aria-label": t("paValueOf", { name }) })),
      num(fmt(sigma.get(q.name) ?? null, 2)),
      num(q.group !== "adp" ? "" : sigma.get(q.name) ? pm(bOf(q.value)!, bOf(sigma.get(q.name))) : fmt(bOf(q.value), 6)),
    );
  };
  const groups = [...new Set(shown.map((q) => q.phase))];
  return h(
    "div",
    { key: "params" },
    h("div", { class: "xrd-filter" }, field(t("paFilter"), h("input", { class: "ui-input", type: "search", value: c.app.filter, cmd: { id: "show_view", args: (filter: string) => ({ filter }) } }))),
    groups.map((g) => table(g < 0 ? t("paHistogram") : p.phases[g].name, [t("paRefine"), t("paName"), t("paValue"), t("paSigma"), t("stB")], shown.filter((q) => q.phase === g).map(line))),
    all.length > shown.length && h("p", { class: "ui-meta" }, t("paMore", { n: all.length - shown.length })),
  );
}

const STEP_NAME: Record<string, Key> = { lebail: "step_lebail", scales: "step_scales", structure: "step_structure", loop: "step_loop", standard: "step_standard" };

/** Whether a stage of a checked routine was kept, and whether it settled. */
function stageState(s: { converged: boolean; check?: StageCheck }): string {
  if (!s.check) return t(s.converged ? "reConverged" : "reNotConverged");
  return t(!s.check.accepted ? "reUndone" : s.check.strict ? "reSettled" : "reKept");
}

export function fitView(c: Ctx): VNode {
  const { app } = c;
  const why = c.reg.available("run_fit");
  const last = app.fit.events[app.fit.events.length - 1];
  const stages = app.fit.events.flatMap((e) => (e.kind === "stage" ? [e] : []));
  const hist = app.store.project.histogram;
  const cycles = app.fit.events.flatMap((e) => (e.kind === "cycle" ? [e.rwp] : []));
  const step = app.fit.events.filter((e) => e.kind === "step").pop();
  const routine = ROUTINES.includes(app.recipe);
  const note: Record<RecipeKind, string> = {
    hydrate_default: t("fiHydrateNote"),
    flagged: t("fiFlaggedNote", { n: app.store.project.refine?.length ?? 0 }),
    identify: t("fiIdentifyNote"),
    quantify: t("fiQuantifyNote"),
    structure: t("fiStructureNote"),
    irf: t("fiIrfNote"),
  };
  return h(
    "div",
    { key: "fit" },
    block(
      t("fiRecipe"),
      h(
        "fieldset",
        { class: "xrd-set-row" },
        h("legend", { class: "ui-field__label" }, t("fiRecipe")),
        h(
          "div",
          { class: "xrd-choices" },
          RECIPES.map((r) =>
            h("label", { class: "xrd-choice" }, h("input", { type: "radio", name: "recipe", value: r, checked: app.recipe === r, cmd: { id: "set_recipe", args: { recipe: r } } }), h("span", null, h("strong", null, t(RECIPE_NAME[r])), h("small", null, note[r]))),
          ),
        ),
      ),
      app.recipe === "structure" &&
        h(
          "label",
          { class: "xrd-switch" },
          h("span", { class: "xrd-switch__text" }, h("span", null, t("fiOrient")), h("small", { class: "ui-meta" }, t("fiOrientHint"))),
          h("input", { type: "checkbox", role: "switch", checked: app.refineOrientation, cmd: { id: "set_refine_orientation", args: (on: boolean) => ({ on }) } }),
        ),
      app.recipe === "structure" &&
        h(
          "label",
          { class: "xrd-switch" },
          h("span", { class: "xrd-switch__text" }, h("span", null, t("fiBackground")), h("small", { class: "ui-meta" }, t("fiBackgroundHint"))),
          h("input", { type: "checkbox", role: "switch", checked: app.refineBackground, cmd: { id: "set_refine_background", args: (on: boolean) => ({ on }) } }),
        ),
      app.recipe === "structure" &&
        h(
          "label",
          { class: "xrd-switch" },
          h("span", { class: "xrd-switch__text" }, h("span", null, t("fiFullCage")), h("small", { class: "ui-meta" }, t("fiFullCageHint"))),
          h("input", { type: "checkbox", role: "switch", checked: app.fullCageAtOne, cmd: { id: "set_full_cage_at_one", args: (on: boolean) => ({ on }) } }),
        ),
      app.recipe === "structure" &&
        h(
          "label",
          { class: "xrd-switch" },
          h("span", { class: "xrd-switch__text" }, h("span", null, t("fiHoldUiso")), h("small", { class: "ui-meta" }, t("fiHoldUisoHint"))),
          h("input", { type: "checkbox", role: "switch", checked: app.holdGuestUiso, cmd: { id: "set_hold_guest_uiso", args: (on: boolean) => ({ on }) } }),
        ),
      app.recipe === "irf" &&
        app.store.project.phases.length > 0 &&
        field(t("fiStandard"), select(String(Math.min(app.standard, app.store.project.phases.length - 1)), app.store.project.phases.map((ph, i) => [String(i), ph.name]), { id: "set_recipe", args: (v: string) => ({ standard: Number(v) }) }), t("fiStandardHint")),
      routine ? h("p", { class: "ui-meta" }, t("fiRoutineNote")) : field(t("fiCycles"), number(app.maxCycles, { id: "set_recipe", args: (v: number) => ({ max_cycles: v }) }, { min: 1, max: 100, step: 1 })),
      h("div", { class: "xrd-row" }, btn(c, "run_fit", {}, t("runFit"), "ui-btn--primary"), btn(c, "stop_fit", {}, t("stopFit")), btn(c, "calculate", {}, t("fiCalc"))),
      why && !app.fit.running && h("p", { class: "ui-callout", role: "status" }, t(why)),
      app.fit.error && h("p", { class: "ui-callout ui-callout--negative", role: "alert" }, t("logFitFail", { err: app.fit.error })),
    ),
    block(
      t("fiProgress"),
      app.fit.running && step && h("p", { class: "ui-meta", role: "status" }, t("fiStep", { index: step.index, of: step.of, name: STEP_NAME[step.name] ? t(STEP_NAME[step.name]) : step.name }), step.eta_ms ? ` · ${t("fiEta", { time: span(step.eta_ms) })}` : ""),
      app.fit.running && last
        ? h("p", { role: "status", class: "xrd-busy" }, last.kind === "cycle" ? `${t("fiRunning", { stage: last.stage, cycle: last.cycle })}, Rwp ${last.rwp.toFixed(3)} %` : last.kind === "scan" ? t("fiScan", { phase: last.phase, factor: last.factor.toFixed(4) }) : last.kind === "stage" ? stageLine(last) : "")
        : !app.fit.events.length && h("p", { class: "ui-meta" }, t("fiIdle")),
      app.fit.running && stages.length > 0 && last?.kind !== "stage" && h("p", { class: "ui-meta" }, stageLine(stages[stages.length - 1])),
      spark(cycles),
      stages.length > 0 && table(t("fiStage"), [t("fiStage"), `${t("reRwp")} (%)`, t("reCycles"), t("reState")], stages.map((s) => row(s.stage, num(stageNumber(s.rwp)), num(s.cycles), stageState(s)))),
    ),
    app.widths &&
      hist.profile_source === "standard" &&
      block(
        t("fiProfile"),
        h("p", { class: "ui-callout ui-callout--positive", role: "status" }, hist.calibration ?? t("psStandard")),
        facts((["Zero", "U", "V", "W", "X", "Y"] as const).map((k) => [k, fmt(hist.instrument[k] as number, 5)])),
        widthCurve(app.widths),
        h("div", { class: "xrd-row" }, btn(c, "export_instprm", {}, t("fiSaveInstprm"), "ui-btn--primary")),
      ),
  );
}

/** FWHM of the instrument profile over the fitted range. */
function widthCurve(w: [number, number][]): Child {
  if (w.length < 2) return null;
  const [x0, x1] = [w[0][0], w[w.length - 1][0]];
  const top = Math.max(...w.map((p) => p[1])) * 1.08;
  const X = (v: number) => 48 + ((v - x0) / (x1 - x0)) * 300;
  const Y = (v: number) => 140 - (v / top) * 116;
  const marks = [x0, (x0 + x1) / 2, x1];
  return h(
    "svg",
    { class: "xrd-chart xrd-chart--side", viewBox: "0 0 360 172", role: "img", "aria-label": t("fiWidthAria", { from: w[0][1].toFixed(4), at: x0.toFixed(1), to: w[w.length - 1][1].toFixed(4), end: x1.toFixed(1) }) },
    h("line", { x1: 48, x2: 348, y1: 140, y2: 140, class: "axis" }),
    h("line", { x1: 48, x2: 48, y1: 24, y2: 140, class: "axis" }),
    [top / 1.08, 0].map((v, k) => h("text", { x: 42, y: Y(v) + 4, "text-anchor": "end", key: `y${k}` }, v.toFixed(3))),
    marks.map((v, k) => h("text", { x: X(v), y: 160, "text-anchor": k === 0 ? "start" : k === 2 ? "end" : "middle", key: `x${k}` }, `${v.toFixed(0)}°`)),
    h("text", { x: 348, y: 12, "text-anchor": "end" }, t("fiWidthAxis")),
    h("polyline", { class: "line", points: w.map(([x, y]) => `${X(x).toFixed(1)},${Y(y).toFixed(1)}`).join(" ") }),
  );
}

/** Rwp of every cycle on a log scale. */
function spark(y: number[]): Child {
  if (y.length < 2) return null;
  const lo = Math.log(Math.min(...y));
  const hi = Math.log(Math.max(...y));
  const at = (v: number, i: number) => `${((i / (y.length - 1)) * 300).toFixed(1)},${(52 - ((Math.log(v) - lo) / (hi - lo || 1)) * 46).toFixed(1)}`;
  return h("svg", { class: "xrd-spark", viewBox: "0 0 300 56", role: "img", "aria-label": `Rwp ${y[0].toFixed(2)} → ${y[y.length - 1].toFixed(2)} %` }, h("polyline", { points: y.map(at).join(" ") }));
}

export function resultsView(c: Ctx): VNode {
  const { app } = c;
  const r = app.fit.result;
  const last = app.store.project.last_fit;
  if (!r) {
    if (!last) return app.fit.running ? empty(t("fiProgress")) : empty(t("reEmpty"), h("div", { class: "xrd-row" }, btn(c, "run_fit", {}, t("runFit"), "ui-btn--primary")));
    return h("div", { key: "results" }, block(t("reFile"), readouts([[t("reRwp"), `${last.rwp.toFixed(3)} %`], ...(last.gof ? [[t("reGof"), last.gof.toFixed(3)] as [string, string]] : []), [t("reState"), last.converged ? t("reConverged") : t("reNotConverged")]])));
  }
  const k = r.checked;
  const above = [...r.occupancy.cages.map((x) => ({ ...x, cage: x.guest ? `${x.cage} · ${x.guest}` : x.cage })), ...(r.occupancy.sums ?? []).map((x) => ({ ...x, cage: `${x.cage} · ${x.guests.join(" + ")}` }))]
    .filter((x) => x.above_one)
    .map((x) => t("reAboveOne", { phase: x.phase, cage: x.cage, theta: pm(x.theta, x.sigma) }));
  const warnings = [...new Set([...r.warnings, ...r.occupancy.warnings, ...(k?.warnings ?? [])])];
  /** A value of a phase whose atoms the routine left as they were is no result. */
  const of = (phase: string, value: number, sigma: number | null) => (k?.minor_structure.includes(phase) ? t("reNotRefined", { value: fmt(value, 5) }) : pm(value, sigma));
  return h(
    "div",
    { key: "results", class: "xrd-results" },
    h(
      "div",
      { class: "xrd-results__top" },
      k && h("p", { class: `ui-callout ${k.status === "stable_candidate" ? "ui-callout--positive" : "ui-callout--warning"}`, role: "status", title: t("reStatusHelp") }, t(k.status === "stable_candidate" ? "stStable" : "stReview")),
      k && h("p", { class: "ui-meta" }, t("reStatusHelp")),
      factors([
        [t("reRwp"), `${r.rwp.toFixed(3)} %`, "defRwp"],
        [t("reRp"), `${r.rp.toFixed(3)} %`, "defRp"],
        [t("reRexp"), r.r_exp > 0 ? `${r.r_exp.toFixed(3)} %` : "–", "defRexp"],
        [t("reChi2"), Number.isFinite(r.chi2) ? r.chi2.toFixed(3) : "–", "defChi2"],
        [t("reGof"), r.gof.toFixed(3), "defGof"],
      ]),
      readouts([
        ...(k ? [[t("reStatus"), t(k.status === "stable_candidate" ? "stStableShort" : "stReviewShort")] as [string, string]] : []),
        ...r.occupancy.cages.map((x) => [`${t("reTheta")} ${x.guest ? `${x.guest} ` : ""}${x.cage}`, of(x.phase, x.theta, x.sigma)] as [string, string]),
        ...r.occupancy.hydration.map((x) => [t("reHydration"), of(x.phase, x.number, x.sigma)] as [string, string]),
        [t("reState"), r.cancelled ? t("reStopped") : r.converged ? t("reConverged") : t("reNotConverged")],
      ]),
      above.map((text) => h("p", { class: "ui-callout ui-callout--warning", role: "status" }, text)),
      !app.fresh && h("p", { class: "ui-meta" }, t("reStale")),
    ),
    h(
      "div",
      { class: "xrd-results__grid" },
      k &&
        k.held.length > 0 &&
        h("div", { key: "held" }, table(t("reHeld"), [t("fiStage"), t("reBlocks"), t("reGate"), t("reReason")], k.held.map((x) => row(x.stage, x.blocks.join(" "), h("code", null, x.code), x.reason))), h("p", { class: "ui-meta" }, t("reHeldHelp"))),
      k && k.unexplained.length > 0 && table(t("reUnexplained"), ["2θ (°)", t("reResidual")], k.unexplained.map((u) => row(num(u.two_theta.toFixed(3)), num(u.weighted_residual.toFixed(1))))),
      k && checkBlock(c, k),
      table(t("fiStage"), [t("fiStage"), `${t("reRwp")} (%)`, t("reGof"), t("reCycles"), t("reState")], r.stages.map((s) => row(s.stage, num(stageNumber(s.rwp)), num(stageNumber(s.gof)), num(s.cycles), stageState(s)))),
      r.occupancy.cages.length > 0 &&
        table(t("reOccupancy"), [t("rePhase"), t("inCage"), t("reTheta"), t("rePopulation")], [
          ...r.occupancy.cages.map((x) => row(x.phase, x.guest ? `${x.cage} · ${x.guest}` : x.cage, num(of(x.phase, x.theta, x.sigma)), num(`${fmt(x.population, 4)} / ${x.cages_per_cell}`))),
          ...(r.occupancy.sums ?? []).map((x) => row(x.phase, `${x.cage} · ${x.guests.join(" + ")}`, num(of(x.phase, x.theta, x.sigma)), "")),
        ]),
      app.baseline &&
        hasPseudo(app.store.project) &&
        table(t("reCompare"), ["", t("reFull"), t("rePseudo")], [
          row(`${t("reRwp")} (%)`, num(app.baseline.rwp.toFixed(3)), num(r.rwp.toFixed(3))),
          ...r.occupancy.cages.flatMap((x) => {
            const b = app.baseline!.cages.find((y) => y.phase === x.phase && y.cage === x.cage);
            return b ? [row(`${t("reTheta")} ${x.cage}`, num(pm(b.theta, b.sigma)), num(pm(x.theta, x.sigma)))] : [];
          }),
        ]),
      r.occupancy.hydration.length > 0 &&
        table(t("reHydration"), [t("rePhase"), t("reHydration"), t("reWater")], r.occupancy.hydration.map((x) => row(x.phase, num(of(x.phase, x.number, x.sigma)), num(`${fmt(x.waters_per_cell, 4)} / ${fmt(x.guests_per_cell, 4)}`)))),
      r.weight_fractions.length > 1 && table(t("reFractions"), [t("rePhase"), t("reFraction")], r.weight_fractions.map((x) => row(x.phase, num(pm(x.fraction, x.sigma))))),
      warnings.length > 0 && block(t("inWarnings"), h("ul", { class: "xrd-list" }, warnings.map((w) => h("li", null, w)))),
    ),
  );
}

/** How a checked routine treated the profile and the background, and how its loop ended. */
function checkBlock(c: Ctx, k: Checked): VNode {
  const d = k.background.diagnostics;
  const end = ({ stable: "loop_stable", plateau: "loop_plateau", limit: "loop_limit" } as Record<string, Key>)[k.loop_end];
  return block(
    t("reCheck"),
    facts([
      [t("reProfile"), t(k.profile_source === "sample-derived" ? "psSample" : k.profile_source === "standard" ? "psStandard" : "psInstrument")],
      [t("reHeldAt"), k.fixed.map(([name, v]) => `${name} ${fmt(v, 4)}`).join(", ")],
      ...(k.loops ? [[t("reLoops"), end ? `${k.loops}: ${t(end)}` : String(k.loops)] as [string, Child]] : []),
      [t("reBackground"), d.flags.length ? d.flags.join("; ") : t("reBkgPassed")],
      [t("reOver"), `${(100 * d.over_subtraction).toFixed(1)} %`],
      [t("reUnder"), fmt(d.under_subtraction, 3)],
    ]),
    k.notes.length > 0 && h("ul", { class: "xrd-list", "aria-label": t("reNotes") }, k.notes.map((n) => h("li", null, n))),
    h("div", { class: "xrd-row" }, btn(c, "show_view", { view: "plot", plot: "background" }, t("reShowBkg"))),
  );
}

/** The agreement factors in one row; each shows its definition under the pointer or with the focus. */
function factors(rows: [string, string, Key][]): VNode {
  return h(
    "dl",
    { class: "xrd-readouts xrd-factors", id: "factors" },
    rows.map(([k, v, def]) => h("div", { tabindex: "0", title: t(def) }, h("dt", null, k), h("dd", null, v), h("dd", { class: "xrd-factors__def" }, t(def)))),
  );
}

/** How the values of the last stage correlate: the matrix, and its strongest pairs as a table. */
export function covarianceView(c: Ctx): VNode {
  const r = c.app.fit.result;
  if (!r) return empty(t("coEmpty"));
  const n = r.correlation.names.length;
  if (n < 2) return h("div", { key: "covariance" }, empty(t("coOne")));
  // The pairs are taken from every value; the drawn matrix holds the first 60.
  const pairs = strongest(r.correlation);
  const m = capped(r.correlation);
  const shade = (v: number) => `${v < 0 ? "n" : "p"}${Math.min(4, Math.floor(Math.abs(v) * 5))}`;
  const value = (i: number) => pm(m.values[i], m.sigma[i]);
  return h(
    "div",
    { key: "covariance", class: "xrd-cov" },
    block(
      t("coTitle"),
      h("p", { class: "ui-meta" }, t("coNote", { n }), m.total > n ? ` ${t("coCut", { n, total: m.total })}` : ""),
      m.left ? h("p", { class: "ui-meta", id: "covariance-cut" }, t("coDrawn", { n: m.names.length, left: m.left })) : null,
      h("div", { class: "xrd-row" }, btn(c, "export_covariance", {}, t("coSave"))),
      h(
        "div",
        { class: "ui-table-wrap xrd-cov__scroll", tabindex: "0", role: "region", "aria-label": t("coTitle") },
        h(
          "table",
          { class: "xrd-cov__matrix", id: "covariance-matrix" },
          h("thead", null, h("tr", null, h("th", null, ""), h("th", null, ""), m.names.map((name, j) => h("th", { scope: "col", title: name }, String(j + 1))))),
          h(
            "tbody",
            null,
            m.names.map((name, i) =>
              h(
                "tr",
                { key: name },
                h("th", { scope: "row" }, `${i + 1} ${name}`),
                h("td", { class: "is-num" }, value(i)),
                m.matrix[i].map((v, j) => h("td", { class: "xrd-cov__cell", "data-s": i === j ? "d" : shade(v), title: t("coCell", { a: name, va: value(i), b: m.names[j], vb: value(j), r: v.toFixed(3) }) }, i === j ? "1" : v.toFixed(2))),
              ),
            ),
          ),
        ),
      ),
    ),
    pairs.length ? table(t("coStrong"), [t("coPairA"), t("coPairB"), t("coR")], pairs.map((p) => row(p.a, p.b, num(p.r.toFixed(3))))) : block(t("coStrong"), h("p", { class: "ui-meta" }, t("coNone"))),
  );
}

export function readouts(rows: [string, string][]): VNode {
  return h("dl", { class: "xrd-readouts" }, rows.map(([k, v]) => h("div", null, h("dt", null, k), h("dd", null, v))));
}
