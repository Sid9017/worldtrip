//! The Frontier Survey Parchment look (`docs/mockups/parchment.html`): old
//! parchment, dark-brown ink, hachured hills, vermilion for routes and
//! seals. Everything is drawn by hand in code: paper made from noise, ink
//! strokes with a little wobble, and small pen drawings for the traveller,
//! the horse, the sites, the materials and the interface.

use crate::gfx::{self, fade, mix, rgb, Align};
use raylib_sys::{self as ffi, Color, Texture2D};
use std::cell::RefCell;

pub mod pal {
    use crate::gfx::rgb;
    use raylib_sys::Color;

    /// The sheet: base and the darker tint its stains run to.
    pub const PAPER: Color = rgb(0xEAD8AE);
    pub const PAPER_TINT: Color = rgb(0xD8BD88);
    /// Labels and plaques pasted on the map.
    pub const PAPER_LIGHT: Color = rgb(0xF0E2BF);
    pub const PAPER_DARK: Color = rgb(0xC9AD7A);
    pub const INK: Color = rgb(0x3A2716);
    pub const INK_SOFT: Color = rgb(0x523A22);
    pub const SEPIA: Color = rgb(0x6B4A2B);
    pub const VERMILION: Color = rgb(0x9B2D1F);
    pub const WATER: Color = rgb(0x3D6E8F);
    pub const SEA_TINT: Color = rgb(0xB89C6A);
    pub const HALO: Color = rgb(0x9E7B45);
    pub const GOLD: Color = rgb(0xB07A3C);
    pub const JADE: Color = rgb(0x5F7F5A);
}

use pal::*;

// ---- Noise -----------------------------------------------------------------

/// Hashes a cell to 0..1, for scattering marks the same way every frame.
pub fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h =
        (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ salt.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Smooth value noise in 0..1.
pub fn vnoise(x: f32, y: f32, salt: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - xi as f32, y - yi as f32);
    let (u, v) = (xf * xf * (3.0 - 2.0 * xf), yf * yf * (3.0 - 2.0 * yf));
    let (a, b) = (hash(xi, yi, salt), hash(xi + 1, yi, salt));
    let (c, d) = (hash(xi, yi + 1, salt), hash(xi + 1, yi + 1, salt));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

pub fn fbm(x: f32, y: f32, salt: u32, oct: u32) -> f32 {
    let (mut t, mut amp, mut f, mut n) = (0.0, 0.5, 1.0, 0.0);
    for i in 0..oct {
        t += amp * vnoise(x * f, y * f, salt + i * 31);
        n += amp;
        f *= 2.03;
        amp *= 0.5;
    }
    t / n
}

// ---- Paper -----------------------------------------------------------------

struct Sheets {
    paper: Option<Texture2D>,
    vignette: Option<Texture2D>,
}

thread_local! {
    static SHEETS: RefCell<Sheets> = const { RefCell::new(Sheets { paper: None, vignette: None }) };
}

/// An RGBA texture from pixels, smoothly filtered.
pub fn upload(px: &mut [u8], w: i32, h: i32) -> Texture2D {
    unsafe {
        let img = ffi::Image {
            data: px.as_mut_ptr().cast(),
            width: w,
            height: h,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        let t = ffi::LoadTextureFromImage(img);
        ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        t
    }
}

/// How much the sheet darkens toward its edges, 0 in the middle.
fn vignette_at(x: f32, y: f32) -> f32 {
    let (dx, dy) = (x / gfx::W - 0.5, y / gfx::H - 0.5);
    (dx * dx * 2.2 + dy * dy * 2.6).powf(1.6) * 2.5
}

/// A sheet of old parchment: stains, a tint where it has yellowed, fibres
/// and grain, darker toward the edges. Made once, as in the mockup.
fn make_paper() -> Texture2D {
    let (w, h) = (gfx::W as i32, gfx::H as i32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let mut k = 1.0;
            k -= 0.13 * (fbm(fx * 0.012, fy * 0.012, 4, 5) - 0.5) * 2.0;
            k -= 0.05 * (vnoise(fx * 0.9, fy * 0.08, 7) - 0.5 + (hash(x, y, 4) - 0.5) * 0.6);
            k -= 0.24 * vignette_at(fx, fy);
            let t = ((fbm(fx * 0.02, fy * 0.02, 13, 3) - 0.45) * 2.0).clamp(0.0, 1.0);
            let c = mix(PAPER, PAPER_TINT, t);
            let k = k.clamp(0.0, 1.2);
            px.extend_from_slice(&[(c.r as f32 * k) as u8, (c.g as f32 * k) as u8, (c.b as f32 * k) as u8, 255]);
        }
    }
    upload(&mut px, w, h)
}

/// The edge darkening alone, laid over the live map.
fn make_vignette() -> Texture2D {
    let (w, h) = (160, 120);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = (vignette_at(x as f32 * 4.0 + 2.0, y as f32 * 4.0 + 2.0) * 0.26).clamp(0.0, 0.8);
            px.extend_from_slice(&[0x3A, 0x27, 0x16, (a * 255.0) as u8]);
        }
    }
    upload(&mut px, w, h)
}

