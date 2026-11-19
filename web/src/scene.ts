// SPDX-License-Identifier: Apache-2.0
// Signature scene for the empty plot: a hydrate box, a Bragg reflection, and the sI-CH4 peaks this engine computes.
import { bracket, clamp, dot, dottedLine, initScene, rng, type SceneState } from "./brand/js/scene.js";
import { t } from "./i18n";

export interface ScenePeak {
  two_theta: number;
  i: number;
}

/** O atoms in a GenIce sI 2×2×2 box (fixtures/md/sI_222.gro). */
const O_ATOMS = 368;
/** Rwp of this engine against GSAS-II 5.10.3 on that box (tests/golden_md.rs, README). */
const RWP_GSAS = "0.0080 %";
const TTH = { min: 5, max: 60 };

/** Procedural site layout: a jittered square lattice with 368 sites, seeded so every visit draws the same box. */
function sites(): [number, number][] {
  const r = rng(11);
  const cols = 23;
  const rows = Math.ceil(O_ATOMS / cols);
  const out: [number, number][] = [];
  for (let k = 0; k < O_ATOMS; k++) {
    const c = k % cols;
    const row = Math.floor(k / cols);
    out.push([(c + 0.5 + (r() - 0.5) * 0.35) / cols, (row + 0.5 + (r() - 0.5) * 0.35) / rows]);
  }
  return out;
}

export function startScene(root: HTMLElement, peaks: ScenePeak[], reduced: () => boolean) {
  const lattice = sites();
  const start = (() => {
    const r = rng(29);
    return lattice.map(() => [r(), r()] as [number, number]);
  })();
  const imax = Math.max(...peaks.map((p) => p.i), 1);
  const strongest = peaks.reduce((a, b) => (b.i > a.i ? b : a), peaks[0] ?? { two_theta: 27.8, i: 1 });
  const theta = (strongest.two_theta / 2) * (Math.PI / 180);
  const order = [...peaks].sort((a, b) => a.two_theta - b.two_theta);

  function layout(s: SceneState) {
    const B = s.box;
    const pad = Math.round(Math.min(s.w, s.h) * 0.06);
    if (s.narrow) {
      const mid = B.t + (B.b - B.t) * 0.5;
      return {
        atoms: { l: B.l + pad, r: B.r - pad, t: B.t + pad, b: mid - pad / 2 },
        plot: { l: B.l + pad, r: B.r - pad, t: mid + pad / 2, b: B.b - pad },
      };
    }
    const split = B.l + (B.r - B.l) * 0.4;
    return {
      atoms: { l: B.l + pad, r: split - pad / 2, t: B.t + pad, b: B.b - pad },
      plot: { l: split + pad, r: B.r - pad, t: B.t + pad * 2, b: B.b - pad },
    };
  }

  function draw(ctx: CanvasRenderingContext2D, s: SceneState) {
    const ink3 = s.color("ink-3");
    const line = s.color("line");
    const ink = s.color("ink");
    const accent = s.color("accent");
    const { atoms: A, plot: P } = layout(s);
    const aw = A.r - A.l;
    const ah = A.b - A.t;
    const size = s.narrow ? 2 : 3;
    const placeK = s.stage === 0 ? s.local : 1;
    const wobble = rng(1000 + (s.t % 64));

    // Stage 1: water oxygens settle from random positions onto their sites.
    bracket(ctx, A.l - 8, A.t - 8, A.r + 8, A.b + 8, 14, ink3);
    lattice.forEach(([x, y], k) => {
      const [x0, y0] = start[k];
      const jx = s.t ? (wobble() - 0.5) * 1.2 : 0;
      const jy = s.t ? (wobble() - 0.5) * 1.2 : 0;
      const px = A.l + (x0 + (x - x0) * placeK) * aw + jx;
      const py = A.t + (y0 + (y - y0) * placeK) * ah + jy;
      dot(ctx, px, py, size, placeK < 1 ? ink3 : ink);
    });

    // Stage 2: lattice planes and one beam reflected at the Bragg angle of the strongest peak.
    if (s.stage >= 1) {
      const k2 = s.stage === 1 ? s.local : 1;
      const planes = 6;
      for (let n = 1; n < planes; n++) {
        const y = A.t + (ah * n) / planes;
        dottedLine(ctx, A.l, y, A.r, y, { gap: 6, size: 1, color: line, t: k2 });
      }
      const hit = { x: A.l + aw * 0.55, y: A.t + ah * 0.5 };
      const len = Math.min(aw * 0.5, ah * 0.45);
      const inX = hit.x - Math.cos(theta) * len;
      const inY = hit.y - Math.sin(theta) * len;
      dottedLine(ctx, inX, inY, hit.x, hit.y, { gap: 5, size: 2, color: accent, t: clamp(k2 * 2) });
      const outX = hit.x + Math.cos(theta) * len;
      const outY = hit.y - Math.sin(theta) * len;
      dottedLine(ctx, hit.x, hit.y, outX, outY, { gap: 5, size: 2, color: accent, t: clamp(k2 * 2 - 1) });
    }

    // Stage 3: the calculated sI-CH4 peaks rise on a 2θ axis.
    {
      const pw = P.r - P.l;
      const ph = P.b - P.t;
      for (let x = 0; x <= pw; x += 4) dot(ctx, P.l + x, P.b, 1, ink3);
      for (let tth = 10; tth <= TTH.max; tth += 10) {
        const x = P.l + ((tth - TTH.min) / (TTH.max - TTH.min)) * pw;
        dottedLine(ctx, x, P.b, x, P.b + 6, { gap: 2, size: 1, color: ink3 });
      }
      if (s.stage >= 2) {
        const shown = Math.round(order.length * s.local);
        order.slice(0, shown).forEach((pk) => {
          const x = P.l + ((pk.two_theta - TTH.min) / (TTH.max - TTH.min)) * pw;
          const h = Math.max(2, (pk.i / imax) * ph);
          const color = pk === strongest ? accent : ink;
          dottedLine(ctx, x, P.b, x, P.b - h, { gap: 3, size: 2, color });
        });
      }
    }
  }

  function readout(s: SceneState): [string, string] {
    if (s.stage === 0) return [`${Math.round(O_ATOMS * s.local)} / ${O_ATOMS}`, t("sceneR1")];
    if (s.stage === 1) return [`2θ ${strongest.two_theta.toFixed(2)}°`, t("sceneR2")];
    const shown = Math.round(order.length * s.local);
    return shown < order.length
      ? [`${shown} / ${order.length}`, t("sceneR3")]
      : [RWP_GSAS, t("sceneR4")];
  }

  const value = root.querySelector<HTMLElement>("[data-tc-scene-value]");
  return initScene(root, {
    draw(ctx, s) {
      draw(ctx, s);
      value?.toggleAttribute("data-pass", s.stage === 2 && s.local >= 1);
    },
    readout,
    reduced,
  });
}
