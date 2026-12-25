// SPDX-License-Identifier: Apache-2.0
// What the views share. A view reads the app and offers commands; it never calls the engine.
import type { App } from "../app";
import type { Args, Registry } from "../commands/registry";
import { t, type Key } from "../i18n";
import { ICONS, type IconName } from "../icons/icons";
import { h, type Child, type Cmd, type Props, type VNode } from "../ui/vdom";

/** A Lucide icon, drawn in the text colour; the control around it carries the name. */
export function icon(name: IconName, size = 16): VNode {
  return h(
    "svg",
    { class: "xrd-icon", viewBox: "0 0 24 24", width: size, height: size, "aria-hidden": "true", focusable: "false", fill: "none", stroke: "currentColor", "stroke-width": 1.75, "stroke-linecap": "round", "stroke-linejoin": "round" },
    ICONS[name].map(([tag, attrs]) => h(tag, { ...attrs })),
  );
}

/** An icon before a label, the label in its own span so a narrow ribbon can hide it. */
export function withIcon(name: IconName, label: string): Child[] {
  return [icon(name), h("span", { class: "xrd-btn__label" }, label)];
}

export interface Ctx {
  app: App;
  reg: Registry<App>;
}

/** Short decimal text of a value. */
export function fmt(v: number | null | undefined, digits = 6): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "";
  const a = Math.abs(v);
  return a !== 0 && (a < 1e-4 || a >= 1e7) ? v.toExponential(Math.max(0, digits - 3)) : String(Number(v.toPrecision(digits)));
}

/** B = 8π²·U, the same displacement in the unit many papers report. */
export const bOf = (u: number | null | undefined): number | null => (u === null || u === undefined ? null : 8 * Math.PI ** 2 * u);

/** `0.801 ± 0.004`, with two digits of σ. */
export function pm(v: number, sigma: number | null | undefined): string {
  if (sigma === null || sigma === undefined || !(sigma > 0)) return fmt(v, 5);
  const places = Math.min(8, Math.max(0, 1 - Math.floor(Math.log10(sigma))));
  return `${v.toFixed(places)} ± ${sigma.toFixed(places)}`;
}

/** `40 s` or `3 min`. */
export function span(ms: number): string {
  const s = Math.round(ms / 1000);
  return s < 90 ? `${Math.max(s, 1)} s` : `${Math.round(s / 60)} min`;
}

/** An Rwp or GOF of a stage; a stage that was undone has none, and gets a dash. */
export const stageNumber = (v: number | null): string => (Number.isFinite(v) ? v!.toFixed(3) : "–");

/** A finished stage with the worker's clock: which of how many, its Rwp and GOF, the time so far and the time left. */
export function stageLine(e: { stage: string; rwp: number; gof: number; index?: number; of?: number; elapsed_s?: number; eta_s?: number }): string {
  const parts = [
    e.index === undefined ? e.stage : e.of === undefined ? t("fiStageAt", { index: e.index, stage: e.stage }) : t("fiStageOf", { index: e.index, of: e.of, stage: e.stage }),
    ...(Number.isFinite(e.rwp) ? [`Rwp ${e.rwp.toFixed(3)} %`, `GOF ${e.gof.toFixed(2)}`] : [t("reUndone")]),
  ];
  if (e.elapsed_s !== undefined) parts.push(span(e.elapsed_s * 1000));
  if (e.eta_s !== undefined) parts.push(t("fiEta", { time: span(e.eta_s * 1000) }));
  return parts.join(" · ");
}

/** A button of a command; disabled with the reason while the command cannot run. */
const reasons = new Map<string, string>();
const reasonIds = new Map<string, string>();

/** The text a disabled control points to with `aria-describedby`. */
export function reasonOf(id: string): string | undefined {
  return reasons.get(id);
}

/**
 * The id of an element that holds `text`, the reason a control is disabled. The element lives in
 * the hidden `#whys`, which `aria-describedby` still reads: a tooltip alone never reaches a screen
 * reader or a touch screen.
 */
export function describe(text: string): string {
  let id = reasonIds.get(text);
  if (!id) {
    id = `why-${reasonIds.size + 1}`;
    reasonIds.set(text, id);
    reasons.set(id, text);
  }
  if (typeof document !== "undefined" && !document.getElementById(id)) {
    const line = document.createElement("span");
    line.id = id;
    line.textContent = text;
    document.getElementById("whys")?.append(line);
  }
  return id;
}

