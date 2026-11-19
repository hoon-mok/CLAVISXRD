/**
 * Woojin Go · Terminalcore kinetic layer. Framework-free ES module, Canvas2D and DOM only (no WebGL).
 *
 *   import { initTerminalcore } from './js/kinetic.js';
 *   const stop = initTerminalcore();          // call again after a client-side route change, after stop()
 *
 * What it drives (each opt-in by markup, all off under prefers-reduced-motion):
 *   lens    a fixed canvas under the content; the page's 32 px plotting grid bends toward the pointer
 *   decode  .ui-coord and [data-tc-decode] text scrambles through ░▒▓#*+=01 near the pointer and decodes in
 *           on first view; elements matching opts.decodeSkip (default: aria-hidden subtrees and [data-tc-live])
 *           are never touched. Decoded elements get aria-label = the real text while scrambled.
 *   rules   [data-tc-rule] sections plot their 3 px accent top rule in four steps as they scroll in
 *   weight  [data-tc-weight] headings (Pretendard): a stepped weight trough follows the pointer across the letters
 *   ticker  [data-tc-ticker] a line of real names that speeds up with pointer velocity, with a beat hairline
 * Body copy never moves. Only a single text node per decoded element is touched, and it is restored on stop().
 * A prefers-reduced-motion change mid-visit stops everything (restored) or boots it again.
 */
const GRID = 32, LENS = 160, DECODE_R = 140, TICK_MS = 33, REVEAL_MS = 420, REROLL_MS = 100, WANDER_MS = 6000, BPM = 128;
const GLYPHS = '░▒▓#*+=01';

