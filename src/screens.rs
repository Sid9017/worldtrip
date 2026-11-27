//! Drawing each screen on the 640×480 canvas, in the Frontier Survey
//! Parchment style (`docs/mockups/parchment.html`).

use crate::app::{App, Screen, PAUSE_ITEMS, ZOOMS};
use crate::art::{self, pal::*, Glyph};
use crate::assets;
use crate::data::{self, SiteKind};
use crate::gfx::{self, fade, Align};
use crate::ink::{self, Cam};
use crate::text as tx;
use crate::world::map::{self, Map};
use crate::world::World;
use raylib_sys::{self as ffi, Color, Texture2D};
use std::cell::RefCell;

pub fn draw(app: &App) {
    if app.icon {
        icon();
        return;
    }
    match app.screen {
        Screen::Title => title(app),
        Screen::World => world(app),
        Screen::Atlas => atlas(app),
        Screen::Puzzle => puzzle(app),
        Screen::Workshop => workshop(app),
        Screen::Codex => codex(app),
    }
    app.fx.draw_banner();
    if app.save.failed {
        gfx::text(app.tr(tx::SAVE_FAILED), 320.0, 6.0, 13.0, VERMILION, Align::Center);
    }
    if app.fade > 0.0 {
        gfx::rect(0.0, 0.0, gfx::W, gfx::H, fade(PAPER, app.fade * app.fade));
    }
}

/// A site's name in the map's manner: Latin capitals over Chinese.
fn site_label(latin: &str, zh: &str, x: f32, y: f32) {
    art::label(&latin.to_uppercase(), x, y, 9.0, 1.8, INK, Align::Center);
    art::label(zh, x, y + 12.0, 10.0, 0.0, INK_SOFT, Align::Center);
}

fn site_mark(site: &crate::world::sites::Site, x: f32, y: f32, done: bool, t: f32) {
    if site.key == crate::world::naples::AQUEDUCT {
        // Surviving arcade at Ponti Rossi, with a blue-grey channel once repaired.
        for dx in [-7.0, 0.0, 7.0] {
            gfx::rect(x + dx - 1.0, y - 3.0, 2.0, 8.0, INK);
        }
        for dx in [-3.5, 3.5] {
            gfx::ring(x + dx, y - 2.0, 2.4, 4.3, 180.0, 360.0, INK);
        }
        gfx::rect(x - 9.0, y - 8.0, 18.0, 2.5, if done { WATER } else { VERMILION });
        return;
    }
    match site.kind() {
        SiteKind::Puzzle => art::sun_stone_mark(x, y, done, t),
        SiteKind::Teleport => art::waystone_mark(x, y, done, t),
        SiteKind::Lore => {
            art::circle_line(x, y, 6.0, 1.2, if done { SEPIA } else { VERMILION });
            gfx::circle(x, y, 1.8, INK);
        }
    }
}

// ---- Map pictures ---------------------------------------------------------

type AtlasKey = (usize, i32, i32, u64);

struct Made {
    world: Option<Texture2D>,
    atlas: Option<(Texture2D, AtlasKey)>,
}

thread_local! {
    static MADE: RefCell<Made> = const { RefCell::new(Made { world: None, atlas: None }) };
}

const TITLE_MAP: (f32, f32, f32, f32) = (44.0, 190.0, 552.0, 233.0);

/// Map pictures are built at the window's pixel density, not the canvas's,
/// and filtered smoothly, so their coasts are drawn lines, not stair steps.
const PIC: i32 = if cfg!(feature = "gizlet-os") { 1 } else { 2 };

/// A [1 2 1] tent blur in both directions; edges clamp.
fn tent(v: &[f32], w: i32, h: i32) -> Vec<f32> {
    let at = |v: &[f32], i: i32, j: i32| v[(j.clamp(0, h - 1) * w + i.clamp(0, w - 1)) as usize];
    let pass = |v: &[f32], dx: i32, dy: i32| -> Vec<f32> {
        (0..w * h)
            .map(|k| {
                let (i, j) = (k % w, k / w);
                (at(v, i - dx, j - dy) + 2.0 * at(v, i, j) + at(v, i + dx, j + dy)) * 0.25
            })
            .collect()
    };
    pass(&pass(v, 1, 0), 0, 1)
}

/// How much ink a softened 0/1 field puts on its own 0.5 contour.
fn contour(v: f32) -> f32 {
    (1.6 - (v - 0.5).abs() * 3.2).clamp(0.0, 1.0)
}

