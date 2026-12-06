// SPDX-License-Identifier: Apache-2.0
// The ribbon: the commands of the registry in tabs that follow the work, file to view.
import { RIBBONS, type App, type Ribbon } from "./app";
import type { Args, Registry } from "./commands/registry";
import { t, type Key } from "./i18n";
import { btn, type Ctx } from "./views/common";
import { h, type VNode } from "./ui/vdom";

/**
 * A button of a command without arguments, or with fixed ones; or a menu of the command's palette
 * lines. A command with exactly one palette line (an on/off switch) is that line's button.
 */
export type Item = { id: string; args?: Args; label?: Key } | { menu: string; label: Key };
export interface Group {
  label: Key;
  items: Item[];
}

export const RIBBON: Record<Ribbon, Group[]> = {
  file: [
    { label: "rbOpen", items: [{ id: "load_data", label: "rbData" }, { id: "load_instrument", label: "rbInstrument" }, { id: "load_cif", label: "rbCifFile" }, { id: "load_image", label: "rbImageFile" }, { id: "load_gpx", label: "rbGpx" }, { id: "open_project", label: "rbProjectFile" }] },
    { label: "rbMd", items: [{ id: "load_gro", label: "rbGro" }, { id: "load_trajectory", label: "rbTrajectory" }, { id: "load_topology", label: "rbTopology" }] },
    { label: "rbSamples", items: [{ menu: "load_sample", label: "rbSampleMenu" }] },
    { label: "rbProject", items: [{ id: "clear" }] },
  ],
  phases: [
    { label: "rbReferences", items: [{ menu: "add_phase", label: "rbAddPhase" }, { menu: "set_overlay", label: "rbOverlay" }] },
    { label: "rbBuild", items: [{ id: "show_view", args: { select: "builder" }, label: "rbHydrateBuilder" }, { id: "show_view", args: { select: "molecule" }, label: "rbMoleculeBuilder" }] },
    { label: "rbModel", items: [{ id: "add_hydrate_constraints" }, { menu: "use_pseudo_atoms", label: "rbPseudo" }] },
  ],
  fit: [
    { label: "rbRun", items: [{ id: "calculate", label: "rbCalculate" }, { id: "show_view", args: { side: "params" }, label: "rbParams" }, { id: "show_view", args: { side: "fit" }, label: "rbFitPanel" }] },
    { label: "rbRecipe", items: [{ menu: "set_recipe", label: "rbRecipeMenu" }, { menu: "set_instrument", label: "rbWavelength" }] },
    { label: "rbOptions", items: [{ menu: "set_refine_orientation", label: "rbOrientation" }, { menu: "set_refine_background", label: "rbBackground" }, { menu: "set_full_cage_at_one", label: "rbFullCage" }, { menu: "set_hold_guest_uiso", label: "rbHoldUiso" }] },
  ],
  analyze: [
    { label: "rbSeries", items: [{ id: "series_add", label: "rbSeriesAdd" }, { id: "show_view", args: { bottom: "series" }, label: "rbSeriesPanel" }] },
    { label: "rbMd", items: [{ id: "md_uiso", label: "rbMdUiso" }, { id: "md_average", label: "rbMdAverage" }, { id: "md_box_pattern", label: "rbMdBox" }, { id: "pose_from_md", label: "rbMdPose" }] },
    { label: "rbImage", items: [{ id: "integrate_image", label: "rbIntegrate" }, { id: "show_view", args: { view: "image" }, label: "rbImagePanel" }] },
    { label: "rbStats", items: [{ id: "show_covariance", label: "rbCorrelation" }] },
  ],
  export: [
    { label: "rbProject", items: [{ id: "export_project", label: "rbSaveProject" }, { id: "export_bundle", label: "rbSaveBundle" }, { menu: "export_cif", label: "rbCif" }, { id: "export_instprm", label: "rbSaveInstprm" }] },
    { label: "rbResults", items: [{ id: "export_csv", label: "rbSaveCurves" }, { id: "series_csv", label: "rbSaveSeries" }, { id: "export_covariance", label: "rbSaveCorrelation" }] },
    { label: "rbFigure", items: [{ menu: "export_figure", label: "rbFigureMenu" }] },
  ],
  view: [
    { label: "rbPlot", items: [{ menu: "set_axis", label: "rbAxis" }, { menu: "set_plot_scale", label: "rbScale" }, { menu: "set_plot_diff", label: "rbDiff" }, { id: "toggle_cumulative_chi2", label: "rbCumulative" }, { id: "reset_zoom", label: "rbResetZoom" }] },
    { label: "rbColors", items: [{ menu: "set_plot_preset", label: "rbPreset" }] },
    { label: "rbPage", items: [{ menu: "set_setting", label: "rbSettings" }, { id: "reset_layout" }, { id: "start_tour" }] },
  ],
};

