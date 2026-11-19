/**
 * Woojin Go · signature scene runner. Framework-free ES module, Canvas2D only.
 *
 * Every Woojin Go website or app has exactly one signature scene: a stepped picture drawn from the product's own
 * subject (see ../references/signature-scene.md, and ../references/scene-recipes.md per kind of app). This module
 * does the plumbing so a page or screen only writes the drawing:
 *
 *   import { initScene, dot, dottedLine, project, rng } from './js/scene.js';
 *   const stop = initScene(document.querySelector('[data-tc-scene]'), {
 *     draw(ctx, s) { ... },                 // paint one frame; s is described below
 *     readout(s) { return ['5 / 6', 'guests trapped']; },   // optional [value, label] for the readout
 *   });
 *
 * s = { frame, frames, p (0..1), stage, stages, local (0..1 inside the stage), t, w, h, live, narrow, color(name) }
 * box = { l, r, t, b } is the free drawing area in canvas px: inside the head's left and right edges, below the head and
 * above the captions while pinned (on a phone the captions cover the lower part of the screen). Lay the drawing in it.
 * narrow is true when the canvas is under data-narrow px wide (default 700): draw a phone layout (fewer columns,
 * taller arrangements, smaller labels) instead of shrinking the desktop one.
 * t is the ambient tick: with data-tick="12" (or opts.tick) the scene redraws 12 times a second while it is live and
 * on screen, and t counts up by one each time. Use it for life inside a frame (vibration, a playing waveform, an
 * orbit). It is still stepped motion: whole redraws at a fixed low rate, nothing eased. t stays 0 in the still state.
 * color('accent') reads var(--c-accent) at draw time. A change to data-theme, data-lang or data-motion on <html>
 * re-evaluates the mode and repaints, so theme, language and a site motion setting apply without a reload.
 *
 * Behaviour (data-drive picks how frames advance):
 *   scroll    (default, websites) motion allowed: the section is pinned for --tc-scene-length (data-length,
 *             default 300vh) and the scroll position picks one of data-frames (default 48) integer frames.
 *             Phones run live too, in the phone layout of scene.css. A frame is drawn only when its index
 *             changes, so motion is stepped by construction.
 *   loop      (app screens: an about panel, an empty state, onboarding, a dashboard header) no pin: the scene
 *             sits in its box and steps through the frames on the tick (data-tick, default 12 here), holds the
 *             last frame for data-hold ticks (default 36), then starts again. The step buttons jump to a stage.
 *   still     reduced motion, or a viewport under data-min-width (default 0, so never by width): no pin,
 *             the final frame is drawn once and every stage caption is shown stacked.
 *   no JS     the CSS default is the still layout; put a still image in .tc-scene__still if the scene must
 *             read without JS.
 * Keyboard: buttons with [data-tc-scene-step="-1|1"] jump between stages by scrolling the pinned span.
 */
const reducedMql = () => matchMedia('(prefers-reduced-motion: reduce)');

/** Square dot at integer pixels. The brand has no round or glowing points. */
export function dot(ctx, x, y, size, color) {
  ctx.fillStyle = color;
  const s = Math.max(1, Math.round(size));
  ctx.fillRect(Math.round(x - s / 2), Math.round(y - s / 2), s, s);
}

/** A line drawn as square dots every `gap` px; `t` (0..1) draws only the first part, for growing edges. */
export function dottedLine(ctx, ax, ay, bx, by, { gap = 4, size = 1, color, t = 1 } = {}) {
  const n = Math.floor(Math.hypot(bx - ax, by - ay) / gap);
  for (let i = 0; i <= n * t; i++) dot(ctx, ax + ((bx - ax) * i) / (n || 1), ay + ((by - ay) * i) / (n || 1), size, color);
}

