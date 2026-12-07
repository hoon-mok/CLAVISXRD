// SPDX-License-Identifier: Apache-2.0
// <xrd-demo cli lang theme start paused>: plays an agent CLI linking with the page and working in it. The tool calls,
// their arguments and the page's answers come verbatim from a real session (session.json); the page side shows the
// page's own screenshots of that session. The agent's words are written for the demo, and the demo says so.
import { t } from "../i18n";
import type { AgentCli } from "../link";
import { provider, setupOf, type Provider } from "./providers";
import raw from "./session.json?raw";

interface Call {
  args: Record<string, unknown>;
  text: string;
  ms: number;
}
export interface Session {
  capturedAt: string;
  site: string;
  code: string;
  calls: { unlinked: string; linked: string; load_sample: Call; add_phase: Call; run_fit: Call };
}
export const SESSION = JSON.parse(raw) as Session;

/** What the CLI printed for its add line in the proven runs (evidence task-1). */
const ADDED: Record<AgentCli, string[]> = {
  claude: ["Added stdio MCP server clavisxrd with command: npx -y clavisxrd-bridge mcp to local config"],
  codex: ["Added global MCP server 'clavisxrd'."],
  antigravity: ['Added MCP server "clavisxrd" (stdio)'],
  opencode: [],
};

/** Where on a 1280 × 800 screenshot each step changed the page. */
type Rect = { x: number; y: number; w: number; h: number };
const FOCUS: Record<"link" | "plot" | "tree" | "results", Rect> = {
  link: { x: 880, y: 170, w: 392, h: 330 },
  plot: { x: 262, y: 170, w: 620, h: 330 },
  tree: { x: 8, y: 170, w: 256, h: 300 },
  results: { x: 262, y: 505, w: 620, h: 290 },
};
const SHOTS = [0, 1, 2, 4] as const;
const CHAPTERS = ["dmC1", "dmC2", "dmC3", "dmC4", "dmC5"] as const;
const W = 1280;
const H = 800;

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const cut = (s: string, n = 96) => (s.length > n ? `${s.slice(0, n)}…` : s);
const span = (cls: string, text: string) => `<span class="${cls}">${esc(text)}</span>`;

/** How each CLI draws its screen, close to how it looks, in the page's own colours. */
interface Look {
  banner(p: Provider): string;
  user(text: string): string;
  call(name: string, args: Record<string, unknown>): string;
  result(text: string): string;
  say(text: string): string;
  busy(): string;
  input(text: string): string;
}
const argText = (args: Record<string, unknown>, sep = ": ") =>
  Object.entries(args)
    .map(([k, v]) => `${k}${sep}${JSON.stringify(v)}`)
    .join(", ");
