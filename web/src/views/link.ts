// SPDX-License-Identifier: Apache-2.0
// The Agent link panel: how to add CLAVISXRD to an agent CLI, the code that links it, and its recent calls.
import { t } from "../i18n";
import { DEFAULT_PORT, HOME, setupLines } from "../link";
import { h, type VNode } from "../ui/vdom";
import { block, btn, field, icon, type Ctx } from "./common";

const clock = (at: number) => new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });

function setupLine(c: Ctx, label: string, text: string): VNode {
  return h(
    "div",
    { class: "xrd-link__line", key: label },
    h("div", { class: "xrd-link__head" }, h("span", { class: "ui-field__label" }, label), btn(c, "copy_text", { text }, t("lkCopy"), "ui-btn--quiet", { "aria-label": `${t("lkCopy")}: ${label}` })),
    h("pre", { class: "xrd-code" }, text),
  );
}

function state(c: Ctx): string {
  const l = c.app.link;
  if (l.status === "linked") return l.retrying ? t("lkRetry") : t("lkLinked", { port: l.port });
  if (l.status === "lost") return t("lkLost", { why: l.why });
  return t("lkOff");
}

export function linkView(c: Ctx): VNode {
  const l = c.app.link;
  const here = typeof location === "undefined" ? HOME : location.origin;
  const s = setupLines(here, l.port);
  return h(
    "div",
    { class: "xrd-link" },
    h("p", { class: "xrd-link__status", "data-state": l.status === "linked" && l.retrying ? "retry" : l.status, role: "status" }, icon(l.status === "linked" ? "link" : "unlink"), h("span", null, state(c))),
    h("p", { class: "ui-meta" }, t("lkIntro")),
    l.status !== "off" && h("div", { class: "xrd-row", key: "unlink" }, btn(c, "link_unlink", {}, undefined, "ui-btn--quiet")),
    !l.linked &&
      block(
        t("lkStep1"),
        setupLine(c, "claude", s.claude),
        setupLine(c, "codex", s.codex),
        setupLine(c, t("lkOther"), s.json),
        h("p", { class: "ui-meta" }, t("lkRepo")),
        setupLine(c, t("lkRepoLabel"), s.repo),
      ),
    !l.linked &&
      block(
        t("lkStep2"),
        h(
          "form",
          { class: "xrd-form", key: "pair", cmd: { id: "link_pair", args: (v: { code: string; port: string }) => ({ code: v.code, port: Number(v.port || DEFAULT_PORT) }) } },
          h(
            "div",
            { class: "xrd-pair" },
            field(t("lkCode"), h("input", { class: "ui-input", name: "code", autocomplete: "off", spellcheck: "false", required: true, maxlength: "40" })),
            field(t("lkPort"), h("input", { class: "ui-input", name: "port", inputmode: "numeric", placeholder: String(DEFAULT_PORT), value: l.port === DEFAULT_PORT ? "" : String(l.port) })),
          ),
          h("button", { class: "ui-btn ui-btn--sm ui-btn--primary", type: "submit" }, t("lkPair")),
        ),
      ),
    block(
      t("lkCalls"),
      l.calls.length
        ? h(
            "ol",
            { class: "xrd-link__calls", role: "log", "aria-label": t("lkCalls") },
            l.calls.map((x) => h("li", { "data-ok": String(x.ok) }, h("time", null, clock(x.at)), h("code", null, x.name), h("span", null, x.ok ? "✓" : "✗"))),
          )
        : h("p", { class: "ui-meta" }, t("lkNoCalls")),
    ),
    h("p", { class: "ui-meta" }, t("lkSends")),
  );
}
