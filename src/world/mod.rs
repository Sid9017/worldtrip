//! A journey across the world: where the traveller is, what they have seen,
//! carry and own, and the sites around them. No drawing here, so tests can
//! play it.

pub mod click_walk;
pub mod fog;
pub mod map;
pub mod naples;
pub mod sites;
pub mod tracks;
pub mod travel;

use crate::data::{self, SiteKind};
use crate::ink::{Cam, Spread};
use crate::save::Journey;
use fog::Fog;
use map::Map;
use sites::Site;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How far around the traveller the fog lifts, in cells.
pub const SIGHT: f32 = 7.0;

/// Things that happened in a frame, for sound and decoration.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Lit(usize),
    Teleported,
    Crafted(&'static str),
    /// An achievement key earned (see `naples::ACHIEVEMENTS`).
    Achieved(&'static str),
    /// The ground starts shaking: the eruption is near.
    Tremor,
    /// Vesuvius erupts.
    Erupted,
    /// This life is over.
    Died,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CraftError {
    Unknown,
    Owned,
    Short,
}

pub struct World {
    pub map: Rc<Map>,
    pub seed: u64,
    pub fog: Fog,
    pub spread: Spread,
    pub pos: (f32, f32),
    /// -1 facing west, 1 east.
    pub face: f32,
    /// Seconds spent moving, for the walk cycle.
    pub walk: f32,
    pub moving: bool,
    pub cam: Cam,
    pub sites: Vec<Site>,
    pub materials: BTreeMap<String, u32>,
    pub vehicles: BTreeSet<String>,
    pub riding: Option<String>,
    pub events: Vec<Event>,
    pub tracks: tracks::Tracks,
    pub trip: Option<naples::TripLog>,
}

impl World {
    /// A new journey: a random spawn on land and its sites.
    pub fn new_journey(map: Rc<Map>, seed: u64) -> World {
        let pos = travel::random_spawn(&map, seed);
        let sites = sites::place(&map, pos, seed);
        Self::start(map, seed, pos, sites)
    }

    /// A life in AD 79 on the Bay of Naples sheet, born at a birthplace.
    pub fn bay_of_naples(map: Rc<Map>, born: usize) -> World {
        let (pos, sites) = (naples::birth(&map, born), naples::sites(&map));
        let mut w = Self::start(map, 79, pos, sites);
        w.trip = Some(naples::TripLog { born: (born % naples::BIRTHPLACES.len()) as u8, ..Default::default() });
        w
    }

    /// Runs this life's clock: the warning, the eruption, the surge.
    fn live(&mut self, dt: f32) {
        let pos = self.pos;
        let Some(log) = &mut self.trip else { return };
        if log.dead {
            return;
        }
        let (before, now) = (log.clock, log.clock + dt);
        log.clock = now;
        let crossed = |t: f32| before < t && now >= t;
        if crossed(naples::ERUPT_AT - naples::WARNING) {
            self.events.push(Event::Tremor);
        }
        if crossed(naples::ERUPT_AT) {
            self.events.push(Event::Erupted);
        }
        if map::dist(pos, naples::vesuvius()) < naples::surge(now) {
            log.dead = true;
            self.events.push(Event::Died);
        } else if crossed(naples::CALM_AT) {
            self.events.push(Event::Achieved("escape"));
        }
    }

    fn start(map: Rc<Map>, seed: u64, pos: (f32, f32), sites: Vec<Site>) -> World {
        let mut w = World {
            map,
            seed,
            fog: Fog::new(),
            spread: Spread::default(),
            pos,
            trip: None,
            face: 1.0,
            walk: 0.0,
            moving: false,
            cam: Cam { x: pos.0, y: pos.1 },
            sites,
            materials: BTreeMap::new(),
            vehicles: BTreeSet::new(),
            riding: None,
            events: Vec::new(),
            tracks: Default::default(),
        };
        w.reveal();
        w
    }

    /// A saved journey.
    pub fn resume(map: Rc<Map>, j: &Journey, fog: Fog) -> World {
        let d = data::get();
        let sites = j
            .sites
            .iter()
            .filter_map(|(k, x, y, done)| d.site(k).map(|def| Site { key: def.key, x: *x, y: *y, done: *done }))
            .collect();
        let mut w = World {
            map,
            seed: j.seed,
            fog,
            spread: Spread::default(),
            pos: j.pos,
            trip: j.trip,
            face: 1.0,
            walk: 0.0,
            moving: false,
            cam: Cam { x: j.pos.0, y: j.pos.1 },
            sites,
            materials: j.materials.clone(),
            vehicles: j.vehicles.clone(),
            riding: j.riding.clone().filter(|r| j.vehicles.contains(r)),
            events: Vec::new(),
            tracks: Default::default(),
        };
        w.reveal();
        w
    }

    pub fn journey(&self) -> Journey {
        Journey {
            seed: self.seed,
            trip: self.trip,
            pos: self.pos,
            materials: self.materials.clone(),
            vehicles: self.vehicles.clone(),
            riding: self.riding.clone(),
            sites: self.sites.iter().map(|s| (s.key.to_string(), s.x, s.y, s.done)).collect(),
        }
    }

    /// Record exploration immediately; only newly seen cells take part in the ink animation.
    fn reveal(&mut self) {
        let new = self.fog.reveal_disc(self.pos.0, self.pos.1, SIGHT);
        self.spread.add(&new);
    }

    /// How many times faster than walking the traveller goes now.
    pub fn speed_mul(&self) -> f32 {
        self.riding.as_deref().and_then(|r| data::get().recipe(r)).map_or(1.0, |r| r.speed)
    }

    /// One frame: walks along `dir` (at most 1 long), lifts the fog and moves the camera.
    pub fn update(&mut self, dt: f32, dir: (f32, f32)) {
        let before = self.pos;
        self.pos = travel::step(&self.map, self.pos, dir, self.speed_mul(), dt);
        let moved = map::dist(before, self.pos);
        self.moving = moved > 1e-4;
        if self.moving {
            self.walk += dt * (moved / dt / travel::WALK).clamp(0.4, 1.0);
            if dir.0.abs() > 0.2 {
                self.face = dir.0.signum();
            }
        }
        let kind =
            self.riding.as_deref().and_then(|r| data::get().recipe(r)).map_or(tracks::TrackKind::Foot, |r| r.track);
        self.tracks.update(dt, before, self.pos, kind);
        if self.moving || !self.fog.get(self.pos.0.floor() as i32, self.pos.1.floor() as i32) {
            self.reveal();
        }
        self.spread.update(dt);
        self.live(dt);
        let k = 1.0 - (-dt * 6.0).exp();
        self.cam.x = map::wrap_x(self.cam.x + map::dx(self.cam.x, self.pos.0) * k);
        self.cam.y += (self.pos.1 - self.cam.y) * k;
    }

    /// The site within reach, nearest first.
    pub fn near_site(&self) -> Option<usize> {
        self.sites
            .iter()
            .enumerate()
            .map(|(i, s)| (i, map::dist(self.pos, s.pos())))
            .filter(|(_, d)| *d <= sites::REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Lights a waystone. False when it is not one or is lit already.
    pub fn light(&mut self, i: usize) -> bool {
        let Some(s) = self.sites.get_mut(i) else { return false };
        if s.kind() != SiteKind::Teleport || s.done {
            return false;
        }
        s.done = true;
        let key = s.key;
        self.events.push(Event::Lit(i));
        self.achieve(key);
        true
    }

    /// Travels to a lit waystone and lifts the fog there.
    pub fn teleport(&mut self, i: usize) -> bool {
        let Some(s) = self.sites.get(i) else { return false };
        if s.kind() != SiteKind::Teleport || !s.done {
            return false;
        }
        let (x, y) = s.pos();
        // Stand beside the stone, not on it.
        self.pos = [(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0), (0.0, 0.0)]
            .iter()
            .map(|(dx, dy)| (map::wrap_x(x + dx), y + dy))
            .find(|&(px, py)| travel::clear(&self.map, px, py))
            .unwrap_or((x, y));
        self.cam = Cam { x: self.pos.0, y: self.pos.1 };
        self.tracks.clear();
        self.reveal();
        if self.sites[i].key == naples::PORT && self.vehicles.contains("horse") {
            if let Some(log) = &mut self.trip {
                log.returned = true;
            }
        }
        self.events.push(Event::Teleported);
        true
    }

    /// The achievement a chapter site brings, once it is done.
    fn achieve(&mut self, site: &str) {
        if self.trip.is_some() {
            if let Some(a) = naples::site_achievement(site) {
                self.events.push(Event::Achieved(a));
            }
        }
    }

    /// Marks a puzzle solved, or a lore site read, and hands over its rewards, once.
    pub fn solve(&mut self, i: usize) -> Vec<(&'static str, u32)> {
        let Some(s) = self.sites.get_mut(i) else { return Vec::new() };
        if s.kind() == SiteKind::Teleport || s.done {
            return Vec::new();
        }
        s.done = true;
        let key = s.key;
        let rewards = s.def().rewards.clone();
        self.achieve(key);
        for &(k, n) in &rewards {
            *self.materials.entry(k.to_string()).or_default() += n;
        }
        rewards
    }

    pub fn has(&self, material: &str) -> u32 {
        self.materials.get(material).copied().unwrap_or(0)
    }

    pub fn can_craft(&self, key: &str) -> Result<(), CraftError> {
        let r = data::get().recipe(key).ok_or(CraftError::Unknown)?;
        if self.vehicles.contains(key) {
            return Err(CraftError::Owned);
        }
        if r.cost.iter().any(|&(m, n)| self.has(m) < n) {
            return Err(CraftError::Short);
        }
        Ok(())
    }

    /// Makes a recipe from materials. A vehicle is mounted at once.
    pub fn craft(&mut self, key: &str) -> Result<(), CraftError> {
        self.can_craft(key)?;
        let r = data::get().recipe(key).ok_or(CraftError::Unknown)?;
        for &(m, n) in &r.cost {
            let have = self.materials.entry(m.to_string()).or_default();
            *have -= n;
            if *have == 0 {
                self.materials.remove(m);
            }
        }
        if r.kind == "vehicle" {
            self.vehicles.insert(r.key.to_string());
            self.riding = Some(r.key.to_string());
        }
        self.events.push(Event::Crafted(r.key));
        Ok(())
    }

    /// Mounts the first vehicle owned, or dismounts. False with none to ride.
    pub fn toggle_ride(&mut self) -> bool {
        if self.riding.take().is_some() {
            return true;
        }
        self.riding = self.vehicles.iter().next().cloned();
        self.riding.is_some()
    }

    pub fn site_index(&self, key: &str) -> Option<usize> {
        self.sites.iter().position(|s| s.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzle;
    use map::test_map;

    #[test]
    fn a_journey_has_its_sites_on_land() {
        for seed in [1u64, 2, 3, 99] {
            let w = World::new_journey(test_map(), seed);
            assert_eq!(w.sites.len(), data::get().sites.iter().filter(|s| s.max > 0).count(), "seed {seed}");
            for s in &w.sites {
                let (x, y) = s.pos();
                assert!(travel::clear(&w.map, x, y), "seed {seed}: {} in the water", s.key);
                assert!(map::dist(w.pos, s.pos()) < 40.0);
            }
            assert!(w.fog.get(w.pos.0 as i32, w.pos.1 as i32), "the spawn is revealed");
        }
    }

    #[test]
    fn solving_grants_and_recipes_deduct() {
        let mut w = World::new_journey(test_map(), 5);
        assert_eq!(w.craft("horse"), Err(CraftError::Short));
        let i = w.site_index("sunstone").unwrap();
        let mut p = puzzle::for_site("sunstone", w.seed).unwrap();
        while let Some(input) = p.autopilot() {
            p.update(1.0 / 60.0, input);
        }
        assert!(p.solved());
        let got = w.solve(i);
        assert!(!got.is_empty());
        assert!(w.solve(i).is_empty(), "rewards come once");
        let (jade, gold) = (w.has("jade"), w.has("gold"));
        let speed = w.speed_mul();
        w.craft("horse").unwrap();
        let cost = &data::get().recipe("horse").unwrap().cost;
        let need = |m: &str| cost.iter().find(|c| c.0 == m).map_or(0, |c| c.1);
        assert_eq!((w.has("jade"), w.has("gold")), (jade - need("jade"), gold - need("gold")));
        assert_eq!(w.riding.as_deref(), Some("horse"));
        assert_eq!(w.speed_mul(), speed * 2.5);
        assert_eq!(w.craft("horse"), Err(CraftError::Owned));
        assert!(w.toggle_ride() && w.riding.is_none() && w.toggle_ride() && w.riding.is_some());
    }

    #[test]
    fn waystones_light_then_teleport() {
        let mut w = World::new_journey(test_map(), 11);
        let i = w.site_index("waystone").unwrap();
        assert!(!w.teleport(i), "an unlit waystone goes nowhere");
        assert!(w.light(i) && !w.light(i));
        // Walk off somewhere, then travel back.
        let start = w.pos;
        w.pos = w.sites[w.site_index("sunstone").unwrap()].pos();
        assert!(w.teleport(i));
        let d = map::dist(w.pos, w.sites[i].pos());
        assert!(d <= 1.01 && travel::clear(&w.map, w.pos.0, w.pos.1), "beside the stone: {d}");
        assert!(w.fog.get(w.pos.0 as i32, w.pos.1 as i32));
        assert!(w.events.contains(&Event::Teleported));
        let _ = start;
    }

    #[test]
    fn ink_walk_crosses_a_chunk_then_settles_and_retraces_without_replay() {
        let m = test_map();
        let mut w = World::new_journey(m.clone(), 18);
        let start_chunk = w.pos.0 as i32 / map::CHUNK;
        let dt = 1.0 / 60.0;
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        for _ in 0..240 {
            w.update(dt, (1.0, 0.0));
        }
        assert!(w.spread.active());
        assert_eq!(w.pos.0 as i32 / map::CHUNK, start_chunk);
        for _ in 0..180 {
            w.update(dt, (diagonal, diagonal));
        }
        assert_ne!(w.pos.0 as i32 / map::CHUNK, start_chunk);
        for _ in 0..180 {
            w.update(dt, (0.0, 0.0));
        }
        assert!(!w.spread.active());
        let explored = w.fog.count;
        let mut w = World::resume(m, &w.journey(), Fog::decode(&w.fog.encode()).unwrap());
        assert!(!w.spread.active());
        for _ in 0..90 {
            w.update(dt, (-diagonal, -diagonal));
        }
        assert_eq!(w.fog.count, explored);
        assert!(!w.spread.active());
    }

    #[test]
    fn walking_reveals() {
        let mut w = World::new_journey(test_map(), 3);
        let before = w.fog.count;
        for _ in 0..240 {
            w.update(1.0 / 60.0, (1.0, 0.3));
        }
        assert!(w.fog.count >= before, "the fog never comes back");
        assert!(travel::clear(&w.map, w.pos.0, w.pos.1));
    }
}
