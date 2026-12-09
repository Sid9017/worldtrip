//! Chapter I, with an independent campaign journal alongside free exploration.
mod catalog;
mod illustration;
mod journal;
mod route;
mod view;

use crate::input::{Button, Controls};
use crate::puzzle::{self, Input, Puzzle};
use crate::world::map::Map;
use catalog::{events, Trial, ERAS};
use journal::{Journal, Outcome};
use route::Route;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(crate) const TITLE: crate::text::Text = crate::text::Text::new("第一章：中国", "Chapter I: China");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Start,
    Warning,
    Story,
    Route,
    Mechanism,
    Pattern,
    Supply,
    Passage,
    Years,
    Result,
    Epitaph,
    Codex,
    Atlas,
    Complete,
    Risk,
}

struct Supply {
    food: u8,
    water: u8,
    day: u8,
    days: u8,
}
impl Supply {
    fn requirement(&self, event: usize) -> (u8, u8) {
        let dry = (event + usize::from(self.day)).is_multiple_of(2);
        if dry {
            (1, 2)
        } else {
            (2, 1)
        }
    }

    fn advance(&mut self, event: usize, option: usize) -> bool {
        let (food, water) = self.requirement(event);
        if option == 0 {
            self.food += 1;
        } else {
            self.water += 1;
        }
        if self.food < food || self.water < water {
            return false;
        }
        self.food -= food;
        self.water -= water;
        self.day += 1;
        true
    }
}

// Ordered work steps shown on the event's sketch, before the player
// reconstructs the sequence from shuffled tiles.
fn pattern_steps(title: &str) -> [&'static str; 4] {
    match title {
        "筑长安城" => ["立板", "填土", "夯实", "拆板"],
        "河西烽燧" => ["望烟", "辨号", "备火", "报信"],
        "博南道" => ["测坡", "定桩", "铺板", "验路"],
        "地动仪" => ["置台", "校平", "查珠", "记向"],
        "大明宫" => ["放线", "立柱", "架梁", "上瓦"],
        "北大像" => ["定样", "凿形", "敷泥", "描纹"],
        "南诏德化碑" => ["清碑", "覆纸", "拓墨", "揭纸"],
        "藏经洞" => ["理页", "系绳", "装匣", "封存"],
        "革囊渡江" => ["点验", "并排", "系缚", "试浮"],
        "筑城" => ["制坯", "刻名", "烧砖", "砌墙"],
        "龙江宝船厂" => ["龙骨", "肋骨", "船板", "甲板"],
        "大报恩寺琉璃塔" => ["选坯", "施釉", "烧制", "装配"],
        "宁远" => ["望楼", "城垛", "旌旗", "关门"],
        "瓜洲断索" => ["看水", "辨索", "解结", "开道"],
        "扬州诗局" => ["校文", "排字", "刷印", "装订"],
        "南三阁" => ["查目", "取卷", "抄读", "归架"],
        _ => ["一", "二", "三", "四"],
    }
}

struct Pattern {
    order: [usize; 4],
    cursor: usize,
    solved: usize,
}

pub(crate) struct Chapter {
    page: Page,
    sel: usize,
    journal: Option<Journal>,
    path: Option<PathBuf>,
    sheet: Option<(usize, Rc<Map>)>,
    route: Option<Route>,
    puzzle: Option<Box<dyn Puzzle>>,
    supply: Option<Supply>,
    pattern: Option<Pattern>,
    trial: usize,
    decision: usize,
    setback: bool,
    passage: usize,
    inspected: bool,
    atlas_from: Page,
    error: Option<&'static str>,
}

