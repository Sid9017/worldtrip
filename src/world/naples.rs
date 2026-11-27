//! Era one: the Bay of Naples, AD 79, on its own survey sheet.
//!
//! The sheet (`assets/world/naples.bin`) is drawn by `tools/worldgen
//! --region` at a quarter kilometre a cell, east-west corrected for the
//! bay's latitude, with its north-west corner on cell (`X0`, `Y0`) of the
//! usual grid. `cell` below must match worldgen's projection.
//!
//! A life here begins at one of four birthplaces. Places are real; the
//! courier and the shaft are inventions on the aqueduct's rough course.
//! Vesuvius erupts on the life's own clock; anyone still within reach of
//! the surge dies, and is born again.

use super::map::Map;
use super::sites::Site;
use super::travel;
use crate::text::Text;
use std::cell::OnceCell;
use std::rc::Rc;

pub const NAME: Text = Text::new("那不勒斯湾", "Bay of Naples");
#[allow(dead_code)] // for the epitaph, still to come
pub const YEAR: Text = Text::new("公元 79 年", "AD 79");

// The sheet: shared with the worldgen command in the README.
pub const WEST: f64 = 13.94;
pub const NORTH: f64 = 41.00;
pub const EAST: f64 = 14.66;
pub const SOUTH: f64 = 40.60;
pub const KM: f64 = 0.25;
pub const X0: f64 = 1024.0;
pub const Y0: f64 = 1024.0;
/// Cells inside the sheet's edge kept out of reach, so the fog never shows the cut.
const MARGIN: f32 = 24.0;

pub const COURIER: &str = "nola_courier";
pub const AQUEDUCT: &str = "aqua_augusta";
pub const CRYPTA: &str = "crypta";
pub const PORT: &str = "puteoli";
pub const PISCINA: &str = "piscina";

/// The cell under a longitude and latitude on the sheet.
pub fn cell(lon: f64, lat: f64) -> (f32, f32) {
    let mid = ((NORTH + SOUTH) / 2.0).to_radians();
    let (sx, sy) = (111.32 * mid.cos() / KM, 110.95 / KM);
    ((X0 + (lon - WEST) * sx) as f32, (Y0 + (NORTH - lat) * sy) as f32)
}

/// Where a life can begin.
pub const BIRTHPLACES: [(Text, f64, f64); 4] = [
    (Text::new("诺拉", "Nola"), 14.527, 40.926),
    (Text::new("波佐利", "Puteoli"), 14.123, 40.828),
    (Text::new("米塞努姆", "Misenum"), 14.084, 40.789),
    (Text::new("赫库兰尼姆", "Herculaneum"), 14.349, 40.807),
];

/// The route's places, in the order a life from Nola meets them.
const PLACES: [(&str, f64, f64); 8] = [
    (COURIER, 14.524, 40.928),
    ("aqua_shaft", 14.397, 40.902),
    (AQUEDUCT, 14.263, 40.873),
    ("neapolis", 14.2565, 40.8505),
    (CRYPTA, 14.2163, 40.8336),
    ("solfatara", 14.1392, 40.8275),
    (PORT, 14.120, 40.823),
    (PISCINA, 14.075, 40.7955),
];

thread_local! {
    static SHEET: OnceCell<Rc<Map>> = const { OnceCell::new() };
}

/// The sheet, loaded once, with its walking bounds set.
pub fn map() -> Result<Rc<Map>, String> {
    SHEET.with(|s| {
        if let Some(m) = s.get() {
            return Ok(m.clone());
        }
        let mut m = Map::load(&crate::assets::root().join("assets/world/naples.bin"))?;
        let (x0, y0) = cell(WEST, NORTH);
        let (x1, y1) = cell(EAST, SOUTH);
        m.bounds = Some((x0 + MARGIN, y0 + MARGIN, x1 - MARGIN, y1 - MARGIN));
        let m = Rc::new(m);
        let _ = s.set(m.clone());
        Ok(m)
    })
}

/// The nearest cell centre at most 8 cells away where the traveller can stand.
fn ashore(map: &Map, (x, y): (f32, f32)) -> (f32, f32) {
    let (cx, cy) = (x.floor() as i32, y.floor() as i32);
    let mut best = None;
    for dy in -8..=8 {
        for dx in -8..=8 {
            let p = ((cx + dx) as f32 + 0.5, (cy + dy) as f32 + 0.5);
            let d = (dx * dx + dy * dy) as f32;
            if travel::clear(map, p.0, p.1) && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, p));
            }
        }
    }
    best.map_or((x, y), |(_, p)| p)
}

