//! Aqua Augusta at Ponti Rossi. Turn channel stones until the Serino spring
//! feeds the cistern. The nine stones below guarantee a route, but any
//! connected route counts; water never crosses a mismatched joint.

use super::{Input, Puzzle};
use crate::art::{self, pal::*};
use crate::gfx::{self, fade, rgb, Align};
use crate::text::{Lang, Text};

const COLS: usize = 6;
const ROWS: usize = 4;
const CELLS: usize = COLS * ROWS;
const N: u8 = 1;
const E: u8 = 2;
const S: u8 = 4;
const W: u8 = 8;
const DIRS: [(u8, i32, i32, u8); 4] = [(N, 0, -1, S), (E, 1, 0, W), (S, 0, 1, N), (W, -1, 0, E)];
const INLET: usize = COLS; // west, second row
const OUTLET: usize = 3 * COLS - 1; // east, third row
const ROUTE: [(usize, u8); 9] = [
    (INLET, W | E),
    (7, W | S),
    (13, N | E),
    (14, W | E),
    (15, W | N),
    (9, S | E),
    (10, W | S),
    (16, N | E),
    (OUTLET, W | E),
];
const TILE: f32 = 54.0;

fn turn(m: u8) -> u8 {
    ((m << 1) | (m >> 3)) & 15
}

fn flow(grid: &[u8; CELLS]) -> [bool; CELLS] {
    let mut wet = [false; CELLS];
    if grid[INLET] & W == 0 {
        return wet;
    }
    wet[INLET] = true;
    let mut pending = vec![INLET];
    while let Some(i) = pending.pop() {
        for (port, dx, dy, back) in DIRS {
            let x = (i % COLS) as i32 + dx;
            let y = (i / COLS) as i32 + dy;
            if grid[i] & port == 0 || !(0..COLS as i32).contains(&x) || !(0..ROWS as i32).contains(&y) {
                continue;
            }
            let j = y as usize * COLS + x as usize;
            if !wet[j] && grid[j] & back != 0 {
                wet[j] = true;
                pending.push(j);
            }
        }
    }
    wet
}

pub(super) struct Aqueduct {
    grid: [u8; CELLS],
    wet: [bool; CELLS],
    selected: usize,
    /// Remaining angle between the displayed and logical channel openings.
    angle: [f32; CELLS],
    moves: u32,
}

impl Aqueduct {
    pub(super) fn generate(seed: u64) -> Self {
        // The xorshift from common.js, with the journey seed folded to 32 bits.
        let mut state = ((seed ^ (seed >> 32)) as u32).max(1);
        let mut below = |n: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            ((state as u64 * n as u64) >> 32) as usize
        };
        let shapes = [N | S, N | E, N | E | S, N | E, N | S];
        let mut grid = [0; CELLS];
        for (i, mask) in ROUTE {
            grid[i] = mask;
        }
        for m in &mut grid {
            if *m == 0 {
                *m = shapes[below(5)];
            }
        }
        for m in &mut grid {
            for _ in 0..1 + below(3) {
                *m = turn(*m);
            }
        }
        // A visible trickle teaches the wet/dry distinction; a closed outlet
        // keeps every journey playable, even if the filler forms a shortcut.
        grid[INLET] = W | E;
        grid[OUTLET] = N | S;
        Self { wet: flow(&grid), grid, selected: INLET, angle: [0.0; CELLS], moves: 0 }
    }
}

impl Puzzle for Aqueduct {
    fn heading(&self) -> (&'static str, Text) {
        ("AQUA AUGUSTA", Text::new("奥古斯塔水道 · 那不勒斯红桥", "Ponti Rossi · Naples"))
    }

    fn completion(&self) -> (&'static str, Text) {
        ("AQUA FLUIT", Text::new("水道贯通", "The cistern fills"))
    }

    fn draw_controls(&self, action: &str, leave: &str) {
        art::prompts(&[(action, art::Glyph::Turn), ("↑↓←→", art::Glyph::Pick), (leave, art::Glyph::Back)]);
    }

    fn update(&mut self, dt: f32, input: Input) {
        for a in &mut self.angle {
            *a *= (-dt * 18.0).exp();
        }
        if self.solved() {
            return;
        }
        let (x, y) = ((self.selected % COLS) as i32, (self.selected / COLS) as i32);
        let x = (x + input.right as i32 - input.left as i32).clamp(0, COLS as i32 - 1);
        let y = (y + input.down as i32 - input.up as i32).clamp(0, ROWS as i32 - 1);
        self.selected = y as usize * COLS + x as usize;
        if input.action {
            self.grid[self.selected] = turn(self.grid[self.selected]);
            self.angle[self.selected] -= 90.0;
            self.wet = flow(&self.grid);
            self.moves += 1;
        }
    }

