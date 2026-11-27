//! Screens and what moves between them: the title, the world, the Atlas, a
//! puzzle, the Workshop and the Codex, with a pause menu over the world.

use crate::art::pal;
use crate::data::{self, SiteKind};
use crate::fx::Fx;
use crate::gfx::rgb;
use crate::input::{Button, Controls};
use crate::puzzle::{self, Input, Puzzle};
use crate::save::Save;
use crate::text::{self as tx, Lang, Text};
use crate::world::map::{self, Map, CELL_PX};
use crate::world::{CraftError, Event, World};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    World,
    Atlas,
    Puzzle,
    Workshop,
    Codex,
}

/// Atlas zoom levels, in cells per canvas pixel; the last fits the world.
pub const ZOOMS: [f32; 5] = [0.25, 1.0, 4.0, 16.0, map::W as f32 / 600.0];

pub const PAUSE_ITEMS: [Text; 5] = [tx::RESUME, tx::WORKSHOP, tx::CODEX, tx::LANGUAGE, tx::TO_TITLE];

pub struct PuzzleRun {
    pub site: usize,
    pub puzzle: Box<dyn Puzzle>,
    /// Seconds since it was solved.
    pub solved_t: Option<f32>,
    pub rewards: Vec<(&'static str, u32)>,
    auto_t: f32,
}

pub struct App {
    pub lang: Lang,
    pub screen: Screen,
    pub t: f32,
    pub screen_t: f32,
    /// 1 right after a screen change, fading to 0.
    pub fade: f32,
    pub fx: Fx,
    pub save: Save,
    // Holds the free-roam slot while Naples is open.
    home_save: Option<Save>,
    pub map: Rc<Map>,
    pub world: Option<World>,
    pub paused: Option<usize>,
    pub click_walk: crate::world::click_walk::ClickWalk,
    pub title_sel: usize,
    pub atlas_zoom: usize,
    /// 0 is the traveller; then lit waystones in site order.
    pub atlas_sel: usize,
    pub puzzle: Option<PuzzleRun>,
    pub workshop_sel: usize,
    pub autopilot: bool,
    /// Draws the app icon instead of a screen, for `WORLDTRIP_SCENE=icon`.
    pub icon: bool,
    seed: u64,
    save_t: f32,
    step_t: f32,
    auto_t: f32,
    /// Labels of the A, B, X and Y buttons after the A/B swap.
    pub labels: [&'static str; 4],
}

impl App {
    pub fn new(save: Save, map: Rc<Map>, controls: &Controls) -> App {
        let lang = match save.lang.as_str() {
            "en" => Lang::En,
            "zh" => Lang::Zh,
            _ => tx::default_lang(),
        };
        let seed =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        App {
            lang,
            screen: Screen::Title,
            t: 0.0,
            screen_t: 0.0,
            fade: 1.0,
            fx: Fx::default(),
            save,
            home_save: None,
            map,
            world: None,
            paused: None,
            click_walk: Default::default(),
            title_sel: 0,
            atlas_zoom: 0,
            atlas_sel: 0,
            puzzle: None,
            workshop_sel: 0,
            autopilot: false,
            icon: false,
            seed,
            save_t: 0.0,
            step_t: 0.0,
            auto_t: 0.0,
            labels: [
                controls.label(Button::A),
                controls.label(Button::B),
                controls.label(Button::X),
                controls.label(Button::Y),
            ],
        }
    }

    pub fn tr(&self, t: Text) -> &'static str {
        t.get(self.lang)
    }

    pub fn go(&mut self, s: Screen) {
        self.click_walk.clear();
        if s == Screen::Title {
            if let Some(home) = self.home_save.take() {
                self.persist();
                self.save = home;
                self.world = None;
            }
        }
        self.screen = s;
        self.screen_t = 0.0;
        self.fade = 1.0;
    }

    /// The title menu: Continue only with a saved journey.
    pub fn title_items(&self) -> Vec<Text> {
        let mut v = Vec::new();
        if self.save.journey.is_some() || self.world.is_some() {
            v.push(tx::CONTINUE);
        }
        v.push(crate::world::naples::NAME);
        v.push(tx::NEW_JOURNEY);
        v
    }

    pub fn new_journey(&mut self, seed: Option<u64>) {
        let seed = seed.unwrap_or_else(|| {
            self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            self.seed >> 8
        });
        let w = World::new_journey(self.map.clone(), seed);
        self.begin(w);
    }

