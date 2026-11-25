// Worldtrip · 墨游天下 — shared mockup engine.
//
// Every screen is the game's 640×480 canvas, drawn here at 2× (R) so it stays
// sharp when zoomed. Maps come from Natural Earth 1:10m (geo.js), one screen =
// 40×30 cells of the 16384×6912 world grid, about 100 km × 75 km.
//
// The fog is a per-pixel field S: S > 0 is revealed, S is how far inside the
// revealed area the pixel lies (in canvas px), roughened by paper noise. Each
// footstep stamps a disc whose radius grows over `spread` seconds, so the ink
// visibly creeps outward; every style chooses how S turns into pixels (rim,
// halo, layers that print at different depths, tile quantization).

'use strict';
const MW = 640, MH = 480, R = 2;
const CELL = 360 / 16384, VW = 40 * CELL, VH = 30 * CELL;

// ---- Noise ---------------------------------------------------------------
function hash2(x, y, s) {
  let h = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 1442695041) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
function vnoise(x, y, s) {
  const xi = Math.floor(x), yi = Math.floor(y), xf = x - xi, yf = y - yi;
  const u = xf * xf * (3 - 2 * xf), v = yf * yf * (3 - 2 * yf);
  const a = hash2(xi, yi, s), b = hash2(xi + 1, yi, s), c = hash2(xi, yi + 1, s), d = hash2(xi + 1, yi + 1, s);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
function fbm(x, y, s, oct = 4) {
  let t = 0, a = 0.5, f = 1, n = 0;
  for (let i = 0; i < oct; i++) { t += a * vnoise(x * f, y * f, s + i * 31); n += a; f *= 2.03; a *= 0.5; }
  return t / n;
}
/** A smooth field evaluated once per canvas px; `bil` reads it back at any (2×) position. */
function field(fn) {
  const f = new Float32Array(MW * MH);
  for (let y = 0; y < MH; y++) for (let x = 0; x < MW; x++) f[y * MW + x] = fn(x, y);
  return f;
}
function bil(f, X, Y) {
  const x = X < 0 ? 0 : X > MW - 1.001 ? MW - 1.001 : X, y = Y < 0 ? 0 : Y > MH - 1.001 ? MH - 1.001 : Y;
  const xi = x | 0, yi = y | 0, fx = x - xi, fy = y - yi, i = yi * MW + xi;
  return (f[i] * (1 - fx) + f[i + 1] * fx) * (1 - fy) + (f[i + MW] * (1 - fx) + f[i + MW + 1] * fx) * fy;
}
function rng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
const lerp = (a, b, t) => a + (b - a) * t;
const easeOut = t => 1 - Math.pow(1 - clamp(t, 0, 1), 3);
function hex(c) { return [parseInt(c.slice(1, 3), 16), parseInt(c.slice(3, 5), 16), parseInt(c.slice(5, 7), 16)]; }

// ---- Canvases ------------------------------------------------------------
function canvas(w = MW, h = MH) {
  const cv = document.createElement('canvas');
  cv.width = w * R; cv.height = h * R;
  cv.style.width = w + 'px'; cv.style.height = h + 'px';
  const ctx = cv.getContext('2d', { willReadFrequently: true });
  ctx.setTransform(R, 0, 0, R, 0, 0);
  return { cv, ctx };
}

// ---- Geography -----------------------------------------------------------
function toPts(flat) { const p = []; for (let i = 0; i < flat.length; i += 2) p.push([flat[i], flat[i + 1]]); return p; }

/** Rounds a coarse Natural Earth ring and gives it a hand-drawn wobble. */
function roughen(flat, closed, seed, amp = 3, step = 2.5) {
  let p = toPts(flat);
  for (let k = 0; k < 2; k++) {
    const q = [], n = p.length, m = closed ? n : n - 1;
    if (!closed) q.push(p[0]);
    for (let i = 0; i < m; i++) {
      const a = p[i], b = p[(i + 1) % n];
      q.push([a[0] * .75 + b[0] * .25, a[1] * .75 + b[1] * .25], [a[0] * .25 + b[0] * .75, a[1] * .25 + b[1] * .75]);
    }
    if (!closed) q.push(p[n - 1]);
    p = q;
  }
  const d = [], n = p.length, m = closed ? n : n - 1;
  for (let i = 0; i < m; i++) {
    const a = p[i], b = p[(i + 1) % n], L = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    const k = Math.max(1, Math.ceil(L / step));
    for (let j = 0; j < k; j++) d.push([a[0] + (b[0] - a[0]) * j / k, a[1] + (b[1] - a[1]) * j / k, (b[0] - a[0]) / L, (b[1] - a[1]) / L]);
  }
  if (!closed) d.push([p[n - 1][0], p[n - 1][1], 0, 0]);
  return d.map(([x, y, tx, ty]) => {
    const o = (fbm(x * 0.035, y * 0.035, seed, 3) - 0.5) * 2.6 * amp + (vnoise(x * 0.35, y * 0.35, seed + 7) - 0.5) * amp * 0.5;
    return [x - ty * o, y + tx * o];
  });
}
function pathOf(rings, closed = true) {
  const p = new Path2D();
  for (const r of rings) {
    if (r.length < 2) continue;
    p.moveTo(r[0][0], r[0][1]);
    for (let i = 1; i < r.length; i++) p.lineTo(r[i][0], r[i][1]);
    if (closed) p.closePath();
  }
  return p;
}

/** A region of geo.js, projected to the 640×480 screen and roughened. */
function region(key, opt = {}) {
  const g = GEO.regions[key];
  const lon0 = g.lon - VW / 2, lat1 = g.lat + VH / 2;
  const amp = opt.amp ?? 3;
  const proj = (lon, lat) => [(lon - lon0) / VW * MW, (lat1 - lat) / VH * MH];
  const landR = g.land.map((f, i) => roughen(f, true, 11 + i, amp));
  const lakeR = g.lakes.map((f, i) => roughen(f, true, 71 + i, amp * 0.8));
  const riverR = g.rivers.map((f, i) => roughen(f, false, 131 + i, amp * 0.6));
  const land = pathOf(landR), lakes = pathOf(lakeR), rivers = pathOf(riverR, false);
  const sea = new Path2D(); sea.rect(-60, -60, MW + 120, MH + 120); sea.addPath(land);
  const probe = canvas(1, 1).ctx; probe.setTransform(1, 0, 0, 1, 0, 0);
  const isLand = (x, y) => probe.isPointInPath(land, x, y, 'evenodd') && !probe.isPointInPath(lakes, x, y);
  const isLake = (x, y) => probe.isPointInPath(lakes, x, y);
  return { key, en: g.en, zh: g.zh, lon: g.lon, lat: g.lat, proj, land, lakes, rivers, sea, landR, lakeR, riverR, isLand, isLake };
}

/** Lines that follow a shoreline at the given offsets, drawn on one side of it only. */
function shoreLines(ctx, g, offsets, color, lw, side = 'sea') {
  const { cv: t, ctx: c } = canvas();
  // Rings are cut with an opaque eraser, so draw them opaque and fade the result.
  let alpha = 1;
  if (color.length === 9) { alpha = parseInt(color.slice(7), 16) / 255; color = color.slice(0, 7); }
  c.lineJoin = 'round';
  const shores = new Path2D(); shores.addPath(g.land); shores.addPath(g.lakes);
  for (const o of [...offsets].sort((a, b) => b - a)) {
    c.globalCompositeOperation = 'source-over'; c.strokeStyle = color; c.lineWidth = 2 * o + lw; c.stroke(shores);
    c.globalCompositeOperation = 'destination-out'; c.strokeStyle = '#000'; c.lineWidth = Math.max(0.1, 2 * o - lw); c.stroke(shores);
  }
  ctx.save();
  ctx.globalAlpha *= alpha;
  if (side === 'sea') {
    ctx.clip(g.sea, 'evenodd');
    ctx.drawImage(t, 0, 0, MW, MH);
    ctx.restore(); ctx.save(); ctx.globalAlpha *= alpha; ctx.clip(g.lakes); ctx.drawImage(t, 0, 0, MW, MH);
  } else {
    ctx.clip(g.land, 'evenodd');
    const keep = new Path2D(); keep.rect(-60, -60, MW + 120, MH + 120); keep.addPath(g.lakes);
    ctx.clip(keep, 'evenodd');
    ctx.drawImage(t, 0, 0, MW, MH);
  }
  ctx.restore();
}

/** Random points that satisfy `ok`, kept at least `gap` px apart. */
function scatter(n, seed, ok, gap = 14, box = [10, 10, MW - 10, MH - 10]) {
  const r = rng(seed), out = [];
  for (let tries = 0; out.length < n && tries < n * 60; tries++) {
    const x = lerp(box[0], box[2], r()), y = lerp(box[1], box[3], r());
    if (!ok(x, y)) continue;
    if (out.some(p => Math.hypot(p[0] - x, p[1] - y) < gap)) continue;
    out.push([x, y, r()]);
  }
  return out;
}

/** Fills the context with paper: base colour, blotches, fibres and a vignette. */
function paper(ctx, o) {
  const { base, blot = 0, fibre = 0, vignette = 0, seed = 1, w = MW, h = MH, tint } = o;
  const img = ctx.getImageData(0, 0, w * R, h * R), d = img.data;
  const [br, bg, bb] = hex(base), [tr, tg, tb] = hex(tint || base);
  const B = blot ? field((x, y) => fbm(x * 0.012, y * 0.012, seed, 5)) : null;
  const TT = field((x, y) => fbm(x * 0.02, y * 0.02, seed + 9, 3));
  for (let y = 0; y < h * R; y++) for (let x = 0; x < w * R; x++) {
    const X = x / R, Y = y / R, i = (y * w * R + x) * 4;
    let k = 1;
    if (blot) k -= blot * (bil(B, X, Y) - 0.5) * 2;
    if (fibre) k -= fibre * (vnoise(X * 0.9, Y * 0.08, seed + 3) - 0.5 + (hash2(x, y, seed) - 0.5) * 0.6);
    if (vignette) { const dx = X / w - 0.5, dy = Y / h - 0.5; k -= vignette * Math.pow(dx * dx * 2.2 + dy * dy * 2.6, 1.6) * 2.5; }
    const t = clamp((bil(TT, X, Y) - 0.45) * 2, 0, 1);
    d[i] = lerp(br, tr, t) * k; d[i + 1] = lerp(bg, tg, t) * k; d[i + 2] = lerp(bb, tb, t) * k; d[i + 3] = 255;
  }
  ctx.save(); ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.putImageData(img, 0, 0); ctx.restore();
}

// ---- Ink fog -------------------------------------------------------------
class Fog {
  /**
   * opt.paper: canvas of the unexplored surface.
   * opt.layers: [{cv, th, soft}] — the map, printed where S > th (eased over soft px).
   * opt.rim: {color, w, a} — ink pooled just inside the frontier.
   * opt.halo: {color, w, a} — stain bleeding just outside it.
   * opt.noise: {freq, amp, sx, sy, seed} — roughens the frontier.
   * opt.tile: quantize the reveal to tiles of this many px.
   * opt.radius, opt.spread: footprint radius in px and how long the ink takes to reach it.
   */
  constructor(opt) {
    this.o = Object.assign({ radius: 78, spread: 1.5, tile: 0 }, opt);
    const W = this.W = MW * R, H = this.H = MH * R;
    this.S = new Float32Array(W * H).fill(-1e4);
    this.N = new Float32Array(W * H); this.T = new Float32Array(W * H);
    const n = Object.assign({ freq: 0.03, amp: 14, sx: 1, sy: 1, seed: 5 }, opt.noise);
    const F = field((x, y) => fbm(x * n.freq * n.sx, y * n.freq * n.sy, n.seed, 5));
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const X = x / R, Y = y / R, i = y * W + x;
      this.N[i] = (bil(F, X, Y) - 0.5) * 2 * n.amp
        + (vnoise(X * 0.6 * n.sx, Y * 0.6 * n.sy, n.seed + 1) - 0.5) * n.amp * 0.25;
      this.T[i] = vnoise(X * 0.25, Y * 0.25, n.seed + 2);
    }
    const data = cv => cv.getContext('2d').getImageData(0, 0, W, H).data;
    this.P = data(this.o.paper.cv);
    this.L = this.o.layers.map(l => ({ d: data(l.cv), th: l.th || 0, soft: l.soft || 2.5 }));
    // A: the moment the ink front reaches a pixel (-Infinity = already there).
    this.A = new Float32Array(W * H).fill(-Infinity);
    this.v = this.o.radius / this.o.spread;
    this.out = new ImageData(W, H);
    this.pts = [];
  }
  reset() { this.S.fill(-1e4); this.A.fill(-Infinity); this.pts = []; }
  /** Reveals at once along a path, as earlier exploration. */
  history(path, step = 10) {
    for (const p of densify(path, step)) this.stamp(p[0], p[1], this.o.radius, null);
    this.compose(0, 0, this.W, this.H, 0);
  }
  /** A footstep: stamped once; the front then creeps out from it over `spread` seconds. */
  step(x, y, now) {
    const last = this.pts[this.pts.length - 1];
    if (last && Math.hypot(last.x - x, last.y - y) <= 9) return;
    this.pts.push({ x, y, t: now, box: this.stamp(x, y, this.o.radius, now) });
  }
  stamp(cx, cy, r, t) {
    const { W, H, S, A, N } = this, m = r + 30, spread = this.o.spread;
    const x0 = Math.max(0, Math.floor((cx - m) * R)), x1 = Math.min(W, Math.ceil((cx + m) * R));
    const y0 = Math.max(0, Math.floor((cy - m) * R)), y1 = Math.min(H, Math.ceil((cy + m) * R));
    for (let y = y0; y < y1; y++) {
      const dy = y / R - cy;
      for (let x = x0; x < x1; x++) {
        const i = y * W + x, dx = x / R - cx, d = Math.sqrt(dx * dx + dy * dy), s = r - d + N[i];
        if (s <= S[i]) continue;
        // Only pixels not yet inked wait for the front; inked ones stay inked.
        if (t !== null && S[i] <= 0) A[i] = Math.min(A[i] === -Infinity ? Infinity : A[i], t + spread * clamp((d - N[i]) / r, 0, 1));
        S[i] = s;
      }
    }
    return [x0, y0, x1, y1];
  }
  /** Recomposes around footsteps whose ink is still moving. */
  update(now) {
    const { spread, radius } = this.o, life = 2 * spread + 40 / this.v;
    this.pts = this.pts.filter(p => now - p.t <= life);
    if (!this.pts.length) return null;
    let box = null;
    for (const p of this.pts) box = box ? [Math.min(box[0], p.box[0]), Math.min(box[1], p.box[1]), Math.max(box[2], p.box[2]), Math.max(box[3], p.box[3])] : p.box.slice();
    const t = this.o.tile * R;
    if (t) box = [Math.floor(box[0] / t) * t, Math.floor(box[1] / t) * t, Math.min(this.W, Math.ceil(box[2] / t) * t), Math.min(this.H, Math.ceil(box[3] / t) * t)];
    this.compose(...box, now);
    return box;
  }
  depth(i, now) {
    const s = this.S[i], a = this.A[i];
    if (a === -Infinity) return s;
    const g = (now - a) * this.v;
    return g < s ? g : s;
  }
  compose(x0, y0, x1, y1, now) {
    const { W, H, T, P, L, o } = this, out = this.out.data;
    const rim = o.rim, halo = o.halo, tile = o.tile * R;
    const rc = rim && hex(rim.color), hc = halo && hex(halo.color);
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) {
      const i = y * W + x, j = i * 4;
      let s;
      if (tile) {
        const tx = Math.min(W - 1, Math.floor(x / tile) * tile + (tile >> 1)), ty = Math.min(H - 1, Math.floor(y / tile) * tile + (tile >> 1));
        s = this.depth(ty * W + tx, now);
      } else s = this.depth(i, now);
      let r = P[j], g = P[j + 1], b = P[j + 2];
      if (halo && s < 0 && s > -halo.w) {
        const a = halo.a * (1 + s / halo.w) * (0.4 + T[i] * 1.2);
        r += (hc[0] - r) * a; g += (hc[1] - g) * a; b += (hc[2] - b) * a;
      }
      for (const l of L) {
        let c = (s - l.th) / l.soft;
        if (c <= 0) continue;
        if (c > 1) c = 1;
        const a = l.d[j + 3] / 255 * c;
        if (a <= 0) continue;
        r += (l.d[j] - r) * a; g += (l.d[j + 1] - g) * a; b += (l.d[j + 2] - b) * a;
      }
      if (rim && s > 0 && s < rim.w) {
        const t = s / rim.w, a = rim.a * (1 - t) * (1 - t) * (0.5 + T[i]);
        r += (rc[0] - r) * a; g += (rc[1] - g) * a; b += (rc[2] - b) * a;
      }
      out[j] = r; out[j + 1] = g; out[j + 2] = b; out[j + 3] = 255;
    }
    this.dirty = [x0, y0, x1, y1];
  }
  blit(ctx, box) {
    box = box || [0, 0, this.W, this.H];
    ctx.save(); ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.putImageData(this.out, 0, 0, box[0], box[1], box[2] - box[0], box[3] - box[1]);
    ctx.restore();
  }
  revealed(x, y, now = Infinity) { return this.depth(Math.floor(y * R) * this.W + Math.floor(x * R), now) > 0; }
}