export function btn(c: Ctx, id: string, args: Cmd["args"] = {}, label?: Child, cls = "", props: Props = {}): VNode {
  const why = c.reg.available(id);
  return h("button", { class: `ui-btn ui-btn--sm ${cls}`.trim(), cmd: { id, args }, disabled: !!why, title: why ? t(why) : null, "aria-describedby": why ? describe(t(why)) : null, ...props }, label ?? t(c.reg.get(id)!.title));
}

/** The reason of a disabled control as a line of the page, for a group's main control. Empty, it is not drawn. */
export function whyLine(id: string, text: string): VNode {
  return h("span", { class: "xrd-why ui-meta", id }, text);
}

export function field(label: string, control: VNode, hint?: Child): VNode {
  return h("label", { class: "ui-field" }, h("span", { class: "ui-field__label" }, label), control, hint && h("span", { class: "ui-meta" }, hint));
}

export function number(value: number | null, cmd: Cmd, props: Props = {}): VNode {
  return h("input", { class: "ui-input xrd-num", type: "number", step: "any", value: fmt(value), cmd, ...props });
}

export function select(value: string, options: [string, string][], cmd: Cmd, props: Props = {}): VNode {
  return h("select", { class: "ui-select", value, cmd, ...props }, options.map(([v, label]) => h("option", { value: v }, label)));
}

export function check(label: Child, checked: boolean, cmd: Cmd, props: Props = {}): VNode {
  return h("label", { class: "ui-check" }, h("input", { type: "checkbox", checked, cmd, ...props }), h("span", null, label));
}

/** Choices side by side. `off` is the reason the choice is not open now; with it the set is disabled. */
export function segmented(name: string, legend: string, value: string, options: [string, string][], cmd: (v: string) => Cmd, cls = "", off = ""): VNode {
  return h(
    "fieldset",
    { class: "xrd-set-row", disabled: !!off, title: off || undefined, "aria-describedby": off ? describe(off) : undefined },
    h("legend", { class: "ui-field__label" }, legend),
    h("div", { class: `xrd-seg ${cls || (options.length > 2 ? "xrd-seg--3" : "")}` }, options.map(([v, label]) => h("label", null, h("input", { type: "radio", name, value: v, checked: v === value, cmd: cmd(v) }), h("span", null, label)))),
  );
}

export function block(title: string, ...kids: Child[]): VNode {
  return h("section", { class: "xrd-block", key: title }, h("h3", { class: "xrd-block__title" }, title), kids);
}

export function empty(text: string, ...more: Child[]): VNode {
  return h("div", { class: "xrd-none" }, h("p", null, text), more);
}

export function facts(rows: [string, Child][]): VNode {
  return h("dl", { class: "xrd-facts" }, rows.map(([k, v]) => [h("dt", null, k), h("dd", null, v)]));
}

export function table(caption: string, head: Child[], rows: VNode[]): VNode {
  return h(
    "div",
    { class: "ui-table-wrap", tabindex: "0", role: "region", "aria-label": caption },
    h("table", { class: "ui-table ui-table--compact" }, h("caption", { class: "xrd-caption" }, caption), h("thead", null, h("tr", null, head.map((x) => h("th", { scope: "col" }, x)))), h("tbody", null, rows)),
  );
}

export const row = (...cells: Child[]): VNode => h("tr", null, cells.map((x) => (typeof x === "object" && x && "tag" in x && (x.tag === "td" || x.tag === "th") ? x : h("td", null, x))));
export const num = (v: Child, props: Props = {}): VNode => h("td", { class: "is-num", ...props }, v);

export function tabs<T extends string>(label: string, ids: readonly T[], value: T, prefix: string, panel: string, arg: string): VNode {
  return h(
    "div",
    { class: "ui-tabs xrd-tabs", role: "tablist", "aria-label": label },
    ids.map((id) =>
      h("button", { role: "tab", id: `${prefix}-${id}`, "aria-controls": panel, "aria-selected": String(id === value), tabindex: id === value ? "0" : "-1", cmd: { id: "show_view", args: { [arg]: id } as Args } }, t(`${prefix}_${id}` as Key)),
    ),
  );
}