/** Perspective projection of [x, y, z] with a yaw and a fixed tilt. Returns [sx, sy, scale, depth]. */
export function project([x, y, z], { yaw = 0, tilt = 0.35, cx, cy, unit, cam = 22 }) {
  const ca = Math.cos(yaw), sa = Math.sin(yaw), ct = Math.cos(tilt), st = Math.sin(tilt);
  const x1 = x * ca + z * sa, z1 = -x * sa + z * ca;
  const y2 = y * ct - z1 * st, z2 = y * st + z1 * ct;
  const k = cam / (cam + z2);
  return [cx + x1 * unit * k, cy + y2 * unit * k, k, z2];
}

export const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
export const lerp = (a, b, u) => a + (b - a) * u;

/** Square corner brackets around a box (the brand's focus mark); L is the arm length. Never a circle or reticle. */
export function bracket(ctx, x0, y0, x1, y1, L, color) {
  ctx.fillStyle = color;
  const r = Math.round, a = Math.min(L, (x1 - x0) / 2, (y1 - y0) / 2);
  for (const [x, y, dx, dy] of [[x0, y0, 1, 1], [x1, y0, -1, 1], [x0, y1, 1, -1], [x1, y1, -1, -1]]) {
    ctx.fillRect(r(dx > 0 ? x : x - a), r(y), r(a), 1);
    ctx.fillRect(r(x), r(dy > 0 ? y : y - a), 1, r(a));
  }
}

/** Seeded PRNG so a scene draws the same every visit (no Math.random flicker between frames). */
export function rng(seed = 7) {
  let s = seed % 2147483647 || 1;
  return () => (s = (s * 16807) % 2147483647) / 2147483647;
}

