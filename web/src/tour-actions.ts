// SPDX-License-Identifier: Apache-2.0
// The tour's hands-on steps: sample pattern, reference phase, fit, and a guest built and optimized in the molecule builder. Each one first does what the
// steps before it would have done, so a step works from any state of the tour.
import type { App, RecipeKind } from "./app";
import { t } from "./i18n";
import { guestRows } from "./params";
import { points } from "./project";
import { SAMPLES } from "./samples";

export const TOUR_PHASE = "sII-THF";
export const TOUR_RECIPE: RecipeKind = "hydrate_default";
export const TOUR_SMILES = "CCO";
export const TOUR_GUEST = "THF";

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
  // MD or a fit gives a guest its pose; the search then looks near that pose for a lower Rwp. THF goes into the large
  // cages once, the fit runs when there is none for this model, and the search changes nothing in the project.
  const search = async () => {
    await phase();
    const p = app.store.project;
    if (!guestRows(p, p.phases[0]).some((g) => g.guest === TOUR_GUEST && g.cage === "LC")) await run("place_guest", { cage: "LC", molecule: TOUR_GUEST, replace: true });
    if (!app.fit.result) await fit();
    const r = (await run("search_pose", { guest: TOUR_GUEST, cage: "LC", start: "current", steps: 150, restarts: 2, radius: 0.3 })) as { ranked: { rwp: number }[]; cancelled: boolean };
    if (r.cancelled || !r.ranked.length) throw new Error(t("logSearchStop"));
    return t("tourSearchDone", { rwp: r.ranked[0].rwp.toFixed(2), n: r.ranked.length });
  };
  return { pattern, phase, fit, molecule, optimize, search };
}