/// Covers the canvas with the parchment sheet.
pub fn paper() {
    let t = SHEETS.with(|s| *s.borrow_mut().paper.get_or_insert_with(make_paper));
    gfx::tex(t, (0.0, 0.0, gfx::W, gfx::H), (0.0, 0.0, gfx::W, gfx::H), (0.0, 0.0), gfx::WHITE);
}

/// Darkens the canvas edge like the sheet's.
pub fn vignette() {
    let t = SHEETS.with(|s| *s.borrow_mut().vignette.get_or_insert_with(make_vignette));
    gfx::tex(t, (0.0, 0.0, 160.0, 120.0), (0.0, 0.0, gfx::W, gfx::H), (0.0, 0.0), gfx::WHITE);
}

// ---- The pen ---------------------------------------------------------------

/// A line drawn by hand: it wanders a little off true and swells in the middle.
pub fn stroke(x1: f32, y1: f32, x2: f32, y2: f32, thick: f32, c: Color, seed: u32) {
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = dx.hypot(dy).max(0.01);
    let (nx, ny) = (-dy / len, dx / len);
    let n = ((len / 6.0).ceil() as i32).clamp(1, 12);
    let wob = (len * 0.03).min(1.2);
    let mut prev = (x1, y1);
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let bulge = (t * std::f32::consts::PI).sin();
        let o = if i == n { 0.0 } else { (hash(i, seed as i32, 3) - 0.5) * 2.0 * wob * bulge };
        let p = (x1 + dx * t + nx * o, y1 + dy * t + ny * o);
        gfx::line(prev.0, prev.1, p.0, p.1, thick * (0.8 + 0.35 * bulge), c);
        prev = p;
    }
}

/// A polyline through `pts` with round joints.
pub fn polyline(pts: &[(f32, f32)], thick: f32, c: Color) {
    for w in pts.windows(2) {
        gfx::line(w[0].0, w[0].1, w[1].0, w[1].1, thick, c);
    }
    if thick > 1.6 && pts.len() > 2 {
        for p in &pts[1..pts.len() - 1] {
            gfx::circle(p.0, p.1, thick / 2.0, c);
        }
    }
}

/// A circle outline in ink.
pub fn circle_line(x: f32, y: f32, r: f32, thick: f32, c: Color) {
    gfx::ring(x, y, (r - thick / 2.0).max(0.0), r + thick / 2.0, 0.0, 360.0, c);
}

/// A dashed circle outline, `n` dashes, turned by `phase` degrees.
pub fn circle_dashed(x: f32, y: f32, r: f32, thick: f32, n: u32, phase: f32, c: Color) {
    let step = 360.0 / n as f32;
    for i in 0..n {
        let a = phase + i as f32 * step;
        gfx::ring(x, y, r - thick / 2.0, r + thick / 2.0, a, a + step * 0.55, c);
    }
}

/// A rectangle outline.
pub fn rect_line(x: f32, y: f32, w: f32, h: f32, thick: f32, c: Color) {
    gfx::rect(x, y, w, thick, c);
    gfx::rect(x, y + h - thick, w, thick, c);
    gfx::rect(x, y, thick, h, c);
    gfx::rect(x + w - thick, y, thick, h, c);
}

/// A dashed rectangle outline.
pub fn rect_dashed(x: f32, y: f32, w: f32, h: f32, thick: f32, dash: f32, c: Color) {
    let mut t = 0.0;
    while t < w {
        let l = dash.min(w - t);
        gfx::rect(x + t, y, l, thick, c);
        gfx::rect(x + t, y + h - thick, l, thick, c);
        t += dash * 1.7;
    }
    let mut t = 0.0;
    while t < h {
        let l = dash.min(h - t);
        gfx::rect(x, y + t, thick, l, c);
        gfx::rect(x + w - thick, y + t, thick, l, c);
        t += dash * 1.7;
    }
}

/// Parallel hatching at 45° across a box, for shade.
pub fn hatch(x: f32, y: f32, w: f32, h: f32, gap: f32, thick: f32, c: Color) {
    // Lines u + v = k, with u from the left and v up from the bottom.
    let mut k = gap / 2.0;
    while k < w + h {
        let (u0, u1) = ((k - h).max(0.0), k.min(w));
        gfx::line(x + u0, y + h - (k - u0), x + u1, y + h - (k - u1), thick, c);
        k += gap;
    }
}

/// Text with a halo of paper behind it, as map labels are lettered.
pub fn label(s: &str, x: f32, y: f32, size: f32, spacing: f32, c: Color, align: Align) -> f32 {
    let halo = fade(PAPER, 0.75);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        gfx::text_spaced(s, x + dx, y + dy, size, spacing, halo, align);
    }
    gfx::text_spaced(s, x, y, size, spacing, c, align)
}

