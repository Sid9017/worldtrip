//! Short-lived decoration: ink specks, sparkles, puffs, floating text,
//! banners and screen shake. Drawn in canvas coordinates; `pan` keeps them
//! on the ground while the world camera moves.

use crate::art::pal;
use crate::gfx::{self, fade, Align};
use raylib_sys::Color;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Speck,
    Sparkle,
    Puff,
}

pub struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    size: f32,
    kind: Kind,
    color: Color,
}

pub struct Floater {
    x: f32,
    y: f32,
    text: String,
    color: Color,
    size: f32,
    life: f32,
    max: f32,
}

pub struct Banner {
    pub title: String,
    pub sub: String,
    pub color: Color,
    pub t: f32,
    pub max: f32,
}

#[derive(Default)]
pub struct Fx {
    parts: Vec<Particle>,
    floats: Vec<Floater>,
    pub banner: Option<Banner>,
    shake: f32,
    rng: u32,
    /// 1 right after the materials change, easing to 0: for HUD bumps.
    pub bump_materials: f32,
    pub time: f32,
}

impl Fx {
    pub fn clear(&mut self) {
        self.parts.clear();
        self.floats.clear();
        self.banner = None;
        self.shake = 0.0;
    }

    fn rand(&mut self) -> f32 {
        if self.rng == 0 {
            self.rng = 0x9E37_79B9;
        }
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x % 10_000) as f32 / 10_000.0
    }

    fn spread(&mut self, k: f32) -> f32 {
        (self.rand() * 2.0 - 1.0) * k
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        for p in &mut self.parts {
            p.life += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            match p.kind {
                Kind::Speck => p.vy += 420.0 * dt,
                Kind::Puff => {
                    p.vx *= 1.0 - 2.0 * dt;
                    p.vy *= 1.0 - 1.5 * dt;
                }
                Kind::Sparkle => {}
            }
        }
        self.parts.retain(|p| p.life < p.max);
        for f in &mut self.floats {
            f.life += dt;
            f.y -= 34.0 * dt * (1.0 - f.life / f.max);
        }
        self.floats.retain(|f| f.life < f.max);
        if let Some(b) = &mut self.banner {
            b.t += dt;
            if b.t > b.max {
                self.banner = None;
            }
        }
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.bump_materials = (self.bump_materials - dt * 3.0).max(0.0);
    }

    /// Moves everything by `(dx, dy)` canvas pixels, as the camera moves the other way.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        for p in &mut self.parts {
            p.x += dx;
            p.y += dy;
        }
        for f in &mut self.floats {
            f.x += dx;
            f.y += dy;
        }
    }

    pub fn offset(&mut self) -> (f32, f32) {
        if self.shake <= 0.0 {
            return (0.0, 0.0);
        }
        let k = self.shake * self.shake * 5.0;
        (self.spread(k), self.spread(k))
    }

    pub fn shake(&mut self, amount: f32) {
        self.shake = self.shake.max(amount);
    }

    /// Ink spattered upward, falling back.
    pub fn specks(&mut self, x: f32, y: f32, color: Color, n: usize) {
        for _ in 0..n {
            let (vx, vy, life, size) =
                (self.spread(70.0), -60.0 - self.rand() * 90.0, 0.45 + self.rand() * 0.3, 1.2 + self.rand() * 1.6);
            self.parts.push(Particle { x, y, vx, vy, life: 0.0, max: life, size, kind: Kind::Speck, color });
        }
    }

    pub fn sparkles(&mut self, x: f32, y: f32, color: Color, n: usize, spread: f32) {
        for _ in 0..n {
            let (dx, dy) = (self.spread(spread), self.spread(spread * 0.7));
            let (vx, vy, max, size) =
                (self.spread(20.0), -20.0 - self.rand() * 30.0, 0.5 + self.rand() * 0.5, 2.5 + self.rand() * 2.5);
            self.parts.push(Particle {
                x: x + dx,
                y: y + dy,
                vx,
                vy,
                life: 0.0,
                max,
                size,
                kind: Kind::Sparkle,
                color,
            });
        }
    }

    pub fn puffs(&mut self, x: f32, y: f32, n: usize) {
        for _ in 0..n {
            let (vx, vy) = (self.spread(60.0), self.spread(25.0) - 10.0);
            let size = 5.0 + self.rand() * 4.0;
            self.parts.push(Particle {
                x,
                y,
                vx,
                vy,
                life: 0.0,
                max: 0.5,
                size,
                kind: Kind::Puff,
                color: pal::PAPER_LIGHT,
            });
        }
    }

    /// Text that floats up and fades, starting `delay` seconds from now.
    pub fn float(&mut self, x: f32, y: f32, text: String, color: Color, size: f32, delay: f32) {
        self.floats.push(Floater { x, y, text, color, size, life: -delay, max: 1.4 });
    }

    pub fn banner(&mut self, title: &str, sub: &str, color: Color, max: f32) {
        self.banner = Some(Banner { title: title.into(), sub: sub.into(), color, t: 0.0, max });
    }

    pub fn draw_world(&self) {
        for p in &self.parts {
            let k = p.life / p.max;
            let a = 1.0 - k * k;
            match p.kind {
                Kind::Speck => gfx::circle(p.x, p.y, p.size, fade(p.color, a)),
                Kind::Sparkle => star(p.x, p.y, p.size * (1.0 - k * 0.5), fade(p.color, a)),
                Kind::Puff => gfx::circle(p.x, p.y, p.size * (0.6 + k), fade(p.color, a * 0.8)),
            }
        }
        for f in &self.floats {
            if f.life < 0.0 {
                continue;
            }
            let k = f.life / f.max;
            let pop = gfx::ease_back((f.life / 0.18).min(1.0));
            let a = if k > 0.7 { 1.0 - (k - 0.7) / 0.3 } else { 1.0 };
            let size = f.size * (0.6 + 0.4 * pop);
            gfx::text_outlined(
                &f.text,
                f.x,
                f.y - size / 2.0,
                size,
                fade(f.color, a),
                fade(pal::PAPER_LIGHT, a),
                2.0,
                Align::Center,
            );
        }
    }

    pub fn draw_banner(&self) {
        let Some(b) = &self.banner else { return };
        // A notice pasted on the sheet: paper, a double rule in its color.
        let inn = gfx::ease_back(b.t / 0.35);
        let a = ((b.max - b.t) / 0.3).clamp(0.0, 1.0);
        let y = 168.0;
        let tw = gfx::measure(&b.title, 30.0).max(gfx::measure(&b.sub, 15.0)) + 80.0;
        let w = tw.max(240.0) * (0.6 + 0.4 * inn);
        let (x0, h) = (320.0 - w / 2.0, if b.sub.is_empty() { 62.0 } else { 86.0 });
        gfx::rect(x0 + 3.0, y + 4.0, w, h, fade(pal::INK, 0.12 * a));
        gfx::rect(x0, y, w, h, fade(pal::PAPER_LIGHT, 0.96 * a));
        crate::art::rect_line(x0, y, w, h, 2.0, fade(b.color, a));
        crate::art::rect_line(x0 + 5.0, y + 5.0, w - 10.0, h - 10.0, 0.7, fade(b.color, a));
        let size = 30.0 * (0.6 + 0.4 * inn);
        gfx::text(&b.title, 320.0, y + 14.0 + (30.0 - size) / 2.0, size, fade(b.color, a), Align::Center);
        if !b.sub.is_empty() {
            gfx::rect(320.0 - 60.0, y + 52.0, 120.0, 0.7, fade(pal::SEPIA, a));
            gfx::text(&b.sub, 320.0, y + 58.0, 15.0, fade(pal::INK_SOFT, a), Align::Center);
        }
    }
}

/// A four-pointed sparkle.
pub fn star(x: f32, y: f32, r: f32, c: Color) {
    let t = r * 0.28;
    gfx::tri((x, y - r), (x - t, y), (x + t, y), c);
    gfx::tri((x, y + r), (x - t, y), (x + t, y), c);
    gfx::tri((x - r, y), (x, y - t), (x, y + t), c);
    gfx::tri((x + r, y), (x, y - t), (x, y + t), c);
}
