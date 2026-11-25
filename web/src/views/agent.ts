// SPDX-License-Identifier: Apache-2.0
// The agent panel: how it is connected, the conversation, and the message field.
import { DEFAULT_OPENCODE, DEFAULT_PORT, isKeyProvider } from "../agent/agent";
import { PROVIDERS, type ProviderId } from "../agent/providers";
import { t, type Key } from "../i18n";
import { h, type VNode } from "../ui/vdom";
import { block, btn, field, select, type Ctx } from "./common";

const NAMES: Record<ProviderId, Key> = { anthropic: "agAnthropic", openai: "agOpenai", xai: "agXai", bridge: "agBridge", opencode: "agOpencode" };

const secret = (name: string) => h("input", { class: "ui-input", type: "password", name, autocomplete: "off", spellcheck: "false", required: name === "key" });
const submit = (label: string, disabled = false) => h("button", { class: "ui-btn ui-btn--sm ui-btn--primary", type: "submit", disabled }, label);

function form(id: string, args: (v: never) => Record<string, unknown>, ...kids: VNode[]): VNode {
  return h("form", { class: "xrd-form", "data-reset": true, key: id, cmd: { id, args } }, kids);
}

function connect(c: Ctx): VNode {
  const a = c.app.agent;
  const id = a.provider;
  if (isKeyProvider(id))
    return form(
      "agent_key",
      (v: { key: string; keep?: string }) => ({ key: v.key, keep: v.keep === "on" }),
      field(t("agKey"), secret("key"), t("agKeyHint")),
      h("label", { class: "ui-check" }, h("input", { type: "checkbox", name: "keep" }), h("span", null, t("agKeep"))),
      submit(t("agConnect")),
    );
  if (id === "bridge")
    return h(
      "div",
      { class: "xrd-form", key: "bridge" },
      h("p", null, t("agBridgeHow")),
      h("pre", { class: "xrd-code" }, "node bridge/bin/clavisxrd-bridge.mjs"),
      form(
        "agent_pair",
        (v: { port: string; code: string }) => ({ port: Number(v.port || DEFAULT_PORT), code: v.code }),
        h(
          "div",
          { class: "xrd-pair" },
          field(t("agCode"), h("input", { class: "ui-input", name: "code", autocomplete: "off", spellcheck: "false", required: true })),
          field(t("agPort"), h("input", { class: "ui-input", name: "port", inputmode: "numeric", placeholder: String(DEFAULT_PORT) })),
        ),
        submit(t("agPair")),
      ),
      h("p", { class: "ui-meta" }, t("agBridgeTerms")),
    );
  return h(
    "div",
    { class: "xrd-form", key: "opencode" },
    h("p", null, t("agOpencodeHow")),
    h("pre", { class: "xrd-code" }, `OPENCODE_SERVER_PASSWORD=… opencode serve --port 4096 --cors ${typeof location === "undefined" ? "" : location.origin}`),
    form(
      "agent_opencode",
      (v: { url: string; password: string }) => ({ url: v.url || DEFAULT_OPENCODE, password: v.password }),
      field(t("agAddress"), h("input", { class: "ui-input", name: "url", placeholder: DEFAULT_OPENCODE, spellcheck: "false" })),
      field(t("agPassword"), secret("password")),
      submit(t("agConnect")),
    ),
  );
}

function status(c: Ctx): string {
  const a = c.app.agent;
  if (a.provider === "bridge") return a.bridge?.claude ? t("agBridgeOk", { version: a.bridge.claude }) : t("agBridgeNoClaude");
  if (a.provider === "opencode") return t("agOpencodeOk", { url: a.opencode?.url ?? "" });
  return t(a.keep ? "agKeyKept" : "agKeyMemory");
}

function model(c: Ctx): VNode | null {
  const a = c.app.agent;
  if (a.provider === "bridge") return null;
  const list = a.models[a.provider] ?? [];
  const value = a.model[a.provider] ?? "";
  const cmd = { id: "agent_model", args: (v: string) => ({ model: v }) };
  const none: [string, string] = ["", t(a.provider === "opencode" ? "agModelDefault" : "agModelChoose")];
  const options = [...(value && !list.includes(value) ? [value] : []), ...list].map((m): [string, string] => [m, m]);
  return field(t("agModel"), select(value, value && a.provider !== "opencode" ? options : [none, ...options], cmd));
}

export function agentView(c: Ctx): VNode {
  const a = c.app.agent;
  const why = c.reg.available("agent_send");
  return h(
    "div",
    { class: "xrd-agent" },
    field(t("agProvider"), select(a.provider, PROVIDERS.map((p) => [p, t(NAMES[p])]), { id: "agent_provider", args: (v: string) => ({ provider: v }) }, { disabled: !!a.running })),
    a.connected
      ? h("div", { class: "xrd-form", key: "on" }, h("p", { class: "xrd-agent__status" }, status(c)), model(c), h("div", { class: "xrd-row" }, btn(c, "agent_reset", {}, undefined, "ui-btn--quiet"), btn(c, "agent_disconnect", {}, undefined, "ui-btn--quiet")))
      : h("div", { key: "off" }, connect(c)),
    a.connected &&
      block(
        t("agChat"),
        h("p", { class: "ui-meta" }, t("agSends", { name: t(NAMES[a.provider]) })),
        h(
          "ol",
          { class: "xrd-chat", role: "log", "aria-label": t("agChat"), tabindex: "0" },
          a.lines.map((l) => h("li", { "data-who": l.who }, h("span", { class: "xrd-chat__who" }, t(`agWho_${l.who}` as Key)), h("div", { class: "xrd-chat__text" }, l.text))),
          a.running && h("li", { "data-who": "note", key: "busy" }, h("div", { class: "xrd-chat__text" }, t("agBusy"))),
        ),
        h(
          "form",
          { class: "xrd-form xrd-send", "data-reset": true, key: "send", cmd: { id: "agent_send", args: (v: { text: string }) => ({ text: v.text }) } },
          field(t("agMessage"), h("textarea", { class: "ui-textarea xrd-message", name: "text", rows: "2", required: true, "data-send": true })),
          h("div", { class: "xrd-row" }, a.running ? btn(c, "agent_stop", {}, undefined, "ui-btn--danger") : submit(t("agSend"), !!why)),
          why && !a.running ? h("p", { class: "ui-meta" }, t(why)) : null,
        ),
      ),
  );
}