/// Degrees and minutes: 40°42'N 14°15'E.
pub fn dms(lon: f32, lat: f32) -> String {
    let f = |v: f32, pos: char, neg: char| {
        let a = v.abs();
        format!("{}°{:02}'{}", a.floor() as i32, (a.fract() * 60.0).floor() as i32, if v >= 0.0 { pos } else { neg })
    };
    format!("{} {}", f(lat, 'N', 'S'), f(lon, 'E', 'W'))
}

// ---- The traveller and the horse --------------------------------------------

/// The traveller standing at `(x, y)` (their feet), facing `face` (-1 west, 1 east).
pub fn traveller(x: f32, y: f32, face: f32, walk: f32, moving: bool, s: f32) {
    let f = face;
    gfx::ellipse(x, y + s, 7.0 * s, 2.2 * s, fade(INK, 0.22));
    let step = if moving { (walk * 9.0).sin() } else { 0.0 };
    let bob = if moving { (walk * 18.0).sin().abs() * 1.2 * s } else { 0.0 };
    // Legs and boots.
    let hip = y - 9.0 * s - bob;
    for (k, side) in [(1.0, -1.0f32), (-1.0, 1.0)] {
        let fx = x + side * 1.6 * s + step * k * 2.6 * s;
        gfx::line(x + side * 1.4 * s, hip, fx, y - 1.2 * s, 2.0 * s, INK);
        gfx::line(fx - 0.6 * s, y - 0.6 * s, fx + f * 2.2 * s, y - 0.6 * s, 1.6 * s, INK);
    }
    let y = y - bob;
    // The pack on the back, strapped.
    let px = x - f * 6.2 * s;
    gfx::rrect(px - 2.8 * s, y - 19.5 * s, 5.6 * s, 8.5 * s, 1.5 * s, SEPIA);
    gfx::line(px - 2.8 * s, y - 15.5 * s, px + 2.8 * s, y - 15.5 * s, 0.6 * s, INK);
    gfx::rect(px - 3.6 * s, y - 20.5 * s, 7.2 * s, 2.0 * s, rgb(0x8A6A48));
    // The coat: a long trapezoid with folds scratched in.
    gfx::tri((x - 5.0 * s, y - 8.0 * s), (x + 5.0 * s, y - 8.0 * s), (x - 2.6 * s, y - 20.0 * s), INK);
    gfx::tri((x + 5.0 * s, y - 8.0 * s), (x + 2.6 * s, y - 20.0 * s), (x - 2.6 * s, y - 20.0 * s), INK);
    for i in 0..3 {
        let fx = x + (i as f32 - 1.0) * 1.8 * s;
        gfx::line(fx, y - 18.0 * s, fx + (i as f32 - 1.0) * 0.8 * s, y - 9.0 * s, 0.5 * s, fade(PAPER, 0.35));
    }
    gfx::line(x - 3.0 * s, y - 15.0 * s, x + 3.0 * s, y - 15.0 * s, 0.9 * s, SEPIA);
    // The arm and staff.
    let sx = x + f * 6.5 * s;
    gfx::line(x + f * 1.5 * s, y - 18.0 * s, sx, y - 13.0 * s, 1.6 * s, INK);
    gfx::line(sx, y - 26.0 * s, sx + f * 0.8 * s, y + bob, 1.1 * s, SEPIA);
    gfx::circle(sx, y - 26.0 * s, 1.0 * s, SEPIA);
    // Head, and a hat with a red band.
    gfx::circle(x, y - 22.5 * s, 2.8 * s, INK);
    gfx::rect(x - 6.0 * s, y - 25.5 * s, 12.0 * s, 1.5 * s, INK);
    gfx::rrect(x - 3.2 * s, y - 29.0 * s, 6.4 * s, 4.0 * s, s, INK);
    gfx::rect(x - 3.2 * s, y - 26.4 * s, 6.4 * s, 0.9 * s, VERMILION);
}

