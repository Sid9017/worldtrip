//! Getting about: walking with terrain speed limits and coastline collision,
//! choosing a spawn on land, and finding the land reachable from a place.

use super::map::{self, Map};
use crate::data;
use std::collections::{HashMap, VecDeque};

/// Walking speed in cells per second, on open grassland at full stick.
pub const WALK: f32 = 2.5;
/// The traveller's footprint, in cells.
pub const RADIUS: f32 = 0.28;

/// The share of walking speed the terrain at a point allows (0 blocks).
pub fn terrain_speed(map: &Map, x: f32, y: f32) -> f32 {
    data::get().terrain(map.at_f(x, y)).speed
}

/// Whether the traveller's footprint fits at a point.
pub fn clear(map: &Map, x: f32, y: f32) -> bool {
    if map.bounds.is_some_and(|(x0, y0, x1, y1)| !(x0..x1).contains(&x) || !(y0..y1).contains(&y)) {
        return false;
    }
    [(0.0, 0.0), (-RADIUS, 0.0), (RADIUS, 0.0), (0.0, -RADIUS), (0.0, RADIUS)]
        .iter()
        .all(|(dx, dy)| terrain_speed(map, x + dx, y + dy) > 0.0)
}

/// One frame of movement from `pos` along `dir` (at most 1 long), at
/// `mul` times walking speed. Sliding along coasts: each axis moves on its
/// own when the other is blocked. The result wraps east-west.
pub fn step(map: &Map, pos: (f32, f32), dir: (f32, f32), mul: f32, dt: f32) -> (f32, f32) {
    let len = dir.0.hypot(dir.1);
    if len < 1e-4 {
        return pos;
    }
    let dir = if len > 1.0 { (dir.0 / len, dir.1 / len) } else { dir };
    let (mut x, mut y) = pos;
    let total = WALK * mul * terrain_speed(map, x, y) * dt;
    // Short substeps, so nothing narrow is jumped over.
    let n = (total / 0.2).ceil().max(1.0) as i32;
    let d = total / n as f32;
    for _ in 0..n {
        let nx = x + dir.0 * d;
        if clear(map, nx, y) {
            x = nx;
        }
        let ny = y + dir.1 * d;
        if clear(map, x, ny) {
            y = ny;
        }
    }
    (map::wrap_x(x), y)
}

/// A small pseudo-random generator for journeys (PCG-style).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let x = self.0;
        (x ^ (x >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB) >> 11
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

/// Land cells reachable on foot from `start` within `max` steps (4-connected),
/// with their step counts.
pub fn reachable(map: &Map, start: (i32, i32), max: u32) -> Vec<((i32, i32), u32)> {
    let walk = |x: i32, y: i32| data::get().terrain(map.at(x, y)).speed > 0.0;
    if !walk(start.0, start.1) {
        return Vec::new();
    }
    let mut seen: HashMap<(i32, i32), u32> = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y)) = queue.pop_front() {
        let d = seen[&(x, y)];
        if d >= max {
            continue;
        }
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            let nx = nx.rem_euclid(map::W);
            if !seen.contains_key(&(nx, ny)) && walk(nx, ny) {
                seen.insert((nx, ny), d + 1);
                queue.push_back((nx, ny));
            }
        }
    }
    seen.into_iter().collect()
}

/// Whether a cell makes a good place to stand: land (not a river or ice)
/// with land all around.
fn good_ground(map: &Map, x: i32, y: i32, r: i32) -> bool {
    let d = data::get();
    let g = map.at(x, y);
    if g == map::RIVER || g == map::ICE || d.terrain(g).speed < 0.7 {
        return false;
    }
    (-r..=r).all(|dy| (-r..=r).all(|dx| d.terrain(map.at(x + dx, y + dy)).speed > 0.0))
}

/// A random place on land to begin a journey: away from the poles, with
/// room around it to walk to the first sites.
pub fn random_spawn(map: &Map, seed: u64) -> (f32, f32) {
    let mut rng = Rng(seed ^ 0xA076_1D64_78BD_642F);
    let (_, top) = map::cell_of(0.0, 66.0);
    let (_, bottom) = map::cell_of(0.0, -50.0);
    for _ in 0..200_000 {
        let x = rng.below(map::W as u64) as i32;
        let y = top as i32 + rng.below((bottom - top) as u64) as i32;
        // The overview rules out the sea quickly.
        if map.overview_at(x, y) == map::OCEAN || !good_ground(map, x, y, 2) {
            continue;
        }
        if reachable(map, (x, y), 30).len() >= 900 {
            return (x as f32 + 0.5, y as f32 + 0.5);
        }
    }
    // Paris, which is certainly land.
    map::cell_of(2.35, 48.86)
}

/// A place for a site `min..=max` steps from `from` on foot, on good ground
/// and at least `apart` cells from each of `taken`.
pub fn site_spot(
    map: &Map,
    from: (f32, f32),
    min: u32,
    max: u32,
    apart: f32,
    taken: &[(f32, f32)],
    rng: &mut Rng,
) -> Option<(i32, i32)> {
    let start = (from.0.floor() as i32, from.1.floor() as i32);
    let mut cells = reachable(map, start, max);
    cells.sort_unstable();
    let fits = |c: &((i32, i32), u32), lo: u32| {
        let p = (c.0 .0 as f32 + 0.5, c.0 .1 as f32 + 0.5);
        c.1 >= lo && good_ground(map, c.0 .0, c.0 .1, 1) && taken.iter().all(|&t| map::dist(p, t) >= apart)
    };
    let mut good: Vec<(i32, i32)> = cells.iter().filter(|c| fits(c, min)).map(|c| c.0).collect();
    if good.is_empty() {
        good = cells.iter().filter(|c| fits(c, 1)).map(|c| c.0).collect();
    }
    (!good.is_empty()).then(|| good[rng.below(good.len() as u64) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::test_map;

    #[test]
    fn spawn_is_always_on_land() {
        let m = test_map();
        for seed in 0..40u64 {
            let (x, y) = random_spawn(&m, seed);
            let g = m.at_f(x, y);
            assert!(g != map::OCEAN && g != map::LAKE, "seed {seed}: spawned on {g} at {x},{y}");
            assert!(clear(&m, x, y), "seed {seed}: the footprint fits");
        }
    }

    #[test]
    fn walking_stops_at_the_coast() {
        let m = test_map();
        // From Brittany walking west into the Atlantic.
        let mut p = map::cell_of(-3.0, 48.2);
        assert!(clear(&m, p.0, p.1));
        for _ in 0..60 * 120 {
            p = step(&m, p, (-1.0, 0.0), 1.0, 1.0 / 60.0);
        }
        assert!(clear(&m, p.0, p.1), "never stands in the sea");
        let (lon, _) = map::lonlat_of(p.0, p.1);
        assert!(lon > -5.5, "stopped at the coast, not at {lon}");
        assert!(!clear(&m, p.0 - 0.1, p.1), "and it is the water that stops it");
    }

    #[test]
    fn terrain_limits_speed() {
        let m = test_map();
        let p = random_spawn(&m, 7);
        let q = step(&m, p, (1.0, 0.0), 1.0, 0.1);
        let moved = map::dx(p.0, q.0);
        assert!(moved <= WALK * 0.1 + 1e-4, "never faster than walking: {moved}");
        let fast = step(&m, p, (1.0, 0.0), 2.5, 0.1);
        assert!(map::dx(p.0, fast.0) > moved || moved == 0.0, "a horse goes further");
    }
}
