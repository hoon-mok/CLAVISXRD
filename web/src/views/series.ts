// SPDX-License-Identifier: Apache-2.0
// The series tab: the patterns, their rows as they finish, and one quantity over time.
import type { SeriesRun } from "../app";
import type { SeriesRow } from "../engine";
import { t } from "../i18n";
import { h, type Child, type VNode } from "../ui/vdom";
import { parseTimes, quantities, valueOf, type Quantity } from "../workflow";
import { block, btn, empty, field, fmt, num, select, stageLine, table, type Ctx } from "./common";

function quantityName(q: Quantity): string {
  if (q.kind === "rwp") return `${t("reRwp")} (%)`;
  if (q.kind === "gof") return t("reGof");
  if (q.kind === "fraction") return `${t("reFraction")}: ${q.of}`;
  if (q.kind === "theta") return `${t("reTheta")}: ${q.of.replace(/\/$/, "").split("/").join(" · ")}`;
  return `${q.kind} (Å): ${q.of}`;
}

function status(s: SeriesRun, i: number, r: SeriesRow | null): Child {
  if (!r) return s.running && s.frame === i ? h("span", { class: "ui-tag ui-tag--info" }, t("seRunning")) : t("seQueued");
  if (r.status === "failed") return [h("span", { class: "ui-tag ui-tag--negative" }, t("seFailed")), ` ${r.message ?? ""}`];
  return [
    h("span", { class: `ui-tag ${r.status === "stable_candidate" ? "ui-tag--positive" : "ui-tag--warning"}` }, t(r.status === "stable_candidate" ? "stStableShort" : "stReviewShort")),
    r.profile_source === "sample-derived" && [" ", h("span", { class: "ui-tag ui-tag--info" }, t("seWidthsSample"))],
  ];
}

export function seriesView(c: Ctx): VNode {
  const { app } = c;
  const s = app.series;
  if (!s.patterns.length) return empty(t("seEmpty"), h("div", { class: "xrd-row" }, btn(c, "series_add", {}, t("seAdd"), "ui-btn--primary")));
  const done = s.rows.filter(Boolean).length;
  const why = c.reg.available("series_run");
  const list = quantities(s.rows);
  const timed = s.patterns.every((p) => typeof p.time === "number");
  return h(
    "div",
    { key: "series", class: "xrd-series" },
    block(
      t("seTitle"),
      h(
        "form",
        { class: "xrd-form xrd-form--row", cmd: { id: "series_run", args: (f: Record<string, string>) => ({ routine: f.routine, carry: f.carry }) } },
        field(t("seRoutine"), h("select", { class: "ui-select", name: "routine", disabled: !!s.running }, (["quantify", "structure"] as const).map((r) => h("option", { value: r, selected: s.routine === r }, t(r === "quantify" ? "recipeQuantify" : "recipeStructure"))))),
        field(t("seCarry"), h("select", { class: "ui-select", name: "carry", disabled: !!s.running }, (["template", "previous"] as const).map((k) => h("option", { value: k, selected: s.carry === k }, t(k === "template" ? "seCarryTemplate" : "seCarryPrevious"))))),
        h("button", { class: "ui-btn ui-btn--sm ui-btn--primary", type: "submit", disabled: !!why, title: why ? t(why) : null }, t(done > 0 && done < s.patterns.length && s.state ? "seResume" : "seRun")),
        btn(c, "series_stop", {}, t("seStop")),
        btn(c, "series_add", {}, t("seAdd")),
        btn(c, "series_csv", {}, t("seCsv")),
        btn(c, "series_add", { clear: true }, t("seClear"), "ui-btn--quiet"),
      ),
      s.running && h("p", { role: "status", class: "xrd-busy" }, t("sePattern", { index: (s.frame ?? done) + 1, of: s.patterns.length }), s.stage ? ` · ${stageLine(s.stage)}` : ""),
      why && !s.running && h("p", { class: "ui-callout", role: "status" }, t(why)),
      s.error && h("p", { class: "ui-callout ui-callout--negative", role: "alert" }, t("logSeriesFail", { err: s.error })),
      s.skipped.length > 0 && h("div", { class: "ui-callout ui-callout--warning", role: "status" }, h("p", {}, t("seSkipped")), h("ul", {}, s.skipped.map((line) => h("li", {}, line)))),
    ),
    table(
      t("seRows"),
      ["#", t("sePatternName"), t("seTime"), t("reState"), `${t("reRwp")} (%)`, t("reGof"), t("seHeld"), t("seSeconds"), ""],
      s.patterns.map((p, i) => {
        const r = s.rows[i] ?? null;
        const shown = s.shown === i;
        return h(
          "tr",
          { key: p.name, "aria-current": shown ? "true" : null },
          num(i + 1),
          h("th", { scope: "row" }, p.name),
          num(fmt(p.time ?? null, 6)),
          h("td", null, status(s, i, r)),
          num(r?.rwp == null ? "" : r.rwp.toFixed(3)),
          num(r?.gof == null ? "" : r.gof.toFixed(3)),
          num(r && r.status !== "failed" ? r.held : ""),
          num(r?.seconds == null ? "" : r.seconds.toFixed(1)),
          h("td", null, s.results.has(i) && btn(c, "series_show", { index: shown ? -1 : i }, t(shown ? "seShowOwn" : "seShow"), shown ? "ui-btn--primary" : "", { "aria-label": `${t(shown ? "seShowOwn" : "seShow")}: ${p.name}`, "aria-pressed": String(shown) })),
        );
      }),
    ),
    s.rows.some((r) => r?.profile_source === "sample-derived") && h("p", { class: "ui-callout", role: "status" }, t("seWidthsNote")),
    list.length > 0 &&
      block(
        t("seChart"),
        field(t("seQuantity"), select(list.some((q) => q.key === s.quantity) ? s.quantity : list[0].key, list.map((q) => [q.key, quantityName(q)]), { id: "series_show", args: (quantity: string) => ({ quantity }) })),
        chart(s, list.find((q) => q.key === s.quantity) ?? list[0], timed),
      ),
    done > 0 && done === s.rows.filter((r) => r?.status === "failed").length && h("p", { class: "ui-meta" }, t("seAllFailed")),
    !s.running &&
      block(
        t("seTimes"),
        h(
          "form",
          { class: "xrd-form xrd-form--row", "data-reset": true, cmd: { id: "series_add", args: (f: Record<string, string>) => ({ times: parseTimes(f.times) }) } },
          field(t("seTimesHint", { n: s.patterns.length }), h("textarea", { class: "ui-input ui-textarea xrd-times", name: "times", rows: 2, required: true, spellcheck: "false", placeholder: "0 30 60 90" })),
          h("button", { class: "ui-btn ui-btn--sm", type: "submit", disabled: !!c.reg.available("series_add") }, t("seTimesSet")),
        ),
      ),
    h("p", { class: "ui-meta" }, t("seNote")),
  );
}

