// SPDX-License-Identifier: Apache-2.0
// The Agent link panel: the agent CLIs to choose from, how to add CLAVISXRD to the chosen one, a demo of it, the code
// that links it, and its recent calls.
import "../guide/demo";
import { PROVIDERS, provider, setupOf, type Provider } from "../guide/providers";
import { getLang, t } from "../i18n";
import { DEFAULT_PORT, HOME, setupLines } from "../link";
import { h, type VNode } from "../ui/vdom";
import { block, btn, field, icon, type Ctx } from "./common";

const clock = (at: number) => new Date(at).toLocaleTimeString(getLang() === "ko" ? "ko-KR" : "en-US", { hour: "2-digit", minute: "2-digit", second: "2-digit" });

/** The theme the page shows now, for pictures that come in a light and a dark form. */
export function shownTheme(): "light" | "dark" {
  const set = typeof document === "undefined" ? undefined : document.documentElement.dataset.theme;
  if (set === "light" || set === "dark") return set;
  return typeof matchMedia !== "undefined" && matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function logo(p: Provider): VNode {
  return h(
    "span",
    { class: "xrd-logo", "aria-hidden": "true" },
    h("img", { class: "xrd-logo__light", src: p.logo.light, alt: "", width: "20", height: "20" }),
    h("img", { class: "xrd-logo__dark", src: p.logo.dark, alt: "", width: "20", height: "20" }),
  );
}

export function setupLine(c: Ctx, label: string, text: string, key = label): VNode {
  return h(
    "div",
    { class: "xrd-link__line", key },
    h("div", { class: "xrd-link__head" }, h("span", { class: "ui-field__label" }, label), btn(c, "copy_text", { text }, t("lkCopy"), "ui-btn--quiet", { "aria-label": `${t("lkCopy")}: ${label}` })),
    h("pre", { class: "xrd-code" }, text),
  );
}

/** The four CLIs as a choice of one. */
export function cliPicker(chosen: string): VNode {
  return h(
    "div",
    { class: "xrd-clis", role: "group", "aria-label": t("lkChoose") },
    PROVIDERS.map((p) =>
      h("button", { class: "xrd-cli", key: p.id, "aria-pressed": String(p.id === chosen), cmd: { id: "link_cli", args: { cli: p.id } } }, logo(p), h("span", null, p.name)),
    ),
  );
}

/** The line, or the config file, that adds CLAVISXRD to this CLI. */
export function addLine(c: Ctx, p: Provider, origin: string, port: number): VNode {
  const text = setupOf(p, origin, port);
  return p.file ? h("div", { key: `add-${p.id}` }, h("p", { class: "ui-meta" }, t("lkFile", { file: p.file })), setupLine(c, p.file, text, `line-${p.id}`)) : setupLine(c, p.name, text, `line-${p.id}`);
}

export function demo(p: Provider, start = 0, paused = false): VNode {
  return h("xrd-demo", { key: "demo", cli: p.id, lang: getLang(), theme: shownTheme(), start: String(start), paused: paused || undefined, class: "xrd-demo" });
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
  const p = provider(c.app.agentCli);
  return h(
    "div",
    { class: "xrd-link" },
    h("p", { class: "xrd-link__status", "data-state": l.status === "linked" && l.retrying ? "retry" : l.status, role: "status" }, icon(l.status === "linked" ? "link" : "unlink"), h("span", null, state(c))),
    h("p", { class: "ui-meta" }, t("lkIntro")),
    l.status !== "off" && h("div", { class: "xrd-row", key: "unlink" }, btn(c, "link_unlink", {}, undefined, "ui-btn--quiet")),
    !l.linked && [
      h(
        "div",
        { class: "xrd-link__pick", key: "pick" },
        h("div", { class: "xrd-link__head" }, h("span", { class: "ui-field__label" }, t("lkChoose")), btn(c, "connect_guide", { step: 0 }, t("lkHow"), "ui-btn--quiet")),
        cliPicker(p.id),
      ),
      demo(p, 0, c.app.connectStep !== null),
      block(t("lkStep1", { name: p.name }), addLine(c, p, here, l.port), h("details", { class: "xrd-link__other", key: "other" }, h("summary", null, t("lkOther")), h("pre", { class: "xrd-code" }, setupLines(here, l.port).json))),
      block(t("lkStep2", { cmd: p.cmd }), h("pre", { class: "xrd-code", key: "ask" }, t("lkAsk"))),
      block(
        t("lkStep3"),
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
        l.failed && h("p", { class: "xrd-link__fail", role: "alert", key: "fail" }, l.failed.unreachable ? t("lkFailReach", { port: l.port }) : t("lkFailCode", { why: l.failed.message })),
      ),
    ],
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
