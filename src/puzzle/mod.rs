//! Puzzles found at sites. Each is a small self-contained game that reads
//! the pad, draws itself in the middle of the canvas and can play itself
//! (for tests, captures and `WORLDTRIP_AUTOPILOT`).

pub mod sunstone;

use crate::text::{Lang, Text};

/// The pad, as a puzzle sees it this frame: presses, with menu repeat.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
}

impl Input {
    pub const UP: Input = Input { up: true, down: false, left: false, right: false };
    pub const DOWN: Input = Input { up: false, down: true, left: false, right: false };
    pub const LEFT: Input = Input { up: false, down: false, left: true, right: false };
    pub const RIGHT: Input = Input { up: false, down: false, left: false, right: true };
}

pub trait Puzzle {
    /// A Latin title and a line under it, for the head of the sheet.
    fn heading(&self) -> (&'static str, Text);
    fn update(&mut self, dt: f32, input: Input);
    /// Draws the puzzle centred on `(cx, cy)` in canvas pixels.
    fn draw(&self, cx: f32, cy: f32, lang: Lang);
    fn solved(&self) -> bool;
    /// The next input toward the solution, or `None` once solved.
    fn autopilot(&self) -> Option<Input>;
    /// Sound-worthy things since the last call: moves made.
    fn take_moves(&mut self) -> u32;
}

/// The puzzle a site holds, from its key and the journey's seed.
pub fn for_site(key: &str, seed: u64) -> Option<Box<dyn Puzzle>> {
    match key {
        "sunstone" => Some(Box::new(sunstone::SunStone::generate(seed))),
        _ => None,
    }
}
