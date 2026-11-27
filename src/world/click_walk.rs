//! Short, local routes for a point picked on the world canvas. Movement still
//! goes through `travel::step`, just like stick input; a click never teleports.
use super::{map, travel, Map};
use std::collections::{HashMap, VecDeque};

type Point = (f32, f32);

#[derive(Default)]
pub struct ClickWalk(VecDeque<Point>);

impl ClickWalk {
    pub fn target(&self) -> Option<Point> {
        self.0.back().copied()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn select(&mut self, map: &Map, from: Point, to: Point) {
        self.plan(from, to, |p| (0.0..map::H as f32).contains(&p.1) && travel::clear(map, p.0, p.1));
    }

    fn plan(&mut self, from: Point, to: Point, clear: impl Fn(Point) -> bool) {
        self.clear();
        if !clear(to) {
            return;
        }
        let straight = |a: Point, b: Point| {
            let (dx, dy) = (map::dx(a.0, b.0), b.1 - a.1);
            let n = (dx.hypot(dy) / 0.15).ceil().max(1.0) as usize;
            (1..=n).all(|i| {
                let f = i as f32 / n as f32;
                clear((a.0 + dx * f, a.1 + dy * f))
            })
        };
        if straight(from, to) {
            self.0.push_back(to);
            return;
        }
        // Search cell centres near the visible map, bounded even on an unreachable island.
        let cell = |p: Point| ((p.0.floor() as i32).rem_euclid(map::W), p.1.floor() as i32);
        let centre = |(x, y): (i32, i32)| (x as f32 + 0.5, y as f32 + 0.5);
        let (start, end) = (cell(from), cell(to));
        let mut parents = HashMap::from([(start, start)]);
        let mut queue = VecDeque::from([start]);
        while let Some((x, y)) = queue.pop_front() {
            if (x, y) == end {
                let mut cur = end;
                let mut path = vec![to];
                while cur != start {
                    path.push(centre(cur));
                    cur = parents[&cur];
                }
                path.push(centre(start));
                let mut at = from;
                // Greedily skip grid corners when there is room for the full footprint.
                while !path.is_empty() {
                    let Some(i) = path.iter().position(|&p| straight(at, p)) else {
                        self.clear();
                        return;
                    };
                    at = path[i];
                    self.0.push_back(at);
                    path.truncate(i);
                }
                return;
            }
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let next = (nx.rem_euclid(map::W), ny);
                if !parents.contains_key(&next) && map::dist(from, centre(next)) < 36.0 && clear(centre(next)) {
                    parents.insert(next, (x, y));
                    queue.push_back(next);
                }
            }
        }
    }

    pub fn steer(&mut self, pos: Point, stride: f32) -> Point {
        while let Some(&(x, y)) = self.0.front() {
            let (dx, dy) = (map::dx(pos.0, x), y - pos.1);
            let len = dx.hypot(dy);
            if len > 0.015 {
                let scale = len.max(stride);
                return (dx / scale, dy / scale);
            }
            self.0.pop_front();
        }
        (0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detours_past_an_inlet_but_does_not_cross_open_water() {
        let start = (0.5, 2.5);
        let goal = (4.5, 2.5);
        let land = |p: Point| {
            (0.0..5.0).contains(&p.0) && (0.0..4.0).contains(&p.1) && (!(2.0..3.0).contains(&p.0) || p.1 < 1.0)
        };
        let mut walk = ClickWalk::default();
        walk.plan(start, goal, land);
        assert_eq!(walk.target(), Some(goal));
        assert!(walk.0.len() > 1);
        let mut pos = start;
        for _ in 0..400 {
            let dir = walk.steer(pos, 0.03);
            pos = (pos.0 + 0.03 * dir.0, pos.1 + 0.03 * dir.1);
            assert!(land(pos));
        }
        assert!(map::dist(pos, goal) < 0.015);
        walk.plan(start, goal, |p| land(p) && p.1 >= 1.0);
        assert!(walk.target().is_none());
    }

    #[test]
    fn click_walk_lands_without_overshoot_and_rejects_ocean() {
        let map = map::test_map();
        let mut pos = travel::random_spawn(&map, 7);
        let to = (pos.0 + 1.375, pos.1 - 0.75);
        let mut walk = ClickWalk::default();
        walk.select(&map, pos, to);
        assert_eq!(walk.target(), Some(to));
        for _ in 0..120 {
            let stride = travel::WALK * travel::terrain_speed(&map, pos.0, pos.1) / 60.0;
            let dir = walk.steer(pos, stride);
            pos = travel::step(&map, pos, dir, 1.0, 1.0 / 60.0);
        }
        assert!(map::dist(pos, to) < 0.015);
        assert_eq!(walk.target(), None);
        walk.select(&map, pos, map::cell_of(-35.0, 40.0));
        assert_eq!(walk.target(), None);
    }
}