const LOOKS: Record<AgentCli, Look> = {
  claude: {
    banner: (p) => `<div class="box c-claude">${span("hue", "✻")} ${span("b", p.name)} ${span("dim", `v${p.version}`)}\n  ${span("dim", "~/my-project")}</div>`,
    user: (s) => `<div class="user">${span("dim", ">")} ${esc(s)}</div>`,
    call: (n, a) => `<div>${span("pos", "●")} ${span("b", `clavisxrd - ${n} (MCP)`)}${span("dim", `(${argText(a)})`)}</div>`,
    result: (s) => `<div class="dim">  ⎿  ${esc(cut(s))}</div>`,
    say: (s) => `<div>${span("ink", "●")} ${esc(s)}</div>`,
    busy: () => `<div class="hue">✻ ${esc(t("dmThinking"))}</div>`,
    input: (s) => `<div class="in box">${span("dim", ">")} ${esc(s)}<i class="caret"></i></div>`,
  },
  codex: {
    banner: (p) => `<div class="box">${span("b", ">_")} ${span("b", p.name)} ${span("dim", `(v${p.version})`)}\n${span("dim", "directory: ~/my-project")}</div>`,
    user: (s) => `<div class="user">${span("dim", "›")} ${esc(s)}</div>`,
    call: (n, a) => `<div>${span("dim", "•")} ${span("b", "Called")} ${span("acc", `clavisxrd.${n}`)}${span("dim", `(${JSON.stringify(a)})`)}</div>`,
    result: (s) => `<div class="dim">  └ ${esc(cut(s))}</div>`,
    say: (s) => `<div>${span("dim", "•")} ${esc(s)}</div>`,
    busy: () => `<div>${span("dim", "•")} ${span("b", t("dmThinking"))} ${span("dim", "(esc to interrupt)")}</div>`,
    input: (s) => `<div class="in">${span("b", "›")} ${esc(s)}<i class="caret"></i></div>`,
  },
  antigravity: {
    banner: (p) => `<div>${span("acc b", "Antigravity")} ${span("vio b", "CLI")} ${span("dim", `v${p.version}`)}\n${span("dim", "~/my-project")}</div>`,
    user: (s) => `<div class="user">${span("vio", ">")} ${esc(s)}</div>`,
    call: (n, a) => `<div class="box gbox">${span("pos", "✓")}  ${span("b", n)} ${span("dim", `(clavisxrd MCP Server) ${JSON.stringify(a)}`)}</div>`,
    result: (s) => `<div class="dim gres">${esc(cut(s))}</div>`,
    say: (s) => `<div>${span("vio", "✦")} ${esc(s)}</div>`,
    busy: () => `<div>${span("acc", "⠋")} ${esc(t("dmThinking"))}</div>`,
    input: (s) => `<div class="in box">${span("vio", ">")} ${esc(s)}<i class="caret"></i></div>`,
  },
  opencode: {
    banner: (p) => `<div>${span("b", "opencode")} ${span("dim", p.version)}\n${span("dim", "~/my-project")}</div>`,
    user: (s) => `<div class="user oc">${esc(s)}</div>`,
    call: (n, a) => `<div>${span("acc", "⚙")} ${span("b", `clavisxrd_${n}`)} ${span("dim", argText(a, "="))}</div>`,
    result: (s) => `<div class="dim">  ${esc(cut(s))}</div>`,
    say: (s) => `<div>${esc(s)}</div>`,
    busy: () => `<div>${span("acc", "⠋")} ${esc(t("dmThinking"))}</div>`,
    input: (s) => `<div class="in oc">${esc(s)}<i class="caret"></i></div>`,
  },
};