function densify(path, step) {
  const out = [];
  for (let i = 0; i < path.length - 1; i++) {
    const a = path[i], b = path[i + 1], L = Math.hypot(b[0] - a[0], b[1] - a[1]), k = Math.max(1, Math.ceil(L / step));
    for (let j = 0; j < k; j++) out.push([lerp(a[0], b[0], j / k), lerp(a[1], b[1], j / k)]);
  }
  if (path.length) out.push(path[path.length - 1]);
  return out;
}
function walker(path, speed) {
  const segs = []; let total = 0;
  for (let i = 0; i < path.length - 1; i++) { const L = Math.hypot(path[i + 1][0] - path[i][0], path[i + 1][1] - path[i][1]); segs.push(L); total += L; }
  return {
    total, duration: total / speed,
    at(t) {
      let d = clamp(t * speed, 0, total);
      for (let i = 0; i < segs.length; i++) {
        if (d <= segs[i] || i === segs.length - 1) {
          const k = clamp(d / segs[i], 0, 1), a = path[i], b = path[i + 1];
          return { x: lerp(a[0], b[0], k), y: lerp(a[1], b[1], k), dx: b[0] - a[0], dy: b[1] - a[1], moving: t * speed < total };
        }
        d -= segs[i];
      }
    },
  };
}