/** One quantity of the finished rows against time, or against the pattern number when a time is missing. */
function chart(s: SeriesRun, q: Quantity, timed: boolean): Child {
  const pts = s.patterns.flatMap((p, i) => {
    const y = valueOf(s.rows[i] ?? null, q.key);
    return y === null ? [] : [{ x: timed ? p.time! : i + 1, y, name: p.name }];
  });
  if (!pts.length) return h("p", { class: "ui-meta" }, t("seChartNone"));
  const xs = s.patterns.map((p, i) => (timed ? p.time! : i + 1));
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
  const [lo, hi] = [Math.min(...pts.map((p) => p.y)), Math.max(...pts.map((p) => p.y))];
  const pad = (hi - lo || Math.abs(hi) || 1) * 0.08;
  const [y0, y1] = [lo - pad, hi + pad];
  const X = (v: number) => 64 + ((v - x0) / (x1 - x0 || 1)) * 520;
  const Y = (v: number) => 150 - ((v - y0) / (y1 - y0)) * 132;
  const marks = x1 === x0 ? [x0] : [x0, (x0 + x1) / 2, x1];
  return h(
    "svg",
    { class: "xrd-chart", viewBox: "0 0 600 184", role: "img", "aria-label": t("seChartAria", { name: quantityName(q), n: pts.length, from: fmt(pts[0].y, 5), to: fmt(pts[pts.length - 1].y, 5) }) },
    h("line", { x1: 64, x2: 584, y1: 150, y2: 150, class: "axis" }),
    h("line", { x1: 64, x2: 64, y1: 18, y2: 150, class: "axis" }),
    [hi, lo].map((v, k) => h("text", { x: 58, y: Y(v) + 4, "text-anchor": "end", key: `y${k}` }, fmt(v, 5))),
    marks.map((v, k) => h("text", { x: X(v), y: 170, "text-anchor": k === 0 ? "start" : k === marks.length - 1 ? "end" : "middle", key: `x${k}` }, fmt(v, 5))),
    h("text", { x: 584, y: 12, "text-anchor": "end" }, timed ? t("seTime") : t("seNumber")),
    pts.length > 1 && h("polyline", { class: "line", points: pts.map((p) => `${X(p.x).toFixed(1)},${Y(p.y).toFixed(1)}`).join(" ") }),
    pts.map((p) => h("circle", { class: "dot", cx: X(p.x).toFixed(1), cy: Y(p.y).toFixed(1), r: 3.5, key: p.name }, h("title", null, `${p.name}: ${fmt(p.y, 6)}`))),
  );
}