const STYLE = `
:host{display:block;container-type:inline-size;font-family:var(--font-mono);color:var(--c-ink)}
*{box-sizing:border-box}
.stage{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.25fr);gap:var(--sp-8);align-items:stretch}
@container (max-width:640px){.stage{grid-template-columns:minmax(0,1fr)}}
.win{border:var(--bw-surface) solid var(--c-line-strong);background:var(--c-sunken);display:flex;flex-direction:column;min-width:0}
.bar{display:flex;align-items:center;gap:var(--sp-8);padding:var(--sp-4) var(--sp-8);border-bottom:var(--bw-rule) solid var(--c-line);font-size:var(--fs-xs);color:var(--c-ink-3);min-height:28px}
.bar img{width:14px;height:14px;object-fit:contain}
.bar .t{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.screen{flex:1 1 0;min-height:0;overflow:hidden;display:flex;flex-direction:column;justify-content:flex-end;padding:var(--sp-8) var(--sp-12);font-size:var(--fs-xs);line-height:1.5;white-space:pre-wrap;overflow-wrap:anywhere}
@container (max-width:640px){.screen{flex:none;height:230px}}
.screen>div{flex:none;margin:0 0 var(--sp-4)}
.b{font-weight:var(--fw-strong)}.dim{color:var(--c-ink-3)}.ink{color:var(--c-ink)}.pos{color:var(--c-positive)}.acc{color:var(--c-accent-ink)}.vio{color:var(--c-chart-4)}.hue{color:var(--c-chart-5)}.neg{color:var(--c-negative)}
.box{border:var(--bw-rule) solid var(--c-line-strong);padding:var(--sp-4) var(--sp-8)}
.c-claude{border-color:var(--c-chart-5)}
.gbox{border-color:var(--c-line-strong)}
.gres{padding-left:var(--sp-12)}
.user{background:var(--c-surface);padding:var(--sp-4) var(--sp-8)}
.user.oc,.in.oc{border-left:3px solid var(--c-accent);display:block;color:var(--c-ink);font-size:var(--fs-xs);padding:var(--sp-4) var(--sp-8);min-height:0}
.in{margin-top:var(--sp-4)}
.caret{display:inline-block;width:.6em;height:1.1em;vertical-align:text-bottom;background:var(--c-ink-2);margin-left:1px}
.shell .p{color:var(--c-accent-ink)}
.view{position:relative;overflow:hidden;aspect-ratio:16/10;background:var(--c-canvas)}
.shot{position:absolute;left:0;top:0;width:${W}px;height:${H}px;transform-origin:0 0;transition:transform 900ms var(--ease)}
.shot img{position:absolute;inset:0;width:100%;height:100%;opacity:0;transition:opacity 400ms var(--ease)}
.shot img.on{opacity:1}
.ring{position:absolute;border:3px solid var(--c-accent);opacity:0;transition:opacity 300ms var(--ease),left 0s,top 0s}
.ring.on{opacity:1}
.pair{position:absolute;inset:0;display:grid;place-items:center;background:var(--c-surface);transition:opacity 300ms var(--ease)}
.pair.off{opacity:0;pointer-events:none}
.card{width:min(78%,360px);border:var(--bw-surface) solid var(--c-line-strong);background:var(--c-canvas);font-size:var(--fs-sm)}
.card .tabs{display:flex;gap:var(--sp-12);padding:var(--sp-8) var(--sp-12);border-bottom:var(--bw-rule) solid var(--c-line);color:var(--c-ink-3);font-size:var(--fs-xs)}
.card .tabs b{color:var(--c-ink);border-bottom:2px solid var(--c-accent)}
.card .body{padding:var(--sp-12);display:grid;gap:var(--sp-8)}
.card .st{color:var(--c-ink-3);font-size:var(--fs-xs)}
.card .row{display:flex;gap:var(--sp-8);align-items:end}
.card label{flex:1;display:grid;gap:var(--sp-4);font-size:var(--fs-xs);color:var(--c-ink-2)}
.card .field{border:var(--bw-control) solid var(--c-control);background:var(--c-surface);padding:var(--sp-4) var(--sp-8);min-height:30px;letter-spacing:.12em;color:var(--c-ink)}
.card .field.focus{outline:2px solid var(--c-focus);outline-offset:1px}
.card .go{border:var(--bw-control) solid var(--c-accent);background:var(--c-accent);color:var(--c-on-accent);padding:var(--sp-4) var(--sp-12);min-height:30px;font-weight:var(--fw-strong)}
.card .go.press{transform:translateY(1px);background:var(--c-accent-hover)}
.cursor{position:absolute;left:0;top:0;width:18px;height:18px;transition:transform 700ms var(--ease);pointer-events:none;z-index:3}
.cursor svg{width:18px;height:18px;fill:var(--c-ink);stroke:var(--c-canvas);stroke-width:1.5}
.ctl{display:flex;flex-wrap:wrap;align-items:center;gap:var(--sp-8);margin-top:var(--sp-8)}
button{font:inherit;font-size:var(--fs-xs);color:var(--c-ink);background:var(--c-surface);border:var(--bw-control) solid var(--c-line-strong);padding:var(--sp-4) var(--sp-8);min-height:28px;cursor:pointer;border-radius:0}
button:hover{border-color:var(--c-accent)}
button:focus-visible{outline:2px solid var(--c-focus);outline-offset:2px}
ol{display:flex;gap:0;list-style:none;margin:0;padding:0;flex:1;min-width:0}
ol li{flex:1;min-width:0}
ol button{width:100%;border-width:0 0 3px;border-color:var(--c-line);background:transparent;color:var(--c-ink-3);text-align:left;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
ol button[aria-current=step]{border-color:var(--c-accent);color:var(--c-ink)}
ol button.done{border-color:var(--c-accent-wash);color:var(--c-ink-2)}
.note{margin:var(--sp-8) 0 0;font-family:var(--font-text);font-size:var(--fs-xs);color:var(--c-ink-3);line-height:var(--lh-body)}
.sr{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}
.still .shot,.still .ring,.still .cursor,.still .pair,.still .shot img{transition:none}
`;

class Abort extends Error {}

/** Tests run without a DOM; there the element is never defined. */
const Base = (typeof HTMLElement === "undefined" ? class {} : HTMLElement) as typeof HTMLElement;

