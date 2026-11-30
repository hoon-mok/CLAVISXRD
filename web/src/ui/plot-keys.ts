// SPDX-License-Identifier: Apache-2.0
// The single keys of the plot, as the commands they run. The letters are the ones GSAS-II users know.

export interface PlotState {
  scale: "linear" | "sqrt" | "log";
  diff: "plain" | "weighted";
  axis: "tth" | "q" | "d";
  mode: "fit" | "background";
  /** A calculated pattern is shown; without one there is no difference or background to switch. */
  fitted: boolean;
}
export interface KeyPress {
  key: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  repeat?: boolean;
}
/** What has the focus: only the plot itself takes the keys, never a field someone types in. */
export interface KeyTarget {
  inPlot: boolean;
  typing: boolean;
}

/** The command of a key press, or null when the key is not the plot's to take. */
export function plotKeyCommand(e: KeyPress, at: KeyTarget, s: PlotState): { id: string; args: Record<string, unknown> } | null {
  if (!at.inPlot || at.typing || e.ctrlKey || e.metaKey || e.altKey || e.repeat) return null;
  // The background view is drawn on a linear axis and has no difference curve; a scale or a
  // difference chosen there would change what the fit view shows without a sign of it.
  const linearOnly = s.fitted && s.mode === "background";
  switch (e.key) {
    case "n":
      return linearOnly ? null : { id: "set_plot_scale", args: { scale: s.scale === "log" ? "linear" : "log" } };
    case "s":
      return linearOnly ? null : { id: "set_plot_scale", args: { scale: s.scale === "sqrt" ? "linear" : "sqrt" } };
    case "q":
      return { id: "set_axis", args: { axis: s.axis === "q" ? "tth" : "q" } };
    case "t":
      return { id: "set_axis", args: { axis: s.axis === "d" ? "tth" : "d" } };
    case "w":
      return s.fitted && !linearOnly ? { id: "set_plot_diff", args: { diff: s.diff === "weighted" ? "plain" : "weighted" } } : null;
    case "X":
      return s.fitted && !linearOnly ? { id: "toggle_cumulative_chi2", args: {} } : null;
    case "b":
      return s.fitted ? { id: "show_view", args: { plot: s.mode === "background" ? "fit" : "background" } } : null;
    default:
      return null;
  }
}