/// The traveller on horseback, the hooves at `(x, y)`.
pub fn rider(x: f32, y: f32, face: f32, walk: f32, moving: bool, s: f32) {
    let f = face;
    let gait = if moving { (walk * 7.0).sin() } else { 0.0 };
    gfx::ellipse(x, y + s, 13.0 * s, 2.6 * s, fade(INK, 0.22));
    let horse = rgb(0x5A3A20);
    // Legs: two pairs swinging opposite, each with a knee and a hoof.
    for (i, lx) in [-8.5f32, -5.5, 6.0, 9.0].iter().enumerate() {
        let swing = if i % 2 == 0 { gait } else { -gait } * 2.6 * s;
        let (top, foot) = ((x + lx * s * f, y - 9.5 * s), (x + lx * s * f + swing, y - 0.5 * s));
        let knee = ((top.0 + foot.0) / 2.0 + swing * 0.4, (top.1 + foot.1) / 2.0);
        polyline(&[top, knee, foot], 1.9 * s, if i % 2 == 0 { horse } else { mix(horse, INK, 0.4) });
        gfx::rect(foot.0 - 1.2 * s, foot.1 - 0.8 * s, 2.4 * s, 1.4 * s, INK);
    }
    let y = y - gait.abs() * s;
    // Body, chest and rump, with hatched shade along the belly.
    gfx::ellipse(x, y - 12.5 * s, 11.5 * s, 4.6 * s, horse);
    gfx::circle(x + f * 7.5 * s, y - 12.5 * s, 4.6 * s, horse);
    gfx::circle(x - f * 8.0 * s, y - 13.0 * s, 4.4 * s, horse);
    for i in 0..5 {
        let hx = x - f * (4.0 - i as f32 * 2.2) * s;
        gfx::line(hx, y - 8.6 * s, hx + f * 1.8 * s, y - 10.8 * s, 0.5 * s, fade(INK, 0.7));
    }
    // Neck, head and ear.
    let (nx, ny) = (x + f * 13.5 * s, y - 22.0 * s);
    gfx::tri((x + f * 6.0 * s, y - 16.5 * s), (x + f * 10.5 * s, y - 10.0 * s), (nx, ny), horse);
    gfx::tri((x + f * 6.0 * s, y - 16.5 * s), (nx - f * 3.0 * s, ny - s), (nx, ny), horse);
    gfx::tri(
        (nx - f * 1.5 * s, ny - 2.0 * s),
        (nx + f * 6.5 * s, ny + 3.5 * s),
        (nx + f * 5.5 * s, ny + 5.5 * s),
        horse,
    );
    gfx::tri(
        (nx - f * 1.5 * s, ny - 2.0 * s),
        (nx + f * 5.5 * s, ny + 5.5 * s),
        (nx - f * 0.5 * s, ny + 3.0 * s),
        horse,
    );
    gfx::tri((nx - f * 0.5 * s, ny - 1.5 * s), (nx + f * s, ny - 5.0 * s), (nx + f * 1.5 * s, ny - s), INK);
    gfx::circle(nx + f * 2.0 * s, ny + 0.5 * s, 0.7 * s, PAPER);
    // Mane and tail in quick strokes.
    for i in 0..5 {
        let t = i as f32 / 4.0;
        let (mx, my) = (x + f * (6.0 + t * 6.5) * s, y - (16.0 + t * 6.0) * s);
        gfx::line(mx, my, mx - f * 2.5 * s, my + 1.5 * s, 0.9 * s, INK);
    }
    let (tx, ty) = (x - f * 12.0 * s, y - 15.0 * s);
    for k in 0..4 {
        let sway = (walk * 5.0 + k as f32).sin() * 1.2 * s;
        gfx::curve(
            (tx, ty),
            (tx - f * 4.0 * s, ty + 3.0 * s),
            (tx - f * (3.0 + k as f32) * s + sway, ty + 10.0 * s),
            0.9 * s,
            INK,
        );
    }
    // Saddle cloth with a red border, then the rider.
    gfx::rect(x - 4.5 * s, y - 17.0 * s, 9.0 * s, 5.0 * s, SEPIA);
    gfx::rect(x - 4.5 * s, y - 12.6 * s, 9.0 * s, 0.9 * s, VERMILION);
    traveller(x - f * 0.5 * s, y - 11.5 * s, f, 0.0, false, s * 0.62);
}

// ---- Map symbols for sites ---------------------------------------------------

/// The sun stone's symbol: a red double ring round a small sun; solved, a ring and a red tick.
pub fn sun_stone_mark(x: f32, y: f32, solved: bool, t: f32) {
    if solved {
        gfx::circle(x, y, 8.0, fade(PAPER, 0.6));
        circle_line(x, y, 8.0, 1.2, SEPIA);
        polyline(&[(x - 4.0, y), (x - 1.0, y + 3.5), (x + 5.0, y - 4.5)], 2.0, VERMILION);
        return;
    }
    gfx::circle(x, y, 9.0, fade(PAPER, 0.7));
    circle_line(x, y, 9.0, 1.6, VERMILION);
    circle_line(x, y, 12.0, 0.8, VERMILION);
    circle_line(x, y, 3.0, 1.2, VERMILION);
    for i in 0..8 {
        let a = (i as f32 * 45.0 + t * 8.0).to_radians();
        gfx::line(x + a.cos() * 4.5, y + a.sin() * 4.5, x + a.cos() * 7.0, y + a.sin() * 7.0, 1.0, VERMILION);
    }
}

