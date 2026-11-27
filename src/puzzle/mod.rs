//! Puzzles found at sites. Each is a small self-contained game that reads
//! the pad, draws itself in the middle of the canvas and can play itself
//! (for tests, captures and `WORLDTRIP_AUTOPILOT`).

mod aqueduct;
pub mod sunstone;

use crate::text::{self as tx, Lang, Text};

/// The pad, as a puzzle sees it this frame: presses, with menu repeat for directions.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Input {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub action: bool,
}

impl Input {
    const NONE: Input = Input { up: false, down: false, left: false, right: false, action: false };
    pub const UP: Input = Input { up: true, ..Self::NONE };
    pub const DOWN: Input = Input { down: true, ..Self::NONE };
    pub const LEFT: Input = Input { left: true, ..Self::NONE };
    pub const RIGHT: Input = Input { right: true, ..Self::NONE };
    pub const ACTION: Input = Input { action: true, ..Self::NONE };
}

pub trait Puzzle {
    /// A Latin title and a line under it, for the head of the sheet.
    fn heading(&self) -> (&'static str, Text);
    /// The seal and announcement when the puzzle is solved.
    fn completion(&self) -> (&'static str, Text) {
        ("SERA APERTA", tx::UNLOCKED)
    }
    fn draw_controls(&self, action: &str, leave: &str);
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
        "aqua_augusta" => Some(Box::new(aqueduct::Aqueduct::generate(seed))),
        "sunstone" => Some(Box::new(sunstone::SunStone::generate(seed))),
        _ => None,
    }
}
