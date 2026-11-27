//! Temporary marks left on the ground or water, sampled in cells along actual movement.

use super::map;
use crate::{art::pal, gfx, ink::Cam};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrackKind {
    #[default]
    Foot,
    Hoof,
    Wheels,
    Wake,
}

impl TrackKind {
    fn spacing(self) -> f32 {
        match self {
            Self::Foot | Self::Wheels => 0.5,
            Self::Hoof => 0.75,
            Self::Wake => 1.0,
        }
    }

    fn lifetime(self) -> f32 {
        match self {
            Self::Foot => 12.0,
            Self::Hoof => 15.0,
            Self::Wheels => 18.0,
            Self::Wake => 4.0,
        }
    }
}

struct Mark {
    pos: (f32, f32),
    heading: f32,
    side: f32,
    age: f32,
    kind: TrackKind,
}

impl Mark {
    fn strength(&self) -> f32 {
        (1.0 - self.age / self.kind.lifetime()).clamp(0.0, 1.0)
    }

    fn draw(&self, cam: Cam) {
        let (x, y) = cam.screen(self.pos.0, self.pos.1);
        if !(-16.0..gfx::W + 16.0).contains(&x) || !(-16.0..gfx::H + 16.0).contains(&y) {
            return;
        }
        let strength = self.strength();
        let ink = gfx::fade(pal::INK_SOFT, 0.65 * strength);
        gfx::transformed(x, y, self.heading, 1.0, 1.0, || match self.kind {
            TrackKind::Foot => {
                let y = self.side * 1.8;
                gfx::ellipse(0.8, y, 1.7, 1.1, ink);
                gfx::circle(-1.8, y, 0.85, ink);
            }
            TrackKind::Hoof => {
                for (x, y) in [(2.0, self.side * 3.0), (-2.0, -self.side * 3.0)] {
                    gfx::ring(x, y, 1.1, 2.2, -130.0, 130.0, ink);
                }
            }
            TrackKind::Wheels => {
                let length = self.kind.spacing() * map::CELL_PX;
                for y in [-3.5, 3.5] {
                    gfx::line(-length, y, 0.0, y, 1.3, ink);
                }
            }
            TrackKind::Wake => {
                let width = 4.0 + (1.0 - strength) * 5.0;
                let foam = gfx::fade(pal::PAPER_LIGHT, 0.8 * strength);
                for y in [-width, width] {
                    gfx::curve((0.0, 0.0), (-1.0, y * 0.7), (-5.0, y), 1.2, foam);
                }
            }
        });
    }
}

const MAX_MARKS: usize = 256;

#[derive(Default)]
pub struct Tracks {
    marks: VecDeque<Mark>,
    kind: TrackKind,
    /// Distance travelled since the last sample, in cells.
    carry: f32,
    right: bool,
}

impl Tracks {
    pub fn update(&mut self, dt: f32, before: (f32, f32), after: (f32, f32), kind: TrackKind) {
        let dt = dt.max(0.0);
        self.marks.retain_mut(|mark| {
            mark.age += dt;
            mark.age < mark.kind.lifetime()
        });
        if self.kind != kind {
            self.kind = kind;
            self.carry = 0.0;
            self.right = false;
        }
        let dx = map::dx(before.0, after.0);
        let dy = after.1 - before.1;
        let distance = dx.hypot(dy);
        let spacing = kind.spacing();
        if self.carry + distance < spacing || distance == 0.0 {
            self.carry += distance;
            return;
        }

        let heading = dy.atan2(dx).to_degrees();
        let mut along = spacing - self.carry;
        while along <= distance {
            let t = along / distance;
            let age = dt * (1.0 - t);
            if age < kind.lifetime() {
                if self.marks.len() == MAX_MARKS {
                    self.marks.pop_front();
                }
                self.marks.push_back(Mark {
                    pos: (map::wrap_x(before.0 + dx * t), before.1 + dy * t),
                    heading,
                    side: if self.right { 1.0 } else { -1.0 },
                    age,
                    kind,
                });
            }
            self.right = !self.right;
            along += spacing;
        }
        self.carry = (distance - (along - spacing)).max(0.0);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn draw(&self, cam: Cam) {
        for mark in &self.marks {
            mark.draw(cam);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_and_age_are_independent_of_frame_size() {
        let mut long = Tracks::default();
        long.update(1.0, (0.0, 0.0), (2.0, 0.0), TrackKind::Foot);
        let mut short = Tracks::default();
        for i in 0..8 {
            short.update(0.125, (i as f32 * 0.25, 0.0), ((i + 1) as f32 * 0.25, 0.0), TrackKind::Foot);
        }
        assert_eq!(long.marks.len(), 4);
        assert_eq!(short.marks.len(), 4);
        for (a, b) in long.marks.iter().zip(&short.marks) {
            assert_eq!((a.pos, a.age, a.side), (b.pos, b.age, b.side));
        }
        assert_ne!(short.marks[0].side, short.marks[1].side);
    }

    #[test]
    fn marks_face_the_short_way_across_the_seam() {
        let mut tracks = Tracks::default();
        tracks.update(1.0, (0.5, 4.0), (map::W as f32 - 0.5, 4.0), TrackKind::Wheels);
        assert_eq!(tracks.marks.len(), 2);
        assert_eq!(tracks.marks[0].pos, (0.0, 4.0));
        assert_eq!(tracks.marks[0].heading.abs(), 180.0);
    }

    #[test]
    fn switching_kind_preserves_old_marks_and_resets_stride() {
        let mut tracks = Tracks::default();
        tracks.update(1.0, (0.0, 0.0), (0.75, 0.0), TrackKind::Foot);
        tracks.update(1.0, (0.75, 0.0), (1.25, 0.0), TrackKind::Hoof);
        assert_eq!(tracks.marks.len(), 1);
        tracks.update(1.0, (1.25, 0.0), (1.5, 0.0), TrackKind::Hoof);
        assert_eq!(tracks.marks[0].kind, TrackKind::Foot);
        assert_eq!(tracks.marks[1].kind, TrackKind::Hoof);
    }

    #[test]
    fn still_water_fades_and_clear_resets_partial_distance() {
        let mut tracks = Tracks::default();
        let end = (1.25, 0.0);
        tracks.update(1.0, (0.0, 0.0), end, TrackKind::Wake);
        let fresh = tracks.marks[0].strength();
        tracks.update(2.0, end, end, TrackKind::Wake);
        assert_eq!(tracks.marks.len(), 1);
        assert!(tracks.marks[0].strength() < fresh);
        tracks.update(2.0, end, end, TrackKind::Wake);
        assert!(tracks.marks.is_empty());
        tracks.update(1.0, end, (2.5, 0.0), TrackKind::Wake);
        tracks.clear();
        tracks.update(1.0, (20.0, 0.0), (20.75, 0.0), TrackKind::Wake);
        assert!(tracks.marks.is_empty());
    }
}
