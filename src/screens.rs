//! Drawing each screen on the 640×480 canvas, in the Frontier Survey
//! Parchment style (`docs/mockups/parchment.html`).

use crate::app::{App, Screen, PAUSE_ITEMS, ZOOMS};
use crate::art::{self, pal::*};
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

fn site_mark(kind: SiteKind, x: f32, y: f32, done: bool, t: f32) {
    match kind {
        SiteKind::Puzzle => art::sun_stone_mark(x, y, done, t),
        SiteKind::Teleport => art::waystone_mark(x, y, done, t),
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

/// The known world for the title: the sea washed in sepia, coasts in ink,
/// the land left as the paper itself.
fn world_picture(map: &Map) -> Texture2D {
    MADE.with(|m| {
        let mut m = m.borrow_mut();
        *m.world.get_or_insert_with(|| {
            let d = data::get();
            let (w, h) = (TITLE_MAP.2 as i32, TITLE_MAP.3 as i32);
            let land = |i: i32, j: i32| {
                let ox = (i.clamp(0, w - 1) as f32 + 0.5) / w as f32 * map.overview_w as f32;
                let oy = (j.clamp(0, h - 1) as f32 + 0.5) / h as f32 * map.overview_h as f32;
                d.terrain(map.overview[(oy as i32 * map.overview_w + ox as i32) as usize]).speed > 0.0
            };
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for j in 0..h {
                for i in 0..w {
                    let l = land(i, j);
                    let edge = l && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| !land(i + dx, j + dy));
                    let (c, a): (Color, f32) = if edge {
                        (INK, 0.85)
                    } else if l {
                        (PAPER, 0.0)
                    } else {
                        (PAPER_DARK, 0.33)
                    };
                    px.extend_from_slice(&[c.r, c.g, c.b, (a * 255.0) as u8]);
                }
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
    let key = (zoom, (centre.0 * 4.0) as i32, (centre.1 * 4.0) as i32, w.fog.count);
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
        let at = |i: i32, j: i32| (centre.0 + (i - ATLAS_W / 2) as f32 * z, centre.1 + (j - ATLAS_H / 2) as f32 * z);
        let (bw, bh) = (ATLAS_W + 2, ATLAS_H + 2);
        let mut seen = vec![false; (bw * bh) as usize];
        let mut land = vec![false; (bw * bh) as usize];
        let mut dist = vec![0.0f32; (bw * bh) as usize];
        for j in -1..=ATLAS_H {
            for i in -1..=ATLAS_W {
                let (x, y) = at(i, j);
                let (cx, cy) = (x.floor() as i32, y.floor() as i32);
                let k = ((j + 1) * bw + i + 1) as usize;
                seen[k] = if coarse {
                    w.fog.seen_near(cx, cy)
                } else {
                    // Sample the fog a little off true, so the edge wobbles like a hand-drawn one.
                    let jx = (art::vnoise(x * 0.6, y * 0.6, 3) - 0.5) * 1.3;
                    let jy = (art::vnoise(x * 0.6, y * 0.6, 8) - 0.5) * 1.3;
                    w.fog.get((x + jx).floor() as i32, (y + jy).floor() as i32)
                };
                if z <= 1.0 {
                    dist[k] = ink::coast_at(&w.map, x, y);
                    land[k] = dist[k] > 0.0;
                } else {
                    let g = if coarse { w.map.overview_at(cx, cy) } else { w.map.at(cx, cy) };
                    land[k] = d.terrain(g).speed > 0.0;
                }
            }
        }
        let idx = |i: i32, j: i32| ((j + 1) * bw + i + 1) as usize;
        let mut px = Vec::with_capacity((ATLAS_W * ATLAS_H * 4) as usize);
        for j in 0..ATLAS_H {
            for i in 0..ATLAS_W {
                let k = idx(i, j);
                let n4 = [idx(i + 1, j), idx(i - 1, j), idx(i, j + 1), idx(i, j - 1)];
                let y = at(i, j).1;
                let (c, a): (Color, f32) = if !(0.0..map::H as f32).contains(&y) {
                    (PAPER_DARK, 0.5)
                } else if seen[k] {
                    let coast = if z <= 1.0 {
                        dist[k].abs() < (0.6 * z).max(0.09)
                    } else {
                        land[k] && n4.iter().any(|&n| !land[n])
                    };
                    let shore =
                        z <= 0.25 && !land[k] && ((dist[k] + 0.3).abs() < 0.07 || (dist[k] + 0.65).abs() < 0.06);
                    if n4.iter().any(|&n| !seen[n]) {
                        (INK, 0.55)
                    } else if coast {
                        (INK, 0.9)
                    } else if shore {
                        (INK, 0.4)
                    } else if land[k] {
                        (PAPER, 0.0)
                    } else {
                        (SEA_TINT, 0.42)
                    }
                } else if n4.iter().any(|&n| seen[n]) {
                    (HALO, 0.35)
                } else if coarse && land[k] && n4.iter().any(|&n| !land[n]) {
                    (SEPIA, 0.22)
                } else {
                    (PAPER, 0.0)
                };
                px.extend_from_slice(&[c.r, c.g, c.b, (a * 255.0) as u8]);
            }
        }
        let t = art::upload(&mut px, ATLAS_W, ATLAS_H);
        unsafe { ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32) };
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
    gfx::tex(world_picture(&app.map), (0.0, 0.0, mw, mh), (mx, my, mw, mh), (0.0, 0.0), gfx::WHITE);
    for i in 1..12 {
        let x = mx + mw * i as f32 / 12.0;
        gfx::line(x, my, x, my + mh, 0.5, fade(SEPIA, 0.27));
    }
    for i in 1..6 {
        let y = my + mh * i as f32 / 6.0;
        gfx::line(mx, y, mx + mw, y, 0.5, fade(SEPIA, 0.27));
    }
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
    let latin = |t: tx::Text| if t.en == tx::CONTINUE.en { "CONTINUE" } else { "BEGIN" };
    let widths: Vec<f32> = items
        .iter()
        .map(|t| {
            22.0 + gfx::measure(t.get(app.lang), 16.0)
                + 6.0
                + gfx::measure(latin(*t), 10.0)
                + latin(*t).len() as f32 * 2.5
        })
        .collect();
    let total = widths.iter().sum::<f32>() + 46.0 * (items.len() as f32 - 1.0);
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
        x += widths[i] + 46.0;
    }
    gfx::text_spaced("ANNO MMXXVI", 20.0, 460.0, 9.0, 2.7, INK_SOFT, Align::Left);
    let lang = format!("Select · {}", app.tr(tx::LANGUAGE));
    gfx::text(&lang, 620.0, 458.0, 11.0, INK_SOFT, Align::Right);
}

// ---- World -------------------------------------------------------------

fn world(app: &App) {
    let Some(w) = &app.world else { return };
    let a = assets::get();
    let cam = w.cam;
    ink::draw_map(&w.map, cam, a.map_shader);
    ink::draw_marks(&w.map, cam, app.t);
    ink::draw_trail(&w.trail, cam);

    for s in &w.sites {
        let (sx, sy) = cam.screen(s.pos().0, s.pos().1);
        if !(-40.0..680.0).contains(&sx) || !(-40.0..520.0).contains(&sy) {
            continue;
        }
        site_mark(s.kind(), sx, sy, s.done, app.t);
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
    let (lon, lat) = map::lonlat_of(w.pos.0, w.pos.1);
    let zh = ground.name.zh;
    let en = ground.name.en.to_uppercase();
    let pw = (gfx::measure(zh, 19.0) + zh.chars().count() as f32 * 2.3)
        .max(gfx::measure(&en, 11.0) + en.len() as f32 * 3.0)
        .max(120.0)
        + 28.0;
    gfx::transformed(16.0, 14.0, -1.2, 1.0, 1.0, || {
        art::plaque(0.0, 0.0, pw, 62.0);
        gfx::text_spaced(zh, pw / 2.0, 4.0, 19.0, 2.3, INK, Align::Center);
        gfx::text_spaced(&en, pw / 2.0, 28.0, 11.0, 3.0, INK, Align::Center);
        gfx::rect(10.0, 44.0, pw - 20.0, 0.8, SEPIA);
        gfx::text_spaced(&art::dms(lon, lat), pw / 2.0, 47.0, 9.0, 0.7, SEPIA, Align::Center);
    });
    art::compass(598.0, 46.0, 37.0);

    // The bar: how the traveller goes, and what they carry.
    let riding = w.riding.is_some();
    let way = app.tr(if riding { tx::RIDE } else { tx::WALK });
    let mut width = 24.0 + gfx::measure(way, 13.0) + if w.materials.is_empty() { 0.0 } else { 24.0 };
    for n in w.materials.values() {
        width += 34.0 + gfx::measure(&n.to_string(), 13.0);
    }
    let (bx, by) = (320.0 - width / 2.0, 436.0);
    gfx::rect(bx - 8.0, by, width + 16.0, 28.0, fade(PAPER_LIGHT, 0.9));
    gfx::rect(bx - 8.0, by, width + 16.0, 1.5, INK);
    gfx::rect(bx - 8.0, by + 26.5, width + 16.0, 1.5, INK);
    let mut x = bx + 8.0;
    if riding {
        art::horse_icon(x, by + 14.0, 1.0);
    } else {
        art::boot_icon(x, by + 14.0, 1.0);
    }
    x += 12.0;
    x += gfx::text(way, x, by + 5.0, 13.0, INK, Align::Left) + 10.0;
    if !w.materials.is_empty() {
        gfx::rect(x, by + 6.0, 1.0, 16.0, SEPIA);
    }
    x += 16.0;
    let bump = 1.0 + app.fx.bump_materials * 0.3;
    for (k, n) in &w.materials {
        art::material(k, x, by + 14.0, 8.0 * bump);
        x += 12.0;
        x += gfx::text(&n.to_string(), x, by + 5.0, 13.0, INK, Align::Left) + 22.0;
    }

    // A site within reach: a note pasted above it.
    let [a, _, xb, y] = app.labels;
    if let Some(i) = w.near_site() {
        let s = &w.sites[i];
        let (sx, sy) = cam.screen(s.pos().0, s.pos().1);
        let def = s.def();
        let act = match (s.kind(), s.done) {
            (SiteKind::Puzzle, false) => tx::EXAMINE,
            (SiteKind::Puzzle, true) => tx::SOLVED,
            (SiteKind::Teleport, false) => tx::ACTIVATE,
            (SiteKind::Teleport, true) => tx::LIT,
        };
        let line = format!("{} · {}", def.name.get(app.lang), app.tr(act));
        let latin = def.name.en.to_uppercase();
        let bw = (gfx::measure(&line, 14.0) + 34.0).max(gfx::measure(&latin, 9.0) + latin.len() as f32 * 2.0 + 40.0);
        let (x0, y0) = (sx - bw / 2.0, sy - 66.0);
        gfx::rect(x0 + 2.0, y0 + 2.0, bw, 38.0, fade(INK, 0.12));
        gfx::rect(x0, y0, bw, 38.0, PAPER_LIGHT);
        art::rect_line(x0, y0, bw, 38.0, 1.5, INK);
        gfx::tri((sx - 6.0, y0 + 37.0), (sx + 6.0, y0 + 37.0), (sx, y0 + 44.0), PAPER_LIGHT);
        gfx::line(sx - 6.0, y0 + 37.5, sx, y0 + 44.0, 1.5, INK);
        gfx::line(sx + 6.0, y0 + 37.5, sx, y0 + 44.0, 1.5, INK);
        art::button(a, x0 + 7.0, y0 + 5.0, 16.0, false);
        gfx::text(&line, x0 + 28.0, y0 + 3.0, 14.0, INK, Align::Left);
        gfx::text_spaced(&latin, x0 + 28.0, y0 + 23.0, 9.0, 2.0, VERMILION, Align::Left);
    }

    let mut items: Vec<(&str, &str)> = vec![(xb, app.tr(tx::ATLAS))];
    if !w.vehicles.is_empty() {
        items.push((y, app.tr(if w.riding.is_some() { tx::DISMOUNT } else { tx::RIDE })));
    }
    items.push(("Start", app.tr(tx::MENU)));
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
    gfx::text(app.tr(tx::QUIT_HINT), 320.0, 356.0, 11.0, SEPIA, Align::Center);
    let [a, b, ..] = app.labels;
    art::prompts(&[(a, app.tr(tx::SELECT)), (b, app.tr(tx::RESUME))]);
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
    gfx::tex(atlas_picture(w, app.atlas_zoom, centre), (0.0, 0.0, mw, mh), (mx, my, mw, mh), (0.0, 0.0), gfx::WHITE);
    let to_px = |x: f32, y: f32| (mx + mw / 2.0 + map::dx(centre.0, x) / z, my + mh / 2.0 + (y - centre.1) / z);
    let inside = |(px, py): (f32, f32)| (mx..mx + mw).contains(&px) && (my..my + mh).contains(&py);
    // Graticule, every 10° (30° zoomed out).
    let step = if z >= 16.0 { 30 } else { 10 };
    for lon in (-180..180).step_by(step) {
        let (px, _) = to_px(map::cell_of(lon as f32, 0.0).0, centre.1);
        if (mx..mx + mw).contains(&px) {
            gfx::line(px, my, px, my + mh, 0.5, fade(SEPIA, 0.3));
        }
    }
    for lat in (-70..=80).step_by(step) {
        let (_, py) = to_px(centre.0, map::cell_of(0.0, lat as f32).1);
        if (my..my + mh).contains(&py) {
            gfx::line(mx, py, mx + mw, py, 0.5, fade(SEPIA, 0.3));
        }
    }
    // The route walked.
    for seg in w.trail.windows(2) {
        let (a, b) = (to_px(seg[0].0, seg[0].1), to_px(seg[1].0, seg[1].1));
        if inside(a) && inside(b) && (b.0 - a.0).hypot(b.1 - a.1) < 60.0 {
            gfx::circle(b.0, b.1, 0.9, fade(VERMILION, 0.8));
        }
    }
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
        site_mark(s.kind(), p.0, p.1, s.done, app.t);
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

    let place = |x: f32, y: f32| {
        let (lon, lat) = map::lonlat_of(x, y);
        art::dms(lon, lat)
    };
    let label = match target {
        None => format!("{} · {}", app.tr(tx::YOU), place(w.pos.0, w.pos.1)),
        Some(i) => {
            format!("{} · {}", w.sites[i].def().name.get(app.lang), place(w.sites[i].pos().0, w.sites[i].pos().1))
        }
    };
    gfx::text(&format!("←   {label}   →"), 320.0, 410.0, 15.0, INK, Align::Center);
    let [a, b, ..] = app.labels;
    let mut items = vec![("↑↓", app.tr(tx::ZOOM))];
    if target.is_some() {
        items.push((a, app.tr(tx::TRAVEL)));
    } else if targets.len() == 1 {
        gfx::text(app.tr(tx::NO_WAYSTONES), 320.0, 430.0, 11.0, SEPIA, Align::Center);
    }
    items.push((b, app.tr(tx::BACK)));
    art::prompts(&items);
}

// ---- Puzzle ------------------------------------------------------------

/// The stepped fret of Mexica stonework, as a frieze along the foot.
fn fret_frieze(y: f32) {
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

fn puzzle(app: &App) {
    let Some(run) = &app.puzzle else { return };
    art::paper();
    fret_frieze(396.0);
    let (latin, sub) = run.puzzle.heading();
    gfx::text_spaced(latin, 320.0, 12.0, 22.0, 6.6, INK, Align::Center);
    gfx::text_spaced(sub.get(app.lang), 320.0, 44.0, 12.0, 4.0, SEPIA, Align::Center);
    gfx::text_wrapped(app.tr(tx::SUNSTONE_HINT), 22.0, 96.0, 112.0, 13.0, 19.0, SEPIA, Align::Left);
    run.puzzle.draw(320.0, 234.0, app.lang);
    if let Some(t) = run.solved_t {
        let a = gfx::ease_out((t - 0.4) / 0.5);
        if a > 0.0 {
            let got: Vec<String> = run
                .rewards
                .iter()
                .filter_map(|(m, n)| data::get().material(m).map(|mat| format!("{} ×{n}", mat.name.get(app.lang))))
                .collect();
            let line = if got.is_empty() {
                app.tr(tx::UNLOCKED).to_string()
            } else {
                format!("{} · {}", app.tr(tx::UNLOCKED), got.join(" "))
            };
            art::stamp("SERA APERTA", &line, 320.0, 234.0, a);
        }
    }
    app.fx.draw_world();
    let [a, b, ..] = app.labels;
    if run.solved_t.is_some_and(|t| t > 1.0) {
        art::prompts(&[(a, app.tr(tx::COLLECT))]);
    } else {
        art::prompts(&[("↑↓", app.tr(tx::RING)), ("←→", app.tr(tx::ROTATE)), (b, app.tr(tx::LEAVE))]);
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
    art::prompts(&[(a, app.tr(tx::CRAFT)), (b, app.tr(tx::BACK))]);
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
        site_mark(s.kind(), 56.0, y + 10.0, s.done && seen, app.t);
        let def = s.def();
        if seen {
            gfx::text(def.name.get(app.lang), 84.0, y - 2.0, 19.0, INK, Align::Left);
            let (lon, lat) = map::lonlat_of(s.pos().0, s.pos().1);
            let latin = format!("{} · {}", def.name.en.to_uppercase(), art::dms(lon, lat));
            gfx::text_spaced(&latin, 84.0, y + 24.0, 9.0, 1.5, SEPIA, Align::Left);
            let st = match (s.kind(), s.done) {
                (SiteKind::Puzzle, true) => tx::SOLVED,
                (SiteKind::Puzzle, false) => tx::UNSOLVED,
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
    art::prompts(&[(b, app.tr(tx::BACK))]);
}
