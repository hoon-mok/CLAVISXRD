// SPDX-License-Identifier: Apache-2.0
// The list of guest molecules a form chooses from, and what the literature record says about the one chosen.
// The list holds what the loaded engine can place; "reported in" says where the sources found a molecule and is no
// rule: every molecule stays in the list for every framework.
import { t, type Key } from "../i18n";
import { doiUrl, filterGuests, groupGuests, guestLabel, structuresOf, STRUCTURES, type GuestEntry, type GuestGroup } from "../guests";
import { h, type Child, type VNode } from "../ui/vdom";
import { facts, field, type Ctx } from "./common";

/** A list this long gets a field to find a molecule in. */
export const GUEST_FILTER_FROM = 12;

export interface GuestList {
  /** Where the choice is kept until the form is sent: place, build0…, molecule. */
  slot: string;
  /** Which filter narrows it: place, build, molecule. */
  scope: string;
  /** The form field. */
  name: string;
  /** The framework of the phase the guest goes into, when that is known. */
  framework?: string;
  /** The line for no molecule, where a row may stay empty. */
  none?: string;
  label?: string;
}

const heading = (group: GuestGroup): string => (group === "none" ? t("glNoStructure") : group === "project" ? t("glProject") : t("glReportedIn", { structure: group }));

/** What a list shows now: its lines under their headings and the molecule chosen in it. */
export function guestChoice(c: Ctx, o: GuestList): { groups: { group: GuestGroup; guests: GuestEntry[] }[]; value: string; chosen: GuestEntry | null } {
  const all = c.app.guests;
  const pick = c.app.guestPick[o.slot];
  const kept = pick !== undefined && all.some((g) => g.name === pick) ? pick : undefined;
  const shown = filterGuests(all, c.app.guestFilter[o.scope] ?? "", kept === undefined ? [] : [kept]);
  const groups = groupGuests(shown, o.framework);
  const value = kept ?? (o.none !== undefined ? "" : (groups[0]?.guests[0]?.name ?? ""));
  return { groups, value, chosen: all.find((g) => g.name === value) ?? null };
}

/** The select of a form: the molecules under the structure each is reported in, those of `framework` first. */
export function guestSelect(c: Ctx, o: GuestList): VNode {
  const { groups, value } = guestChoice(c, o);
  const line = (g: GuestEntry) => h("option", { value: g.name }, guestLabel(g, t("glHelpGas")));
  return h(
    "select",
    { class: "ui-select", name: o.name, value, "aria-label": o.label ?? null, cmd: { id: "guest_pick", args: (name: string) => ({ slot: o.slot, name }) } },
    o.none !== undefined && h("option", { value: "" }, o.none),
    groups.length > 1 ? groups.map((x) => h("optgroup", { label: heading(x.group) }, x.guests.map(line))) : groups.flatMap((x) => x.guests.map(line)),
  );
}

/**
 * The field that narrows the lists of a scope as it is typed in, with how many molecules it leaves. A short library has
 * none. It belongs to no form, so that Enter in it sends nothing.
 */
export function guestFilter(c: Ctx, o: GuestList): Child {
  const of = c.app.guests.length;
  if (of < GUEST_FILTER_FROM) return null;
  const text = c.app.guestFilter[o.scope] ?? "";
  // What the text finds; a molecule chosen before stays in its list beside these and is not counted.
  const shown = filterGuests(c.app.guests, text).length;
  return field(
    t("glFind"),
    h("input", { class: "ui-input", type: "search", form: "xrd-no-form", "data-live": true, spellcheck: "false", autocomplete: "off", value: text, placeholder: t("glFindHint"), cmd: { id: "guest_filter", args: (v: string) => ({ scope: o.scope, text: v }) } }),
    h("span", { role: "status" }, text.trim() ? (shown ? t("glFound", { n: shown, of }) : t("glNoMatch", { of })) : t("glCount", { of })),
  );
}

/** What the record says about a molecule, where the user decides. Nothing here changes a value of the model. */
export function guestEvidence(g: GuestEntry | null, framework?: string): Child {
  if (!g) return null;
  const head = h("p", { class: "xrd-evidence__head" }, h("strong", null, g.name), [g.title, g.formula !== g.name && g.formula].filter(Boolean).map((x) => ` · ${x}`));
  const m = g.meta;
  if (!m) return h("div", { class: "xrd-evidence" }, head, h("p", { class: "ui-meta" }, t(g.source === "project" ? "glOwn" : "glNoRecord")));
  const known = STRUCTURES.find((s) => s === framework);
  const elsewhere = known && m.structure && !structuresOf(m.structure).includes(known);
  const rows: [string, Child][] = [];
  const add = (key: Key, value: Child) => value !== undefined && value !== null && value !== "" && rows.push([t(key), value]);
  add("glStructure", m.structure);
  add("glCage", m.cage);
  add("glHelp", m.help_gas === undefined ? null : t(m.help_gas ? "glHelpYes" : "glHelpNo"));
  const boils = m.boiling_point_C === undefined ? "" : t("glBoils", { t: String(m.boiling_point_C) });
  add("glState", m.state ? (boils ? `${m.state} (${boils})` : m.state) : boils);
  add("glLattice", m.lattice && [m.lattice, h("span", { class: "ui-meta" }, ` ${t("glLatticeNote")}`)]);
  add("glNote", m.note);
  add("glReference", m.reference);
  // An entry whose paper was read only as an abstract is weaker evidence, and says so.
  add("glTier", m.tier && (m.tier === "full text" ? t("glTierFull") : m.tier === "abstract" ? t("glTierAbstract") : m.tier));
  add(
    "glDoi",
    m.doi?.length &&
      m.doi.map((d, k) => [k > 0 && ", ", h("a", { href: doiUrl(d), target: "_blank", rel: "noopener noreferrer" }, d)]),
  );
  return h(
    "div",
    { class: "xrd-evidence" },
    head,
    elsewhere && h("p", { class: "ui-meta" }, t("glElsewhere", { name: g.name, structure: m.structure!, framework: known })),
    facts(rows),
    m.evidence && h("details", { class: "xrd-evidence__more" }, h("summary", null, t("glEvidence")), h("p", null, m.evidence)),
    h("p", { class: "ui-meta" }, t("glNoRule")),
  );
}
