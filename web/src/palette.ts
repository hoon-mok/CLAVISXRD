// SPDX-License-Identifier: Apache-2.0
// Ctrl+K / ⌘K command palette: a modal combobox over a grouped list of actions.
import { t } from "./i18n";

export interface Command {
  id: string;
  group: string;
  title: string;
  /** Short state shown at the right, such as "on" or "current". */
  hint?: string;
  /** Extra words to match, in both languages. */
  keywords?: string;
  run: () => void;
}

/**
 * Every query word must match: as a prefix (3 points), a substring (2) or, for words of four or more
 * letters, an in-order subsequence (0.5). Short words match loosely by accident, so they need a substring.
 */
function score(text: string, words: string[]) {
  let total = 0;
  for (const w of words) {
    if (text.includes(w)) {
      total += text.startsWith(w) ? 3 : 2;
      continue;
    }
    if (w.length < 4) return 0;
    let i = 0;
    for (const ch of text) if (ch === w[i]) i++;
    if (i < w.length) return 0;
    total += 0.5;
  }
  return total;
}

export function initPalette(commands: () => Command[]) {
  const dialog = document.getElementById("palette") as HTMLDialogElement;
  const input = document.getElementById("palette-input") as HTMLInputElement;
  const list = document.getElementById("palette-list") as HTMLUListElement;
  let shown: Command[] = [];
  let active = 0;
  let opener: HTMLElement | null = null;

  const select = (i: number) => {
    active = Math.max(0, Math.min(shown.length - 1, i));
    list.querySelectorAll<HTMLElement>("[role=option]").forEach((el, k) => {
      el.setAttribute("aria-selected", String(k === active));
      if (k === active) {
        input.setAttribute("aria-activedescendant", el.id);
        el.scrollIntoView({ block: "nearest" });
      }
    });
    if (!shown.length) input.removeAttribute("aria-activedescendant");
  };

  const draw = () => {
    const q = input.value.trim().toLowerCase();
    const words = q.split(/\s+/).filter(Boolean);
    const all = commands();
    shown = words.length
      ? all
          // A match in the title itself adds its own score again, so it outranks a keyword-only match.
          .map((c, k) => ({ c, k, s: score(`${c.title} ${c.group} ${c.keywords ?? ""}`.toLowerCase(), words) + score(c.title.toLowerCase(), words) }))
          .filter((x) => x.s > 0)
          .sort((a, b) => b.s - a.s || a.k - b.k)
          .map((x) => x.c)
      : all;
    list.replaceChildren();
    if (!shown.length) {
      const li = document.createElement("li");
      li.className = "xrd-palette__none";
      li.setAttribute("role", "presentation");
      li.textContent = t("paletteNone", { q: input.value.trim() });
      list.append(li);
    }
    let group = "";
    shown.forEach((c, k) => {
      // Groups are headed only while browsing; a ranked search result reads as one list.
      if (!words.length && c.group !== group) {
        group = c.group;
        const h = document.createElement("li");
        h.className = "xrd-palette__group";
        h.setAttribute("role", "presentation");
        h.textContent = group;
        list.append(h);
      }
      const li = document.createElement("li");
      li.id = `cmd-${c.id}`;
      li.setAttribute("role", "option");
      li.className = "xrd-palette__item";
      const title = document.createElement("span");
      title.textContent = c.title;
      li.append(title);
      if (c.hint) {
        const hint = document.createElement("span");
        hint.className = "xrd-palette__hint";
        hint.textContent = c.hint;
        li.append(hint);
      }
      li.addEventListener("pointermove", () => active !== k && select(k));
      li.addEventListener("click", () => run(k));
      list.append(li);
    });
    select(0);
  };

  const close = () => {
    if (dialog.open) dialog.close();
  };
  const run = (k: number) => {
    const c = shown[k];
    if (!c) return;
    close();
    c.run();
  };

  const open = () => {
    // The tour makes the rest of the page inert, the palette included; it closes first.
    if (dialog.open || document.documentElement.classList.contains("xrd-touring")) return;
    opener = document.activeElement as HTMLElement | null;
    input.value = "";
    draw();
    dialog.showModal();
    input.focus();
  };

  input.addEventListener("input", draw);
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") select(active + 1);
    else if (e.key === "ArrowUp") select(active - 1);
    else if (e.key === "Home") select(0);
    else if (e.key === "End") select(shown.length - 1);
    else if (e.key === "Enter") run(active);
    else return;
    e.preventDefault();
  });
  // A click on the backdrop lands on the dialog element itself.
  dialog.addEventListener("click", (e) => e.target === dialog && close());
  dialog.addEventListener("close", () => {
    // A command may have moved focus on purpose (a file chooser, the tour); restore only if it did not.
    if (document.activeElement === document.body || dialog.contains(document.activeElement)) opener?.focus();
  });
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if (dialog.open) close();
      else open();
    }
  });
  return { open, close, isOpen: () => dialog.open };
}