    fn solved(&self) -> bool {
        self.wet[OUTLET] && self.grid[OUTLET] & E != 0
    }

    fn autopilot(&self) -> Option<Input> {
        if self.solved() {
            return None;
        }
        let &(target, _) = ROUTE.iter().find(|&&(i, want)| self.grid[i] != want)?;
        Some(if self.selected % COLS < target % COLS {
            Input::RIGHT
        } else if self.selected % COLS > target % COLS {
            Input::LEFT
        } else if self.selected < target {
            Input::DOWN
        } else if self.selected > target {
            Input::UP
        } else {
            Input::ACTION
        })
    }

    fn take_moves(&mut self) -> u32 {
        std::mem::take(&mut self.moves)
    }

    fn draw(&self, cx: f32, cy: f32, lang: Lang) {
        let (w, h) = (TILE * COLS as f32, TILE * ROWS as f32);
        let (x0, y0) = (cx - w * 0.5, cy - h * 0.5 - 34.0);
        gfx::rect(x0 - 4.0, y0 - 4.0, w + 8.0, h + 8.0, fade(PAPER_DARK, 0.4));
        for (gap, stroke) in [(8.0, 1.5), (4.0, 0.7)] {
            art::rect_line(x0 - gap, y0 - gap, w + 2.0 * gap, h + 2.0 * gap, stroke, INK);
        }
        let sy = y0 + 1.5 * TILE;
        let sx = x0 - 58.0;
        gfx::line(sx, sy, x0, sy, 7.0, WATER);
        gfx::circle(sx, sy, 14.0, rgb(0xC6D3CF));
        art::circle_line(sx, sy, 14.0, 1.5, INK);
        gfx::curve((sx - 8.0, sy), (sx - 4.0, sy - 6.0), (sx, sy), 1.5, WATER);
        gfx::curve((sx, sy), (sx + 4.0, sy + 6.0), (sx + 8.0, sy), 1.5, WATER);
        let (px, py) = (x0 + w + 44.0, y0 + 2.5 * TILE);
        gfx::line(x0 + w, py, px, py, 7.0, if self.solved() { WATER } else { PAPER_DARK });
        gfx::rect(px, py - 16.0, 30.0, 32.0, PAPER);
        art::rect_line(px, py - 16.0, 30.0, 32.0, 1.5, INK);
        if self.solved() {
            gfx::rect(px + 3.0, py - 5.0, 24.0, 18.0, WATER);
        }
        for k in 0..3 {
            arch(px + 3.0 + 8.0 * k as f32, py + 6.0, 4.0, py + 16.0, 0.8);
        }
        for (label, name, x, y) in [
            ("FONS SERINI", Text::new("塞里诺泉", "Serino spring"), sx, sy),
            ("PISCINA", Text::new("蓄水池", "Cistern"), px + 15.0, py),
        ] {
            gfx::text_spaced(label, x, y + 22.0, 10.0, 1.2, INK, Align::Center);
            gfx::text(name.get(lang), x, y + 35.0, 11.0, SEPIA, Align::Center);
        }
        for i in 0..CELLS {
            let (x, y) = (x0 + (i % COLS) as f32 * TILE, y0 + (i / COLS) as f32 * TILE);
            gfx::rect(x + 2.0, y + 2.0, TILE - 4.0, TILE - 4.0, rgb(0xE3CFA2));
            art::rect_line(x + 2.0, y + 2.0, TILE - 4.0, TILE - 4.0, 0.8, fade(SEPIA, 0.6));
            for k in 0..6 {
                let hx = x + 6.0 + k as f32 * 3.0;
                gfx::line(hx, y + TILE - 4.0, hx + 6.0, y + TILE - 10.0, 0.7, fade(SEPIA, 0.28));
            }
            gfx::transformed(x + TILE / 2.0, y + TILE / 2.0, self.angle[i], 1.0, 1.0, || {
                let layers = [(18.0, SEPIA), (11.0, rgb(0xCDB68A)), (6.0, WATER)];
                for &(width, col) in &layers[..if self.wet[i] { 3 } else { 2 }] {
                    for (bit, dx, dy, _) in DIRS {
                        if self.grid[i] & bit != 0 {
                            gfx::line(0.0, 0.0, dx as f32 * TILE / 2.0, dy as f32 * TILE / 2.0, width, col);
                        }
                    }
                    gfx::circle(0.0, 0.0, width / 2.0, col);
                }
                gfx::circle(0.0, 0.0, 2.0, SEPIA);
            });
        }
        if !self.solved() {
            let x = x0 + (self.selected % COLS) as f32 * TILE;
            let y = y0 + (self.selected / COLS) as f32 * TILE;
            for k in 0..6 {
                let d = k as f32 * 9.0;
                for side in [0.0, TILE] {
                    gfx::line(x + d, y + side, x + d + 6.0, y + side, 2.5, VERMILION);
                    gfx::line(x + side, y + d, x + side, y + d + 6.0, 2.5, VERMILION);
                }
            }
        }
        let hint =
            Text::new("旋转石槽，让泉水流入蓄水池。", "Turn the channel stones to carry spring water to the cistern.");
        gfx::text(hint.get(lang), cx, y0 + h + 26.0, 14.0, SEPIA, Align::Center);
        // The long arcade below the board echoes the remains at Ponti Rossi.
        for y in [376.0, 382.0, 436.0] {
            gfx::line(0.0, y, gfx::W, y, 0.9, SEPIA);
        }
        for x in (6..640).step_by(34) {
            let x = x as f32;
            arch(x, 402.0, 14.0, 436.0, 1.0);
            for k in 0..4 {
                let hx = x + 2.0 + 1.5 * k as f32;
                gfx::line(hx, 404.0, hx, 436.0, 0.6, fade(SEPIA, 0.55));
            }
        }
    }
}