/** The tab strip: the chosen tab again folds the commands away or brings them back. */
export function ribbonTabs(app: App): VNode {
  return h(
    "div",
    { class: "ui-tabs xrd-tabs xrd-ribbon__tabs", role: "tablist", "aria-label": t("rbAria") },
    RIBBONS.map((id) => {
      const on = id === app.ribbon;
      return h(
        "button",
        { role: "tab", id: `ribbon-${id}`, "aria-controls": app.ribbonOpen ? "ribbon" : null, "aria-selected": String(on), "aria-expanded": on ? String(app.ribbonOpen) : null, tabindex: on ? "0" : "-1", title: on ? t(app.ribbonOpen ? "rbFold" : "rbUnfold") : null, cmd: { id: "show_view", args: { ribbon: id, ribbonOpen: !(on && app.ribbonOpen) } } },
        t(`rb_${id}` as Key),
      );
    }),
  );
}

/** The groups of the chosen tab. */
export function ribbonBody(c: Ctx): VNode[] {
  return RIBBON[c.app.ribbon].map((g) => h("section", { class: "xrd-ribbon__group", key: `${c.app.ribbon}-${g.label}`, "aria-label": t(g.label) }, h("div", { class: "xrd-ribbon__items" }, g.items.map((it) => item(c, it))), h("span", { class: "xrd-ribbon__label", "aria-hidden": "true" }, t(g.label))));
}

function item(c: Ctx, it: Item): VNode {
  // A short label in the ribbon keeps the command's full name under the pointer.
  if ("id" in it) return btn(c, it.id, it.args ?? {}, it.label ? t(it.label) : undefined, "ui-btn--quiet", it.label && !c.reg.available(it.id) ? { title: t(c.reg.get(it.id)!.title) } : {});
  return menu(c.reg, c.app, it.menu, t(it.label));
}

function menu(reg: Registry<App>, app: App, id: string, label: string): VNode {
  const cmd = reg.get(id)!;
  const why = cmd.available(app);
  const lines = why ? [] : (cmd.entries?.(app) ?? []);
  // An on/off switch says its state by being pressed; its line, what a click does, is the title.
  if (lines.length === 1 && typeof lines[0].args.on === "boolean") return h("button", { type: "button", class: "ui-btn ui-btn--sm ui-btn--quiet xrd-ribbon__toggle", cmd: { id, args: lines[0].args }, "aria-pressed": String(!lines[0].args.on), title: lines[0].title }, label);
  if (lines.length === 1) return h("button", { type: "button", class: "ui-btn ui-btn--sm ui-btn--quiet", cmd: { id, args: lines[0].args }, title: label }, lines[0].title);
  if (!lines.length) return h("button", { type: "button", class: "ui-btn ui-btn--sm ui-btn--quiet", disabled: true, title: why ? t(why) : t("rbNothing") }, `${label} ▾`);
  return h(
    "details",
    { class: "xrd-menu xrd-ribbon__menu", key: `menu-${id}` },
    h("summary", { class: "ui-btn ui-btn--sm ui-btn--quiet" }, `${label} ▾`),
    h(
      "div",
      { class: "xrd-menu__list" },
      lines.map((e) => h("button", { type: "button", class: "ui-btn ui-btn--sm ui-btn--quiet xrd-ribbon__line", cmd: { id, args: e.args }, "aria-current": e.hint === t("current") ? "true" : null }, e.title, e.hint ? h("span", { class: "ui-meta" }, ` · ${e.hint}`) : null)),
    ),
  );
}