const reducedMql = () => matchMedia('(prefers-reduced-motion: reduce)');
const reduced = () => reducedMql().matches;
const coarse = () => matchMedia('(pointer: coarse)').matches;
const onMql = (mql, fn) => { if (mql.addEventListener) mql.addEventListener('change', fn); else mql.addListener(fn); };
const offMql = (mql, fn) => { if (mql.removeEventListener) mql.removeEventListener('change', fn); else mql.removeListener(fn); };
const rgba = (hex, a) => { const m = /^#?([0-9a-f]{6})$/i.exec(hex); if (!m) return hex; const n = parseInt(m[1], 16); return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`; };
const token = (n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const pulseAt = (now) => { const b = (now / 60000) * BPM; return { beat: Math.floor(b), pulse: Math.exp(-(b - Math.floor(b)) * 6) }; };

export function initTerminalcore(opts = {}) {
  const o = { lens: true, decode: '.ui-coord, [data-tc-decode]', decodeSkip: '[aria-hidden="true"] *, [data-tc-live] *, [data-tc-live]', rules: '[data-tc-rule]', weight: '[data-tc-weight]', ticker: '[data-tc-ticker]', ...opts };
  const stops = [];
  const boot = () => {
    if (o.lens || o.decode) stops.push(lensAndDecode(o));
    if (o.rules) stops.push(rules(o.rules));
    if (o.weight) for (const el of document.querySelectorAll(o.weight)) stops.push(weightTitle(el));
    if (o.ticker) for (const el of document.querySelectorAll(o.ticker)) stops.push(ticker(el));
  };
  const shutdown = () => { let s; while ((s = stops.pop())) s(); };
  const mql = reducedMql();
  const onMotion = () => { shutdown(); if (!mql.matches) boot(); };
  if (!mql.matches) boot();
  onMql(mql, onMotion);
  return () => { offMql(mql, onMotion); shutdown(); };
}

function lensAndDecode(o) {
  let alive = true;
  const touch = coarse();
  const canvas = document.createElement('canvas');
  canvas.className = 'tc-lens';
  canvas.setAttribute('aria-hidden', 'true');
  document.body.prepend(canvas);
  const ctx = canvas.getContext('2d');
  const col = { a: '#7aa2f7', b: '#9ece6a' };
  const readCol = () => { col.a = token('--c-accent') || col.a; col.b = token('--c-accent-2') || col.b; dirty = true; wake(); };
  let dpr = 1, dirty = true, raf = 0, lastTick = 0, wander = 0, wanderUntil = performance.now() + WANDER_MS, busy = true, hoverNear = false, lastScroll = scrollY, box = { x: 0, y: 0, w: 0, h: 0 };
  const ptr = { x: innerWidth / 2, y: innerHeight / 3, tx: innerWidth / 2, ty: innerHeight / 3, on: false, seen: 0 };
  const size = () => { dpr = Math.min(2, devicePixelRatio || 1); canvas.width = Math.round(innerWidth * dpr); canvas.height = Math.round(innerHeight * dpr); dirty = true; };

  let entries = [], measuredAt = 0;
  const io = new IntersectionObserver((list) => {
    const now = performance.now();
    for (const it of list) if (it.isIntersecting) { for (const e of entries) if (e.el === it.target && e.reveal < 0) e.reveal = now; io.unobserve(it.target); }
    wake();
  }, { threshold: 0.6 });
  const measure = () => {
    if (!o.decode) return;
    measuredAt = performance.now();
    const keep = new Map(entries.map((e) => [e.node, e]));
    const next = [];
    for (const el of document.querySelectorAll(o.decode)) {
      if (o.decodeSkip && el.matches(o.decodeSkip)) continue;
      if (el.closest('[aria-hidden="true"]')) continue;
      const node = el.firstChild;
      if (el.childElementCount || !(node instanceof Text) || node !== el.lastChild || !node.data.trim()) continue;
      const prev = keep.get(node);
      if (prev && node.data !== prev.shown) {
        prev.orig = node.data; prev.shown = node.data; prev.glyphs = [...node.data]; prev.nextT = new Array(node.data.length).fill(0);
        if (prev.addedLabel) el.setAttribute('aria-label', prev.orig);
      }
      const orig = prev ? prev.orig : node.data;
      const range = document.createRange(); range.selectNodeContents(node);
      const rects = [...range.getClientRects()].filter((r) => r.width > 0 && r.height > 0);
      if (!rects.length) continue;
      const lines = [];
      for (const r of rects) {
        const mid = r.top + r.height / 2;
        let line = lines.find((l) => Math.abs(l.mid - mid) < Math.min(l.h, r.height) * 0.5);
        if (!line) { line = { mid, h: r.height, left: Infinity, right: -Infinity, top: Infinity, bottom: -Infinity }; lines.push(line); }
        line.left = Math.min(line.left, r.left); line.right = Math.max(line.right, r.right);
        line.top = Math.min(line.top, r.top); line.bottom = Math.max(line.bottom, r.bottom);
        line.h = Math.max(line.h, r.height); line.mid = (line.top + line.bottom) / 2;
      }
      lines.sort((a, b) => a.top - b.top);
      const totalW = lines.reduce((s, l) => s + (l.right - l.left), 0) || 1;
      const cx = new Array(orig.length), cy = new Array(orig.length), chh = new Array(orig.length);
      let ci = 0;
      lines.forEach((l, li) => {
        const w = l.right - l.left;
        const n = li === lines.length - 1 ? orig.length - ci : Math.max(1, Math.round(orig.length * w / totalW));
        for (let k = 0; k < n && ci < orig.length; k++, ci++) {
          cx[ci] = l.left + (w * (k + 0.5)) / n;
          cy[ci] = (l.top + l.bottom) / 2;
          chh[ci] = l.bottom - l.top;
        }
      });
      while (ci < orig.length) { const l = lines[lines.length - 1]; cx[ci] = l.right; cy[ci] = (l.top + l.bottom) / 2; chh[ci] = l.bottom - l.top; ci++; }
      const addedLabel = prev ? prev.addedLabel : !el.hasAttribute('aria-label');
      if (!prev && addedLabel) el.setAttribute('aria-label', orig);
      next.push({ el, node, orig, shown: prev ? prev.shown : node.data, glyphs: prev ? prev.glyphs : [...node.data], nextT: prev ? prev.nextT : new Array(orig.length).fill(0), cx, cy, ch: chh, reveal: prev ? prev.reveal : -1, addedLabel });
    }
    const live = new Set(next.map((e) => e.node));
    for (const e of entries) {
      if (live.has(e.node)) continue;
      if (e.node.isConnected && e.node.data === e.shown) e.node.data = e.orig;
      if (e.addedLabel && e.el.isConnected) e.el.removeAttribute('aria-label');
    }
    entries = next;
    for (const e of entries) io.observe(e.el);
  };
  const decodeTick = (now) => {
    let changed = false;
    hoverNear = false;
    const px = ptr.x, py = ptr.y;
    for (const e of entries) {
      const len = e.orig.length;
      const settling = e.reveal >= 0 && now - e.reveal < REVEAL_MS;
      const cut = settling ? Math.floor(((now - e.reveal) / REVEAL_MS) * len) : len;
      let out = '';
      for (let i = 0; i < len; i++) {
        const ch = e.orig[i];
        let nx = e.glyphs[i] ?? ch;
        if (ch !== ' ') {
          let scramble = i >= cut;
          if (!scramble && !touch && ptr.on) {
            const d = Math.hypot(e.cx[i] - px, e.cy[i] - py);
            scramble = d < DECODE_R && Math.random() < 0.75 * (1 - d / DECODE_R) + 0.15;
          }
          if (!touch && ptr.on && !hoverNear && Math.hypot(e.cx[i] - px, e.cy[i] - py) < DECODE_R) hoverNear = true;
          if (scramble && now >= e.nextT[i]) { nx = GLYPHS[(Math.random() * GLYPHS.length) | 0]; e.nextT[i] = now + REROLL_MS; }
          else if (!scramble && i < cut) nx = ch;
        } else nx = ch;
        e.glyphs[i] = nx;
        out += nx;
      }
      if (e.node.data !== e.shown) { e.orig = e.node.data; e.shown = e.node.data; e.glyphs = [...e.node.data]; e.nextT = new Array(e.node.data.length).fill(0); continue; }
      if (out !== e.shown) { e.shown = out; e.node.data = out; }
      if (out !== e.orig) changed = true;
    }
    return changed;
  };
  const drawLens = () => {
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(box.x - 2, box.y - 2, box.w + 4, box.h + 4);
    box = { x: 0, y: 0, w: 0, h: 0 };
    if (!o.lens || !ptr.on) return;
    const R = LENS, cx = ptr.x, cy = ptr.y, sy = scrollY;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, R);
    g.addColorStop(0, rgba(col.a, touch ? 0.45 : 0.85)); g.addColorStop(1, rgba(col.a, 0));
    ctx.strokeStyle = g; ctx.lineWidth = 1; ctx.beginPath();
    for (let x = Math.ceil((cx - R) / GRID) * GRID; x <= cx + R; x += GRID) {
      for (let y = cy - R, f = true; y <= cy + R; y += 8, f = false) { const dx = x - cx, d = Math.hypot(dx, y - cy); const p = d < R ? (1 - d / R) * 18 * (dx / (d || 1)) : 0; f ? ctx.moveTo(x - p, y) : ctx.lineTo(x - p, y); }
    }
    for (let gy = Math.ceil((cy - R + sy) / GRID) * GRID; gy - sy <= cy + R; gy += GRID) {
      const y = gy - sy;
      for (let x = cx - R, f = true; x <= cx + R; x += 8, f = false) { const dy = y - cy, d = Math.hypot(x - cx, dy); const p = d < R ? (1 - d / R) * 18 * (dy / (d || 1)) : 0; f ? ctx.moveTo(x, y - p) : ctx.lineTo(x, y - p); }
    }
    ctx.stroke();
    ctx.strokeStyle = col.b; ctx.beginPath();
    ctx.moveTo(cx - 14, cy); ctx.lineTo(cx - 5, cy); ctx.moveTo(cx + 5, cy); ctx.lineTo(cx + 14, cy);
    ctx.moveTo(cx, cy - 14); ctx.lineTo(cx, cy - 5); ctx.moveTo(cx, cy + 5); ctx.lineTo(cx, cy + 14);
    ctx.stroke();
    box = { x: Math.floor((cx - R - 24) * dpr), y: Math.floor((cy - R - 24) * dpr), w: Math.ceil((2 * R + 48) * dpr), h: Math.ceil((2 * R + 48) * dpr) };
  };
  const frame = (now) => {
    raf = 0;
    let moving = false;
    if (touch && o.lens) {
      if (now < wanderUntil) {
        wander += 0.004; ptr.on = true;
        ptr.tx = innerWidth * (0.5 + Math.sin(wander) * 0.38); ptr.ty = innerHeight * (0.5 + Math.cos(wander * 0.7) * 0.32);
        moving = true;
      } else if (ptr.on) { ptr.on = false; dirty = true; }
    }
    const dx = ptr.tx - ptr.x, dy = ptr.ty - ptr.y;
    if (Math.abs(dx) + Math.abs(dy) > 0.3) { ptr.x += dx * 0.22; ptr.y += dy * 0.22; dirty = true; moving = true; }
    if (scrollY !== lastScroll) { lastScroll = scrollY; dirty = true; }
    if (dirty) { drawLens(); dirty = false; }
    if (now - lastTick >= TICK_MS) { lastTick = now; if (now - measuredAt > 1500 && ptr.on) measure(); busy = decodeTick(now); }
    if (moving || busy || hoverNear || now - ptr.seen < 400) wake();
  };
  const wake = () => { if (!raf && !document.hidden) raf = requestAnimationFrame(frame); };
  const onMove = (e) => { if (e.pointerType === 'touch') return; ptr.tx = e.clientX; ptr.ty = e.clientY; if (!ptr.on) { ptr.x = e.clientX; ptr.y = e.clientY; ptr.on = true; } ptr.seen = performance.now(); wake(); };
  const onLeave = () => { ptr.on = false; dirty = true; wake(); };
  const onScroll = () => { dirty = true; if (touch) wanderUntil = performance.now() + WANDER_MS; wake(); };
  const onResize = () => { size(); measure(); wake(); };
  const mo = new MutationObserver(readCol);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  const darkMql = matchMedia('(prefers-color-scheme: dark)');
  const onDark = () => readCol();
  onMql(darkMql, onDark);
  const ro = new ResizeObserver(() => { measure(); wake(); });
  ro.observe(document.documentElement);
  size(); readCol();
  document.fonts.ready.then(() => { if (!alive) return; measure(); wake(); });
  addEventListener('pointermove', onMove, { passive: true });
  document.documentElement.addEventListener('pointerleave', onLeave);
  addEventListener('scroll', onScroll, { passive: true });
  addEventListener('resize', onResize);
  document.addEventListener('visibilitychange', wake);
  return () => {
    alive = false;
    cancelAnimationFrame(raf); io.disconnect(); mo.disconnect(); offMql(darkMql, onDark); ro.disconnect();
    removeEventListener('pointermove', onMove); document.documentElement.removeEventListener('pointerleave', onLeave);
    removeEventListener('scroll', onScroll); removeEventListener('resize', onResize); document.removeEventListener('visibilitychange', wake);
    for (const e of entries) {
      if (e.node.isConnected && e.node.data === e.shown) e.node.data = e.orig;
      if (e.addedLabel && e.el.isConnected) e.el.removeAttribute('aria-label');
    }
    canvas.remove();
  };
}

function rules(selector) {
  const els = [...document.querySelectorAll(selector)];
  const stepOf = (r) => (r < 0.08 ? 0 : r < 0.2 ? 0.34 : r < 0.4 ? 0.67 : 1);
  const io = new IntersectionObserver((list) => {
    for (const it of list) {
      const step = stepOf(it.intersectionRect.height / Math.max(1, Math.min(it.boundingClientRect.height, innerHeight)));
      if (step > Number(it.target.dataset.tcStep ?? -1)) { it.target.dataset.tcStep = String(step); it.target.style.setProperty('--tc-rule', String(step)); }
    }
  }, { threshold: [0, 0.02, 0.05, 0.08, 0.12, 0.2, 0.3, 0.4, 0.6] });
  for (const el of els) { if (el.getBoundingClientRect().top > innerHeight) { el.style.setProperty('--tc-rule', '0'); el.dataset.tcStep = '0'; } io.observe(el); }
  return () => { io.disconnect(); for (const el of els) { el.style.removeProperty('--tc-rule'); delete el.dataset.tcStep; } };
}

/** Splits the heading into letter spans (the heading keeps the real string as its accessible name). */
export function weightTitle(h, { rest = 860, dip = 520, radius = 240 } = {}) {
  let alive = true;
  const text = h.textContent.trim();
  h.setAttribute('aria-label', text);
  h.textContent = '';
  const letters = [];
  text.split(' ').forEach((word, wi, all) => {
    const w = document.createElement('span'); w.className = 'tc-w__word'; w.setAttribute('aria-hidden', 'true');
    for (const ch of word) { const c = document.createElement('span'); c.className = 'tc-w__c'; c.textContent = ch; w.append(c); letters.push(c); }
    h.append(w); if (wi < all.length - 1) h.append(' ');
  });
  let centers = [], raf = 0, on = false, t = 0, quiet = 0;
  const touch = coarse();
  const ptr = { x: -9999, y: -9999, tx: -9999, ty: -9999 };
  const kick = () => { quiet = 0; if (on && !raf) raf = requestAnimationFrame(step); };
  const measure = () => {
    for (const el of letters) { el.style.width = ''; el.style.fontVariationSettings = ''; }
    centers = letters.map((el) => { const r = el.getBoundingClientRect(); el.style.width = `${r.width}px`; return { el, x: r.left + r.width / 2 + scrollX, y: r.top + r.height / 2 + scrollY, w: rest }; });
  };
  const step = () => {
    raf = 0;
    if (touch && centers.length) { t += 0.012; const a = centers[0], b = centers[centers.length - 1]; ptr.tx = a.x + (b.x - a.x) * (0.5 + 0.55 * Math.sin(t)); ptr.ty = (a.y + b.y) / 2; }
    if (ptr.x < -9000) { ptr.x = ptr.tx; ptr.y = ptr.ty; }
    ptr.x += (ptr.tx - ptr.x) * 0.2; ptr.y += (ptr.ty - ptr.y) * 0.2;
    let moved = false;
    for (const c of centers) {
      const k = Math.max(0, 1 - Math.hypot(c.x - ptr.x, (c.y - ptr.y) * 1.4) / radius);
      const w = rest - Math.round(((rest - dip) * k * k * (3 - 2 * k)) / 40) * 40;
      if (w !== c.w) { c.w = w; c.el.style.fontVariationSettings = `"wght" ${w}`; moved = true; }
    }
    if (moved) quiet = 0; else quiet++;
    if (on && (touch || quiet <= 5)) raf = requestAnimationFrame(step);
  };
  const onMove = (e) => { if (e.pointerType !== 'touch') { ptr.tx = e.clientX + scrollX; ptr.ty = e.clientY + scrollY; kick(); } };
  const io = new IntersectionObserver(([e]) => { on = e.isIntersecting; kick(); });
  const ro = new ResizeObserver(() => { measure(); kick(); });
  ro.observe(document.documentElement);
  const onResize = () => { measure(); kick(); };
  document.fonts.ready.then(() => { if (!alive) return; measure(); io.observe(h); });
  addEventListener('pointermove', onMove, { passive: true });
  addEventListener('resize', onResize);
  return () => { alive = false; on = false; cancelAnimationFrame(raf); io.disconnect(); ro.disconnect(); removeEventListener('pointermove', onMove); removeEventListener('resize', onResize); h.textContent = text; h.removeAttribute('aria-label'); };
}

/** Markup: <div data-tc-ticker><div class="tc-ticker__rail"><div class="tc-ticker__track">A · B · C · </div></div><span class="tc-ticker__beat"></span></div> */
export function ticker(root) {
  const track = root.querySelector('.tc-ticker__track'), beat = root.querySelector('.tc-ticker__beat');
  if (!track) return () => {};
  const orig = track.textContent;
  track.textContent = orig + orig;
  track.setAttribute('aria-hidden', 'true');
  const railLabel = !root.hasAttribute('aria-label');
  if (railLabel) root.setAttribute('aria-label', orig.trim().replace(/\s+/g, ' '));
  const touch = coarse();
  let v = 0, lastX = null, x = 0, span = 0, raf = 0, on = false;
  const onMove = (e) => { if (lastX !== null) v = v * 0.8 + Math.abs(e.clientX - lastX) * 0.0125; lastX = e.clientX; };
  const step = (now) => {
    raf = on ? requestAnimationFrame(step) : 0;
    if (!span) span = track.scrollWidth / 2 || 1;
    v *= 0.96;
    x = (x + (touch ? 0.6 : 0.45 + Math.min(2.2, v) * 1.4)) % span;
    track.style.transform = `translate3d(${-x.toFixed(1)}px,0,0)`;
    if (beat) { const c = pulseAt(now); beat.style.transform = `scaleX(${(0.55 + c.pulse * 0.45).toFixed(3)})`; beat.style.opacity = (0.4 + c.pulse * 0.35).toFixed(3); }
  };
  const io = new IntersectionObserver(([e]) => {
    on = e.isIntersecting;
    track.style.willChange = on ? 'transform' : '';
    if (on && !raf) raf = requestAnimationFrame(step);
  });
  io.observe(root);
  const onResize = () => { span = 0; };
  addEventListener('pointermove', onMove, { passive: true });
  addEventListener('resize', onResize);
  return () => {
    on = false; cancelAnimationFrame(raf); io.disconnect(); removeEventListener('pointermove', onMove); removeEventListener('resize', onResize);
    track.textContent = orig;
    if (railLabel) root.removeAttribute('aria-label');
  };
}