fn smooth(e0: f32, e1: f32, v: f32) -> f32 {
    let t = ((v - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The explored share around a point, read with cubic B-spline weights over
/// the 4×4 nearest cells: a smooth field whose 0.5 contour has no cell steps.
fn fog_soft(fog: &crate::world::fog::Fog, x: f32, y: f32) -> f32 {
    let w = |f: f32| {
        let g = 1.0 - f;
        [
            g * g * g / 6.0,
            (3.0 * f * f * f - 6.0 * f * f + 4.0) / 6.0,
            (-3.0 * f * f * f + 3.0 * f * f + 3.0 * f + 1.0) / 6.0,
            f * f * f / 6.0,
        ]
    };
    let (gx, gy) = (x - 0.5, y - 0.5);
    let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
    let (wx, wy) = (w(gx - ix as f32), w(gy - iy as f32));
    let mut v = 0.0;
    for (b, wb) in wy.iter().enumerate() {
        for (a, wa) in wx.iter().enumerate() {
            if fog.get(ix - 1 + a as i32, iy - 1 + b as i32) {
                v += wa * wb;
            }
        }
    }
    v
}

/// Signed distance in output pixels to a field's 0.5 contour, from its slope.
fn contour_px(v: &[f32], k: usize, row: usize) -> f32 {
    let gx = (v[k + 1] - v[k - 1]) * 0.5;
    let gy = (v[k + row] - v[k - row]) * 0.5;
    (v[k] - 0.5) / gx.hypot(gy).max(1e-4)
}

/// An inked line one canvas pixel wide, anti-aliased, along a signed distance.
fn ink_line(sd: f32) -> f32 {
    (PIC as f32 * 0.5 + 0.5 - sd.abs()).clamp(0.0, 1.0)
}

/// Straight-alpha colour laid over another.
#[derive(Clone, Copy)]
struct Px([f32; 4]);

impl Px {
    fn over(&mut self, c: Color, a: f32) {
        let a = a.clamp(0.0, 1.0);
        let [r, g, b, da] = self.0;
        let oa = a + da * (1.0 - a);
        if oa <= 0.0 {
            return;
        }
        let mixc = |s: u8, d: f32| (s as f32 * a + d * da * (1.0 - a)) / oa;
        self.0 = [mixc(c.r, r), mixc(c.g, g), mixc(c.b, b), oa];
    }

    fn push(self, out: &mut Vec<u8>) {
        let [r, g, b, a] = self.0;
        out.extend_from_slice(&[r.round() as u8, g.round() as u8, b.round() as u8, (a * 255.0).round() as u8]);
    }
}

/// The known world for the title: the sea washed in sepia, coasts in ink,
/// the land left as the paper itself.
fn world_picture(map: &Map) -> Texture2D {
    MADE.with(|m| {
        let mut m = m.borrow_mut();
        *m.world.get_or_insert_with(|| {
            let d = data::get();
            let (w, h) = (TITLE_MAP.2 as i32 * PIC, TITLE_MAP.3 as i32 * PIC);
            let (ow, oh) = (map.overview_w, map.overview_h);
            let cell = |x: i32, y: i32| {
                let g = map.overview[(y.clamp(0, oh - 1) * ow + x.rem_euclid(ow)) as usize];
                if d.terrain(g).speed > 0.0 {
                    1.0
                } else {
                    0.0
                }
            };
            // Land as a continuous field, read between overview samples.
            let land: Vec<f32> = (0..w * h)
                .map(|k| {
                    let fx = ((k % w) as f32 + 0.5) / w as f32 * ow as f32 - 0.5;
                    let fy = ((k / w) as f32 + 0.5) / h as f32 * oh as f32 - 0.5;
                    let (x, y) = (fx.floor() as i32, fy.floor() as i32);
                    let (tx, ty) = (fx - x as f32, fy - y as f32);
                    let top = cell(x, y) + (cell(x + 1, y) - cell(x, y)) * tx;
                    let bot = cell(x, y + 1) + (cell(x + 1, y + 1) - cell(x, y + 1)) * tx;
                    top + (bot - top) * ty
                })
                .collect();
            let land = tent(&land, w, h);
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for &l in &land {
                let mut p = Px([PAPER.r as f32, PAPER.g as f32, PAPER.b as f32, 0.0]);
                p.over(PAPER_DARK, 0.33 * (1.0 - smooth(0.35, 0.65, l)));
                p.over(INK, 0.85 * contour(l));
                p.push(&mut px);
            }
            art::upload(&mut px, w, h)
        })
    })
}

const ATLAS_X: f32 = 20.0;
const ATLAS_Y: f32 = 84.0;
const ATLAS_W: i32 = 600;
const ATLAS_H: i32 = 316;

/// The Atlas around `centre` at a zoom: explored country drawn as the survey
/// map (coasts in ink, the sea washed), the rest blank paper with an ink
/// stain at the edge of the known.
fn atlas_picture(w: &World, zoom: usize, centre: (f32, f32)) -> Texture2D {
    let key = (zoom, (centre.0 * 4.0) as i32, (centre.1 * 4.0) as i32, w.fog.count ^ (w.map.id as u64) << 48);
    MADE.with(|m| {
        let mut m = m.borrow_mut();
        if let Some((t, k)) = m.atlas {
            if k == key {
                return t;
            }
            unsafe { ffi::UnloadTexture(t) };
        }
        let d = data::get();
        let z = ZOOMS[zoom];
        let coarse = z >= 16.0;
        let (ow, oh) = (ATLAS_W * PIC, ATLAS_H * PIC);
        let step = z / PIC as f32;
        // Sample centres, with one sample of border all round.
        let (bw, bh) = (ow + 2, oh + 2);
        let at = |i: i32, j: i32| {
            (centre.0 + (i as f32 - 0.5 - ow as f32 / 2.0) * step, centre.1 + (j as f32 - 0.5 - oh as f32 / 2.0) * step)
        };
        let n = (bw * bh) as usize;
        let (mut seen, mut land, mut dist) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
        for j in 0..bh {
            for i in 0..bw {
                let (x, y) = at(i, j);
                let (cx, cy) = (x.floor() as i32, y.floor() as i32);
                let k = (j * bw + i) as usize;
                seen[k] = if coarse {
                    w.fog.seen_near(cx, cy) as u8 as f32
                } else if z <= 1.0 {
                    // Sample the fog a little off true, so the edge wobbles like a hand-drawn one.
                    let jx = (art::vnoise(x * 0.6, y * 0.6, 3) - 0.5) * 0.9;
                    let jy = (art::vnoise(x * 0.6, y * 0.6, 8) - 0.5) * 0.9;
                    fog_soft(&w.fog, x + jx, y + jy)
                } else {
                    w.fog.get(cx, cy) as u8 as f32
                };
                land[k] = if z <= 1.0 {
                    dist[k] = ink::coast_at(&w.map, x, y);
                    (dist[k] / step + 0.5).clamp(0.0, 1.0)
                } else {
                    let g = if coarse { w.map.overview_at(cx, cy) } else { w.map.at(cx, cy) };
                    (d.terrain(g).speed > 0.0) as u8 as f32
                };
            }
        }
        // Binary fields are softened first; continuous ones already are.
        let seen = if z <= 1.0 { seen } else { tent(&seen, bw, bh) };
        let land = tent(&land, bw, bh);
        let row = bw as usize;
        let aa = |e: f32, width: f32| (1.0 - e / (width + step)).clamp(0.0, 1.0);
        let mut px = Vec::with_capacity((ow * oh * 4) as usize);
        for j in 1..=oh {
            for i in 1..=ow {
                let k = (j * bw + i) as usize;
                let mut p = Px([PAPER.r as f32, PAPER.g as f32, PAPER.b as f32, 0.0]);
                if !(0.0..map::H as f32).contains(&at(i, j).1) {
                    p.over(PAPER_DARK, 0.5);
                    p.push(&mut px);
                    continue;
                }
                let fog_sd = contour_px(&seen, k, row);
                let land_sd = if z <= 1.0 { dist[k] / step } else { contour_px(&land, k, row) };
                let known = (fog_sd + 0.5).clamp(0.0, 1.0);
                let sea = (0.5 - land_sd).clamp(0.0, 1.0);
                p.over(SEA_TINT, 0.42 * sea * known);
                if z <= 0.25 {
                    let shore = aa((dist[k] + 0.3).abs(), 0.04).max(aa((dist[k] + 0.65).abs(), 0.035));
                    p.over(INK, 0.4 * shore * sea * known);
                }
                p.over(INK, 0.9 * ink_line(land_sd) * known);
                if coarse {
                    p.over(SEPIA, 0.22 * ink_line(land_sd) * (1.0 - known));
                }
                // A brown stain a few pixels wide outside the known edge, then its ink rim.
                p.over(HALO, 0.35 * (1.0 - known) * (1.0 + fog_sd / (3.0 * PIC as f32)).clamp(0.0, 1.0));
                p.over(INK, 0.55 * ink_line(fog_sd));
                p.push(&mut px);
            }
        }
        let t = art::upload(&mut px, ow, oh);
        m.atlas = Some((t, key));
        t
    })
}

/// A double frame around a map: a heavy rule outside a fine one.
fn map_frame(x: f32, y: f32, w: f32, h: f32) {
    art::rect_line(x - 4.0, y - 4.0, w + 8.0, h + 8.0, 1.0, INK);
    art::rect_line(x - 1.5, y - 1.5, w + 3.0, h + 3.0, 0.5, INK);
}

/// The app icon, in the 480×480 square in the middle of the canvas: a compass
/// rose on parchment with the seal of 墨.
fn icon() {
    art::paper();
    art::circle_line(320.0, 240.0, 206.0, 1.4, INK);
    art::circle_line(320.0, 240.0, 198.0, 0.6, INK);
    art::compass(320.0, 236.0, 230.0);
    let (x, y) = (436.0, 354.0);
    gfx::rect(x - 44.0, y - 44.0, 88.0, 88.0, VERMILION);
    art::rect_line(x - 38.0, y - 38.0, 76.0, 76.0, 1.5, PAPER_LIGHT);
    gfx::text("墨", x, y - 34.0, 64.0, PAPER_LIGHT, Align::Center);
}

// ---- Title -------------------------------------------------------------

fn title(app: &App) {
    art::paper();
    let (mx, my, mw, mh) = TITLE_MAP;
    gfx::rect(mx, my, mw, mh, fade(PAPER_DARK, 0.12));
    gfx::tex(
        world_picture(&app.map),
        (0.0, 0.0, mw * PIC as f32, mh * PIC as f32),
        (mx, my, mw, mh),
        (0.0, 0.0),
        gfx::WHITE,
    );
    // Where the journey stands.
    let pos = app.world.as_ref().map(|w| w.pos).or(app.save.journey.as_ref().map(|j| j.pos));
    if let Some((x, y)) = pos {
        let (px, py) = (mx + x / map::W as f32 * mw, my + y / map::H as f32 * mh);
        gfx::circle(px, py, 3.0, VERMILION);
        art::circle_line(px, py, 6.0 + (app.t * 2.0).sin(), 0.8, VERMILION);
    }
    map_frame(mx, my, mw, mh);

    gfx::text_spaced(tx::TITLE.zh, 322.0, 43.0, 60.0, 11.0, fade(SEPIA, 0.3), Align::Center);
    gfx::text_spaced(tx::TITLE.zh, 320.0, 40.0, 60.0, 11.0, INK, Align::Center);
    gfx::rect(170.0, 116.0, 300.0, 1.5, INK);
    gfx::rect(170.0, 120.0, 300.0, 0.8, INK);
    gfx::text_spaced("WORLDTRIP", 320.0, 128.0, 17.0, 10.5, INK, Align::Center);
    gfx::text_spaced("A SURVEY OF THE KNOWN WORLD", 320.0, 154.0, 10.0, 3.2, SEPIA, Align::Center);

    // The menu along the foot.
    let items = app.title_items();
    let [a, ..] = app.labels;
    let latin = |t: tx::Text| {
        if t.en == tx::CONTINUE.en {
            "CONTINUE"
        } else if t.en == crate::world::naples::NAME.en {
            "NAPOLI"
        } else {
            "BEGIN"
        }
    };
    let widths: Vec<f32> = items
        .iter()
        .map(|t| {
            22.0 + gfx::measure(t.get(app.lang), 16.0)
                + 6.0
                + gfx::measure(latin(*t), 10.0)
                + latin(*t).len() as f32 * 2.5
        })
        .collect();
    let gap = if items.len() > 2 { 18.0 } else { 46.0 };
    let total = widths.iter().sum::<f32>() + gap * (items.len() as f32 - 1.0);
    let mut x = 320.0 - total / 2.0;
    for (i, it) in items.iter().enumerate() {
        let on = i == app.title_sel;
        let c = if on { VERMILION } else { INK };
        if on {
            art::button(a, x, 437.0, 18.0, true);
        } else {
            art::circle_line(x + 9.0, 446.0, 8.0, 1.0, INK);
        }
        let tw = gfx::text(it.get(app.lang), x + 22.0, 437.0, 16.0, c, Align::Left);
        gfx::text_spaced(latin(*it), x + 28.0 + tw, 442.0, 10.0, 2.5, if on { VERMILION } else { SEPIA }, Align::Left);
        x += widths[i] + gap;
    }
    gfx::text_spaced("ANNO MMXXVI", 20.0, 460.0, 9.0, 2.7, INK_SOFT, Align::Left);
    art::corner_prompts(&[("Select", Glyph::Globe)]);
}

// ---- World -------------------------------------------------------------

fn world(app: &App) {
    let Some(w) = &app.world else { return };
    let a = assets::get();
    let cam = w.cam;
    ink::draw_map(&w.map, cam, a.map_shader);
    ink::draw_marks(&w.map, cam, app.t);
    w.tracks.draw(cam);

    for s in &w.sites {
        let (sx, sy) = cam.screen(s.pos().0, s.pos().1);
        if !(-40.0..680.0).contains(&sx) || !(-40.0..520.0).contains(&sy) {
            continue;
        }
        site_mark(s, sx, sy, s.done, app.t);
        let def = s.def();
        site_label(def.name.en, def.name.zh, sx, sy + 15.0);
    }
    let (px, py) = cam.screen(w.pos.0, w.pos.1);
    if w.riding.is_some() {
        art::rider(px, py + 5.0, w.face, w.walk, w.moving, 1.0);
    } else {
        art::traveller(px, py + 5.0, w.face, w.walk, w.moving, 1.0);
    }

    ink::draw_fog(&w.fog, &w.spread, cam, a.fog_shader);
    if let Some((x, y)) = app.click_walk.target() {
        let (sx, sy) = cam.screen(x, y);
        art::circle_line(sx, sy, 5.0, 1.0, fade(INK_SOFT, 0.55));
    }
    art::vignette();
    app.fx.draw_world();
    hud(app, w, cam);
    if let Some(sel) = app.paused {
        pause(app, sel);
    }
}

fn hud(app: &App, w: &World, cam: Cam) {
    let d = data::get();
    // The plaque: what ground this is, and where.
    let ground = d.terrain(w.map.at_f(w.pos.0, w.pos.1));
    let zh = ground.name.zh;
    let en = ground.name.en.to_uppercase();
    // Inked straight onto the map: no plaque, no coordinates.
    let pw = gfx::text_spaced(zh, 20.0, 14.0, 19.0, 2.3, INK, Align::Left).max(gfx::text_spaced(
        &en,
        21.0,
        38.0,
        10.0,
        3.0,
        INK_SOFT,
        Align::Left,
    ));
    art::compass_metal(612.0, 28.0, 15.0);

    if let Some(note) = crate::world::naples::field_note(w) {
        let label = if let Some(log) = w.trip.filter(|log| log.returned) {
            let [walk, puzzle, back] = log.seconds;
            let times = tx::Text::new("探索 / 解谜 / 返程", "Explore / Puzzle / Return");
            format!("{} · {}  {:.0}s / {:.0}s / {:.0}s", app.tr(note), app.tr(times), walk, puzzle, back)
        } else {
            app.tr(note).to_owned()
        };
        let width = gfx::measure(&label, 13.0) + 18.0;
        gfx::rect(320.0 - width / 2.0, 406.0, width, 20.0, fade(PAPER_LIGHT, 0.9));
        gfx::text(&label, 320.0, 408.0, 13.0, INK, Align::Center);
    }

    // Transport and inventory are status, not controls. Read them beside the terrain plaque.
    let mut x = 20.0 + pw + 22.;
    let y = 29.;
    art::glyph(if w.riding.is_some() { Glyph::Horse } else { Glyph::Boot }, x, y);
    x += 22.;
    let bump = 1.0 + app.fx.bump_materials * 0.3;
    for (k, n) in &w.materials {
        art::material(k, x, y, 7.0 * bump);
        x += 10.;
        x += gfx::text(&n.to_string(), x, y - 7., 13., INK, Align::Left) + 15.;
    }

    // A site within reach: a note pasted above it.
    let [a, _, xb, y] = app.labels;
    if let Some(i) = w.near_site() {
        let s = &w.sites[i];
        let (sx, sy) = cam.screen(s.pos().0, s.pos().1);
        let def = s.def();
        let act = match (s.kind(), s.done) {
            (_, true) => Glyph::Confirm,
            (SiteKind::Puzzle | SiteKind::Lore, false) => Glyph::Inspect,
            (SiteKind::Teleport, false) => Glyph::Light,
        };
        let line = def.name.get(app.lang);
        let latin = def.name.en.to_uppercase();
        let bw = (gfx::measure(line, 14.0) + 57.0).max(gfx::measure(&latin, 9.0) + latin.len() as f32 * 2.0 + 40.0);
        let (x0, y0) = (sx - bw / 2.0, sy - 66.0);
        gfx::rect(x0 + 2.0, y0 + 2.0, bw, 38.0, fade(INK, 0.12));
        gfx::rect(x0, y0, bw, 38.0, PAPER_LIGHT);
        art::rect_line(x0, y0, bw, 38.0, 1.5, INK);
        gfx::tri((sx - 6.0, y0 + 37.0), (sx + 6.0, y0 + 37.0), (sx, y0 + 44.0), PAPER_LIGHT);
        gfx::line(sx - 6.0, y0 + 37.5, sx, y0 + 44.0, 1.5, INK);
        gfx::line(sx + 6.0, y0 + 37.5, sx, y0 + 44.0, 1.5, INK);
        art::button(a, x0 + 7.0, y0 + 5.0, 16.0, false);
        art::glyph(act, x0 + 34., y0 + 13.);
        gfx::text(line, x0 + 47.0, y0 + 3.0, 14.0, INK, Align::Left);
        gfx::text_spaced(&latin, x0 + 28.0, y0 + 23.0, 9.0, 2.0, VERMILION, Align::Left);
    }

    let mut items = vec![(xb, Glyph::Map)];
    if !w.vehicles.is_empty() {
        items.push((y, if w.riding.is_some() { Glyph::Boot } else { Glyph::Horse }));
    }
    items.push(("Start", Glyph::Menu));
    art::corner_prompts(&items);
}

fn pause(app: &App, sel: usize) {
    gfx::rect(0.0, 0.0, gfx::W, gfx::H, fade(INK, 0.4));
    art::sheet(190.0, 86.0, 260.0, 300.0);
    art::heading("PAUSA", app.tr(tx::PAUSED), 320.0, 104.0, Align::Center);
    for (i, it) in PAUSE_ITEMS.iter().enumerate() {
        let y = 170.0 + i as f32 * 36.0;
        let on = i == sel;
        if on {
            gfx::tri((222.0, y + 3.0), (222.0, y + 15.0), (231.0, y + 9.0), VERMILION);
            gfx::rect(240.0, y + 23.0, 160.0, 0.8, fade(VERMILION, 0.6));
        }
        gfx::text(it.get(app.lang), 320.0, y, 18.0, if on { VERMILION } else { INK }, Align::Center);
    }
    if cfg!(feature = "gizlet-os") {
        art::button("Select", 276., 354., 15., false);
        gfx::text("+", 301., 354., 12., INK, Align::Center);
        art::button("Start", 308., 354., 15., false);
        gfx::text("2 s", 331., 354., 12., INK, Align::Left);
        gfx::line(354., 361., 364., 361., 1.3, INK);
        art::glyph(Glyph::Back, 373., 361.);
    }
    let [a, b, ..] = app.labels;
    art::prompts(&[(a, Glyph::Confirm), (b, Glyph::Play)]);
}

// ---- Atlas -------------------------------------------------------------

fn atlas(app: &App) {
    let Some(w) = &app.world else { return };
    art::paper();
    let targets = app.atlas_targets();
    let target = targets.get(app.atlas_sel).copied().flatten();
    let centre = target.map_or(w.pos, |i| w.sites[i].pos());
    let z = ZOOMS[app.atlas_zoom];
    let explored = format!("{} · {} {} {}", app.tr(tx::ATLAS), app.tr(tx::EXPLORED), w.fog.count, app.tr(tx::CELLS));
    art::heading("ATLAS", &explored, 24.0, 14.0, Align::Left);
    gfx::text_spaced(&app.tr(tx::ZOOM).to_uppercase(), 524.0, 26.0, 11.0, 2.0, SEPIA, Align::Right);
    for k in 0..ZOOMS.len() {
        let x = 538.0 + k as f32 * 18.0;
        if k == app.atlas_zoom {
            gfx::circle(x, 32.0, 5.0, VERMILION);
        } else {
            art::circle_line(x, 32.0, 4.5, 1.0, INK);
        }
    }

    let (mx, my, mw, mh) = (ATLAS_X, ATLAS_Y, ATLAS_W as f32, ATLAS_H as f32);
    gfx::tex(
        atlas_picture(w, app.atlas_zoom, centre),
        (0.0, 0.0, mw * PIC as f32, mh * PIC as f32),
        (mx, my, mw, mh),
        (0.0, 0.0),
        gfx::WHITE,
    );
    let to_px = |x: f32, y: f32| (mx + mw / 2.0 + map::dx(centre.0, x) / z, my + mh / 2.0 + (y - centre.1) / z);
    let inside = |(px, py): (f32, f32)| (mx..mx + mw).contains(&px) && (my..my + mh).contains(&py);
    // Sites seen, the chosen place ringed.
    let pulse = (app.t * 4.0).sin() * 1.5;
    for (i, s) in w.sites.iter().enumerate() {
        if !w.fog.get(s.x, s.y) {
            continue;
        }
        let p = to_px(s.pos().0, s.pos().1);
        if !inside(p) {
            continue;
        }
        site_mark(s, p.0, p.1, s.done, app.t);
        if Some(i) == target {
            let def = s.def();
            site_label(def.name.en, def.name.zh, p.0, p.1 + 20.0);
            art::circle_dashed(p.0, p.1, 17.0 + pulse, 1.4, 12, app.t * 20.0, VERMILION);
        }
    }
    let p = to_px(w.pos.0, w.pos.1);
    if inside(p) {
        art::traveller(p.0, p.1 + 4.0, 1.0, 0.0, false, 0.6);
        if target.is_none() {
            art::circle_dashed(p.0, p.1 - 4.0, 15.0 + pulse, 1.4, 12, app.t * 20.0, VERMILION);
        }
    }
    map_frame(mx, my, mw, mh);
    art::compass(mx + mw - 36.0, my + 40.0, 30.0);

    let label = match target {
        None => app.tr(tx::YOU),
        Some(i) => w.sites[i].def().name.get(app.lang),
    };
    gfx::text(&format!("←   {label}   →"), 320.0, 410.0, 15.0, INK, Align::Center);
    let [a, b, ..] = app.labels;
    let mut items = vec![("↑↓", Glyph::Zoom)];
    if target.is_some() {
        items.push((a, Glyph::Travel));
    } else if targets.len() == 1 {
        gfx::text(app.tr(tx::NO_WAYSTONES), 320.0, 430.0, 11.0, SEPIA, Align::Center);
    }
    items.push((b, Glyph::Back));
    art::prompts(&items);
}

// ---- Puzzle ------------------------------------------------------------

fn puzzle(app: &App) {
    let Some(run) = &app.puzzle else { return };
    art::paper();
    let (latin, sub) = run.puzzle.heading();
    gfx::text_spaced(latin, 320.0, 12.0, 22.0, 6.6, INK, Align::Center);
    gfx::text_spaced(sub.get(app.lang), 320.0, 44.0, 12.0, 4.0, SEPIA, Align::Center);
    run.puzzle.draw(320.0, 234.0, app.lang);
    if let Some(t) = run.solved_t {
        let a = gfx::ease_out((t - 0.4) / 0.5);
        if a > 0.0 {
            let got: Vec<String> = run
                .rewards
                .iter()
                .filter_map(|(m, n)| data::get().material(m).map(|mat| format!("{} ×{n}", mat.name.get(app.lang))))
                .collect();
            let (seal, completion) = run.puzzle.completion();
            let line = if got.is_empty() {
                app.tr(completion).to_string()
            } else {
                format!("{} · {}", app.tr(completion), got.join(" "))
            };
            art::stamp(seal, &line, 320.0, 234.0, a);
        }
    }
    app.fx.draw_world();
    let [a, b, ..] = app.labels;
    if run.solved_t.is_some_and(|t| t > 1.0) {
        art::prompts(&[(a, Glyph::Collect)]);
    } else if run.solved_t.is_none() {
        run.puzzle.draw_controls(a, b);
    }
}

// ---- Workshop ------------------------------------------------------------

fn workshop(app: &App) {
    let Some(w) = &app.world else { return };
    let d = data::get();
    art::paper();
    art::heading("OFFICINA", app.tr(tx::WORKSHOP), 24.0, 14.0, Align::Left);

    // What is carried.
    art::sheet(20.0, 82.0, 600.0, 72.0);
    gfx::text_spaced(&app.tr(tx::MATERIALS).to_uppercase(), 38.0, 92.0, 11.0, 2.5, SEPIA, Align::Left);
    if w.materials.is_empty() {
        gfx::text(app.tr(tx::NOTHING_YET), 38.0, 116.0, 15.0, SEPIA, Align::Left);
    }
    let mut x = 46.0;
    for m in &d.materials {
        let have = w.has(m.key);
        if have == 0 {
            continue;
        }
        art::material(m.key, x, 127.0, 10.0);
        x += 16.0
            + gfx::text(&format!("{} ×{have}", m.name.get(app.lang)), x + 16.0, 117.0, 16.0, INK, Align::Left)
            + 40.0;
    }

    // What can be made.
    for (i, r) in d.recipes.iter().enumerate() {
        let y = 170.0 + i as f32 * 214.0;
        let on = i == app.workshop_sel;
        art::sheet(20.0, y, 600.0, 200.0);
        if on {
            art::rect_dashed(28.0, y + 8.0, 584.0, 184.0, 1.6, 7.0, VERMILION);
        }
        // The horse, drawn large on a strip of hatched ground.
        let (hx, hy) = (132.0, y + 166.0);
        gfx::rect(44.0, hy + 2.0, 178.0, 0.9, SEPIA);
        art::hatch(44.0, hy + 4.0, 178.0, 10.0, 4.0, 0.5, fade(SEPIA, 0.5));
        art::rider(hx, hy, 1.0, app.t * 0.6, true, 3.3);
        let (tx0, ty0) = (252.0, y + 22.0);
        gfx::text(r.name.get(app.lang), tx0, ty0, 26.0, INK, Align::Left);
        gfx::text_spaced(&r.name.en.to_uppercase(), tx0, ty0 + 36.0, 11.0, 3.0, VERMILION, Align::Left);
        gfx::rect(tx0, ty0 + 54.0, 300.0, 0.8, SEPIA);
        gfx::text(&format!("{} ×{}", app.tr(tx::SPEED), r.speed), tx0, ty0 + 62.0, 15.0, SEPIA, Align::Left);
        let mut cx = tx0;
        for &(m, n) in &r.cost {
            let mat = d.material(m).expect("checked when the tables load");
            let have = w.has(m);
            art::material(m, cx + 9.0, ty0 + 108.0, 9.0);
            let s = format!("{} {have}/{n}", mat.name.get(app.lang));
            cx += 24.0
                + gfx::text(&s, cx + 22.0, ty0 + 98.0, 16.0, if have >= n { INK } else { VERMILION }, Align::Left)
                + 26.0;
        }
        if w.vehicles.contains(r.key) {
            let owned = app.tr(tx::OWNED);
            gfx::transformed(548.0, y + 156.0, -8.0, 1.0, 1.0, || {
                let tw = gfx::measure(owned, 16.0) + 24.0;
                art::rect_line(-tw / 2.0, -16.0, tw, 32.0, 2.0, VERMILION);
                art::rect_line(-tw / 2.0 - 3.0, -19.0, tw + 6.0, 38.0, 0.8, VERMILION);
                gfx::text(owned, 0.0, -9.0, 16.0, VERMILION, Align::Center);
            });
        }
    }
    app.fx.draw_world();
    let [a, b, ..] = app.labels;
    art::prompts(&[(a, Glyph::Hammer), (b, Glyph::Back)]);
}

// ---- Codex -------------------------------------------------------------

fn codex(app: &App) {
    let Some(w) = &app.world else { return };
    let d = data::get();
    art::paper();
    let explored = format!("{} · {} {} {}", app.tr(tx::CODEX), app.tr(tx::EXPLORED), w.fog.count, app.tr(tx::CELLS));
    art::heading("ITINERARIUM", &explored, 24.0, 14.0, Align::Left);

    art::sheet(20.0, 82.0, 600.0, 196.0);
    gfx::text_spaced(&app.tr(tx::SITES).to_uppercase(), 38.0, 92.0, 11.0, 2.5, SEPIA, Align::Left);
    let mut y = 124.0;
    for s in &w.sites {
        let seen = w.fog.get(s.x, s.y);
        site_mark(s, 56.0, y + 10.0, s.done && seen, app.t);
        let def = s.def();
        if seen {
            gfx::text(def.name.get(app.lang), 84.0, y - 2.0, 19.0, INK, Align::Left);
            let (lon, lat) = map::lonlat_of(s.pos().0, s.pos().1);
            let latin = format!("{} · {}", def.name.en.to_uppercase(), art::dms(lon, lat));
            gfx::text_spaced(&latin, 84.0, y + 24.0, 9.0, 1.5, SEPIA, Align::Left);
            let st = match (s.kind(), s.done) {
                (SiteKind::Puzzle | SiteKind::Lore, true) => tx::SOLVED,
                (SiteKind::Puzzle | SiteKind::Lore, false) => tx::UNSOLVED,
                (SiteKind::Teleport, true) => tx::LIT,
                (SiteKind::Teleport, false) => tx::UNLIT,
            };
            gfx::text(app.tr(st), 596.0, y + 2.0, 16.0, if s.done { VERMILION } else { SEPIA }, Align::Right);
        } else {
            gfx::text_spaced("? ? ?", 84.0, y, 17.0, 3.0, SEPIA, Align::Left);
        }
        gfx::rect(40.0, y + 44.0, 560.0, 0.6, fade(SEPIA, 0.5));
        y += 66.0;
    }

    art::sheet(20.0, 292.0, 600.0, 136.0);
    gfx::text_spaced(&app.tr(tx::MATERIALS).to_uppercase(), 38.0, 302.0, 11.0, 2.5, SEPIA, Align::Left);
    for (i, m) in d.materials.iter().enumerate() {
        let x = 60.0 + i as f32 * 190.0;
        let have = w.has(m.key);
        if have > 0 {
            art::material(m.key, x, 352.0, 13.0);
        } else {
            art::circle_line(x, 352.0, 11.0, 0.8, fade(SEPIA, 0.6));
        }
        gfx::text(m.name.get(app.lang), x + 22.0, 334.0, 17.0, if have > 0 { INK } else { SEPIA }, Align::Left);
        gfx::text_spaced(&m.name.en.to_uppercase(), x + 22.0, 356.0, 8.0, 1.5, SEPIA, Align::Left);
        gfx::text(&format!("×{have}"), x + 22.0, 370.0, 15.0, INK_SOFT, Align::Left);
    }
    for (i, v) in w.vehicles.iter().enumerate() {
        if let Some(r) = d.recipe(v) {
            let x = 60.0 + i as f32 * 190.0;
            art::horse_icon(x, 404.0, 1.0);
            gfx::text(r.name.get(app.lang), x + 16.0, 396.0, 15.0, VERMILION, Align::Left);
        }
    }
    let [_, b, ..] = app.labels;
    art::prompts(&[(b, Glyph::Back)]);
}