    pub fn open_naples(&mut self) {
        let sheet = match crate::world::naples::map() {
            Ok(m) => m,
            Err(e) => {
                eprintln!("worldtrip: {e}");
                return;
            }
        };
        let region = self.save.naples_slot();
        self.home_save = Some(std::mem::replace(&mut self.save, region));
        let w = match &self.save.journey {
            Some(j) => World::resume(sheet, j, self.save.load_fog()),
            None => World::bay_of_naples(sheet, self.save.lives as usize),
        };
        self.begin(w);
    }

    fn begin(&mut self, w: World) {
        self.world = Some(w);
        self.fx.clear();
        self.fx.banner(self.tr(tx::ARRIVED), &self.place_name(), pal::INK, 2.6);
        self.persist();
        self.go(Screen::World);
    }

    fn continue_journey(&mut self) {
        if self.world.is_none() {
            let Some(j) = &self.save.journey else { return };
            self.world = Some(World::resume(self.map.clone(), j, self.save.load_fog()));
        }
        self.fx.clear();
        self.go(Screen::World);
    }

    /// Latitude and longitude of the traveller, as a sub-title.
    pub fn place_name(&self) -> String {
        let Some(w) = &self.world else { return String::new() };
        let (lon, lat) = map::lonlat_of(w.pos.0, w.pos.1);
        format!(
            "{:.1}°{} {:.1}°{}",
            lat.abs(),
            if lat >= 0.0 { "N" } else { "S" },
            lon.abs(),
            if lon >= 0.0 { "E" } else { "W" }
        )
    }

    /// Saves the language, the journey and its fog.
    pub fn persist(&mut self) {
        self.save.lang = if self.lang == Lang::Zh { "zh" } else { "en" }.into();
        if let Some(w) = &self.world {
            self.save.journey = Some(w.journey());
        }
        let fog = self.world.as_ref().map(|w| &w.fog);
        self.save.store(fog);
    }

    fn toggle_lang(&mut self) {
        self.lang = if self.lang == Lang::Zh { Lang::En } else { Lang::Zh };
        self.persist();
    }

    pub fn update(&mut self, dt: f32, c: &Controls) {
        self.t += dt;
        self.screen_t += dt;
        self.fade = (self.fade - dt * 4.0).max(0.0);
        self.fx.update(dt);
        if let Some(w) = self.world.as_mut().filter(|w| w.trip.is_some() && self.paused.is_none()) {
            let phase = if self.screen == Screen::Puzzle {
                1
            } else if w.site_index(crate::world::naples::AQUEDUCT).is_some_and(|i| w.sites[i].done) {
                2
            } else {
                0
            };
            if let Some(log) = &mut w.trip {
                if !log.returned {
                    log.seconds[phase] += dt;
                }
            }
        }
        match self.screen {
            Screen::Title => self.update_title(c),
            Screen::World => self.update_world(dt, c),
            Screen::Atlas => self.update_atlas(c),
            Screen::Puzzle => self.update_puzzle(dt, c),
            Screen::Workshop => self.update_workshop(c),
            Screen::Codex => {
                if c.pressed(Button::B) || c.pressed(Button::A) {
                    self.go(Screen::World);
                }
            }
        }
    }

    fn update_title(&mut self, c: &Controls) {
        let n = self.title_items().len();
        if (c.nav(Button::Up) || c.nav(Button::Left)) && self.title_sel > 0 {
            self.title_sel -= 1;
        }
        if (c.nav(Button::Down) || c.nav(Button::Right)) && self.title_sel + 1 < n {
            self.title_sel += 1;
        }
        self.title_sel = self.title_sel.min(n - 1);
        if c.pressed(Button::A) || (self.autopilot && self.screen_t > 1.5) {
            let selected = self.title_items()[self.title_sel];
            if selected.en == crate::world::naples::NAME.en {
                self.open_naples();
            } else if selected.en == tx::CONTINUE.en {
                self.continue_journey();
            } else {
                self.new_journey(None);
            }
        } else if c.pressed(Button::Select) {
            self.toggle_lang();
        }
    }