export class DemoElement extends Base {
  static observedAttributes = ["cli", "lang", "theme", "start", "paused"];
  #root = this.attachShadow({ mode: "open" });
  #run = 0;
  #playing = false;
  #userPaused = false;
  #hidden = true;
  #skipTo = -1;
  /** The chapter the demo holds on, done; -1 while it plays. */
  #holdAt = -1;
  #chapter = 0;
  #lines: string[] = [];
  #input: string | null = null;
  #busy = false;
  #shell = true;
  #focus: Rect | null = null;
  #built = false;
  #seen: IntersectionObserver | null = null;
  /** Taken out of the page while playing: plays again once it is back and seen. */
  #cut = false;
  #sized: ResizeObserver | null = null;
  /** The cursor's place, as fractions of the view: put back when the view first gets a size. */
  #cur: [number, number] = [0.86, 0.9];
  /** The chapter the user chose, said once by the live region; autoplay says nothing. */
  #say = -1;
  #timer = 0;

  get #p() {
    return provider((this.getAttribute("cli") as AgentCli) ?? "claude");
  }
  get #still() {
    return document.documentElement.dataset.motion === "reduce";
  }
  #$<T extends Element>(sel: string) {
    return this.#root.querySelector(sel) as T;
  }

  connectedCallback() {
    if (!this.#built) this.#build();
    this.#seen = new IntersectionObserver((entries) => {
      this.#hidden = !entries[entries.length - 1].isIntersecting;
      if (!this.#hidden && !this.#playing && (this.#run === 0 || this.#cut) && !this.#still) this.#play(this.#startAt());
    });
    this.#seen.observe(this);
    this.#sized = new ResizeObserver(() => {
      this.#place();
      this.#moveCursor(...this.#cur, true);
    });
    this.#sized.observe(this.#$(".view"));
    if (this.#still) this.#jump(this.#startAt(), false);
  }

  disconnectedCallback() {
    this.#seen?.disconnect();
    this.#sized?.disconnect();
    this.#run++;
    this.#cut = this.#playing;
    this.#playing = false;
    clearTimeout(this.#timer);
  }

  attributeChangedCallback(name: string, old: string | null, now: string | null) {
    if (!this.#built || old === now) return;
    if (name === "paused") return this.#controls();
    this.#images();
    if (name === "theme") return;
    // Another CLI, language or start: begin again from where the demo is asked to start.
    this.#jump(this.#startAt(), !this.#still && !this.#userPaused);
  }

  #startAt() {
    const n = Number(this.getAttribute("start") ?? 0);
    return Number.isInteger(n) && n >= 0 && n < CHAPTERS.length ? n : 0;
  }

  #build() {
    this.#built = true;
    // The page allows no inline <style> (its CSP says style-src 'self'); a constructed sheet is not inline markup.
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(STYLE);
    this.#root.adoptedStyleSheets = [sheet];
    this.#root.innerHTML = `<div class="stage" aria-hidden="true">
  <div class="win term"><div class="bar"><img alt=""><span class="t"></span></div><div class="screen"></div></div>
  <div class="win"><div class="bar"><span class="t">clavisxrd.vercel.app</span></div>
    <div class="view"><div class="shot">${SHOTS.map((n) => `<img alt="" data-n="${n}" decoding="async">`).join("")}<div class="ring"></div></div>
      <div class="pair"><div class="card"><div class="tabs"><span></span><span></span><b></b></div><div class="body"><div class="st"></div><div class="row"><label><span class="lab"></span><div class="field"></div></label><div class="go"></div></div></div></div></div>
      <div class="cursor"><svg viewBox="0 0 18 18"><path d="M2 1 L2 15 L6 11.5 L9 17 L11.5 16 L8.6 10.4 L13.5 10.4 Z"/></svg></div>
    </div></div>
</div>
<div class="ctl"><button class="pp" type="button"></button><ol></ol></div>
<p class="note"></p><p class="sr" aria-live="polite"></p>`;
    this.#$(".pp").addEventListener("click", () => {
      if (this.#playing && !this.#userPaused) {
        this.#userPaused = true;
        this.#controls();
      } else if (this.#playing) {
        this.#userPaused = false;
        this.#controls();
      } else {
        this.#userPaused = false;
        this.#play(this.#chapter >= CHAPTERS.length - 1 ? 0 : this.#chapter);
      }
    });
    this.#$("ol").addEventListener("click", (e) => {
      const b = (e.target as Element).closest<HTMLButtonElement>("button[data-c]");
      if (!b) return;
      this.#say = Number(b.dataset.c);
      this.#jump(this.#say, !this.#still && !this.#userPaused);
    });
    this.#images();
    this.#reset();
  }

  #images() {
    const theme = this.getAttribute("theme") === "light" ? "light" : "dark";
    const lang = this.getAttribute("lang") === "ko" ? "ko" : "en";
    this.#$<HTMLImageElement>(".term .bar img").src = theme === "light" ? this.#p.logo.light : this.#p.logo.dark;
    for (const img of this.#root.querySelectorAll<HTMLImageElement>(".shot img")) img.src = `${import.meta.env.BASE_URL}guide/${lang}-${theme}-${img.dataset.n}.webp`;
  }

  /** The screen before the first chapter. */
  #reset() {
    const p = this.#p;
    this.#$(".term .bar .t").textContent = `${p.name} · ~/my-project`;
    const tabs = this.#root.querySelectorAll(".card .tabs > *");
    [t("side_inspect"), t("side_params"), t("gAgent")].forEach((s, i) => (tabs[i].textContent = s));
    this.#$(".card .st").textContent = t("lkOff");
    this.#$(".card .lab").textContent = t("dmCode");
    this.#$(".card .go").textContent = t("lkPair");
    this.#$(".field").textContent = "";
    this.#$(".field").classList.remove("focus");
    this.#$(".pair").classList.remove("off");
    this.#lines = [];
    this.#input = null;
    this.#busy = false;
    this.#shell = true;
    this.#focus = null;
    this.#$(".note").textContent = t("dmNote", { date: SESSION.capturedAt.slice(0, 10) });
    this.#moveCursor(0.86, 0.9, true);
    this.#draw();
    this.#show(-1, null);
    this.#controls();
  }

  #controls() {
    const pp = this.#$(".pp");
    pp.textContent = this.#playing && !this.#paused() ? t("dmPause") : this.#chapter >= CHAPTERS.length - 1 && !this.#playing ? t("dmAgain") : t("dmPlay");
    const ol = this.#$("ol");
    if (!ol.childElementCount) ol.innerHTML = CHAPTERS.map((_, i) => `<li><button type="button" data-c="${i}"></button></li>`).join("");
    ol.querySelectorAll("button").forEach((b, i) => {
      b.textContent = `${i + 1} ${t(CHAPTERS[i])}`;
      b.classList.toggle("done", i < this.#chapter);
      if (i === this.#chapter) b.setAttribute("aria-current", "step");
      else b.removeAttribute("aria-current");
    });
    this.#root.querySelector(".stage")?.classList.toggle("still", this.#still);
    this.setAttribute("aria-label", t("dmLabel", { name: this.#p.name }));
    this.setAttribute("role", "group");
  }

  #paused() {
    return this.#userPaused || this.#hidden || this.hasAttribute("paused");
  }

  /* ---------- the clock ---------- */

  #frame(): Promise<number> {
    return new Promise((ok) => {
      const t0 = performance.now();
      requestAnimationFrame(() => ok(performance.now() - t0));
    });
  }

  async #wait(ms: number, run: number) {
    if (this.#skipping()) return;
    let left = ms;
    while (left > 0) {
      if (this.#paused()) {
        await new Promise((ok) => setTimeout(ok, 200));
        if (run !== this.#run) throw new Abort();
        continue;
      }
      const dt = await this.#frame();
      if (run !== this.#run) throw new Abort();
      if (!this.#paused()) left -= dt;
    }
  }

  #skipping() {
    return this.#chapter < this.#skipTo;
  }

  async #type(text: string, perChar: number, run: number, into: (s: string) => void) {
    if (this.#skipping() || this.#still) return into(text);
    for (let i = 1; i <= text.length; i++) {
      into(text.slice(0, i));
      this.#draw();
      await this.#wait(perChar, run);
    }
  }

  /** Plays from chapter n, or shows chapter n done and holds there. */
  #jump(n: number, play: boolean) {
    this.#play(n, !play);
  }

  #play(from: number, hold = false) {
    this.#cut = false;
    const run = ++this.#run;
    clearTimeout(this.#timer);
    this.#holdAt = hold ? from : -1;
    this.#skipTo = hold ? from + 1 : from;
    this.#chapter = 0;
    this.#playing = !hold;
    this.#reset();
    this.#script(run)
      .then(() => {
        if (run !== this.#run) return;
        this.#playing = false;
        this.#controls();
        // Plays again after a pause, while it is seen and nobody stopped it.
        if (!hold && !this.#still) this.#timer = window.setTimeout(() => run === this.#run && !this.#paused() && this.#play(this.#startAt()), 7000);
      })
      .catch((e) => {
        if (!(e instanceof Abort)) throw e;
      });
  }

  async #enter(n: number, run: number) {
    if (run !== this.#run) throw new Abort();
    // Holding: the chapter before this one is done, and the screen stays there.
    if (this.#holdAt >= 0 && n > this.#holdAt) return this.#halt();
    this.#chapter = n;
    this.#controls();
    if (n === this.#say) {
      this.#$(".sr").textContent = `${n + 1}. ${t(CHAPTERS[n])}`;
      this.#say = -1;
    }
  }

  #halt(): never {
    this.#chapter = this.#holdAt;
    this.#playing = false;
    this.#draw();
    this.#controls();
    throw new Abort();
  }

  /* ---------- the story ---------- */

  async #script(run: number) {
    const p = this.#p;
    const look = LOOKS[p.id];
    const s = SESSION.calls;
    const say = (html: string) => (this.#lines.push(html), this.#draw());
    const prompt = `<span class="p">~/my-project</span> $ `;
    const shell = async (cmd: string) => {
      let line = "";
      const i = this.#lines.push("") - 1;
      await this.#type(cmd, 26, run, (x) => {
        line = x;
        this.#lines[i] = `<div class="shell">${prompt}${esc(line)}</div>`;
      });
      this.#draw();
      await this.#wait(350, run);
    };
    const ask = async (text: string) => {
      this.#input = "";
      await this.#type(text, 32, run, (x) => (this.#input = x));
      this.#draw();
      await this.#wait(400, run);
      this.#input = "";
      say(look.user(text));
    };
    const think = async (ms: number) => {
      this.#busy = true;
      this.#draw();
      await this.#wait(ms, run);
      this.#busy = false;
    };
    const tool = async (name: string, args: Record<string, unknown>, text: string, ms: number) => {
      await think(Math.max(700, Math.min(ms, 2600)));
      say(look.call(name, args));
      await this.#wait(350, run);
      say(look.result(text));
      await this.#wait(500, run);
    };

    // 1. Add CLAVISXRD to the CLI, once.
    await this.#enter(0, run);
    await this.#wait(600, run);
    if (p.file) {
      await shell(`cat ${p.file}`);
      for (const l of setupOf(p, "https://clavisxrd.vercel.app").split("\n")) say(`<div class="dim">${esc(l)}</div>`);
      await this.#wait(900, run);
      await shell(`${p.cmd} mcp list`);
      say(`<div>${span("pos", "✓")} clavisxrd ${span("pos", "connected")}\n    ${span("dim", "npx -y clavisxrd-bridge mcp")}</div>`);
    } else {
      await shell(setupOf(p, "https://clavisxrd.vercel.app"));
      for (const l of ADDED[p.id]) say(`<div class="dim">${esc(l)}</div>`);
    }
    await this.#wait(1400, run);

    // 2. Start it and ask for the link; the bridge gives a code.
    await this.#enter(1, run);
    await shell(p.cmd);
    this.#lines = [look.banner(p)];
    this.#shell = false;
    this.#input = "";
    this.#draw();
    await this.#wait(700, run);
    await ask(t("dmUserLink"));
    await tool("link_status", {}, s.unlinked, 900);
    say(look.say(t("dmSayCode", { code: SESSION.code })));
    await this.#wait(1500, run);

    // 3. The code is typed in the page, and the page links.
    await this.#enter(2, run);
    await this.#moveCursorTo(".field", run);
    this.#$(".field").classList.add("focus");
    await this.#type(SESSION.code, 110, run, (x) => (this.#$(".field").textContent = x));
    await this.#wait(300, run);
    await this.#moveCursorTo(".go", run);
    this.#$(".go").classList.add("press");
    await this.#wait(220, run);
    this.#$(".go").classList.remove("press");
    this.#$(".pair").classList.add("off");
    this.#show(0, FOCUS.link);
    this.#moveCursor(0.95, 0.95, false);
    await this.#wait(1100, run);
    await ask(t("dmUserDone"));
    await tool("link_status", {}, s.linked, 700);
    say(look.say(t("dmSayLinked", { site: SESSION.site })));
    await this.#wait(1200, run);

    // 4. One request in plain words; the agent runs the page's commands and the page moves with it.
    await this.#enter(3, run);
    this.#show(0, null);
    await ask(t("dmUserWork"));
    await tool("load_sample", s.load_sample.args, s.load_sample.text, s.load_sample.ms + 900);
    this.#show(1, FOCUS.plot);
    await this.#wait(1500, run);
    await tool("add_phase", s.add_phase.args, s.add_phase.text, s.add_phase.ms + 900);
    this.#show(2, FOCUS.tree);
    await this.#wait(1500, run);
    await tool("run_fit", s.run_fit.args, s.run_fit.text, s.run_fit.ms);
    this.#show(3, FOCUS.results);
    await this.#wait(1800, run);

    // 5. The agent reads the answers back.
    await this.#enter(4, run);
    this.#show(3, null);
    await think(900);
    const fit = JSON.parse(s.run_fit.text) as { rwp: number; gof: number; occupancy: { cages: { theta: number; sigma: number }[]; hydration: { number: number; sigma: number }[] } };
    const cage = fit.occupancy.cages[0];
    const hyd = fit.occupancy.hydration[0];
    say(look.say(t("dmSayResult", { rwp: fit.rwp.toFixed(2), gof: fit.gof.toFixed(2), theta: cage.theta.toFixed(3), sigma: cage.sigma.toFixed(3), n: hyd.number.toFixed(2), nsigma: hyd.sigma.toFixed(2) })));
    await this.#wait(400, run);
    if (this.#holdAt >= 0) this.#halt();
  }

  /* ---------- drawing ---------- */

  #draw() {
    const look = LOOKS[this.#p.id];
    const tail = this.#busy ? look.busy() : "";
    const input = !this.#shell && this.#input !== null && !this.#busy ? look.input(this.#input) : "";
    this.#$(".screen").innerHTML = this.#lines.join("") + tail + input;
  }

  /** Shows screenshot i (-1: the pairing card) and zooms on a part of it. */
  #show(i: number, focus: Rect | null) {
    this.#focus = focus;
    this.#root.querySelector(".stage")?.classList.toggle("still", this.#still || this.#skipping());
    this.#root.querySelectorAll(".shot img").forEach((img, n) => img.classList.toggle("on", n === i));
    const ring = this.#$<HTMLElement>(".ring");
    ring.classList.toggle("on", !!focus);
    if (focus) Object.assign(ring.style, { left: `${focus.x - 6}px`, top: `${focus.y - 6}px`, width: `${focus.w + 12}px`, height: `${focus.h + 12}px` });
    this.#place();
  }

  #place() {
    const view = this.#$<HTMLElement>(".view");
    const vw = view.clientWidth;
    const vh = view.clientHeight;
    if (!vw || !vh) return;
    const base = Math.min(vw / W, vh / H);
    let scale = base;
    let x = (vw - W * base) / 2;
    let y = (vh - H * base) / 2;
    const f = this.#focus;
    if (f) {
      scale = Math.min(vw / (f.w + 48), vh / (f.h + 48), base * 2.4);
      x = vw / 2 - (f.x + f.w / 2) * scale;
      y = vh / 2 - (f.y + f.h / 2) * scale;
      x = Math.min(0, Math.max(vw - W * scale, x));
      y = Math.min(0, Math.max(vh - H * scale, y));
    }
    this.#$<HTMLElement>(".shot").style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
  }

  #moveCursor(fx: number, fy: number, instant: boolean) {
    const view = this.#$<HTMLElement>(".view");
    const c = this.#$<HTMLElement>(".cursor");
    this.#cur = [fx, fy];
    if (instant || this.#still || this.#skipping()) c.style.transition = "none";
    c.style.transform = `translate(${fx * view.clientWidth}px, ${fy * view.clientHeight}px)`;
    void c.offsetWidth;
    c.style.transition = "";
  }

  async #moveCursorTo(sel: string, run: number) {
    const view = this.#$<HTMLElement>(".view").getBoundingClientRect();
    const r = this.#$<HTMLElement>(sel).getBoundingClientRect();
    if (!view.width) return;
    this.#moveCursor((r.left + r.width * 0.5 - view.left) / view.width, (r.top + r.height * 0.6 - view.top) / view.height, false);
    await this.#wait(750, run);
  }
}

if (typeof customElements !== "undefined" && !customElements.get("xrd-demo")) customElements.define("xrd-demo", DemoElement);
