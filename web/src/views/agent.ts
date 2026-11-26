// SPDX-License-Identifier: Apache-2.0
// The agent panel: how it is connected, the conversation, and the message field.
import { DEFAULT_LOCAL, DEFAULT_OPENCODE, DEFAULT_PORT, isBridge, isKeyProvider, takesSignIn } from "../agent/agent";
import { PROVIDERS, type ProviderId } from "../agent/providers";
import { t, type Key } from "../i18n";
import { h, type VNode } from "../ui/vdom";
import { block, btn, field, select, type Ctx } from "./common";

const NAMES: Record<ProviderId, Key> = { anthropic: "agAnthropic", openai: "agOpenai", google: "agGoogle", xai: "agXai", openrouter: "agOpenrouter", huggingface: "agHuggingface", mistral: "agMistral", deepseek: "agDeepseek", groq: "agGroq", together: "agTogether", fireworks: "agFireworks", moonshot: "agMoonshot", local: "agLocal", bridge: "agBridge", codex: "agCodex", opencode: "agOpencode" };

const secret = (name: string) => h("input", { class: "ui-input", type: "password", name, autocomplete: "off", spellcheck: "false", required: name === "key" });
const submit = (label: string, disabled = false) => h("button", { class: "ui-btn ui-btn--sm ui-btn--primary", type: "submit", disabled }, label);

function form(id: string, args: (v: never) => Record<string, unknown>, ...kids: VNode[]): VNode {
  return h("form", { class: "xrd-form", "data-reset": true, key: id, cmd: { id, args } }, kids);
}

function connect(c: Ctx): VNode {
  const a = c.app.agent;
  const id = a.provider;
  if (isKeyProvider(id)) {
    const key = form(
      "agent_key",
      (v: { key: string; keep?: string }) => ({ key: v.key, keep: v.keep === "on" }),
      field(t("agKey"), secret("key"), t("agKeyHint")),
      h("label", { class: "ui-check" }, h("input", { type: "checkbox", name: "keep" }), h("span", null, t("agKeep"))),
      submit(t("agConnect")),
    );
    if (!takesSignIn(id)) return key;
    return h(
      "div",
      { class: "xrd-form", key: id },
      h(
        "div",
        { class: "xrd-row" },
        a.signing === id ? btn(c, "agent_sign_in_cancel") : btn(c, "agent_sign_in", {}, t("agSignIn"), "ui-btn--primary"),
      ),
      h("p", { class: "ui-meta", role: "status" }, t(a.signing === id ? "agSigning" : id === "openrouter" ? "agSignOpenrouter" : "agSignHuggingface")),
      h("p", { class: "ui-field__label" }, t("agOrKey")),
      key,
    );
  }
  if (id === "local")
    return h(
      "div",
      { class: "xrd-form", key: "local" },
      h("p", null, t("agLocalHow")),
      h("pre", { class: "xrd-code" }, `OLLAMA_ORIGINS=${typeof location === "undefined" ? "" : location.origin} ollama serve`),
      form(
        "agent_local",
        (v: { url: string; key: string }) => ({ url: v.url || DEFAULT_LOCAL, key: v.key }),
        field(t("agAddress"), h("input", { class: "ui-input", name: "url", placeholder: DEFAULT_LOCAL, spellcheck: "false" }), t("agLocalHint")),
        field(t("agLocalKey"), h("input", { class: "ui-input", type: "password", name: "key", autocomplete: "off", spellcheck: "false" })),
        submit(t("agConnect")),
      ),
    );
  if (isBridge(id))
    return h(
      "div",
      { class: "xrd-form", key: id },
      h("p", null, t(id === "codex" ? "agCodexHow" : "agBridgeHow")),
      h("pre", { class: "xrd-code" }, id === "codex" ? "node bridge/bin/clavisxrd-bridge.mjs --agent codex" : "node bridge/bin/clavisxrd-bridge.mjs"),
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
      h("p", { class: "ui-meta" }, t(id === "codex" ? "agCodexTerms" : "agBridgeTerms")),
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

/** Sign-ins that opencode offers: ChatGPT, GitHub Copilot and others. It opens them and keeps what they grant. */
function logins(c: Ctx): VNode | null {
  const a = c.app.agent;
  const list = a.opencode?.logins ?? [];
  if (a.provider !== "opencode" || !list.length) return null;
  const m = a.login.method;
  const at = a.login.at;
  return h(
    "details",
    { key: "logins" },
    h("summary", null, t("agLogins")),
    h(
      "div",
      { class: "xrd-form" },
      h("p", { class: "ui-meta" }, t("agLoginsHow")),
      field(t("agLogin"), select(m ? `${m.provider}:${m.method}` : "", [["", t("agLoginChoose")], ...list.map((x): [string, string] => [`${x.provider}:${x.method}`, `${x.provider}: ${x.label}`])], { id: "agent_login_choice", args: (v: string) => ({ login: v }) })),
      m && !at
        ? form(
            "agent_login",
            (v: Record<string, string>) => ({ inputs: Object.entries(v).map(([key, value]) => ({ key, value })) }),
            ...m.prompts.map((p) => field(p.message, p.options ? h("select", { class: "ui-select", name: p.key }, p.options.map((o) => h("option", { value: o.value }, o.label))) : h("input", { class: "ui-input", name: p.key, placeholder: p.placeholder ?? "", spellcheck: "false" }))),
            submit(t("agSignIn")),
          )
        : null,
      at &&
        h(
          "div",
          { class: "xrd-form", key: "at" },
          at.instructions && h("p", null, at.instructions),
          h("a", { class: "ui-btn ui-btn--sm ui-btn--primary", href: at.url, target: "_blank", rel: "noopener noreferrer" }, t("agLoginOpen")),
          at.code
            ? form("agent_login_code", (v: { code: string }) => ({ code: v.code }), field(t("agLoginCode"), secret("code")), submit(t("agConnect")))
            : h("p", { class: "ui-meta", role: "status" }, t("agSigning")),
          h("div", { class: "xrd-row" }, btn(c, "agent_sign_in_cancel", {}, undefined, "ui-btn--quiet")),
        ),
    ),
  );
}

function status(c: Ctx): string {
  const a = c.app.agent;
  if (isBridge(a.provider)) {
    const b = a.bridges[a.provider];
    return b?.version ? t("agBridgeOk", { version: b.version }) : t("agBridgeNoCommand", { agent: b?.agent ?? "" });
  }
  if (a.provider === "opencode") return t("agOpencodeOk", { url: a.opencode?.url ?? "" });
  if (a.provider === "local") return t("agLocalOk", { url: a.local?.url ?? "" });
  return t(a.isKept(a.provider) ? "agKeyKept" : "agKeyMemory");
}

function model(c: Ctx): VNode | null {
  const a = c.app.agent;
  if (isBridge(a.provider)) return null;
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
      ? h("div", { class: "xrd-form", key: "on" }, h("p", { class: "xrd-agent__status" }, status(c)), model(c), logins(c), h("div", { class: "xrd-row" }, btn(c, "agent_reset", {}, undefined, "ui-btn--quiet"), btn(c, "agent_disconnect", {}, undefined, "ui-btn--quiet")))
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