// ---- HUD helpers -----------------------------------------------------------
function dms(lat, lon) {
  const f = (v, p, n) => { const a = Math.abs(v), d = Math.floor(a), m = Math.round((a - d) * 60); return `${d}°${String(m).padStart(2, '0')}′${v >= 0 ? p : n}`; };
  return `${f(lat, 'N', 'S')}  ${f(lon, 'E', 'W')}`;
}
function el(tag, cls, html, parent) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html != null) e.innerHTML = html;
  if (parent) parent.appendChild(e);
  return e;
}

/** Button glyphs of the handheld, as small inline SVG. */
function btn(letter) { return `<b class="btn">${letter}</b>`; }

// ---- World screen ----------------------------------------------------------
/**
 * cfg: { region, amp, paper(ctx,g), layers:[{draw(ctx,g,P), th, soft}], fog:{…},
 *        history:[[lon,lat]], walk:[[lon,lat]], speed, sites:[{lon,lat,…}],
 *        player(ctx,p,t,P), trail(ctx,pts), hud(screen,g,P), prompt(site) }
 */
function worldScreen(screen, cfg) {
  const g = region(cfg.region, { amp: cfg.amp });
  const P = ll => g.proj(ll[0], ll[1]);
  const sites = (cfg.sites || []).map(s => Object.assign({}, s, { p: P([s.lon, s.lat]) }));
  const paperC = canvas(); cfg.paper(paperC.ctx, g);
  const layers = cfg.layers.map(l => { const c = canvas(); l.draw(c.ctx, g, P, sites); return { cv: c.cv, th: l.th, soft: l.soft }; });
  const fog = new Fog(Object.assign({ paper: paperC, layers }, cfg.fog));
  const main = canvas(); main.cv.className = 'map';
  const over = canvas(); over.cv.className = 'over';
  screen.append(main.cv, over.cv);
  const hist = (cfg.history || []).map(P), path = (cfg.walk || []).map(P);
  const w = walker(path, cfg.speed || 55);
  const prompt = el('div', 'prompt', '', screen); prompt.style.opacity = 0;
  cfg.hud && cfg.hud(screen, g, P);

  let t0 = null, trail = [];
  function restart() {
    fog.reset(); fog.history(hist.concat(path.length ? [path[0]] : []));
    fog.blit(main.ctx); trail = hist.slice(); t0 = null;
  }
  restart();
  let visible = true;
  new IntersectionObserver(es => { visible = es[0].isIntersecting; }).observe(screen);
  function frame(ms) {
    requestAnimationFrame(frame);
    if (!visible) return;
    const now = ms / 1000;
    if (t0 === null) t0 = now;
    const t = now - t0;
    const pause = 1.2, hold = 3.5;
    const p = w.at(Math.max(0, t - pause));
    if (t > pause + w.duration + hold) { restart(); return; }
    if (p.moving && t > pause) { fog.step(p.x, p.y, now); trail.push([p.x, p.y]); }
    const box = fog.update(now);
    if (box) fog.blit(main.ctx, box);
    const o = over.ctx; o.clearRect(0, 0, MW, MH);
    cfg.trail && cfg.trail(o, trail);
    cfg.player(o, p, now, P);
    let near = null;
    for (const s of sites) if (s.prompt && t > pause && fog.revealed(s.p[0], s.p[1], now) && Math.hypot(s.p[0] - p.x, s.p[1] - p.y) < 46) near = s;
    if (near) {
      prompt.innerHTML = cfg.prompt(near);
      prompt.style.left = near.p[0] + 'px'; prompt.style.top = near.p[1] + 'px'; prompt.style.opacity = 1;
    } else prompt.style.opacity = 0;
    cfg.overlay && cfg.overlay(o, now, P, fog);
  }
  requestAnimationFrame(frame);
  return { g, P, fog };
}