/// A waystone: an ink obelisk with a cap, red once lit, sending out signal arcs.
pub fn waystone_mark(x: f32, y: f32, lit: bool, t: f32) {
    gfx::ellipse(x, y + 6.5, 6.0, 1.6, fade(INK, 0.2));
    gfx::tri((x - 4.0, y + 6.0), (x + 4.0, y + 6.0), (x - 2.5, y - 7.0), INK);
    gfx::tri((x + 4.0, y + 6.0), (x + 2.5, y - 7.0), (x - 2.5, y - 7.0), INK);
    gfx::line(x - 1.0, y - 5.0, x - 2.2, y + 5.0, 0.6, fade(PAPER, 0.5));
    gfx::rect(x - 3.5, y - 11.0, 7.0, 4.0, if lit { VERMILION } else { SEPIA });
    if lit {
        let k = (t * 1.5).fract();
        for (r, a) in [(9.0, 1.0), (9.0 + 5.0 * k, 1.0 - k)] {
            gfx::ring(x, y - 9.0, r - 0.4, r + 0.4, -34.0, 34.0, fade(VERMILION, a));
            gfx::ring(x, y - 9.0, r - 0.4, r + 0.4, 146.0, 214.0, fade(VERMILION, a));
        }
    }
}

// ---- Material and vehicle icons ---------------------------------------------

/// A material's icon, about `2r` across.
pub fn material(key: &str, x: f32, y: f32, r: f32) {
    let s = r / 8.0;
    match key {
        "jade" => {
            // A carved bi disc.
            gfx::circle(x, y, 7.0 * s, rgb(0x6F8F6A));
            gfx::circle(x - 1.5 * s, y - 1.5 * s, 4.0 * s, fade(rgb(0x9DB894), 0.6));
            gfx::circle(x, y, 2.4 * s, PAPER);
            circle_line(x, y, 7.0 * s, 1.1 * s, INK);
            circle_line(x, y, 2.4 * s, 0.8 * s, INK);
            for i in 0..6 {
                let a = (i as f32 * 60.0 + 15.0).to_radians();
                gfx::circle(x + a.cos() * 4.7 * s, y + a.sin() * 4.7 * s, 0.6 * s, INK);
            }
        }
        "gold" => {
            // A little pouch of gold dust, spilling.
            let bag = rgb(0x8A6A48);
            gfx::ellipse(x, y + 2.0 * s, 5.5 * s, 4.8 * s, bag);
            gfx::tri((x - 3.0 * s, y - 2.0 * s), (x + 3.0 * s, y - 2.0 * s), (x, y - 6.5 * s), bag);
            gfx::tri((x - 3.0 * s, y - 6.5 * s), (x + 3.0 * s, y - 6.5 * s), (x, y - 3.5 * s), bag);
            gfx::line(x - 3.2 * s, y - 2.5 * s, x + 3.2 * s, y - 2.5 * s, 1.0 * s, INK);
            circle_line(x, y + 2.0 * s, 5.0 * s, 0.9 * s, INK);
            for (dx, dy) in [(5.5, 5.5), (7.0, 3.5), (3.5, 6.8), (7.5, 6.5)] {
                gfx::circle(x + dx * s, y + dy * s, s, rgb(0xC99A3C));
            }
            gfx::circle(x - 1.5 * s, y + s, 1.6 * s, rgb(0xC99A3C));
        }
        "obsidian" => {
            // A knapped shard with ripple marks.
            let dark = rgb(0x2F2A33);
            let p = [
                (x - 6.0 * s, y + 5.0 * s),
                (x - 2.0 * s, y - 7.0 * s),
                (x + 5.0 * s, y - 3.5 * s),
                (x + 4.0 * s, y + 6.0 * s),
            ];
            gfx::tri(p[0], p[1], p[2], dark);
            gfx::tri(p[0], p[2], p[3], dark);
            polyline(&[p[0], p[1], p[2], p[3], p[0]], 0.9 * s, INK);
            gfx::line(x - 1.5 * s, y - 4.5 * s, x + 2.5 * s, y + 4.0 * s, 0.7 * s, fade(PAPER, 0.5));
            gfx::curve((x - 3.5 * s, y + s), (x - s, y - s), (x + s, y + 3.5 * s), 0.5 * s, fade(PAPER, 0.35));
        }
        _ => {
            gfx::circle(x, y, 5.0 * s, SEPIA);
            circle_line(x, y, 5.0 * s, 1.0, INK);
        }
    }
}

/// A boot, for walking.
pub fn boot_icon(x: f32, y: f32, s: f32) {
    gfx::rect(x - 4.0 * s, y - 7.0 * s, 5.0 * s, 9.0 * s, INK);
    gfx::tri((x - 4.0 * s, y + 2.0 * s), (x + 6.0 * s, y + 2.0 * s), (x + s, y - 2.0 * s), INK);
    gfx::rect(x - 4.0 * s, y + 2.0 * s, 10.0 * s, 2.5 * s, INK);
    gfx::line(x - 4.0 * s, y + 3.2 * s, x + 6.0 * s, y + 3.2 * s, 0.6 * s, PAPER);
}

