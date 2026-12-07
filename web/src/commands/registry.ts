// SPDX-License-Identifier: Apache-2.0
// One list of commands for the buttons, the palette and agents.
import type { Key } from "../i18n";
import { validate, type ArgError, type ObjectSchema } from "./schema";

export type Source = "ui" | "palette" | "agent";
export type Args = Record<string, unknown>;

/** A palette line: a command with its arguments filled in. */
export interface Entry {
  title: string;
  hint?: string;
  args: Args;
}

export interface Command<S> {
  /** Lower-case words joined by `_`, so that it is a valid tool name for every provider. */
  id: string;
  /** i18n keys of the title and of the palette group, so both exist in English and Korean. */
  title: Key;
  group: Key;
  /** What an agent needs to know; English, as tool descriptions are. */
  description: string;
  args: ObjectSchema;
  /** Loses something that undo cannot bring back: the user is asked first. */
  destructive: boolean;
  /** Brings something in from outside the page, such as a file of the agent's: the user is asked first. */
  asks?: boolean;
  /** Search words for the palette. */
  keywords?: string;
  /** Null when it can run now, or the i18n key of why it cannot. */
  available(state: S): Key | null;
  run(args: never, ctx: RunContext): Promise<unknown>;
  /** Palette lines; one without arguments when left out, none when empty. */
  entries?(state: S): Entry[];
  /** Not a tool for agents. */
  noAgent?: boolean;
}

export interface RunContext {
  source: Source;
}

export type ErrorCode = "unknown_command" | "invalid_args" | "unavailable" | "declined" | "failed";
export interface CommandError {
  code: ErrorCode;
  message: string;
  details?: ArgError[];
}
export type CommandResult = { ok: true; value: unknown } | { ok: false; error: CommandError };

export interface Call {
  id: string;
  args: Args;
  source: Source;
  result: CommandResult;
}

export interface Tool {
  name: string;
  description: string;
  schema: ObjectSchema;
}

export class Registry<S> {
  private commands = new Map<string, Command<S>>();
  /** Asks the user before a destructive or an asking command; a call runs only when it answers true. */
  confirm: (command: Command<S>, args: Args, source: Source) => Promise<boolean> = async () => false;
  /** Sees every finished call. */
  onCall: (call: Call) => void = () => {};
  /** Text of an i18n key, for the reason a command is unavailable. */
  text: (key: Key) => string = (key) => key;

  constructor(private state: () => S) {}

  define(command: Command<S>) {
    if (!/^[a-z][a-z0-9_]*$/.test(command.id)) throw new Error(`command id ${command.id}`);
    if (this.commands.has(command.id)) throw new Error(`command ${command.id} is defined twice`);
    this.commands.set(command.id, command);
  }

  get(id: string) {
    return this.commands.get(id);
  }

  list() {
    return [...this.commands.values()];
  }

  available(id: string): Key | null {
    const c = this.commands.get(id);
    return c ? c.available(this.state()) : null;
  }

  tools(): Tool[] {
    return this.list()
      .filter((c) => !c.noAgent)
      .map((c) => ({ name: c.id, description: c.destructive ? `${c.description} The user is asked to confirm.` : c.asks ? `${c.description} The user is asked to allow it.` : c.description, schema: c.args }));
  }

  async run(id: string, args: Args = {}, source: Source = "ui"): Promise<CommandResult> {
    const result = await this.attempt(id, args, source);
    this.onCall({ id, args, source, result });
    return result;
  }

  /** A command run by another command: its result goes to the caller, which reports its own. */
  inner(id: string, args: Args, source: Source): Promise<CommandResult> {
    return this.attempt(id, args, source);
  }

  private async attempt(id: string, args: Args, source: Source): Promise<CommandResult> {
    const fail = (code: ErrorCode, message: string, details?: ArgError[]): CommandResult => ({
      ok: false,
      error: details ? { code, message, details } : { code, message },
    });
    const command = this.commands.get(id);
    if (!command || (source === "agent" && command.noAgent)) return fail("unknown_command", `unknown command ${id}`);
    const errors = validate(command.args, args);
    if (errors.length) return fail("invalid_args", errors.map((e) => `${e.path || "arguments"} ${e.message}`).join("; "), errors);
    const why = command.available(this.state());
    if (why) return fail("unavailable", this.text(why));
    try {
      if ((command.destructive || command.asks) && !(await this.confirm(command, args, source))) return fail("declined", "the user did not confirm");
      return { ok: true, value: await command.run(args as never, { source }) };
    } catch (e) {
      return fail("failed", String((e as Error)?.message ?? e));
    }
  }
}
