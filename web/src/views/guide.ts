// SPDX-License-Identifier: Apache-2.0
// The guide to connecting an agent, full screen, in five steps: how the parts connect, adding CLAVISXRD to the CLI,
// linking, a real session, and every command an agent may or may not run.
import { SESSION } from "../guide/demo";
import { PROVIDERS, provider } from "../guide/providers";
import { t, type Key } from "../i18n";
import { HOME, setupLines } from "../link";
import { h, type VNode } from "../ui/vdom";
import { btn, icon, type Ctx } from "./common";
import { addLine, cliPicker, demo, logo } from "./link";

export const GUIDE_STEPS = ["gdS1", "gdS2", "gdS3", "gdS4", "gdS5"] as const;

function node(title: string, sub: string, ...more: (VNode | false)[]): VNode {
  return h("div", { class: "xrd-flow__node" }, more, h("b", null, title), h("span", { class: "ui-meta" }, sub));
}

function wire(label: string): VNode {
  return h("div", { class: "xrd-flow__wire", "aria-hidden": "true" }, h("span", null, label), h("i"));
}

function connects(): VNode[] {
  return [
    h(
      "div",
      { class: "xrd-flow", role: "img", "aria-label": `${t("gdCli")} → ${t("gdStdio")} → ${t("gdBridge")} → ${t("gdLoop")} → ${t("gdPage")}`, "data-ui-moment": "diagram" },
      node(t("gdCli"), t("gdCliSub"), h("span", { class: "xrd-flow__logos" }, PROVIDERS.map((p) => logo(p)))),
      wire(t("gdStdio")),
      node(t("gdBridge"), t("gdBridgeSub"), h("code", { class: "xrd-flow__port" }, "127.0.0.1:43117")),
      wire(t("gdLoop")),
      node(t("gdPage"), t("gdPageSub"), h("code", { class: "xrd-flow__port" }, "clavisxrd.vercel.app")),
    ),
    h("ul", { class: "xrd-guide__list" }, h("li", null, t("gdWhy1")), h("li", null, t("gdWhy2")), h("li", null, t("gdWhy3"))),
  ];
}

/** The calls of the captured session, word for word. */
function transcript(): VNode {
  const s = SESSION.calls;
  const rows: [string, string, string][] = [
    ["link_status", "{}", s.unlinked],
    ["link_status", "{}", s.linked],
    ["load_sample", JSON.stringify(s.load_sample.args), s.load_sample.text],
    ["add_phase", JSON.stringify(s.add_phase.args), s.add_phase.text],
    ["run_fit", JSON.stringify(s.run_fit.args), s.run_fit.text],
  ];
  return h(
    "ol",
    { class: "xrd-guide__calls" },
    rows.map(([name, args, text], i) => h("li", { key: String(i) }, h("code", { class: "xrd-guide__call" }, `${name}(${args})`), h("pre", { class: "xrd-code" }, text))),
  );
}

/** The registry's commands, by group: those an agent may run, and those only the user runs. */
function catalogue(c: Ctx): VNode[] {
  const all = c.reg.list();
  const open = all.filter((x) => !x.noAgent);
  const groups = (list: typeof all) => {
    const by = new Map<Key, string[]>();
    for (const x of list) by.set(x.group, [...(by.get(x.group) ?? []), x.id]);
    return [...by].map(([g, ids]) => h("div", { class: "xrd-guide__group", key: g }, h("b", null, t(g)), h("p", null, ids.map((id) => h("code", { key: id }, id)))));
  };
  return [
    h("p", null, t("gdCanIntro", { agent: open.length, all: all.length })),
    h(
      "div",
      { class: "xrd-guide__cat" },
      h("section", null, h("h3", { class: "xrd-block__title" }, `${t("gdAgent")} · ${open.length}`), groups(open)),
      h("section", null, h("h3", { class: "xrd-block__title" }, `${t("gdYou")} · ${all.length - open.length}`), groups(all.filter((x) => x.noAgent))),
    ),
  ];
}

export function guideView(c: Ctx): VNode {
  const step = Math.min(Math.max(c.app.connectStep ?? 0, 0), GUIDE_STEPS.length - 1);
  const p = provider(c.app.agentCli);
  const here = typeof location === "undefined" ? HOME : location.origin;
  const body =
    step === 0
      ? connects()
      : step === 1
        ? [
            h("p", null, t("gdAddIntro")),
            cliPicker(p.id),
            addLine(c, p, here, c.app.link.port),
            h("details", { class: "xrd-link__other", key: "other" }, h("summary", null, t("lkOther")), h("pre", { class: "xrd-code" }, setupLines(here, c.app.link.port).json)),
          ]
        : step === 2
          ? [h("p", null, t("gdLinkIntro")), h("p", { class: "xrd-guide__note" }, icon("lock"), h("span", null, t("gdChrome"))), cliPicker(p.id), demo(p, 1)]
          : step === 3
            ? [h("p", null, t("gdTalkIntro")), cliPicker(p.id), demo(p, 3), h("p", { class: "ui-meta" }, t("gdCalls")), transcript()]
            : catalogue(c);
  return h(
    "div",
    { class: "xrd-guide" },
    h(
      "nav",
      { class: "xrd-guide__steps", "aria-label": t("gdTitle") },
      h(
        "ol",
        null,
        GUIDE_STEPS.map((k, i) => h("li", { key: k }, h("button", { class: "xrd-guide__step", "aria-current": i === step ? "step" : null, cmd: { id: "connect_guide", args: { step: i } } }, h("span", null, String(i + 1)), t(k)))),
      ),
    ),
    h("section", { class: "xrd-guide__body", key: `step-${step}`, "aria-labelledby": "connect-step-title" }, h("h3", { class: "xrd-guide__title", id: "connect-step-title" }, `${step + 1}. ${t(GUIDE_STEPS[step])}`), body),
    h(
      "div",
      { class: "xrd-guide__nav" },
      btn(c, "connect_guide", { step: step - 1 }, t("gdBack"), "ui-btn--quiet", { disabled: step === 0, key: "back" }),
      step < GUIDE_STEPS.length - 1 ? btn(c, "connect_guide", { step: step + 1 }, t("gdNext"), "ui-btn--primary", { key: "next" }) : null,
    ),
  );
}