fn arch(x: f32, y: f32, r: f32, foot: f32, pen: f32) {
    gfx::line(x, foot, x, y, pen, SEPIA);
    gfx::ring(x + r, y, r - pen / 2.0, r + pen / 2.0, 180.0, 360.0, SEPIA);
    gfx::line(x + 2.0 * r, y, x + 2.0 * r, foot, pen, SEPIA);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_requires_matching_joints_and_a_real_exit() {
        let mut p = Aqueduct::generate(12);
        // An alternate route across the second row, turning down at the end.
        p.grid = [0; CELLS];
        p.grid[INLET..INLET + COLS - 1].fill(W | E);
        p.grid[INLET + COLS - 1] = W | S;
        p.grid[OUTLET] = N | S;
        p.wet = flow(&p.grid);
        assert!(p.wet[OUTLET]);
        assert!(!p.solved(), "water reaches the last stone but not the cistern");
        p.grid[OUTLET] = N | E;
        p.wet = flow(&p.grid);
        assert!(p.solved(), "accept routes other than the one used in generation");
        p.grid[INLET + 1] = E | S;
        p.wet = flow(&p.grid);
        assert_eq!(p.wet.iter().filter(|&&wet| wet).count(), 1);
        assert!(!p.solved());
        p.grid[INLET] = N | S;
        assert_eq!(flow(&p.grid), [false; CELLS]);
    }

    #[test]
    fn pad_selects_without_wrapping_and_counts_only_rotations() {
        let mut p = Aqueduct::generate(42);
        for input in [Input::UP, Input::LEFT, Input::UP] {
            p.update(0.1, input);
        }
        assert_eq!(p.selected, 0);
        assert_eq!(p.take_moves(), 0);
        let original = p.grid;
        p.update(0.1, Input::ACTION);
        assert_eq!(p.grid[0], turn(original[0]));
        assert_eq!(p.grid[1..], original[1..]);
        for _ in 0..3 {
            p.update(0.1, Input::ACTION);
        }
        assert_eq!(p.grid, original);
        assert_eq!(p.take_moves(), 4);
        assert_eq!(p.take_moves(), 0);
    }

    #[test]
    fn autopilot_solves_registered_boards_after_manual_play_and_stops() {
        for seed in 0..128u64 {
            let mut p = crate::puzzle::for_site("aqua_augusta", seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)).unwrap();
            assert!(!p.solved());
            for input in [Input::ACTION, Input::DOWN, Input::RIGHT, Input::ACTION] {
                p.update(0.1, input);
            }
            for _ in 0..64 {
                let Some(input) = p.autopilot() else {
                    break;
                };
                p.update(0.1, input);
            }
            assert!(p.solved(), "seed {seed}");
            assert_eq!(p.autopilot(), None);
            assert!(p.take_moves() > 0);
            p.update(0.1, Input::ACTION);
            assert!(p.solved());
            assert_eq!(p.take_moves(), 0, "the solved board is locked");
        }
    }
}