/// A horse's head, for riding.
pub fn horse_icon(x: f32, y: f32, s: f32) {
    let c = rgb(0x5A3A20);
    gfx::tri((x - 4.0 * s, y + 6.0 * s), (x + 3.0 * s, y + 6.0 * s), (x - s, y - 5.0 * s), c);
    gfx::tri((x - s, y - 5.0 * s), (x + 7.0 * s, y), (x + 5.0 * s, y + 2.5 * s), c);
    gfx::tri((x - s, y - 5.0 * s), (x + 5.0 * s, y + 2.5 * s), (x - s, y + 2.0 * s), c);
    gfx::tri((x - 1.5 * s, y - 4.0 * s), (x - 0.5 * s, y - 8.0 * s), (x + s, y - 4.0 * s), INK);
    for i in 0..4 {
        let my = y - 4.0 * s + i as f32 * 2.5 * s;
        gfx::line(x - 1.5 * s, my, x - 4.5 * s, my + 1.5 * s, 0.8 * s, INK);
    }
    gfx::circle(x + 1.8 * s, y - 2.0 * s, 0.6 * s, PAPER);
}

// ---- Interface -----------------------------------------------------------------

/// A button: an inked roundel with the letter in paper. Returns its width.
pub fn button(label: &str, x: f32, y: f32, size: f32, hot: bool) -> f32 {
    let fill = if hot { VERMILION } else { INK };
    if matches!(label, "Start" | "Select") {
        // The two small system keys, not words in a pill.
        let w = size * 1.22;
        gfx::rrect(x, y + size * 0.2, w, size * 0.6, size * 0.3, fill);
        let (cx, cy) = (x + w * 0.5, y + size * 0.5);
        if label == "Start" {
            gfx::tri((cx - 2., cy - 3.), (cx - 2., cy + 3.), (cx + 3., cy), PAPER_LIGHT);
        } else {
            gfx::line(cx - 3., cy, cx + 3., cy, 1.6, PAPER_LIGHT);
        }
        return w;
    }
    let ts = size * 0.62;
    if label.chars().count() == 1 {
        let r = size / 2.0;
        gfx::circle(x + r, y + r, r, fill);
        gfx::text(label, x + r, y + (size - ts) / 2.0 - ts * 0.12, ts, PAPER_LIGHT, Align::Center);
        return size;
    }
    let w = gfx::measure(label, ts) + size * 0.6;
    gfx::rrect(x, y, w, size, size / 2.0, fill);
    gfx::text(label, x + w / 2.0, y + (size - ts) / 2.0 - ts * 0.12, ts, PAPER_LIGHT, Align::Center);
    w
}

/// Small ink drawings for actions. Physical key legends remain independent (including swapped A/B).
#[derive(Clone, Copy)]
pub enum Glyph {
    Map,
    Menu,
    Boot,
    Horse,
    Back,
    Confirm,
    Play,
    Zoom,
    Travel,
    Turn,
    Ring,
    Pick,
    Collect,
    Hammer,
    Globe,
    Inspect,
    Light,
}

pub fn glyph(g: Glyph, x: f32, y: f32) {
    use Glyph::*;
    gfx::transformed(x, y, 0., 1., 1., || {
        let line = |pts: &[(f32, f32)]| polyline(pts, 1.55, INK);
        match g {
            Map => {
                line(&[
                    (-8., -5.),
                    (-3., -7.),
                    (2., -5.),
                    (8., -7.),
                    (8., 5.),
                    (2., 7.),
                    (-3., 5.),
                    (-8., 7.),
                    (-8., -5.),
                ]);
                line(&[(-3., -7.), (-3., 5.)]);
                line(&[(2., -5.), (2., 7.)]);
            }
            Menu => {
                for y in [-4.5, 0., 4.5] {
                    line(&[(-7., y), (7., y)]);
                }
            }
            Boot => boot_icon(0., 0., 1.1),
            Horse => horse_icon(0., 0., 1.05),
            Back => {
                line(&[(-1., -6.), (-7., 0.), (-1., 5.)]);
                line(&[(-6., 0.), (3., 0.), (6., -2.), (6., -5.)]);
            }
            Confirm => line(&[(-7., 0.), (-2., 5.), (7., -5.)]),
            Play => gfx::tri((-4., -6.), (-4., 6.), (6., 0.), INK),
            Zoom | Inspect => {
                circle_line(-2., -2., 4.6, 1.5, INK);
                line(&[(1.5, 1.5), (7., 7.)]);
                if matches!(g, Zoom) {
                    line(&[(-4., -2.), (0., -2.)]);
                    line(&[(-2., -4.), (-2., 0.)]);
                }
            }
            Travel => {
                line(&[(-6., 6.), (-2., -2.), (7., -7.), (3., 3.), (-6., 6.)]);
                line(&[(-2., -2.), (2., 2.)]);
            }
            Turn => {
                gfx::ring(0., 0., 4.7, 6.3, 35., 325., INK);
                line(&[(2., -4.), (6., -3.), (6., -7.)]);
            }
            Ring => {
                circle_line(0., 0., 6.4, 1.5, INK);
                circle_line(0., 0., 3.2, 1.4, INK);
            }
            Pick => {
                for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    line(&[(3. * a, 6. * b), (6. * a, 6. * b), (6. * a, 3. * b)]);
                }
                gfx::circle(0., 0., 1.5, INK);
            }
            Collect => {
                line(&[(-7., 2.), (-6., 6.), (6., 6.), (7., 2.)]);
                line(&[(0., -7.), (0., 2.)]);
                line(&[(-3., -1.), (0., 2.), (3., -1.)]);
            }
            Hammer => {
                gfx::transformed(0., 0., 35., 1., 1., || {
                    gfx::rect(-1.2, -3., 2.4, 11., INK);
                    gfx::rect(-5., -6., 10., 4.5, INK);
                });
            }
            Globe => {
                circle_line(0., 0., 6.5, 1.4, INK);
                line(&[(-6., 0.), (6., 0.)]);
                for k in [-1., 1.] {
                    gfx::curve((0., -6.), (6. * k, 0.), (0., 6.), 1.1, INK);
                }
            }
            Light => {
                gfx::tri((-3., 3.), (0., -7.), (4., 3.), VERMILION);
                line(&[(-4., 5.), (4., 5.)]);
            }
        }
    });
}