impl Chapter {
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut chapter = Self {
            page: Page::Start,
            sel: 2,
            journal: None,
            path,
            sheet: None,
            route: None,
            puzzle: None,
            supply: None,
            pattern: None,
            trial: 0,
            decision: 0,
            setback: false,
            passage: 0,
            inspected: false,
            atlas_from: Page::Story,
            error: None,
        };
        if let Some(path) = &chapter.path {
            match Journal::read(path) {
                Ok(journal) => {
                    chapter.journal = Some(journal);
                    chapter.open_event();
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    eprintln!("worldtrip: China save: {error}");
                    chapter.error = Some("中国篇存档无法读取");
                }
            }
        }
        chapter
    }

    pub fn path(dir: &Path) -> PathBuf {
        journal::save_path(dir)
    }

    pub fn draw(&self, buttons: [&str; 4]) {
        view::draw(self, buttons);
    }

    pub fn capture(id: usize) -> Self {
        let mut chapter = Self::open(None);
        let id = id.min(events().len() - 1);
        let event = &events()[id];
        let mut journal = Journal::new(event.era);
        journal.current = id;
        journal.origin = id;
        chapter.journal = Some(journal);
        chapter.open_event();
        chapter
    }

    fn active(&self) -> usize {
        self.journal.as_ref().expect("chapter in progress").current
    }

    fn open_event(&mut self) {
        let event = &events()[self.active()];
        self.sel = 0;
        self.trial = 0;
        self.decision = 0;
        self.setback = false;
        self.route = None;
        self.puzzle = None;
        self.supply = None;
        self.pattern = None;
        self.page = match self.journal.as_ref().and_then(|journal| journal.result) {
            Some(_) => Page::Result,
            None if event.warning => Page::Warning,
            None => Page::Story,
        };
    }

    fn persist(&mut self) {
        if let Some(journal) = &self.journal {
            match journal.write(self.path.as_deref()) {
                Ok(()) => self.error = None,
                Err(error) => {
                    eprintln!("worldtrip: China save: {error}");
                    self.error = Some("进度没能保存，请重试");
                }
            }
        }
    }

    fn finish(&mut self, outcome: Outcome) {
        self.journal.as_mut().unwrap().finish(outcome);
        self.page = Page::Result;
        self.persist();
    }

    fn advance(&mut self, rebirth: bool) {
        let journal = self.journal.as_mut().unwrap();
        let target = if rebirth { journal.rebirth_target() } else { journal.next_in_life().unwrap() };
        journal.advance(target, rebirth);
        self.open_event();
        self.persist();
    }

    fn atlas(&mut self, id: usize, world: &Rc<Map>) {
        let sheet = route::sheet_id(&events()[id]);
        if self.sheet.as_ref().is_none_or(|(key, _)| *key != sheet) {
            match route::load_sheet(sheet, world) {
                Ok(map) => self.sheet = Some((sheet, map)),
                Err(error) => {
                    eprintln!("worldtrip: China atlas: {error}");
                    self.error = Some("地图无法打开");
                    return;
                }
            }
        }
        self.error = None;
        self.sel = id;
        self.page = Page::Atlas;
    }

    fn next_trial(&mut self, world: &Rc<Map>) {
        let id = self.active();
        let event = &events()[id];
        while let Some(&trial) = event.trials.get(self.trial) {
            self.trial += 1;
            match trial {
                Trial::Choice => continue,
                Trial::Years => {
                    self.page = Page::Years;
                    return;
                }
                Trial::Passage => {
                    self.passage = 0;
                    self.page = Page::Passage;
                    return;
                }
                Trial::Mechanism => {
                    if matches!(event.title, "老鹳河" | "昆明池") {
                        self.puzzle = puzzle::for_site("canal", id as u64 + self.decision as u64);
                        self.page = Page::Mechanism;
                    } else {
                        let mut order = [0, 1, 2, 3];
                        let mut rng = crate::world::travel::Rng((id + 100 * self.decision) as u64);
                        for i in (1..4).rev() {
                            order.swap(i, rng.below((i + 1) as u64) as usize);
                        }
                        self.pattern = Some(Pattern { order, cursor: 0, solved: 0 });
                        self.inspected = false;
                        self.page = Page::Pattern;
                    }
                    return;
                }
                Trial::Supply => {
                    let days = if self.decision == 0 { 2 } else { 3 };
                    self.supply = Some(Supply { food: days, water: days, day: 0, days });
                    self.sel = 0;
                    self.page = Page::Supply;
                    return;
                }
                Trial::Escape | Trial::Delivery | Trial::Explore => {
                    let sheet = route::sheet_id(event);
                    let map = if let Some((key, map)) = self.sheet.as_ref().filter(|(key, _)| *key == sheet) {
                        Ok((*key, map.clone()))
                    } else {
                        route::load_sheet(sheet, world).map(|map| (sheet, map))
                    };
                    match map.and_then(|(key, map)| {
                        self.sheet = Some((key, map.clone()));
                        Route::new(event, trial, id, self.decision != 0, map)
                    }) {
                        Ok(route) => {
                            self.route = Some(route);
                            self.page = Page::Route;
                        }
                        Err(error) => {
                            eprintln!("worldtrip: {}: {error}", event.title);
                            self.trial -= 1;
                            self.page = Page::Story;
                            self.error = Some("地图无法打开，按确认重试");
                        }
                    }
                    return;
                }
            }
        }
        if self.setback && event.danger && !event.trials.iter().any(|t| matches!(t, Trial::Escape | Trial::Supply)) {
            self.sel = 0;
            self.page = Page::Risk;
        } else {
            self.finish(if self.setback { Outcome::Setback } else { Outcome::Success });
        }
    }

    pub fn update(&mut self, dt: f32, controls: &Controls, world: &Rc<Map>) -> bool {
        let confirm = controls.pressed(Button::A);
        let back = controls.pressed(Button::B);
        if controls.pressed(Button::Start) {
            if let (Some(route), Some(journal)) = (&self.route, &mut self.journal) {
                route.record(journal);
            }
            self.persist();
            return self.journal.is_none() || self.error.is_none();
        }
        if self.page == Page::Atlas {
            if back || controls.pressed(Button::Y) {
                self.page = self.atlas_from;
                if self.page == Page::Story {
                    self.sel = 0;
                }
                return false;
            }
            let id = self.sel;
            let era = events()[id].era;
            let candidate = if controls.nav(Button::Left) {
                id.checked_sub(1)
            } else if controls.nav(Button::Right) {
                Some(id + 1)
            } else {
                None
            };
            if let Some(next) = candidate.filter(|&next| events().get(next).is_some_and(|event| event.era == era)) {
                self.atlas(next, world);
            }
            return false;
        }
        if self.page == Page::Codex {
            if controls.nav(Button::Left) {
                self.sel = self.sel.saturating_sub(1);
            }
            if controls.nav(Button::Right) {
                self.sel = (self.sel + 1).min(events().len() - 1);
            }
            if controls.nav(Button::Up) {
                self.sel = self.sel.saturating_sub(10);
            }
            if controls.nav(Button::Down) {
                self.sel = (self.sel + 10).min(events().len() - 1);
            }
            if controls.pressed(Button::Y) {
                self.atlas_from = Page::Codex;
                self.atlas(self.sel, world);
            } else if back || controls.pressed(Button::X) {
                self.open_event();
            }
            return false;
        }
        match self.page {
            Page::Start => {
                if back {
                    return true;
                }
                if controls.nav(Button::Up) || controls.nav(Button::Left) {
                    self.sel = self.sel.saturating_sub(1);
                }
                if controls.nav(Button::Down) || controls.nav(Button::Right) {
                    self.sel = (self.sel + 1).min(ERAS.len() - 1);
                }
                if confirm && self.error.is_none() {
                    self.journal = Some(Journal::new(self.sel));
                    self.open_event();
                    self.persist();
                }
            }
            Page::Warning => {
                if confirm {
                    self.page = Page::Story;
                }
            }
            Page::Story => {
                if controls.pressed(Button::Y) && self.trial == 0 {
                    self.atlas_from = Page::Story;
                    self.atlas(self.active(), world);
                    return false;
                }
                if controls.pressed(Button::X) && self.trial == 0 {
                    self.sel = self.active();
                    self.page = Page::Codex;
                    return false;
                }
                if controls.nav(Button::Up) || controls.nav(Button::Left) {
                    self.sel = 0;
                }
                if controls.nav(Button::Down) || controls.nav(Button::Right) {
                    self.sel = 1;
                }
                if confirm {
                    self.decision = self.sel;
                    self.setback = self.decision != 0;
                    self.error = None;
                    self.next_trial(world);
                }
            }
            Page::Route => {
                let route = self.route.as_mut().unwrap();
                route.update(dt, controls.movement(), controls.map_click);
                if route.reached == route.targets.len() || back || route.time_left == Some(0.0) {
                    let route = self.route.take().unwrap();
                    route.record(self.journal.as_mut().unwrap());
                    if route.time_left == Some(0.0) && route.reached < route.targets.len() {
                        self.finish(if events()[self.active()].danger {
                            Outcome::DiedOnRoad
                        } else {
                            Outcome::Setback
                        });
                    } else {
                        self.setback |= route.reached != route.targets.len();
                        self.next_trial(world);
                    }
                }
            }
            Page::Mechanism => {
                let puzzle = self.puzzle.as_mut().unwrap();
                puzzle.update(
                    dt,
                    Input {
                        up: controls.nav(Button::Up),
                        down: controls.nav(Button::Down),
                        left: controls.nav(Button::Left),
                        right: controls.nav(Button::Right),
                        action: confirm,
                    },
                );
                if puzzle.take_moves() > 0 {
                    crate::assets::play(|s| s.turn);
                }
                if puzzle.solved() || back {
                    self.setback |= !puzzle.solved();
                    self.next_trial(world);
                }
            }
            Page::Pattern => {
                let pattern = self.pattern.as_mut().unwrap();
                if !self.inspected {
                    if confirm {
                        self.inspected = true;
                    }
                } else {
                    if controls.nav(Button::Left) {
                        pattern.cursor = pattern.cursor.saturating_sub(1);
                    }
                    if controls.nav(Button::Right) {
                        pattern.cursor = (pattern.cursor + 1).min(3);
                    }
                    if confirm {
                        if pattern.order[pattern.cursor] == pattern.solved {
                            pattern.solved += 1;
                        } else {
                            pattern.solved = 0;
                            self.inspected = false;
                        }
                    }
                }
                if pattern.solved == 4 || back {
                    self.setback |= pattern.solved != 4;
                    self.next_trial(world);
                }
            }
            Page::Supply => {
                if controls.nav(Button::Up) || controls.nav(Button::Left) {
                    self.sel = 0;
                }
                if controls.nav(Button::Down) || controls.nav(Button::Right) {
                    self.sel = 1;
                }
                if confirm {
                    let id = self.active();
                    let supply = self.supply.as_mut().unwrap();
                    if !supply.advance(id, self.sel) {
                        self.finish(if events()[id].danger { Outcome::DiedWithoutSupplies } else { Outcome::Setback });
                    } else if supply.day == supply.days {
                        self.next_trial(world);
                    }
                }
            }
            Page::Risk => {
                if controls.nav(Button::Up) || controls.nav(Button::Left) {
                    self.sel = 0;
                }
                if controls.nav(Button::Down) || controls.nav(Button::Right) {
                    self.sel = 1;
                }
                if confirm {
                    self.finish(if self.sel == 0 { Outcome::Setback } else { Outcome::DiedInEvent });
                }
            }
            Page::Passage => {
                if confirm {
                    self.passage += 1;
                    if self.passage == 2 {
                        self.next_trial(world);
                    }
                }
            }
            Page::Years => {
                if confirm {
                    self.next_trial(world);
                }
            }
            Page::Result => {
                if confirm {
                    if self.error.is_some() {
                        self.persist();
                    }
                    if self.error.is_none() {
                        if self.journal.as_ref().unwrap().next_in_life().is_some() {
                            self.advance(false);
                        } else {
                            self.page = Page::Epitaph;
                        }
                    }
                }
            }
            Page::Epitaph => {
                if confirm {
                    if self.journal.as_ref().unwrap().records.len() == catalog::TOTAL {
                        self.page = Page::Complete;
                    } else {
                        self.advance(true);
                    }
                }
            }
            Page::Complete => {
                if confirm {
                    self.advance(true);
                } else if back {
                    self.persist();
                    return true;
                }
            }
            Page::Codex | Page::Atlas => unreachable!(),
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map;

    #[test]
    fn every_event_can_be_played_to_a_recorded_result() {
        let world = map::test_map();
        let mut controls = Controls::new();
        for (id, event) in events().iter().enumerate() {
            for alternative in [false, true] {
                let mut chapter = Chapter::capture(id);
                for _ in 0..2000 {
                    controls.test_buttons(&[]);
                    match chapter.page {
                        Page::Result => break,
                        Page::Story if alternative => controls.test_buttons(&[Button::Down, Button::A]),
                        Page::Warning | Page::Story | Page::Years | Page::Passage | Page::Risk => {
                            controls.test_buttons(&[Button::A])
                        }
                        Page::Route => {
                            let route = chapter.route.as_ref().unwrap();
                            let target = route.targets[route.reached];
                            let dx = map::dx(route.world.pos.0, target.0);
                            let dy = target.1 - route.world.pos.1;
                            controls.test_buttons(&[if dx.abs() > dy.abs() {
                                if dx > 0.0 {
                                    Button::Right
                                } else {
                                    Button::Left
                                }
                            } else if dy > 0.0 {
                                Button::Down
                            } else {
                                Button::Up
                            }]);
                        }
                        Page::Mechanism => {
                            let input = chapter.puzzle.as_ref().unwrap().autopilot().expect("solution input");
                            let button = if input.up {
                                Button::Up
                            } else if input.down {
                                Button::Down
                            } else if input.left {
                                Button::Left
                            } else if input.right {
                                Button::Right
                            } else {
                                Button::A
                            };
                            controls.test_buttons(&[button]);
                        }
                        Page::Pattern => {
                            let p = chapter.pattern.as_ref().unwrap();
                            let target = p.order.iter().position(|&step| step == p.solved).unwrap();
                            controls.test_buttons(&[if !chapter.inspected || p.cursor == target {
                                Button::A
                            } else if p.cursor < target {
                                Button::Right
                            } else {
                                Button::Left
                            }]);
                        }
                        Page::Supply => {
                            let (food, water) = chapter.supply.as_ref().unwrap().requirement(id);
                            controls.test_buttons(&[if food > water { Button::Up } else { Button::Down }, Button::A]);
                        }
                        other => panic!("unexpected page {other:?} for {}", event.title),
                    };
                    chapter.update(1.0 / 60.0, &controls, &world);
                    assert!(chapter.error.is_none(), "{}: {:?}", event.title, chapter.error);
                }
                let expected = if alternative { Outcome::Setback } else { Outcome::Success };
                assert_eq!(
                    chapter.journal.as_ref().unwrap().result,
                    Some(expected),
                    "{} ({id}), alternative {alternative}",
                    event.title
                );
            }
        }
    }

    #[test]
    fn title_opens_china_and_atlas_returns_to_the_same_story() {
        let mut controls = Controls::new();
        let mut app = crate::app::App::new(crate::save::Save::scratch(), map::test_map(), &controls);
        controls.test_buttons(&[Button::A]);
        app.update(0.0, &controls);
        assert_eq!(app.screen, crate::app::Screen::China);
        app.update(0.0, &controls);
        let chapter = app.chapter.as_ref().unwrap();
        let event = chapter.active();
        assert_eq!(events()[event].era, 2);
        controls.test_buttons(&[Button::Y]);
        app.update(0.0, &controls);
        assert_eq!(app.chapter.as_ref().unwrap().page, Page::Atlas);
        controls.test_buttons(&[Button::B]);
        app.update(0.0, &controls);
        let chapter = app.chapter.as_ref().unwrap();
        assert_eq!((chapter.page, chapter.active(), chapter.sel), (Page::Story, event, 0));
    }
}
