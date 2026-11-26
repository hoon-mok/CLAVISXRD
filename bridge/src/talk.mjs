// SPDX-License-Identifier: Apache-2.0
// What every conversation shares: one message at a time, and the tool calls it makes on the page.

export class Talk {
  busy = false;
  ended = false;
  tools = [];
  #pending = new Map();
  #calls = 0;
  #emit = null;
  #finish = null;

  /** Sends one message; resolves with the last event, `done` or `error`. */
  send(text, tools, emit) {
    if (this.ended) return Promise.resolve({ type: "error", message: "the conversation has ended" });
    this.tools = tools;
    this.busy = true;
    this.#emit = emit;
    return new Promise((ok) => {
      this.#finish = ok;
      this.deliver(text);
    });
  }

  /** Hands the message to the command; the subclass says. */
  deliver() {
    throw new Error("not implemented");
  }

  say(text) {
    if (text) this.#emit?.({ type: "text", text });
  }

  done(event) {
    this.busy = false;
    this.#emit = null;
    for (const p of this.#pending.values()) p({ text: "the run was stopped", isError: true });
    this.#pending.clear();
    this.#finish?.(event);
    this.#finish = null;
  }

  /** A tool call from the command; resolves with what the page answers. */
  call(name, args) {
    if (!this.#emit) return Promise.resolve({ text: "the page is not waiting for a reply", isError: true });
    if (!this.tools.some((t) => t.name === name)) return Promise.resolve({ text: `unknown tool ${name}`, isError: true });
    const id = String(++this.#calls);
    return new Promise((ok) => {
      this.#pending.set(id, ok);
      this.#emit({ type: "tool", id, name, args });
    });
  }

  answer(id, text, isError) {
    const p = this.#pending.get(id);
    if (!p) return false;
    this.#pending.delete(id);
    p({ text, isError });
    return true;
  }
}