    fn update_world(&mut self, dt: f32, c: &Controls) {
        if let Some(sel) = &mut self.paused {
            self.click_walk.clear();
            if c.nav(Button::Up) {
                *sel = (*sel + PAUSE_ITEMS.len() - 1) % PAUSE_ITEMS.len();
            }
            if c.nav(Button::Down) {
                *sel = (*sel + 1) % PAUSE_ITEMS.len();
            }
            if c.pressed(Button::Start) || c.pressed(Button::B) {
                self.paused = None;
            } else if c.pressed(Button::A) {
                let item = PAUSE_ITEMS[*sel];
                if item.en != tx::LANGUAGE.en {
                    self.paused = None;
                }
                match item.en {
                    e if e == tx::WORKSHOP.en => self.go(Screen::Workshop),
                    e if e == tx::CODEX.en => self.go(Screen::Codex),
                    e if e == tx::LANGUAGE.en => self.toggle_lang(),
                    e if e == tx::TO_TITLE.en => {
                        self.persist();
                        self.title_sel = 0;
                        self.go(Screen::Title);
                    }
                    _ => {}
                }
            }
            return;
        }
        if c.pressed(Button::Start) {
            self.paused = Some(0);
            self.persist();
            return;
        }
        if c.pressed(Button::X) {
            self.atlas_sel = 0;
            self.go(Screen::Atlas);
            return;
        }
        if c.pressed(Button::Select) {
            self.go(Screen::Workshop);
            return;
        }
        let lang = self.lang;
        let auto = self.autopilot.then(|| self.autowalk()).flatten();
        // With every site done, the autopilot summons what it can afford.
        if self.autopilot && auto.is_none() {
            let key = data::get()
                .recipes
                .iter()
                .map(|r| r.key)
                .find(|k| self.world.as_ref().is_some_and(|w| w.can_craft(k).is_ok()));
            if key.is_some() {
                self.workshop_sel = data::get().recipes.iter().position(|r| Some(r.key) == key).unwrap_or(0);
                self.go(Screen::Workshop);
                return;
            }
        }
        let Some(w) = &mut self.world else { return };
        if c.pressed(Button::Y) && !w.vehicles.is_empty() {
            w.toggle_ride();
            self.fx.puffs(320.0, 250.0, 6);
        }
        let interact = c.pressed(Button::A) || auto.is_some_and(|a| a.1);
        if interact {
            if let Some(i) = w.near_site() {
                let s = &w.sites[i];
                match (s.kind(), s.done) {
                    (SiteKind::Puzzle, false) => {
                        if let Some(p) = puzzle::for_site(s.key, w.seed ^ i as u64) {
                            self.puzzle = Some(PuzzleRun {
                                site: i,
                                puzzle: p,
                                solved_t: None,
                                rewards: Vec::new(),
                                auto_t: 0.0,
                            });
                            self.go(Screen::Puzzle);
                            return;
                        }
                    }
                    (SiteKind::Puzzle, true) => {
                        self.fx.float(320.0, 190.0, tx::SOLVED_BEFORE.get(lang).into(), pal::INK_SOFT, 18.0, 0.0)
                    }
                    (SiteKind::Teleport, false) => {
                        w.light(i);
                    }
                    (SiteKind::Teleport, true) => {
                        self.fx.float(320.0, 190.0, tx::ALREADY_LIT.get(lang).into(), pal::INK_SOFT, 18.0, 0.0)
                    }
                    (SiteKind::Lore, _) => {
                        let def = s.def();
                        let note = def.note.map_or("", |n| n.get(lang));
                        self.fx.banner(def.name.get(lang), note, pal::INK, 3.2);
                        w.solve(i);
                    }
                }
            }
        }
        let manual = c.movement();
        let dir = if self.autopilot || manual != (0.0, 0.0) {
            self.click_walk.clear();
            auto.map_or(manual, |a| a.0)
        } else {
            if let Some((x, y)) = c.map_click {
                let to = (
                    map::wrap_x(w.cam.x + (x - crate::gfx::W / 2.0) / CELL_PX),
                    w.cam.y + (y - crate::gfx::H / 2.0) / CELL_PX,
                );
                self.click_walk.select(&w.map, w.pos, to);
            }
            if self.click_walk.target().is_some() {
                let stride = crate::world::travel::WALK
                    * w.speed_mul()
                    * crate::world::travel::terrain_speed(&w.map, w.pos.0, w.pos.1)
                    * dt;
                self.click_walk.steer(w.pos, stride)
            } else {
                (0.0, 0.0)
            }
        };
        let before = w.cam;
        w.update(dt, dir);
        if dir != (0.0, 0.0) && !w.moving && dt > 0.0 {
            self.click_walk.clear(); // a blocked footprint cannot keep pushing forever
        }
        self.fx.pan(-map::dx(before.x, w.cam.x) * CELL_PX, -(w.cam.y - before.y) * CELL_PX);
        if w.moving {
            self.step_t += dt * w.speed_mul().sqrt();
            if self.step_t > 0.36 {
                self.step_t = 0.0;
                crate::assets::play(|s| s.step);
            }
        }
        self.handle_events();
        self.save_t += dt;
        if self.save_t > 30.0 {
            self.save_t = 0.0;
            self.persist();
        }
    }

