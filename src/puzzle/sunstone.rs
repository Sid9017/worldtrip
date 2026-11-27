//! The sun stone: a rotating-ring lock. Four stone rings of eight signs turn
//! around a carved sun; the lock opens when every ring's sun mark points up.
//! Some rings are geared to another, so turning one also turns its partner,
//! the same way or the other way.
//!
//! A puzzle is made by scrambling a solved stone with random turns, so it can
//! always be undone. The autopilot follows a table of distances to the
//! solution, made by a breadth-first search over all 8⁴ positions.

use super::{Input, Puzzle};
use crate::art::{self, pal};
use crate::gfx::{self, ease_out, fade, mix, rgb, Align};
use crate::text::{self as tx, Lang, Text};

pub const RINGS: usize = 4;
pub const SIGNS: usize = 8;
const STATES: usize = SIGNS * SIGNS * SIGNS * SIGNS;

pub struct SunStone {
    /// Steps each ring has turned clockwise, without wrapping (for animation).
    turns: [i32; RINGS],
    /// Eases toward `turns`.
    shown: [f32; RINGS],
    /// Turning ring i also turns ring j by `d` times as much (d is ±1).
    pub links: [Option<(usize, i32)>; RINGS],
    /// The selected ring, 0 the innermost.
    pub sel: usize,
    /// The decorative sign in each sector; sector 0 holds the sun mark.
    glyphs: [[u8; SIGNS]; RINGS],
    /// Moves to the solution from each position.
    dist: Vec<u8>,
    moves: u32,
    t: f32,
    /// Seconds since the lock opened.
    open_t: Option<f32>,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let x = self.0;
        (x ^ (x >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD) >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn encode(rot: [usize; RINGS]) -> usize {
    rot.iter().fold(0, |acc, &r| acc * SIGNS + r)
}

fn decode(mut s: usize) -> [usize; RINGS] {
    let mut rot = [0; RINGS];
    for r in rot.iter_mut().rev() {
        *r = s % SIGNS;
        s /= SIGNS;
    }
    rot
}

/// The position after turning `ring` by `dir`.
fn apply(links: &[Option<(usize, i32)>; RINGS], rot: [usize; RINGS], ring: usize, dir: i32) -> [usize; RINGS] {
    let mut out = rot;
    let turn = |v: usize, by: i32| (v as i32 + by).rem_euclid(SIGNS as i32) as usize;
    out[ring] = turn(out[ring], dir);
    if let Some((j, d)) = links[ring] {
        out[j] = turn(out[j], dir * d);
    }
    out
}

/// Moves to the solved position from every position. Turning back undoes a
/// turn, so the search runs outward from the solution.
fn distances(links: &[Option<(usize, i32)>; RINGS]) -> Vec<u8> {
    let mut dist = vec![u8::MAX; STATES];
    let mut queue = std::collections::VecDeque::from([0usize]);
    dist[0] = 0;
    while let Some(s) = queue.pop_front() {
        for ring in 0..RINGS {
            for dir in [-1, 1] {
                let n = encode(apply(links, decode(s), ring, dir));
                if dist[n] == u8::MAX {
                    dist[n] = dist[s] + 1;
                    queue.push_back(n);
                }
            }
        }
    }
    dist
}

impl SunStone {
    pub fn generate(seed: u64) -> SunStone {
        let mut rng = Rng(seed ^ 0x5EED_0F5A_57AB);
        let mut links = [None; RINGS];
        for (i, l) in links.iter_mut().enumerate() {
            if rng.below(4) != 0 {
                let j = (i + 1 + rng.below(RINGS - 1)) % RINGS;
                *l = Some((j, if rng.below(2) == 0 { 1 } else { -1 }));
            }
        }
        let mut glyphs = [[0u8; SIGNS]; RINGS];
        for g in glyphs.iter_mut() {
            for (k, s) in g.iter_mut().enumerate().skip(1) {
                *s = 1 + ((k + rng.below(5)) % 6) as u8;
            }
        }
        let dist = distances(&links);
        // Scramble until the stone is a few honest moves from open.
        let mut rot = [0; RINGS];
        while dist[encode(rot)] < 4 {
            for _ in 0..10 {
                rot = apply(&links, rot, rng.below(RINGS), if rng.below(2) == 0 { 1 } else { -1 });
            }
        }
        let turns = rot.map(|r| r as i32);
        SunStone {
            turns,
            shown: turns.map(|t| t as f32),
            links,
            sel: RINGS - 1,
            glyphs,
            dist,
            moves: 0,
            t: 0.0,
            open_t: None,
        }
    }

    pub fn rot(&self) -> [usize; RINGS] {
        self.turns.map(|t| t.rem_euclid(SIGNS as i32) as usize)
    }

    /// Moves left to open the lock, at best.
    #[cfg(test)]
    pub fn moves_left(&self) -> u8 {
        self.dist[encode(self.rot())]
    }

    fn turn(&mut self, dir: i32) {
        self.turns[self.sel] += dir;
        if let Some((j, d)) = self.links[self.sel] {
            self.turns[j] += dir * d;
        }
        self.moves += 1;
    }
}

impl Puzzle for SunStone {
    fn heading(&self) -> (&'static str, Text) {
        ("PIEDRA DEL SOL", tx::SUNSTONE_SUB)
    }

    fn update(&mut self, dt: f32, input: Input) {
        self.t += dt;
        let k = 1.0 - (-dt * 14.0).exp();
        for (s, t) in self.shown.iter_mut().zip(self.turns) {
            *s += (t as f32 - *s) * k;
        }
        if let Some(o) = &mut self.open_t {
            *o += dt;
            return;
        }
        if input.up && self.sel + 1 < RINGS {
            self.sel += 1;
        }
        if input.down && self.sel > 0 {
            self.sel -= 1;
        }
        if input.left {
            self.turn(-1);
        }
        if input.right {
            self.turn(1);
        }
        if self.solved() {
            self.open_t = Some(0.0);
        }
    }

    fn solved(&self) -> bool {
        self.rot() == [0; RINGS]
    }

    fn autopilot(&self) -> Option<Input> {
        let rot = self.rot();
        let here = self.dist[encode(rot)];
        if here == 0 {
            return None;
        }
        // The best turn, preferring rings close to the selected one.
        let mut best: Option<(usize, i32)> = None;
        for ring in 0..RINGS {
            for dir in [-1, 1] {
                if self.dist[encode(apply(&self.links, rot, ring, dir))] < here
                    && best.is_none_or(|(b, _)| ring.abs_diff(self.sel) < b.abs_diff(self.sel))
                {
                    best = Some((ring, dir));
                }
            }
        }
        let (ring, dir) = best?;
        Some(match ring.cmp(&self.sel) {
            std::cmp::Ordering::Greater => Input::UP,
            std::cmp::Ordering::Less => Input::DOWN,
            std::cmp::Ordering::Equal if dir > 0 => Input::RIGHT,
            std::cmp::Ordering::Equal => Input::LEFT,
        })
    }

    fn take_moves(&mut self) -> u32 {
        std::mem::take(&mut self.moves)
    }

    fn draw_controls(&self, _action: &str, leave: &str) {
        art::prompts(&[("↑↓", art::Glyph::Ring), ("←→", art::Glyph::Turn), (leave, art::Glyph::Back)]);
    }

    fn draw(&self, cx: f32, cy: f32, lang: Lang) {
        fret_frieze(396.0);
        gfx::text_wrapped(tx::SUNSTONE_HINT.get(lang), 22.0, 96.0, 112.0, 13.0, 19.0, pal::SEPIA, Align::Left);
        let open = self.open_t.map_or(0.0, |o| ease_out(o / 0.8));
        let fills = [rgb(0xE3CFA2), rgb(0xDCC392), rgb(0xE3CFA2), rgb(0xD6BC8A)];
        let linked = self.links[self.sel].map(|(j, _)| j);
        let busy = self.open_t.is_none();

        // The stone: a shadow, an outer band of dots, then each ring.
        gfx::circle(cx + 3.0, cy + 5.0, 160.0, fade(pal::INK, 0.16));
        gfx::circle(cx, cy, 159.0, rgb(0xD6BC8A));
        art::circle_line(cx, cy, 159.0, 1.6, pal::INK);
        art::circle_line(cx, cy, 155.5, 0.6, pal::INK);
        for i in 0..60 {
            let a = (i as f32 * 6.0).to_radians();
            gfx::circle(cx + a.cos() * 151.5, cy + a.sin() * 151.5, 1.1, pal::SEPIA);
        }
        for ring in (0..RINGS).rev() {
            let (r0, r1) = ring_radii(ring);
            let fill = if ring == self.sel && busy { mix(fills[ring], pal::PAPER_LIGHT, 0.55) } else { fills[ring] };
            gfx::ring(cx, cy, r0, r1, 0.0, 360.0, mix(fill, rgb(0xE8C98A), open * 0.5));
            let step = 360.0 / SIGNS as f32;
            for k in 0..SIGNS {
                let a = -90.0 + (k as f32 + self.shown[ring]) * step;
                // Sector dividers, double-cut.
                for off in [-step / 2.0, -step / 2.0 + 1.6] {
                    let rad = (a + off).to_radians();
                    gfx::line(
                        cx + rad.cos() * r0,
                        cy + rad.sin() * r0,
                        cx + rad.cos() * r1,
                        cy + rad.sin() * r1,
                        if off < -step / 2.0 + 1.0 { 1.1 } else { 0.5 },
                        pal::INK,
                    );
                }
                let rad = a.to_radians();
                let (gx, gy) = (cx + rad.cos() * (r0 + r1) / 2.0, cy + rad.sin() * (r0 + r1) / 2.0);
                glyph(self.glyphs[ring][k], gx, gy, a + 90.0, if k == 0 { pal::VERMILION } else { pal::INK_SOFT });
            }
            art::circle_line(cx, cy, r1, 1.3, pal::INK);
            art::circle_line(cx, cy, r1 - 2.6, 0.5, pal::INK);
            art::circle_line(cx, cy, r0, 1.0, pal::INK);
        }
        // Shade hatched across the lower right, as if lit from the upper left.
        hatch_crescent(cx, cy, 44.0, 158.0);
        // Which ring is in hand, and which it drags along.
        if busy {
            let (r0, r1) = ring_radii(self.sel);
            let spin = self.t * 12.0;
            art::circle_dashed(cx, cy, r0 + 1.5, 2.0, 24, spin, pal::VERMILION);
            art::circle_dashed(cx, cy, r1 - 1.5, 2.0, 32, -spin, pal::VERMILION);
            if let Some(j) = linked {
                let (q0, q1) = ring_radii(j);
                art::circle_dashed(cx, cy, (q0 + q1) / 2.0 + 9.0, 0.8, 48, spin, fade(pal::VERMILION, 0.6));
            }
        }

        // The face of the sun in the middle, tongue out as a blade.
        let face = mix(rgb(0xE3CFA2), rgb(0xE8C98A), open);
        gfx::circle(cx, cy, 44.0, rgb(0xDCC392));
        for i in 0..8 {
            let a = (i as f32 * 45.0 + 22.5).to_radians();
            let (w, r0, r1) = (0.22, 26.0, 42.0);
            let p = |ang: f32, r: f32| (cx + ang.cos() * r, cy + ang.sin() * r);
            let (tip, l, rr) = (p(a, r1), p(a - w, r0), p(a + w, r0));
            gfx::tri(tip, l, rr, rgb(0xE3CFA2));
            art::polyline(&[l, tip, rr], 0.9, pal::INK);
        }
        art::circle_line(cx, cy, 44.0, 1.4, pal::INK);
        gfx::circle(cx, cy, 25.0, face);
        art::circle_line(cx, cy, 25.0, 1.2, pal::INK);
        // Headband with beads, brows, eyes, nose, mouth and blade.
        gfx::ring(cx, cy, 19.0, 20.5, 200.0, 340.0, pal::INK);
        for i in 0..5 {
            let a = (215.0 + i as f32 * 27.5f32).to_radians();
            gfx::circle(cx + a.cos() * 22.5, cy + a.sin() * 22.5, 1.1, pal::INK);
        }
        for s in [-1.0f32, 1.0] {
            gfx::curve((cx + s * 4.0, cy - 7.0), (cx + s * 8.0, cy - 10.0), (cx + s * 12.0, cy - 7.0), 1.0, pal::INK);
            gfx::curve((cx + s * 4.5, cy - 4.0), (cx + s * 8.0, cy - 7.0), (cx + s * 11.5, cy - 4.0), 0.9, pal::INK);
            gfx::curve((cx + s * 4.5, cy - 4.0), (cx + s * 8.0, cy - 1.5), (cx + s * 11.5, cy - 4.0), 0.9, pal::INK);
            gfx::circle(cx + s * 8.0, cy - 4.0, 1.3, pal::INK);
            // Ear spools.
            art::circle_line(cx + s * 25.0, cy + 2.0, 4.0, 1.0, pal::INK);
            gfx::circle(cx + s * 25.0, cy + 2.0, 1.2, pal::INK);
        }
        gfx::line(cx, cy - 3.0, cx - 1.5, cy + 4.0, 0.9, pal::INK);
        gfx::curve((cx - 3.5, cy + 4.5), (cx, cy + 6.5), (cx + 3.5, cy + 4.5), 0.9, pal::INK);
        art::rect_line(cx - 6.5, cy + 8.5, 13.0, 4.5, 0.9, pal::INK);
        gfx::tri((cx - 3.0, cy + 13.0), (cx + 3.0, cy + 13.0), (cx, cy + 22.0), pal::VERMILION);
        art::polyline(&[(cx - 3.0, cy + 13.0), (cx, cy + 22.0), (cx + 3.0, cy + 13.0)], 0.7, pal::INK);

        // The mark the suns must meet.
        let top = cy - 162.0;
        gfx::tri((cx - 9.0, top - 13.0), (cx + 9.0, top - 13.0), (cx, top + 1.0), pal::VERMILION);
        art::polyline(
            &[(cx - 11.0, top - 15.0), (cx + 11.0, top - 15.0), (cx, top + 3.0), (cx - 11.0, top - 15.0)],
            0.8,
            pal::INK,
        );
        if open > 0.0 {
            for i in 0..24 {
                let a = (i as f32 * 15.0 + self.t * 10.0).to_radians();
                let (r0, r1) = (163.0, 163.0 + (8.0 + (i % 2) as f32 * 8.0) * open);
                art::stroke(
                    cx + a.cos() * r0,
                    cy + a.sin() * r0,
                    cx + a.cos() * r1,
                    cy + a.sin() * r1,
                    1.3,
                    fade(pal::VERMILION, open),
                    i,
                );
            }
        }
        if busy {
            if let Some((j, d)) = self.links[self.sel] {
                let s = match lang {
                    Lang::Zh => {
                        format!("{}第{}环（{}）", tx::LINKED.get(lang), j + 1, if d > 0 { "同向" } else { "反向" })
                    }
                    Lang::En => format!(
                        "{} ring {}, {}",
                        tx::LINKED.get(lang),
                        j + 1,
                        if d > 0 { "the same way" } else { "the other way" }
                    ),
                };
                gfx::text_wrapped(&s, cx - 298.0, cy + 30.0, 112.0, 13.0, 18.0, pal::VERMILION, Align::Left);
            }
        }
    }
}

/// The stepped fret of Mexica stonework, as a frieze along the foot.
fn fret_frieze(y: f32) {
    use pal::SEPIA;
    gfx::rect(0.0, y, gfx::W, 0.9, SEPIA);
    gfx::rect(0.0, y + 4.0, gfx::W, 0.9, SEPIA);
    gfx::rect(0.0, y + 40.0, gfx::W, 0.9, SEPIA);
    let mut x = -6.0;
    while x < gfx::W {
        let b = y + 36.0;
        art::polyline(
            &[
                (x, b),
                (x, y + 10.0),
                (x + 20.0, y + 10.0),
                (x + 20.0, b - 7.0),
                (x + 9.0, b - 7.0),
                (x + 9.0, y + 18.0),
                (x + 14.0, y + 18.0),
            ],
            1.0,
            SEPIA,
        );
        gfx::line(x, b, x + 30.0, b, 1.0, SEPIA);
        for k in 0..4 {
            let hx = x + 23.0 + k as f32 * 1.6;
            gfx::line(hx, y + 12.0, hx, b - 2.0, 0.5, fade(SEPIA, 0.5));
        }
        x += 30.0;
    }
}

/// Inner and outer radius of a ring, 0 the innermost.
fn ring_radii(ring: usize) -> (f32, f32) {
    (44.0 + ring as f32 * 27.0, 70.0 + ring as f32 * 27.0)
}

/// Hatching at 45° over the stone's lower-right crescent.
fn hatch_crescent(cx: f32, cy: f32, r0: f32, r1: f32) {
    let c = fade(pal::SEPIA, 0.28);
    let shade = |x: f32, y: f32| {
        let (dx, dy) = (x - cx, y - cy);
        let d = dx.hypot(dy);
        d > r0 + 2.0 && d < r1 - 1.0 && (dx + dy) / d.max(1.0) > 0.35 && (dx + 9.0).hypot(dy + 9.0) > r1 - 16.0
    };
    let mut k = -r1 * 1.5;
    while k < r1 * 1.5 {
        // Points on the line x - cx + (y - cy) = ... at 45°: walk along it.
        let mut run: Option<(f32, f32)> = None;
        let mut t = -r1;
        while t <= r1 {
            let (x, y) = (cx + k / 2.0 + t * 0.707, cy + k / 2.0 - t * 0.707);
            let inside = shade(x, y);
            match (inside, run) {
                (true, None) => run = Some((x, y)),
                (false, Some((sx, sy))) => {
                    gfx::line(sx, sy, x, y, 0.6, c);
                    run = None;
                }
                _ => {}
            }
            t += 2.0;
        }
        if let Some((sx, sy)) = run {
            gfx::line(sx, sy, cx + k / 2.0 + r1 * 0.707, cy + k / 2.0 - r1 * 0.707, 0.6, c);
        }
        k += 6.0;
    }
}

/// One carved day sign, in ink, upright toward the centre at `deg` degrees.
fn glyph(kind: u8, x: f32, y: f32, deg: f32, c: raylib_sys::Color) {
    gfx::transformed(x, y, deg, 1.0, 1.0, || match kind {
        // The sun mark.
        0 => {
            art::circle_line(0.0, 0.0, 4.5, 1.4, c);
            gfx::circle(0.0, 0.0, 1.4, c);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                gfx::line(a.cos() * 6.5, a.sin() * 6.5, a.cos() * 9.5, a.sin() * 9.5, 1.3, c);
            }
        }
        // Reed.
        1 => {
            gfx::line(0.0, -8.0, 0.0, 7.0, 1.3, c);
            for y in [-4.0, 0.0, 4.0] {
                gfx::line(-2.5, y, 2.5, y, 0.9, c);
            }
            gfx::curve((0.0, -8.0), (4.0, -10.0), (6.0, -5.0), 0.9, c);
        }
        // Flint knife.
        2 => {
            gfx::curve((-7.0, 0.0), (0.0, -6.0), (7.0, 0.0), 1.2, c);
            gfx::curve((-7.0, 0.0), (0.0, 6.0), (7.0, 0.0), 1.2, c);
            for k in [-2.5f32, 0.0, 2.5] {
                gfx::line(k, 1.0, k + 0.8, 3.0, 0.8, c);
            }
            gfx::circle(-2.5, -1.5, 0.9, c);
        }
        // Water.
        3 => {
            for y in [-4.0f32, 0.0, 4.0] {
                gfx::curve((-7.0, y), (-3.5, y - 2.5), (0.0, y), 0.9, c);
                gfx::curve((0.0, y), (3.5, y + 2.5), (7.0, y), 0.9, c);
            }
        }
        // Wind: a spiral.
        4 => {
            gfx::ring(0.0, 0.0, 5.6, 6.6, 0.0, 300.0, c);
            gfx::ring(0.0, 0.0, 3.0, 4.0, 120.0, 400.0, c);
            gfx::circle(0.0, 0.0, 1.1, c);
        }
        // House.
        5 => {
            art::rect_line(-5.0, -1.0, 10.0, 7.5, 0.9, c);
            art::polyline(&[(-6.5, -1.0), (0.0, -7.5), (6.5, -1.0)], 1.0, c);
            gfx::rect(-1.5, 2.5, 3.0, 3.5, c);
        }
        // Movement (ollin).
        _ => {
            gfx::curve((-6.0, -6.0), (0.0, 0.0), (6.0, -6.0), 1.0, c);
            gfx::curve((-6.0, 6.0), (0.0, 0.0), (6.0, 6.0), 1.0, c);
            art::circle_line(0.0, 0.0, 2.4, 0.9, c);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autopilot_solves_generated_puzzles() {
        for seed in 0..300u64 {
            let mut p = SunStone::generate(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            assert!(!p.solved(), "seed {seed} starts solved");
            assert!(p.moves_left() >= 4 && p.moves_left() != u8::MAX, "seed {seed}: {} moves", p.moves_left());
            let mut steps = 0;
            while let Some(input) = p.autopilot() {
                p.update(1.0 / 60.0, input);
                steps += 1;
                assert!(steps < 200, "seed {seed}: the autopilot wanders");
            }
            assert!(p.solved(), "seed {seed}");
        }
    }

    #[test]
    fn links_turn_partners() {
        let links = [Some((2, -1)), None, None, Some((0, 1))];
        let r = apply(&links, [0; RINGS], 0, 1);
        assert_eq!(r, [1, 0, 7, 0]);
        assert_eq!(apply(&links, r, 0, -1), [0; RINGS], "turning back undoes a turn");
        assert_eq!(decode(encode([3, 1, 4, 1])), [3, 1, 4, 1]);
    }
}
