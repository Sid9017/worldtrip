use super::catalog::{Event, Trial};
use super::journal::Journal;
use crate::ink::Cam;
use crate::world::{map, travel, World};
use std::rc::Rc;

// WEST, EAST, SOUTH, NORTH, as passed to worldgen --region.
const BOUNDS: [[f64; 4]; 5] = [
    [107.9, 110.5, 33.85, 34.95],
    [93.3, 99.1, 38.65, 41.0],
    [118.35, 119.7, 31.5, 32.65],
    [114.65, 117.1, 39.5, 41.1],
    [98.7, 100.8, 24.9, 27.5],
];
const KEYS: [&str; 5] = ["gz", "hx", "cj", "bj", "dl"];
const NAMES: [&str; 5] = ["关中", "河西", "长江下游", "北京与长城", "大理与洱海"];

pub(super) fn sheet_id(event: &Event) -> usize {
    KEYS.iter().position(|&key| key == event.map).unwrap_or(KEYS.len())
}

pub(super) fn sheet_name(event: &Event) -> &'static str {
    match event.map {
        "exit" => "图册出口",
        "card" => "纪事",
        _ => NAMES.get(sheet_id(event)).copied().unwrap_or("世界图册"),
    }
}

pub(super) fn bounds(sheet: usize) -> (f32, f32, f32, f32) {
    BOUNDS.get(sheet).map_or((0.0, 0.0, map::W as f32, map::H as f32), |&[west, east, south, north]| {
        let scale = 111.32 * ((north + south) / 2.0).to_radians().cos() / 0.5;
        (1024.0, 1024.0, 1024.0 + ((east - west) * scale) as f32, 1024.0 + ((north - south) * 110.95 / 0.5) as f32)
    })
}

pub(super) fn name(sheet: usize) -> &'static str {
    NAMES.get(sheet).copied().unwrap_or("世界图册")
}

pub(super) fn load_sheet(sheet: usize, world: &Rc<map::Map>) -> Result<Rc<map::Map>, String> {
    let Some(key) = KEYS.get(sheet) else {
        return Ok(world.clone());
    };
    map::Map::load(&crate::assets::root().join(format!("assets/world/china/{key}.bin"))).map(Rc::new)
}

pub(super) fn project(event: &Event, sheet: usize) -> (f32, f32) {
    let Some(&[west, east, south, north]) = BOUNDS.get(sheet) else {
        return map::cell_of(event.lon as f32, event.lat as f32);
    };
    let lon = event.lon.clamp(west + 0.02, east - 0.02);
    let lat = event.lat.clamp(south + 0.02, north - 0.02);
    let east_scale = 111.32 * ((north + south) / 2.0).to_radians().cos() / 0.5;
    (1024.0 + ((lon - west) * east_scale) as f32, 1024.0 + ((north - lat) * 110.95 / 0.5) as f32)
}

type Point = (f32, f32);

pub(super) struct Route {
    pub world: World,
    pub sheet: usize,
    pub targets: Vec<Point>,
    pub reached: usize,
    pub time_left: Option<f32>,
    pub trial: Trial,
    traced: Vec<(i32, i32)>,
    clicks: crate::world::click_walk::ClickWalk,
}

impl Route {
    pub fn new(
        event: &Event,
        trial: Trial,
        seed: usize,
        alternative: bool,
        terrain: Rc<map::Map>,
    ) -> Result<Self, String> {
        let sheet = sheet_id(event);
        let centre = project(event, sheet);
        let count = if matches!(trial, Trial::Explore | Trial::Delivery) { 2 } else { 1 };
        let (start, targets) =
            route_points(&terrain, centre, seed, alternative, count).ok_or("no walkable route near the event")?;
        let world = World::start(terrain, seed as u64, start, Vec::new());
        Ok(Self {
            world,
            sheet,
            targets,
            reached: 0,
            trial,
            traced: vec![(start.0.floor() as i32, start.1.floor() as i32)],
            time_left: (trial == Trial::Escape).then_some(if alternative { 16.0 } else { 24.0 }),
            clicks: Default::default(),
        })
    }

    pub fn update(&mut self, dt: f32, mut direction: (f32, f32), click: Option<(f32, f32)>) {
        if direction != (0.0, 0.0) {
            self.clicks.clear();
        } else {
            if let Some((x, y)) = click {
                let Cam { x: cx, y: cy } = self.world.cam;
                let point = (cx + (x - 320.0) / map::CELL_PX, cy + (y - 240.0) / map::CELL_PX);
                self.clicks.select(&self.world.map, self.world.pos, point);
            }
            let pos = self.world.pos;
            direction =
                self.clicks.steer(pos, dt * travel::WALK * travel::terrain_speed(&self.world.map, pos.0, pos.1));
        }
        self.world.update(dt, direction);
        let (x, y) = self.world.pos;
        let point = (x.floor() as i32, y.floor() as i32);
        if self.traced.last().copied() != Some(point) && !self.traced.contains(&point) {
            self.traced.push(point);
        }
        if let Some(target) = self.targets.get(self.reached) {
            if map::dist(self.world.pos, *target) < 1.05 {
                self.reached += 1;
            }
        }
        if let Some(left) = &mut self.time_left {
            *left = (*left - dt).max(0.0);
        }
    }

    pub fn record(&self, journal: &mut Journal) {
        journal.traces.extend(self.traced.iter().map(|&(x, y)| (self.sheet, x, y)));
    }
}

// Find a contiguous stretch of dry ground close to the named place. Each leg
// stays within sight from its previous marker and never requires wading.
fn route_points(
    terrain: &map::Map,
    centre: Point,
    seed: usize,
    alternative: bool,
    count: usize,
) -> Option<(Point, Vec<Point>)> {
    let dry = |x: f32, y: f32| terrain.at_f(x, y) != map::RIVER && travel::clear(terrain, x, y);
    let directions = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    let origin = (centre.0.floor() + 0.5, centre.1.floor() + 0.5);
    for radius in 0_i32..=48 {
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                if dx.abs().max(dy.abs()) != radius {
                    continue;
                }
                let start = (map::wrap_x(origin.0 + dx as f32), origin.1 + dy as f32);
                if !dry(start.0, start.1) {
                    continue;
                }
                for d in 0..directions.len() {
                    let (vx, vy) = directions[(seed + d + usize::from(alternative) * 2) % directions.len()];
                    let reach = |step: usize| (map::wrap_x(start.0 + vx * step as f32), start.1 + vy * step as f32);
                    if (1..=count * 6).all(|step| {
                        let (x, y) = reach(step);
                        dry(x, y)
                    }) {
                        return Some((start, (1..=count).map(|p| reach(p * 6)).collect()));
                    }
                }
            }
        }
    }
    None
}
