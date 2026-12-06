// SPDX-License-Identifier: Apache-2.0
import { t } from "../i18n";
import { formula } from "../molecule";
import { points } from "../project";
import { h, type Cmd, type VNode } from "../ui/vdom";
import { icon, type Ctx } from "./common";

interface Item {
  id: string;
  label: string;
  meta?: string;
  /** Shows and hides an overlay. */
  on?: boolean;
  color?: string;
  /** Takes the item out of the project, from its row. */
  remove?: { cmd: Cmd; name: string };
}

/** Tree of everything in work; arrow keys move in it (`keys.ts`). */
export function treeView(c: Ctx): VNode {
  const { app } = c;
  const p = app.store.project;
  const items: VNode[] = [];
  const item = (x: Item, level: number): VNode =>
    h(
      "div",
      { key: x.id, class: "xrd-node", role: "treeitem", "aria-level": level, "aria-selected": String(app.selected === x.id), tabindex: app.selected === x.id ? "0" : "-1", cmd: { id: "show_view", args: { select: x.id } } },
      x.on !== undefined && h("input", { type: "checkbox", checked: x.on, "aria-label": t("refShow", { name: x.label }), cmd: { id: "set_overlay", args: (on: boolean) => ({ id: x.id, on }) } }),
      x.color && h("span", { class: "swatch", "data-color": x.color.slice(2) }),
      h("span", { class: "xrd-node__label" }, x.label),
      x.meta && h("span", { class: "xrd-node__meta" }, x.meta),
      x.remove && h("button", { type: "button", class: "ui-btn ui-btn--sm ui-btn--quiet xrd-node__remove", tabindex: "-1", "aria-label": `${x.remove.name}: ${x.label}`, title: x.remove.name, cmd: x.remove.cmd }, icon("x", 14)),
    );
  const group = (id: string, label: string, rows: Item[], none: string) => {
    const open = !app.folded.has(id);
    items.push(
      h(
        "div",
        { key: `g-${id}`, class: "xrd-node xrd-node--group", role: "treeitem", "aria-level": 1, "aria-expanded": String(open), tabindex: "-1", cmd: { id: "show_view", args: { fold: id } } },
        h("span", { class: "xrd-node__fold", "aria-hidden": "true" }, open ? "−" : "+"),
        h("span", { class: "xrd-node__label" }, label),
        h("span", { class: "xrd-node__meta" }, rows.length),
      ),
    );
    if (open) items.push(...(rows.length ? rows.map((r) => item(r, 2)) : [h("p", { key: `n-${id}`, class: "xrd-node__none", role: "none" }, none)]));
  };

  items.push(item({ id: "project", label: p.name }, 1));
  const pts = points(p);
  group("data", t("treeData"), [{ id: "histogram", label: p.histogram.data.path?.split("/").pop() || t("inInstrument"), meta: pts ? t("expCoord", { n: pts.two_theta.length }) : t("inNone") }], t("treeNoData"));
  group("phases", t("treePhases"), p.phases.map((ph, i) => ({ id: `phase:${i}`, label: ph.name, meta: ph.framework ?? "", remove: { cmd: { id: "remove_phase", args: { phase: i } }, name: t("c_remove_phase") } })), t("treeNoPhases"));
  // The builder is a wide-screen form; a phone has no item for it.
  if (!app.folded.has("phases") && c.reg.available("build_phase") !== "phoneNotice") items.push(item({ id: "builder", label: t("treeNewPhase") }, 2));
  if (c.reg.available("molecule_new") !== "phoneNotice") items.push(item({ id: "molecule", label: t("treeMolecule"), meta: app.editor ? formula(app.editor.structure) : "" }, 1));
  group("refs", t("treeRefs"), app.refs.map((r) => ({ id: r.id, label: r.label, on: r.on, color: r.color })), "");
  group("cifs", t("treeCifs"), app.cifs.map((x) => ({ id: x.id, label: x.name, on: x.on, color: x.color })), t("treeNoCifs"));
  const md: Item[] = [];
  if (app.md) md.push({ id: "md", label: app.md.name, on: app.md.on, color: "--c-support-ink" });
  md.push(...app.trajectories.map((x) => ({ id: x.id, label: x.file.name, meta: x.index ? String(x.index.frames.length) : "" })));
  group("md", t("treeMd"), md, t("treeNoMd"));
  group("images", t("treeImages"), app.images.map((i) => ({ id: i.id, label: i.name })), t("treeNoImages"));
  items.push(item({ id: "results", label: t("treeResults"), meta: app.fit.result ? `Rwp ${app.fit.result.rwp.toFixed(2)}` : "" }, 1));
  // One item takes the focus even when the selected one is folded away.
  if (!items.some((x) => x.props.tabindex === "0") && items[0]) items[0] = { ...items[0], props: { ...items[0].props, tabindex: "0" } };
  return h("div", { role: "tree", "aria-label": t("treeAria"), class: "xrd-tree" }, items);
}