/** The 110m world on the title screen, partly explored. */
function worldOutline(x, y, w, h) {
  const rings = GEO.world.map(r => toPts(r).map(([u, v]) => [x + u * w, y + v * h]));
  return pathOf(rings);
}

// ---- Page scaffolding ------------------------------------------------------
const SCREENS = [['title', '标题 · Title'], ['world', '大地图探索 · Exploration'], ['puzzle', '解谜 · Puzzle']];
function page(style) {
  const qs = new URLSearchParams(location.search), only = qs.get('screen');
  let z = parseFloat(qs.get('z') || (only ? '1' : '1.5'));
  document.title = `${style.zh} · ${style.en} — 墨游天下 mockup`;
  if (qs.get('sheet')) { document.body.classList.add('sheet'); z = 1; }
  if (only) document.body.classList.add('bare');
  else {
    const head = el('header', 'chrome', `<a href="shots/parchment.png">查看三屏效果图</a><h1>${style.no} · ${style.zh} <small>${style.en}</small></h1><p>${style.note}</p><div class="zoom"></div>`, document.body);
    for (const v of [1, 1.5, 2]) {
      const b = el('button', '', v + '×', head.querySelector('.zoom'));
      b.onclick = () => { z = v; layout(); };
    }
  }
  const frames = [];
  for (const [id, label] of SCREENS) {
    if (only && only !== id) continue;
    const f = el('section', 'frame', only ? null : `<h2>${label}</h2>`, document.body);
    const box = el('div', 'box', null, f);
    const s = el('div', `screen s-${id}`, null, box);
    frames.push({ box, s, id });
  }
  function layout() {
    for (const f of frames) {
      f.box.style.width = MW * z + 'px'; f.box.style.height = MH * z + 'px';
      f.s.style.transform = `scale(${z})`;
    }
  }
  layout();
  const fonts = (style.fonts || []).map(f => document.fonts.load(f, style.sample || '墨游天下 WORLDTRIP'));
  Promise.all(fonts).catch(() => {}).then(() => {
    for (const f of frames) style[f.id](f.s);
  });
}
