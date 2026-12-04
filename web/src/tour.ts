// SPDX-License-Identifier: Apache-2.0
// Guided tour: four shades leave a hole over the current target, a 2px frame marks it, and a card explains it.
// The rest of the page is inert while the tour runs, so focus and screen readers stay in the card.
import { t, type Key } from "./i18n";

/** A hands-on action inside a step: load a sample, pick a file, switch something on. */
export interface StepAction {
  label: Key;
  primary?: boolean;
  /** When set, the button opens a file chooser with this accept list and passes the chosen file to run. */
  accept?: string;
  /** Resolves to the status line shown after it worked; a rejection shows the error instead. */
  run: (file?: File) => Promise<string>;
}

export interface Step {
  title: Key;
  body: Key;
  /** The element to frame; none centres the card over a full shade. */
  target?: () => HTMLElement | null;
  /** Runs before the step is shown, for example to switch tabs. */
  before?: () => void;
  /** An element inside the target to scroll into view, within its own scrolling panel, when the step shows and while its actions run. */
  reveal?: () => HTMLElement | null;
  actions?: StepAction[];
}

const PAD = 8;
const GAP = 16;
const CARD_W = 360;

export function startTour(steps: Step[], opts: { reduced: () => boolean; onEnd: () => void }) {
  const opener = document.activeElement as HTMLElement | null;
  const root = document.createElement("div");
  root.className = "xrd-tour";
  const shades = Array.from({ length: 4 }, () => {
    const d = document.createElement("div");
    d.className = "xrd-tour__shade";
    root.append(d);
    return d;
  });
  const ring = document.createElement("div");
  ring.className = "xrd-tour__ring";
  ring.setAttribute("aria-hidden", "true");
  const card = document.createElement("section");
  card.className = "xrd-tour__card";
  card.setAttribute("role", "dialog");
  card.setAttribute("aria-modal", "true");
  card.setAttribute("aria-labelledby", "tour-title");
  card.setAttribute("aria-describedby", "tour-body");
  card.innerHTML = `
    <div class="xrd-tour__head"><span class="ui-label" id="tour-count"></span><button type="button" class="ui-btn ui-btn--sm ui-btn--quiet" data-act="skip"></button></div>
    <h2 class="xrd-tour__title" id="tour-title"></h2>
    <p class="xrd-tour__body" id="tour-body"></p>
    <div class="xrd-tour__try" hidden>
      <div class="xrd-tour__try-btns"></div>
      <p class="xrd-tour__status" role="status" aria-live="polite"></p>
    </div>
    <div class="xrd-tour__foot">
      <ol class="xrd-tour__dots" aria-hidden="true"></ol>
      <div class="xrd-tour__actions">
        <button type="button" class="ui-btn ui-btn--sm" data-act="back"></button>
        <button type="button" class="ui-btn ui-btn--sm ui-btn--primary" data-act="next"></button>
      </div>
    </div>`;
  root.append(ring, card);
  const q = <T extends HTMLElement>(s: string) => card.querySelector(s) as T;
  const dots = q<HTMLOListElement>(".xrd-tour__dots");
  dots.replaceChildren(...steps.map(() => document.createElement("li")));

  const inertEls = [...document.body.children].filter((el) => el !== root) as HTMLElement[];
  inertEls.forEach((el) => (el.inert = true));
  document.body.append(root);
  document.documentElement.classList.add("xrd-touring");

  let i = 0;
  let raf = 0;
  /** Status line per step, kept so Back shows what was already loaded. */
  const statuses = new Map<number, { ok: boolean | null; text: string }>();
  const picker = document.createElement("input");
  picker.type = "file";
  picker.hidden = true;
  card.append(picker);
  let target: HTMLElement | null = null;

  const bar = () => (document.querySelector(".ui-sitebar") as HTMLElement | null)?.offsetHeight ?? 0;

  function place() {
    raf = 0;
    const W = innerWidth;
    const H = innerHeight;
    const r = target?.getBoundingClientRect();
    const narrow = W < 700;
    root.classList.toggle("is-narrow", narrow);
    if (!r) {
      shades.forEach((s, k) => Object.assign(s.style, k ? { width: "0", height: "0" } : { left: "0", top: "0", width: `${W}px`, height: `${H}px` }));
      ring.hidden = true;
      Object.assign(card.style, { left: `${Math.max(16, (W - Math.min(CARD_W + 120, W - 32)) / 2)}px`, top: narrow ? "" : `${H * 0.24}px`, width: narrow ? "" : `${Math.min(CARD_W + 120, W - 32)}px` });
      root.classList.toggle("is-centre", true);
      return;
    }
    root.classList.toggle("is-centre", false);
    const x0 = Math.max(0, r.left - PAD);
    const y0 = Math.max(0, r.top - PAD);
    const x1 = Math.min(W, r.right + PAD);
    const y1 = Math.min(H, r.bottom + PAD);
    const box = (s: HTMLElement, l: number, tp: number, w: number, h: number) =>
      Object.assign(s.style, { left: `${l}px`, top: `${tp}px`, width: `${Math.max(0, w)}px`, height: `${Math.max(0, h)}px` });
    box(shades[0], 0, 0, W, y0);
    box(shades[1], 0, y1, W, H - y1);
    box(shades[2], 0, y0, x0, y1 - y0);
    box(shades[3], x1, y0, W - x1, y1 - y0);
    ring.hidden = false;
    Object.assign(ring.style, { left: `${x0}px`, top: `${y0}px`, width: `${x1 - x0}px`, height: `${y1 - y0}px` });
    if (narrow) {
      Object.assign(card.style, { left: "", top: "", width: "" });
      return;
    }
    card.style.width = `${CARD_W}px`;
    const ch = card.offsetHeight;
    let w = CARD_W;
    let left: number;
    let top: number;
    if (W - x1 >= w + GAP * 2) {
      left = x1 + GAP;
      top = y0;
    } else if (x0 >= w + GAP * 2) {
      left = x0 - GAP - w;
      top = y0;
    } else if (H - y1 >= ch + GAP * 2) {
      left = x0;
      top = y1 + GAP;
    } else {
      left = x0;
      top = y0 - GAP - ch;
    }
    left = Math.min(Math.max(16, left), W - w - 16);
    top = Math.min(Math.max(bar() + 16, top), H - ch - 16);
    // A step's reveal element stays clear of the card: when the card would cover it, a wider, shorter card goes above or below it.
    const keep = steps[i].reveal?.()?.getBoundingClientRect();
    if (keep && left < keep.right && left + w > keep.left && top < keep.bottom && top + ch > keep.top) {
      w = Math.min(Math.max(CARD_W, keep.width), W - 32, 720);
      card.style.width = `${w}px`;
      const h2 = card.offsetHeight;
      left = Math.min(Math.max(16, keep.left), W - w - 16);
      top = keep.top - GAP - h2 >= 16 ? keep.top - GAP - h2 : keep.bottom + GAP;
      top = Math.min(Math.max(16, top), H - h2 - 16);
    }
    Object.assign(card.style, { left: `${left}px`, top: `${top}px`, width: `${w}px` });
  }
  const schedule = () => {
    if (!raf) raf = requestAnimationFrame(place);
  };

  /** Keeps the step's reveal element in view each frame until `until` settles, then a few frames more for the render after it. */
  let following = 0;
  function follow(until: Promise<unknown> = Promise.resolve()) {
    const run = ++following;
    const k = i;
    let left = 6;
    let done = false;
    const settle = () => (done = true);
    void until.then(settle, settle);
    const tick = () => {
      if (run !== following || k !== i || !root.isConnected) return;
      steps[k].reveal?.()?.scrollIntoView({ block: "nearest", inline: "nearest" });
      schedule();
      if (done && --left <= 0) return;
      requestAnimationFrame(tick);
    };
    if (steps[k].reveal) requestAnimationFrame(tick);
  }

  function show(k: number) {
    i = k;
    const step = steps[i];
    step.before?.();
    target = step.target?.() ?? null;
    q("#tour-count").textContent = t("tourStep", { i: i + 1, n: steps.length });
    q("#tour-title").textContent = t(step.title);
    q("#tour-body").textContent = t(step.body);
    q("[data-act=skip]").textContent = t("tourSkip");
    const back = q<HTMLButtonElement>("[data-act=back]");
    back.textContent = t("tourBack");
    back.disabled = i === 0;
    q("[data-act=next]").textContent = i === steps.length - 1 ? t("tourDone") : t("tourNext");
    [...dots.children].forEach((d, k2) => d.toggleAttribute("data-on", k2 <= i));
    drawActions(step);
    card.classList.remove("is-step");
    void card.offsetWidth;
    card.classList.add("is-step");
    if (target) {
      const r = target.getBoundingClientRect();
      const narrow = innerWidth < 700;
      // Keep the target clear of the sticky bar, and on phones clear of the card docked at the bottom.
      const room = innerHeight - bar() - (narrow ? card.offsetHeight + 24 : 32);
      const fits = r.top >= bar() + 16 && r.bottom <= bar() + room;
      if (!fits) {
        const y = scrollY + r.top - bar() - 16 - Math.max(0, (room - r.height) / 3);
        scrollTo({ top: Math.max(0, y), behavior: opts.reduced() ? "auto" : "smooth" });
      }
    }
    place();
    follow();
    q<HTMLButtonElement>("[data-act=next]").focus();
  }

  function setStatus(k: number, st: { ok: boolean | null; text: string } | null) {
    if (st) statuses.set(k, st);
    if (k !== i) return;
    const el = q(".xrd-tour__status");
    const cur = statuses.get(k);
    el.textContent = cur ? (cur.ok === null ? cur.text : `${cur.ok ? "✓" : "!"} ${cur.text}`) : "";
    el.toggleAttribute("data-ok", cur?.ok === true);
    el.toggleAttribute("data-error", cur?.ok === false);
    schedule();
  }

  function drawActions(step: Step) {
    const box = q(".xrd-tour__try");
    const btns = q(".xrd-tour__try-btns");
    box.hidden = !step.actions?.length;
    btns.replaceChildren(
      ...(step.actions ?? []).map((a) => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = `ui-btn ui-btn--sm${a.primary ? " ui-btn--primary" : ""}`;
        b.textContent = t(a.label);
        b.addEventListener("click", () => act(a, b));
        return b;
      }),
    );
    setStatus(i, null);
  }

  async function act(a: StepAction, button: HTMLButtonElement) {
    const k = i;
    let file: File | undefined;
    if (a.accept) {
      picker.accept = a.accept;
      picker.value = "";
      file = await new Promise<File | undefined>((resolve) => {
        picker.onchange = () => resolve(picker.files?.[0]);
        picker.oncancel = () => resolve(undefined);
        picker.click();
      });
      if (!file) return;
    }
    const all = [...card.querySelectorAll<HTMLButtonElement>(".xrd-tour__try-btns button")];
    all.forEach((b) => (b.disabled = true));
    setStatus(k, { ok: null, text: t("tourWorking") });
    try {
      const running = a.run(file);
      follow(running);
      setStatus(k, { ok: true, text: await running });
    } catch (e) {
      setStatus(k, { ok: false, text: t("tourErr", { err: String((e as Error)?.message ?? e) }) });
    }
    all.forEach((b) => (b.disabled = false));
    if (k === i) (statuses.get(k)?.ok ? q<HTMLButtonElement>("[data-act=next]") : button).focus();
  }

  function end() {
    removeEventListener("resize", schedule);
    removeEventListener("scroll", schedule, true);
    document.removeEventListener("keydown", onKey, true);
    cancelAnimationFrame(raf);
    inertEls.forEach((el) => (el.inert = false));
    root.remove();
    document.documentElement.classList.remove("xrd-touring");
    opener?.focus?.();
    opts.onEnd();
  }

  function onKey(e: KeyboardEvent) {
    if ((document.getElementById("palette") as HTMLDialogElement | null)?.open) return;
    if (e.key === "Escape") end();
    else if (e.key === "ArrowRight") i < steps.length - 1 ? show(i + 1) : end();
    else if (e.key === "ArrowLeft") i > 0 && show(i - 1);
    else if (e.key === "Tab") {
      const f = [...card.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
      const at = f.indexOf(document.activeElement as HTMLButtonElement);
      const to = e.shiftKey ? (at <= 0 ? f.length - 1 : at - 1) : at === f.length - 1 ? 0 : at + 1;
      f[to]?.focus();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }

  card.addEventListener("click", (e) => {
    const act = (e.target as HTMLElement).closest<HTMLElement>("[data-act]")?.dataset.act;
    if (act === "skip") end();
    else if (act === "back" && i > 0) show(i - 1);
    else if (act === "next") i < steps.length - 1 ? show(i + 1) : end();
  });
  addEventListener("resize", schedule);
  addEventListener("scroll", schedule, true);
  document.addEventListener("keydown", onKey, true);
  show(0);
  return end;
}