pub fn birth(map: &Map, i: usize) -> (f32, f32) {
    let (_, lon, lat) = BIRTHPLACES[i % BIRTHPLACES.len()];
    ashore(map, cell(lon, lat))
}

pub fn sites(map: &Map) -> Vec<Site> {
    PLACES
        .iter()
        .map(|&(key, lon, lat)| {
            let (x, y) = ashore(map, cell(lon, lat));
            Site { key, x: x.floor() as i32, y: y.floor() as i32, done: false }
        })
        .collect()
}

// ---- The life and Vesuvius ------------------------------------------------

/// Seconds walked in this life before the mountain wakes, the warning before
/// it, how long the surge takes to reach its full reach, and that reach.
pub const ERUPT_AT: f32 = 420.0;
pub const WARNING: f32 = 45.0;
pub const SURGE_GROW: f32 = 90.0;
pub const SURGE_KM: f32 = 12.0;
/// When the danger is over for those still alive.
pub const CALM_AT: f32 = ERUPT_AT + SURGE_GROW + 20.0;

pub fn vesuvius() -> (f32, f32) {
    cell(14.426, 40.821)
}

/// How far the surge has run from the crater, in cells, at a moment of the life.
pub fn surge(clock: f32) -> f32 {
    let t = ((clock - ERUPT_AT) / SURGE_GROW).clamp(0.0, 1.0);
    // Fast at first, slowing as it spreads.
    (1.0 - (1.0 - t) * (1.0 - t)) * SURGE_KM / KM as f32
}

/// A life in this era: where it began, its clock, and how the trip went.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct TripLog {
    /// Active seconds exploring, working the puzzle, and making the return trip.
    pub seconds: [f32; 3],
    pub returned: bool,
    /// Seconds walked on the sheet in this life: Vesuvius keeps this time.
    pub clock: f32,
    pub born: u8,
    pub dead: bool,
}

/// How a life ended.
pub const SURGE_DEATH: Text = Text::new("火山碎屑流", "The pyroclastic surge");

// ---- Achievements -----------------------------------------------------------

pub const ACHIEVEMENTS: [(&str, Text); 6] = [
    ("aqua", Text::new("水道贯通", "Water flows")),
    ("crypta", Text::new("穿过黑暗", "Through the dark")),
    ("puteoli", Text::new("抵达波佐利", "Puteoli reached")),
    ("piscina", Text::new("水道尽头", "Where the aqueduct ends")),
    ("escape", Text::new("逃离火山", "Out of the fire")),
    ("rebirth", Text::new("轮回", "Born again")),
];

pub fn achievement(key: &str) -> Option<Text> {
    ACHIEVEMENTS.iter().find(|a| a.0 == key).map(|a| a.1)
}

/// The achievement a finished site brings, if any.
pub fn site_achievement(site: &str) -> Option<&'static str> {
    match site {
        AQUEDUCT => Some("aqua"),
        CRYPTA => Some("crypta"),
        PORT => Some("puteoli"),
        PISCINA => Some("piscina"),
        _ => None,
    }
}

