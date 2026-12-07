// SPDX-License-Identifier: Apache-2.0
// The agent CLIs the Agent link explains: their names, logos and how each adds CLAVISXRD. Each line was proven
// with that CLI (see web/src/brands/SOURCES.md for the logos).
import antigravityLogo from "../brands/antigravity.svg?url";
import claudeLogo from "../brands/claude-code.svg?url";
import openaiDark from "../brands/openai-dark.svg?url";
import openaiLight from "../brands/openai-light.svg?url";
import opencodeDark from "../brands/opencode-dark.svg?url";
import opencodeLight from "../brands/opencode-light.svg?url";
import { setupLines, type AgentCli } from "../link";

export interface Provider {
  id: AgentCli;
  name: string;
  /** The command that starts it in a terminal. */
  cmd: string;
  /** The version the line was proven with. */
  version: string;
  logo: { light: string; dark: string };
  /** A config file to save, when the CLI has no one-line way to add a server. */
  file?: string;
}

export const PROVIDERS: Provider[] = [
  { id: "claude", name: "Claude Code", cmd: "claude", version: "2.1.337", logo: { light: claudeLogo, dark: claudeLogo } },
  { id: "codex", name: "Codex CLI", cmd: "codex", version: "0.174.0", logo: { light: openaiLight, dark: openaiDark } },
  { id: "antigravity", name: "Antigravity CLI", cmd: "agy", version: "1.5.25", logo: { light: antigravityLogo, dark: antigravityLogo } },
  { id: "opencode", name: "OpenCode", cmd: "opencode", version: "1.19.5", logo: { light: opencodeLight, dark: opencodeDark }, file: "opencode.json" },
];

export const provider = (id: AgentCli): Provider => PROVIDERS.find((p) => p.id === id) ?? PROVIDERS[0];

/** What the user types or saves to add CLAVISXRD to this CLI. */
export function setupOf(p: Provider, origin: string, port?: number): string {
  return setupLines(origin, port)[p.id];
}
