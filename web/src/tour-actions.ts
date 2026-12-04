// SPDX-License-Identifier: Apache-2.0
// The tour's hands-on steps: sample pattern, reference phase, fit, and a guest built and optimized in the molecule builder. Each one first does what the
// steps before it would have done, so a step works from any state of the tour.
import type { App, RecipeKind } from "./app";
import { t } from "./i18n";
import { points } from "./project";
import { SAMPLES } from "./samples";

export const TOUR_PHASE = "sII-THF";
export const TOUR_RECIPE: RecipeKind = "hydrate_default";
export const TOUR_SMILES = "CCO";

/** `run` executes a command and throws its error message when it fails. */
export function tourActions(app: App, run: (id: string, args?: Record<string, unknown>) => Promise<unknown>) {
  const pattern = async () => {
    if (!points(app.store.project)) await run("load_sample", { name: SAMPLES.pattern });
    return t("logLoaded", { name: SAMPLES.pattern });
  };
  const phase = async () => {
    await pattern();
    if (!app.store.project.phases.length) await run("add_phase", { structure: TOUR_PHASE });
    return t("tourPhaseDone", { name: app.store.project.phases[0].name });
  };
  const fit = async () => {
    await phase();
    await run("set_recipe", { recipe: TOUR_RECIPE });
    const r = (await run("run_fit")) as { rwp: number | null; cancelled?: boolean };
    if (r.rwp == null) throw new Error(t("logFitStop"));
    return t("tourFitDone", { rwp: r.rwp.toFixed(2) });
  };
  // Builds ethanol in the molecule builder; nothing is saved, so the project stays as it is.
  const molecule = async () => {
    const r = (await run("molecule_new", { smiles: TOUR_SMILES })) as { formula: string; atoms: number };
    return t("tourMolDone", { formula: r.formula, atoms: r.atoms });
  };
  // Optimizes the molecule in the builder, building ethanol first when the builder is empty.
  const optimize = async () => {
    if (!app.editor) await molecule();
    const r = (await run("molecule_optimize", {})) as { energy_kj: number; steps: number };
    return t("tourMolOptDone", { steps: r.steps, energy: r.energy_kj.toFixed(2) });
  };
  return { pattern, phase, fit, molecule, optimize };
}