/// The line under the map: what to do next, or what is coming.
pub fn field_note(w: &super::World) -> Option<Text> {
    let log = w.trip?;
    let done = |k: &str| w.site_index(k).is_some_and(|i| w.sites[i].done);
    Some(if (ERUPT_AT..CALM_AT).contains(&log.clock) {
        Text::new("火山碎屑流冲下山坡 · 远离维苏威！", "The surge is coming down · get away from Vesuvius!")
    } else if (ERUPT_AT - WARNING..ERUPT_AT).contains(&log.clock) {
        Text::new("大地在颤动，维苏威冒出松树状的烟柱", "The ground shakes; a pine-shaped cloud rises over Vesuvius")
    } else if log.returned {
        Text::new("那不勒斯湾游历完成", "Bay of Naples survey complete")
    } else if !done(AQUEDUCT) {
        Text::new("红桥的水道断了 · 去修通它", "The aqueduct has failed at Ponti Rossi · repair it")
    } else if !w.vehicles.contains("horse") {
        Text::new("水道已通 · 去工坊召马", "Water flows. Summon a horse in the Workshop")
    } else if !done(PORT) {
        Text::new("穿过山下的古隧道，去波佐利港", "Take the old tunnel under the hill to Puteoli")
    } else if !done(PISCINA) {
        Text::new("顺水道走到米塞努姆的尽头", "Follow the aqueduct to its end at Misenum")
    } else {
        Text::new("从地图传送回波佐利港", "Return to Puteoli from the Atlas")
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::world::map;
    use std::collections::{BinaryHeap, HashMap};

    /// Shortest walking path between two points, in cells (8-connected,
    /// diagonals only where both sides are clear). Cell centres, start first.
    pub fn path(map: &Map, from: (f32, f32), to: (f32, f32)) -> Option<Vec<(i32, i32)>> {
        let cellof = |p: (f32, f32)| (p.0.floor() as i32, p.1.floor() as i32);
        let ok = |(x, y): (i32, i32)| travel::clear(map, x as f32 + 0.5, y as f32 + 0.5);
        let (start, goal) = (cellof(from), cellof(to));
        let mut cost: HashMap<(i32, i32), u32> = HashMap::from([(start, 0)]);
        let mut prev: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
        let mut heap = BinaryHeap::from([(std::cmp::Reverse(0u32), start)]);
        while let Some((std::cmp::Reverse(c), p)) = heap.pop() {
            if p == goal {
                let mut out = vec![p];
                let mut at = p;
                while let Some(&q) = prev.get(&at) {
                    out.push(q);
                    at = q;
                }
                out.reverse();
                return Some(out);
            }
            if c > cost[&p] {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let n = (p.0 + dx, p.1 + dy);
                if !ok(n) || (dx != 0 && dy != 0 && !(ok((p.0 + dx, p.1)) && ok((p.0, p.1 + dy)))) {
                    continue;
                }
                let nc = c + if dx != 0 && dy != 0 { 14 } else { 10 };
                if cost.get(&n).is_none_or(|&o| nc < o) {
                    cost.insert(n, nc);
                    prev.insert(n, p);
                    heap.push((std::cmp::Reverse(nc), n));
                }
            }
        }
        None
    }

    /// Length of a path in cells.
    pub fn length(p: &[(i32, i32)]) -> f32 {
        p.windows(2).map(|w| (((w[1].0 - w[0].0).pow(2) + (w[1].1 - w[0].1).pow(2)) as f32).sqrt()).sum()
    }

    #[test]
    fn the_sheet_is_real_ground_where_the_places_are() {
        let m = map().unwrap();
        for (i, (name, lon, lat)) in BIRTHPLACES.iter().enumerate() {
            let b = birth(&m, i);
            assert!(travel::clear(&m, b.0, b.1), "{} is not on dry ground", name.en);
            assert!(map::dist(b, cell(*lon, *lat)) < 4.0, "{} moved too far ashore", name.en);
        }
        // Nola is far inland; the middle of the bay is sea.
        let (x, y) = cell(14.53, 40.93);
        assert!(travel::clear(&m, x, y));
        let (x, y) = cell(14.25, 40.75);
        assert!(!travel::clear(&m, x, y));
        for s in sites(&m) {
            assert!(travel::clear(&m, s.pos().0, s.pos().1), "{} is not on dry ground", s.key);
        }
    }

    /// Density rule: walking the route for the first time, from any place
    /// to the next one, is never more than 90 cells (three screens' short
    /// side), and every birthplace has a place within the same distance.
    #[test]
    fn no_gap_on_the_route_is_longer_than_three_screens() {
        let m = map().unwrap();
        let places = sites(&m);
        let mut legs = Vec::new();
        let mut at = birth(&m, 0);
        for s in &places {
            let p = path(&m, at, s.pos()).unwrap_or_else(|| panic!("no path to {}", s.key));
            legs.push((s.key, length(&p)));
            at = s.pos();
        }
        println!("legs from Nola, in cells: {legs:?}");
        for (key, len) in &legs {
            assert!(*len <= 90.0, "the walk to {key} is {len:.0} cells");
        }
        for (i, (name, _, _)) in BIRTHPLACES.iter().enumerate() {
            let b = birth(&m, i);
            let nearest =
                places.iter().filter_map(|s| path(&m, b, s.pos()).map(|p| length(&p))).fold(f32::INFINITY, f32::min);
            assert!(nearest <= 90.0, "{} is {nearest:.0} cells from any place", name.en);
        }
    }

    #[test]
    fn the_surge_reaches_herculaneum_but_not_nola_or_naples() {
        let m = map().unwrap();
        let reach = surge(CALM_AT);
        let v = vesuvius();
        assert!(map::dist(v, birth(&m, 3)) < reach, "Herculaneum was buried");
        assert!(map::dist(v, birth(&m, 0)) > reach, "Nola survived");
        let s = sites(&m);
        let naples = s.iter().find(|s| s.key == "neapolis").unwrap();
        assert!(map::dist(v, naples.pos()) > reach, "Neapolis survived");
        assert_eq!(surge(ERUPT_AT - 1.0), 0.0);
    }
}