    /// Where the autopilot walks: toward the next unfinished site; true when there to use it.
    fn autowalk(&mut self) -> Option<((f32, f32), bool)> {
        let w = self.world.as_ref()?;
        let target = w.sites.iter().find(|s| !s.done)?;
        let (tx, ty) = target.pos();
        let (dx, dy) = (map::dx(w.pos.0, tx), ty - w.pos.1);
        let d = dx.hypot(dy);
        if d < crate::world::sites::REACH * 0.8 {
            self.auto_t += 1.0 / 60.0;
            let go = self.auto_t > 0.6;
            if go {
                self.auto_t = 0.0;
            }
            return Some(((0.0, 0.0), go));
        }
        Some(((dx / d, dy / d), false))
    }

    fn handle_events(&mut self) {
        let lang = self.lang;
        let Some(w) = &mut self.world else { return };
        let events = std::mem::take(&mut w.events);
        let mut save = false;
        for e in events {
            match e {
                Event::Lit(_) => {
                    crate::assets::play(|s| s.teleport);
                    self.fx.banner(tx::WAYSTONE_LIT.get(lang), tx::WAYSTONE_SUB.get(lang), pal::JADE, 2.4);
                    self.fx.sparkles(320.0, 220.0, pal::JADE, 16, 30.0);
                    self.fx.specks(320.0, 236.0, pal::INK_SOFT, 10);
                    save = true;
                }
                Event::Teleported => {
                    crate::assets::play(|s| s.teleport);
                    self.fx.clear();
                    save = true;
                }
                Event::Crafted(_) => {
                    crate::assets::play(|s| s.summon);
                    save = true;
                }
                Event::Achieved(k) => {
                    if self.save.achievements.insert(k.to_string()) {
                        if let Some(name) = crate::world::naples::achievement(k) {
                            self.fx.banner(name.get(lang), "", pal::GOLD, 2.4);
                        }
                    }
                    save = true;
                }
                Event::Tremor => self.fx.shake(0.6),
                Event::Erupted => self.fx.shake(1.2),
                // TODO: epitaph and rebirth. For now the life is marked over.
                Event::Died => {
                    self.fx.banner(crate::world::naples::SURGE_DEATH.get(lang), "", pal::INK, 4.0);
                    save = true;
                }
            }
        }
        if save {
            self.persist();
        }
    }

    /// The Atlas's places: the traveller, then each lit waystone (site indices).
    pub fn atlas_targets(&self) -> Vec<Option<usize>> {
        let mut v = vec![None];
        if let Some(w) = &self.world {
            v.extend(
                w.sites
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.kind() == SiteKind::Teleport && s.done)
                    .map(|(i, _)| Some(i)),
            );
        }
        v
    }

    fn update_atlas(&mut self, c: &Controls) {
        let n = self.atlas_targets().len();
        if c.nav(Button::Up) || c.pressed(Button::R1) {
            self.atlas_zoom = self.atlas_zoom.saturating_sub(1);
        }
        if (c.nav(Button::Down) || c.pressed(Button::L1)) && self.atlas_zoom + 1 < ZOOMS.len() {
            self.atlas_zoom += 1;
        }
        if c.nav(Button::Left) {
            self.atlas_sel = (self.atlas_sel + n - 1) % n;
        }
        if c.nav(Button::Right) {
            self.atlas_sel = (self.atlas_sel + 1) % n;
        }
        self.atlas_sel = self.atlas_sel.min(n - 1);
        if c.pressed(Button::A) {
            if let Some(Some(i)) = self.atlas_targets().get(self.atlas_sel).copied() {
                if let Some(w) = &mut self.world {
                    if w.teleport(i) {
                        self.handle_events();
                        self.go(Screen::World);
                    }
                }
            }
        } else if c.pressed(Button::B) || c.pressed(Button::X) {
            self.go(Screen::World);
        }
    }

