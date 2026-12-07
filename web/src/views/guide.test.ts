// SPDX-License-Identifier: Apache-2.0
// The Agent link tab and the connection guide: the four CLIs, their proven lines, the demo's real session and the
// catalogue of commands an agent may run.
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "../app";
import { createCommands, type Host } from "../commands/core";
import { SESSION } from "../guide/demo";
import { PROVIDERS, setupOf } from "../guide/providers";
import { setLang } from "../i18n";
import { AGENT_CLIS, HOME } from "../link";
import type { Settings } from "../settings";
import { commandsIn, textOf, type VNode } from "../ui/vdom";
import { GUIDE_STEPS, guideView } from "./guide";
import { linkView } from "./link";

const settings: Settings = { theme: "system", lang: "en", motion: "auto", ticks: true, scene: true, lens: true, preset: "brand", toured: true };
const host: Host = {
  pick: async () => null,
  pickMany: async () => [],
  download: () => {},
  sample: async (name) => new File([""], name),
  applySettings: () => {},
  resetSettings: () => {},
  resetLayout: () => {},
  startTour: () => {},
  figure: async (format) => ({ blob: new Blob(["x"]), name: `plot.${format}` }),
  hasPlot: () => true,
  reducedScreen: () => false,
};

let app: App;
let cmds: ReturnType<typeof createCommands>;
const ctx = () => ({ app, reg: cmds.reg });
const all = (n: VNode): VNode[] => [n, ...n.kids.flatMap((k) => (typeof k === "string" ? [] : all(k)))];

beforeEach(() => {
  setLang("en");
  app = new App({ ...settings });
  cmds = createCommands(app, host);
});

describe("the agent CLIs", () => {
  it("are the four the guide names, each with its proven line and a logo for both themes", () => {
    expect(PROVIDERS.map((p) => p.id)).toEqual([...AGENT_CLIS]);
    expect(PROVIDERS.map((p) => p.name)).toEqual(["Claude Code", "Codex CLI", "Antigravity CLI", "OpenCode"]);
    for (const p of PROVIDERS) expect(p.logo.light && p.logo.dark, p.id).toMatch(/\.svg/);
    const lines = Object.fromEntries(PROVIDERS.map((p) => [p.id, setupOf(p, HOME)]));
    expect(lines.claude).toBe("claude mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(lines.codex).toBe("codex mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(lines.antigravity).toBe("agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(JSON.parse(lines.opencode).mcp.clavisxrd).toEqual({ type: "local", command: ["npx", "-y", "clavisxrd-bridge", "mcp"] });
  });

  it("are chosen in the tab, which then shows that CLI's line and its demo", async () => {
    const pickers = all(linkView(ctx())).filter((n) => n.props.class === "xrd-cli");
    expect(pickers.map((n) => n.props["aria-pressed"])).toEqual(["true", "false", "false", "false"]);
    expect(await cmds.reg.run("link_cli", { cli: "antigravity" })).toMatchObject({ ok: true });
    const view = linkView(ctx());
    expect(textOf(view)).toContain("agy mcp add clavisxrd -- npx -y clavisxrd-bridge mcp");
    expect(all(view).find((n) => n.tag === "xrd-demo")?.props.cli).toBe("antigravity");
    expect(textOf(view)).not.toContain("bridge/bin");
  });

  it("are not a tool for agents, nor is the guide", () => {
    const tools = cmds.reg.tools().map((x) => x.name);
    expect(tools).not.toContain("link_cli");
    expect(tools).not.toContain("connect_guide");
  });
});

describe("a failed pairing", () => {
  it("is explained in the panel, with the browser's permission when the bridge did not answer", () => {
    app.link.failed = { unreachable: true, message: "no answer" };
    expect(textOf(linkView(ctx()))).toContain("Chrome asks once whether this site may reach devices on your local network");
    app.link.failed = { unreachable: false, message: "wrong pairing code" };
    expect(textOf(linkView(ctx()))).toContain("The bridge did not take the code: wrong pairing code.");
  });
});

describe("the guide", () => {
  it("opens at a step and moves between its five steps", async () => {
    expect(app.connectStep).toBeNull();
    await cmds.reg.run("connect_guide", {});
    expect(app.connectStep).toBe(0);
    const ids = commandsIn(guideView(ctx())).filter((c) => c.id === "connect_guide");
    expect(ids.slice(0, GUIDE_STEPS.length).map((c) => (c.args as { step: number }).step)).toEqual([0, 1, 2, 3, 4]);
    expect((await cmds.reg.run("connect_guide", { step: 5 })).ok).toBe(false);
    const guide = cmds.reg.list().find((x) => x.id === "connect_guide");
    expect((guide?.args.properties?.step as { maximum?: number }).maximum).toBe(GUIDE_STEPS.length - 1);
  });

  it("shows the real session word for word", async () => {
    await cmds.reg.run("connect_guide", { step: 3 });
    const text = textOf(guideView(ctx()));
    for (const answer of [SESSION.calls.unlinked, SESSION.calls.load_sample.text, SESSION.calls.add_phase.text, SESSION.calls.run_fit.text]) expect(text).toContain(answer);
    expect(JSON.parse(SESSION.calls.run_fit.text)).toMatchObject({ converged: true });
  });

  it("lists every command an agent may run, and only those, as the agent's", async () => {
    await cmds.reg.run("connect_guide", { step: 4 });
    const view = guideView(ctx());
    const [agentSide, userSide] = all(view).filter((n) => n.tag === "section" && n.kids.some((k) => typeof k !== "string" && k.props.class === "xrd-block__title"));
    const codes = (n: VNode) => all(n).filter((x) => x.tag === "code").map(textOf).sort();
    expect(codes(agentSide)).toEqual(cmds.reg.tools().map((x) => x.name).sort());
    expect(codes(userSide)).toEqual(cmds.reg.list().filter((x) => x.noAgent).map((x) => x.id).sort());
  });
});
