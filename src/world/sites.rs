//! Sites: places worth stopping at. A puzzle site holds a puzzle and its
//! rewards; a teleport site is a waystone that, once lit, can be travelled
//! to from the Atlas. Which sites exist comes from `assets/data/sites.tsv`.

use super::map::Map;
use super::travel::{self, Rng};
use crate::data::{self, SiteDef, SiteKind};

pub struct Site {
    /// The site's row in sites.tsv.
    pub key: &'static str,
    pub x: i32,
    pub y: i32,
    /// Solved (puzzles) or lit (waystones).
    pub done: bool,
}

impl Site {
    pub fn def(&self) -> &'static SiteDef {
        data::get().site(self.key).expect("sites come from sites.tsv")
    }

    pub fn kind(&self) -> SiteKind {
        self.def().kind
    }

    /// The middle of its cell.
    pub fn pos(&self) -> (f32, f32) {
        (self.x as f32 + 0.5, self.y as f32 + 0.5)
    }
}

/// How near the traveller must be to use a site, in cells.
pub const REACH: f32 = 1.6;

/// Places every site in sites.tsv around a journey's spawn.
pub fn place(map: &Map, spawn: (f32, f32), seed: u64) -> Vec<Site> {
    let mut rng = Rng(seed ^ 0x51735_u64);
    let mut taken = vec![spawn];
    let mut out = Vec::new();
    for def in data::get().sites.iter().filter(|s| s.max > 0) {
        if let Some((x, y)) = travel::site_spot(map, spawn, def.min, def.max, 3.0, &taken, &mut rng) {
            taken.push((x as f32 + 0.5, y as f32 + 0.5));
            out.push(Site { key: def.key, x, y, done: false });
        }
    }
    out
}