    fn update_puzzle(&mut self, dt: f32, c: &Controls) {
        let lang = self.lang;
        let autopilot = self.autopilot;
        let Some(run) = &mut self.puzzle else {
            self.go(Screen::World);
            return;
        };
        let input = if autopilot {
            run.auto_t += dt;
            if run.auto_t > 0.22 {
                run.auto_t = 0.0;
                run.puzzle.autopilot().unwrap_or_default()
            } else {
                Input::default()
            }
        } else {
            Input {
                up: c.nav(Button::Up),
                down: c.nav(Button::Down),
                left: c.nav(Button::Left),
                right: c.nav(Button::Right),
                action: c.pressed(Button::A),
            }
        };
        run.puzzle.update(dt, input);
        let mut rewarded = false;
        if run.puzzle.take_moves() > 0 {
            crate::assets::play(|s| s.turn);
        }
        if run.puzzle.solved() && run.solved_t.is_none() {
            run.solved_t = Some(0.0);
            crate::assets::play(|s| s.unlock);
            self.fx.banner(run.puzzle.completion().1.get(lang), "", pal::GOLD, 1.6);
        }
        if let Some(t) = &mut run.solved_t {
            let before = *t;
            *t += dt;
            // The rewards float up once the stone has opened.
            if before < 1.0 && *t >= 1.0 {
                let site = run.site;
                if let Some(w) = &mut self.world {
                    run.rewards = w.solve(site);
                }
                crate::assets::play(|s| s.reward);
                let d = data::get();
                let n = run.rewards.len() as f32;
                for (k, &(m, count)) in run.rewards.iter().enumerate() {
                    let x = 320.0 + (k as f32 - (n - 1.0) / 2.0) * 150.0;
                    let mat = d.material(m).expect("checked when the tables load");
                    self.fx.float(
                        x,
                        300.0,
                        format!("+{count} {}", mat.name.get(lang)),
                        rgb(mat.color),
                        26.0,
                        k as f32 * 0.25,
                    );
                    self.fx.sparkles(x, 300.0, rgb(mat.color), 10, 30.0);
                }
                self.fx.bump_materials = 1.0;
                rewarded = true;
            }
        }
        let done = run.solved_t.is_some_and(|t| t > 1.0);
        let leave = if done {
            c.pressed(Button::A) || c.pressed(Button::B) || (autopilot && run.solved_t.is_some_and(|t| t > 3.0))
        } else {
            c.pressed(Button::B)
        };
        if rewarded {
            self.persist();
        }
        if leave {
            self.puzzle = None;
            self.go(Screen::World);
        }
    }

    fn update_workshop(&mut self, c: &Controls) {
        let lang = self.lang;
        let n = data::get().recipes.len();
        if c.nav(Button::Up) && self.workshop_sel > 0 {
            self.workshop_sel -= 1;
        }
        if c.nav(Button::Down) && self.workshop_sel + 1 < n {
            self.workshop_sel += 1;
        }
        let auto = self.autopilot && self.screen_t > 1.0;
        if auto && self.screen_t > 3.0 {
            self.go(Screen::World);
            return;
        }
        let auto_craft = auto
            && self.world.as_ref().is_some_and(|w| w.can_craft(data::get().recipes[self.workshop_sel].key).is_ok());
        if c.pressed(Button::A) || auto_craft {
            let key = data::get().recipes[self.workshop_sel].key;
            let Some(w) = &mut self.world else { return };
            match w.craft(key) {
                Ok(()) => {
                    self.fx.banner(tx::SUMMONED.get(lang), "", pal::VERMILION, 2.0);
                    self.fx.sparkles(320.0, 200.0, pal::GOLD, 18, 60.0);
                    self.fx.bump_materials = 1.0;
                    self.handle_events();
                }
                Err(CraftError::Owned) => {
                    self.fx.float(320.0, 380.0, tx::OWNED.get(lang).into(), pal::INK_SOFT, 18.0, 0.0)
                }
                Err(_) => {
                    self.fx.float(320.0, 380.0, tx::NOT_ENOUGH.get(lang).into(), pal::VERMILION, 18.0, 0.0);
                    self.fx.shake(0.3);
                }
            }
        } else if c.pressed(Button::B) || c.pressed(Button::Select) {
            self.go(Screen::World);
        }
    }
}