fn button_width(label: &str, size: f32) -> f32 {
    if matches!(label, "Start" | "Select") {
        size * 1.22
    } else if label.chars().count() == 1 {
        size
    } else {
        gfx::measure(label, size * 0.62) + size * 0.6
    }
}

/// Unboxed key + pictogram pairs. Same pair spacing in world and menu screens.
fn prompt_row(items: &[(&str, Glyph)], right: bool) {
    const KEY: f32 = 16.;
    const ICON: f32 = 16.;
    const SPACE: f32 = 4.;
    const GAP: f32 = 15.;
    let width = items.iter().map(|(b, _)| button_width(b, KEY) + SPACE + ICON).sum::<f32>()
        + GAP * items.len().saturating_sub(1) as f32;
    let (mut x, y) = if right { (gfx::W - 14. - width, 456.) } else { ((gfx::W - width) / 2., 449.) };
    for &(key, action) in items {
        let w = button(key, x, y, KEY, false);
        glyph(action, x + w + SPACE + ICON / 2., y + KEY / 2.);
        x += w + SPACE + ICON + GAP;
    }
}

pub fn prompts(items: &[(&str, Glyph)]) {
    prompt_row(items, false);
}
pub fn corner_prompts(items: &[(&str, Glyph)]) {
    prompt_row(items, true);
}

/// A larger panel: paper, a double rule, and a flourish in each corner.
pub fn sheet(x: f32, y: f32, w: f32, h: f32) {
    gfx::rect(x + 3.0, y + 4.0, w, h, fade(INK, 0.1));
    gfx::rect(x, y, w, h, fade(PAPER_LIGHT, 0.88));
    rect_line(x, y, w, h, 1.4, INK);
    rect_line(x + 4.0, y + 4.0, w - 8.0, h - 8.0, 0.6, INK);
    for (cx, cy, sx, sy) in [
        (x + 4.0, y + 4.0, 1.0, 1.0),
        (x + w - 4.0, y + 4.0, -1.0, 1.0),
        (x + 4.0, y + h - 4.0, 1.0, -1.0),
        (x + w - 4.0, y + h - 4.0, -1.0, -1.0),
    ] {
        gfx::curve((cx, cy + sy * 14.0), (cx + sx * 2.0, cy + sy * 2.0), (cx + sx * 14.0, cy), 0.9, INK);
        gfx::curve(
            (cx + sx * 4.0, cy + sy * 10.0),
            (cx + sx * 9.0, cy + sy * 9.0),
            (cx + sx * 10.0, cy + sy * 4.0),
            0.7,
            SEPIA,
        );
        gfx::circle(cx + sx * 7.0, cy + sy * 7.0, 1.3, VERMILION);
    }
}

/// A heading: a letter-spaced title, a double rule, then a smaller line (may be empty).
pub fn heading(title: &str, sub: &str, x: f32, y: f32, align: Align) {
    let w = gfx::text_spaced(&title.to_uppercase(), x, y, 20.0, 6.0, INK, align).max(140.0);
    let x0 = match align {
        Align::Left => x,
        Align::Center => x - w / 2.0,
        Align::Right => x - w,
    };
    gfx::rect(x0, y + 27.0, w, 1.3, INK);
    gfx::rect(x0, y + 30.5, w, 0.6, INK);
    gfx::text_spaced(sub, x, y + 35.0, 13.0, 5.0, INK_SOFT, align);
}

/// The compass rose of the mockup: eight points, half inked and half paper.
pub fn compass(x: f32, y: f32, size: f32) {
    let s = size / 37.0;
    gfx::circle(x, y, 24.0 * s, fade(PAPER, 0.8));
    circle_line(x, y, 24.0 * s, 0.8, INK);
    circle_line(x, y, 21.0 * s, 0.5, INK);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let (l, w) = if i % 2 == 1 { (18.0 * s, 4.0 * s) } else { (31.0 * s, 6.0 * s) };
        let at = |ang: f32, r: f32| (x + ang.sin() * r, y - ang.cos() * r);
        let tip = at(a, l);
        let left = at(a - std::f32::consts::FRAC_PI_2, w);
        let right = at(a + std::f32::consts::FRAC_PI_2, w);
        gfx::tri(tip, left, (x, y), if i == 0 { VERMILION } else { INK });
        gfx::tri(tip, right, (x, y), PAPER);
        polyline(&[tip, right, (x, y)], 0.6, INK);
    }
    gfx::text("N", x, y - 37.5 * s, 9.0 * s.max(0.9), VERMILION, Align::Center);
}

