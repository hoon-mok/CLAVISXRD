// SPDX-License-Identifier: Apache-2.0
// Keyboard and pointer movement in the tree, the tab rows and the splitters.

/** Arrow keys move the focus in a tree and between tabs; Enter and Space act like a click. */
export function moveWithKeys(root: HTMLElement) {
  root.addEventListener("keydown", (e) => {
    const el = e.target as HTMLElement;
    if (el.getAttribute("role") === "treeitem") {
      const all = [...root.querySelectorAll<HTMLElement>("[role=treeitem]")];
      const at = all.indexOf(el);
      const open = el.getAttribute("aria-expanded");
      const go = (i: number) => focusOnly(all, all[Math.max(0, Math.min(all.length - 1, i))]);
      if (e.key === "ArrowDown") go(at + 1);
      else if (e.key === "ArrowUp") go(at - 1);
      else if (e.key === "Home") go(0);
      else if (e.key === "End") go(all.length - 1);
      else if (e.key === "ArrowRight" && open === "false") el.click();
      else if (e.key === "ArrowLeft" && open === "true") el.click();
      else if (e.key === "ArrowLeft") go(at - 1 - all.slice(0, at).reverse().findIndex((x) => x.hasAttribute("aria-expanded")));
      else if (e.key === "Enter" || e.key === " ") el.click();
      else return;
      e.preventDefault();
    } else if (el.getAttribute("role") === "tab") {
      const all = [...(el.closest("[role=tablist]")?.querySelectorAll<HTMLElement>("[role=tab]") ?? [])];
      const at = all.indexOf(el);
      const to = e.key === "ArrowRight" ? (at + 1) % all.length : e.key === "ArrowLeft" ? (at + all.length - 1) % all.length : e.key === "Home" ? 0 : e.key === "End" ? all.length - 1 : -1;
      if (to < 0) return;
      e.preventDefault();
      all[to].focus();
      all[to].click();
    }
  });
}

function focusOnly(all: HTMLElement[], el: HTMLElement | undefined) {
  if (!el) return;
  for (const x of all) x.tabIndex = x === el ? 0 : -1;
  el.focus();
}

/**
 * A separator that sets a size variable of `app`, by dragging or with arrow keys. Returns a
 * function that reads the size again, for when something else changed it.
 */
export function splitter(bar: HTMLElement, app: HTMLElement, name: string, opts: { min: number; max: number; sign: 1 | -1; vertical: boolean }, done: () => void): () => void {
  const size = () => {
    const v = parseFloat(getComputedStyle(app).getPropertyValue(name));
    return Number.isFinite(v) ? v : opts.min;
  };
  const set = (v: number) => {
    const clamped = Math.round(Math.max(opts.min, Math.min(opts.max, v)));
    app.style.setProperty(name, `${clamped}px`);
    bar.setAttribute("aria-valuenow", String(clamped));
    done();
  };
  bar.setAttribute("aria-valuemin", String(opts.min));
  bar.setAttribute("aria-valuemax", String(opts.max));
  bar.setAttribute("aria-valuenow", String(size()));
  bar.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    bar.setPointerCapture(e.pointerId);
    const from = opts.vertical ? e.clientY : e.clientX;
    const start = size();
    const move = (m: PointerEvent) => set(start + opts.sign * ((opts.vertical ? m.clientY : m.clientX) - from));
    const up = () => {
      bar.removeEventListener("pointermove", move);
      bar.removeEventListener("pointerup", up);
      bar.removeEventListener("pointercancel", up);
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up);
    bar.addEventListener("pointercancel", up);
  });
  bar.addEventListener("keydown", (e) => {
    const step = e.key === (opts.vertical ? "ArrowUp" : "ArrowLeft") ? -16 : e.key === (opts.vertical ? "ArrowDown" : "ArrowRight") ? 16 : 0;
    if (!step) return;
    e.preventDefault();
    set(size() + opts.sign * step);
  });
  return () => bar.setAttribute("aria-valuenow", String(Math.round(size())));
}