export function initScene(root, opts = {}) {
  if (!root) return () => {};
  const o = {
    frames: Number(root.dataset.frames) || 48,
    drive: root.dataset.drive === 'loop' ? 'loop' : 'scroll',
    minWidth: Number(root.dataset.minWidth) || 0,
    narrow: Number(root.dataset.narrow) || 700,
    hold: root.dataset.hold != null ? Number(root.dataset.hold) : 36,
    length: root.dataset.length || '300vh',
    draw: () => {},
    readout: null,
    reduced: () => reducedMql().matches,   // pass a function to honour a site-level motion setting too
    tick: Number(root.dataset.tick) || (root.dataset.drive === 'loop' ? 12 : 0),  // redraws per second while live and visible
    ...opts,
  };
  const loop = o.drive === 'loop';
  const canvas = root.querySelector('canvas');
  const ctx = canvas.getContext('2d');
  const stages = [...root.querySelectorAll('[data-stage]')];
  const valueEl = root.querySelector('[data-tc-scene-value]');
  const labelEl = root.querySelector('[data-tc-scene-label]');
  const stageNo = root.querySelector('[data-tc-scene-no]');
  const css = () => getComputedStyle(document.documentElement);
  let live = false, frame = -1, w = 0, h = 0, dpr = 1, queued = false, stage = -1, t = 0, timer = 0, inView = false;

  const color = (name) => css().getPropertyValue(name.startsWith('--') ? name : `--c-${name}`).trim();

  function size() {
    dpr = Math.min(2, window.devicePixelRatio || 1);
    w = canvas.clientWidth; h = canvas.clientHeight;
    canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
    // Clear a sticky site bar: its height becomes --tc-scene-bar (scene.css adds a gap; --tc-scene-top still overrides).
    const bar = document.querySelector && document.querySelector('[data-tc-scene-bar], .ui-sitebar');
    if (bar && /sticky|fixed/.test(getComputedStyle(bar).position || '')) root.style.setProperty('--tc-scene-bar', `${Math.round(bar.getBoundingClientRect().height)}px`);
  }
  function freeBox() {
    const head = root.querySelector('.tc-scene__head'), copy = root.querySelector('.tc-scene__copy');
    if (!live || loop || !canvas.getBoundingClientRect) return { l: 0, r: w, t: 0, b: h };
    const c = canvas.getBoundingClientRect(), hb = head && head.getBoundingClientRect(), cb = copy && copy.getBoundingClientRect();
    const firstKid = head && head.firstElementChild && head.firstElementChild.getBoundingClientRect();
    const l = hb && firstKid ? firstKid.left - c.left : 0, r = hb && firstKid ? l + (hb.width - 2 * (firstKid.left - hb.left)) : w;
    const t = hb ? hb.bottom - c.top + 16 : 0, b = cb ? Math.min(h, cb.top - c.top - 16) : h;
    return b - t > 80 ? { l, r, t, b } : { l: 0, r: w, t: 0, b: h };
  }
  function progress() {
    if (!live) return 1;
    if (loop) return Math.min(o.frames, t % (o.frames + 1 + o.hold)) / o.frames;
    const r = root.getBoundingClientRect();
    const span = r.height - innerHeight;
    return span > 0 ? clamp(-r.top / span) : 1;
  }
  function paint(force) {
    queued = false;
    const f = Math.min(o.frames, Math.floor(progress() * (o.frames + 1)));
    if (f === frame && !force) return;
    frame = f;
    const p = f / o.frames, n = stages.length || 1;
    stage = Math.min(n - 1, Math.floor(p * n));
    stages.forEach((el, i) => el.classList.toggle('is-active', i === stage));  // before freeBox(): the caption sets the box
    const s = { frame: f, frames: o.frames, p, stage, stages: n, local: clamp(p * n - stage), t: live ? t : 0, w, h, live, narrow: w < o.narrow, box: freeBox(), color };
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = color('canvas');
    ctx.fillRect(0, 0, w, h);
    o.draw(ctx, s);
    root.dataset.stage = String(stage);
    if (stageNo) stageNo.textContent = `${stage + 1} / ${n}`;
    if (o.readout && (valueEl || labelEl)) {
      const [v, l] = o.readout(s) || [];
      if (valueEl && v != null) valueEl.textContent = v;
      if (labelEl && l != null) labelEl.textContent = l;
    }
  }
  const onScroll = () => { if (live && !loop && !queued) { queued = true; requestAnimationFrame(() => paint(false)); } };
  function ticker() {
    const want = live && o.tick > 0 && inView && !document.hidden;
    if (want && !timer) timer = setInterval(() => { t++; paint(true); }, 1000 / o.tick);
    if (!want && timer) { clearInterval(timer); timer = 0; }
  }
  function mode() {
    live = !o.reduced() && innerWidth >= o.minWidth;
    root.classList.toggle('is-live', live);
    root.classList.toggle('is-loop', live && loop);
    if (!loop) root.style.setProperty('--tc-scene-length', o.length);
    size();
    root.classList.toggle('is-narrow', w < o.narrow);
    paint(true);
    ticker();
  }
  const onStep = (e) => {
    const b = e.target.closest('[data-tc-scene-step]');
    if (!b || !live) return;
    const n = stages.length || 1, to = clamp(stage + Number(b.dataset.tcSceneStep), 0, n - 1);
    if (loop) { t = to === n - 1 ? o.frames : Math.ceil((to * o.frames) / n); paint(true); return; }
    const r = root.getBoundingClientRect(), span = r.height - innerHeight;
    scrollTo({ top: scrollY + r.top + span * Math.min(0.999, (to + (to === n - 1 ? 0.98 : 0.5)) / n) });
  };
  const theme = new MutationObserver(() => mode());
  const mql = reducedMql();
  const onMql = () => mode();
  const io = new IntersectionObserver((es) => { inView = es.some((e) => e.isIntersecting); ticker(); });

  addEventListener('scroll', onScroll, { passive: true });
  addEventListener('resize', mode);
  root.addEventListener('click', onStep);
  theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'data-lang', 'data-motion', 'class'] });
  if (mql.addEventListener) mql.addEventListener('change', onMql);
  io.observe(root);
  document.addEventListener('visibilitychange', ticker);
  mode();

  return () => {
    removeEventListener('scroll', onScroll);
    removeEventListener('resize', mode);
    root.removeEventListener('click', onStep);
    theme.disconnect();
    io.disconnect();
    document.removeEventListener('visibilitychange', ticker);
    if (timer) clearInterval(timer);
    if (mql.removeEventListener) mql.removeEventListener('change', onMql);
    root.classList.remove('is-live', 'is-loop', 'is-narrow');
  };
}