/// A small brass pocket compass for the HUD. Light falls from the upper left:
/// the bezel is shaded by angle, every point has a lit and a shaded half.
pub fn compass_metal(x: f32, y: f32, r: f32) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let brass_dark = rgb(0x5E4421);
    let brass = rgb(0xB08A47);
    let brass_light = rgb(0xF0DCA2);
    let lit = |deg: f32| 0.5 + 0.5 * (deg.to_radians() - 225f32.to_radians()).cos();
    gfx::circle(x + 0.8, y + 1.3, r + 0.8, fade(INK, 0.22));
    // Bezel: short arcs, each coloured by how it faces the light.
    let steps = 48;
    for k in 0..steps {
        let a0 = k as f32 * 360.0 / steps as f32;
        let a1 = a0 + 360.0 / steps as f32 + 0.4;
        let l = lit(a0 + 180.0 / steps as f32);
        let c = if l > 0.5 { mix(brass, brass_light, (l - 0.5) * 2.0) } else { mix(brass_dark, brass, l * 2.0) };
        gfx::ring(x, y, r * 0.78, r, a0, a1, c);
    }
    circle_line(x, y, r, 0.6, brass_dark);
    // The face, slightly sunk: darker toward the light because the bezel shades it.
    gfx::circle(x, y, r * 0.78, rgb(0xE9DDBC));
    gfx::ring(x, y, r * 0.66, r * 0.78, 150.0, 300.0, fade(brass_dark, 0.16));
    circle_line(x, y, r * 0.78, 0.5, brass_dark);
    for i in 0..16 {
        let a = i as f32 * std::f32::consts::PI / 8.0;
        let (r0, r1) = if i % 4 == 0 { (r * 0.6, r * 0.76) } else { (r * 0.68, r * 0.76) };
        gfx::line(x + a.sin() * r0, y - a.cos() * r0, x + a.sin() * r1, y - a.cos() * r1, 0.45, fade(brass_dark, 0.7));
    }
    // Points: diagonals in brass under cardinals in steel; north tipped red.
    let at = |ang: f32, d: f32| (x + ang.sin() * d, y - ang.cos() * d);
    for pass in 0..2 {
        for i in 0..8 {
            if (i % 2 == 0) != (pass == 1) {
                continue;
            }
            let a = i as f32 * FRAC_PI_4;
            let (len, half) = if i % 2 == 0 { (r * 0.92, r * 0.17) } else { (r * 0.55, r * 0.13) };
            let tip = at(a, len);
            let (left, right) = (at(a - FRAC_PI_2, half), at(a + FRAC_PI_2, half));
            let (light, shade) = match i {
                0 => (rgb(0xE0604A), rgb(0x8E2A1C)),
                _ if i % 2 == 0 => (rgb(0xE8E6DE), rgb(0x6F7376)),
                _ => (brass_light, brass_dark),
            };
            // The half facing the upper left catches the light.
            let left_lit = lit((a - FRAC_PI_2).to_degrees() - 90.0) > 0.5;
            gfx::tri(tip, left, (x, y), if left_lit { light } else { shade });
            gfx::tri(tip, right, (x, y), if left_lit { shade } else { light });
        }
    }
    gfx::circle(x, y, r * 0.12 + 0.6, brass_dark);
    gfx::circle(x, y, r * 0.12, brass);
    gfx::circle(x - r * 0.04, y - r * 0.04, r * 0.05, brass_light);
}

/// A seal-like stamp: a red double frame round a short seal word and a line under it.
pub fn stamp(seal: &str, line: &str, x: f32, y: f32, a: f32) {
    let lw = gfx::measure(seal, 15.0) + seal.chars().count() as f32 * 4.5;
    let w = (gfx::measure(line, 14.0) + 56.0).max(lw + 56.0);
    let (x0, y0, h) = (x - w / 2.0, y - 34.0, 68.0);
    gfx::rect(x0, y0, w, h, fade(PAPER_LIGHT, a));
    rect_line(x0, y0, w, h, 2.0, fade(VERMILION, a));
    rect_line(x0 - 4.0, y0 - 4.0, w + 8.0, h + 8.0, 1.0, fade(VERMILION, a));
    gfx::text_spaced(&seal.to_uppercase(), x, y0 + 12.0, 15.0, 4.5, fade(VERMILION, a), Align::Center);
    gfx::text(line, x, y0 + 38.0, 14.0, fade(INK, a), Align::Center);
}
