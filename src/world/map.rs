//! The world's terrain: `assets/world/terrain.bin`, written by
//! `tools/worldgen` (its doc comment describes the format).
//!
//! The map is equirectangular from 80°N to 72°S: 16384×6912 cells, each one
//! byte of terrain (ids in `assets/data/terrain.tsv`), drawn 16 px a side.
//! It wraps east-west. It is kept compressed in 64×64-cell chunks; chunks are
//! inflated when first read and the most recent few hundred kept.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::rc::Rc;

pub const W: i32 = 16384;
pub const H: i32 = 6912;
pub const CHUNK: i32 = 64;
pub const CELL_PX: f32 = 16.0;
pub const NORTH: f32 = 80.0;
pub const SOUTH: f32 = -72.0;

pub const OCEAN: u8 = 0;
#[cfg(test)]
pub const LAKE: u8 = 1;
pub const RIVER: u8 = 2;
pub const ICE: u8 = 7;

/// Inflated chunks kept: 4 KiB each.
const CACHE: usize = 1024;

pub type Chunk = Rc<[u8]>;

enum Stored {
    Uniform(u8),
    Packed { offset: usize, len: usize },
}

pub struct Map {
    cols: i32,
    rows: i32,
    table: Vec<Stored>,
    data: Vec<u8>,
    /// One byte per 16×16 cells: the most common terrain there.
    pub overview: Vec<u8>,
    pub overview_w: i32,
    pub overview_h: i32,
    cache: RefCell<(HashMap<i32, Chunk>, VecDeque<i32>)>,
    /// Tells maps apart, for caches drawn from them.
    pub id: u32,
    /// Where the traveller may walk: `(x0, y0, x1, y1)` in cells. None is everywhere.
    pub bounds: Option<(f32, f32, f32, f32)>,
}

static NEXT_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "terrain.bin is cut short".into())
}

impl Map {
    pub fn load(path: &Path) -> Result<Map, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Map::parse(bytes)
    }

    pub fn parse(bytes: Vec<u8>) -> Result<Map, String> {
        if bytes.get(..8) != Some(b"WTTERR1\0") {
            return Err("terrain.bin: not a Worldtrip terrain file".into());
        }
        let head: Vec<u32> = (0..8).map(|i| u32_at(&bytes, 8 + i * 4)).collect::<Result<_, _>>()?;
        let [w, h, chunk, cols, rows, ow, oh, olen] = head[..] else { unreachable!() };
        if (w, h, chunk) != (W as u32, H as u32, CHUNK as u32) || cols * chunk != w || rows * chunk != h {
            return Err(format!("terrain.bin: a {w}×{h} map in {chunk}-cell chunks, not {W}×{H} in {CHUNK}"));
        }
        let mut at = 40;
        let ov = bytes.get(at..at + olen as usize).ok_or("terrain.bin is cut short")?;
        let overview =
            lz4_flex::block::decompress_size_prepended(ov).map_err(|e| format!("terrain.bin overview: {e}"))?;
        if overview.len() != (ow * oh) as usize {
            return Err("terrain.bin: the overview has the wrong size".into());
        }
        at += olen as usize;
        let n = (cols * rows) as usize;
        let mut table = Vec::with_capacity(n);
        for i in 0..n {
            let (offset, len) = (u32_at(&bytes, at + i * 8)?, u32_at(&bytes, at + i * 8 + 4)?);
            table.push(if len == 0 {
                Stored::Uniform(offset as u8)
            } else {
                Stored::Packed { offset: offset as usize, len: len as usize }
            });
        }
        let data = bytes[at + n * 8..].to_vec();
        for s in &table {
            if let Stored::Packed { offset, len } = s {
                if offset + len > data.len() {
                    return Err("terrain.bin: a chunk lies past the end".into());
                }
            }
        }
        Ok(Map {
            cols: cols as i32,
            rows: rows as i32,
            table,
            data,
            overview,
            overview_w: ow as i32,
            overview_h: oh as i32,
            cache: RefCell::new((HashMap::new(), VecDeque::new())),
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            bounds: None,
        })
    }

    /// The chunk at chunk column `cx` (wrapping) and row `cy`, or `None` off the map.
    pub fn chunk(&self, cx: i32, cy: i32) -> Option<Chunk> {
        if !(0..self.rows).contains(&cy) {
            return None;
        }
        let i = cy * self.cols + cx.rem_euclid(self.cols);
        let mut cache = self.cache.borrow_mut();
        if let Some(c) = cache.0.get(&i) {
            return Some(c.clone());
        }
        let c: Chunk = match self.table[i as usize] {
            Stored::Uniform(t) => vec![t; (CHUNK * CHUNK) as usize].into(),
            Stored::Packed { offset, len } => {
                lz4_flex::block::decompress(&self.data[offset..offset + len], (CHUNK * CHUNK) as usize)
                    .unwrap_or_else(|_| vec![OCEAN; (CHUNK * CHUNK) as usize])
                    .into()
            }
        };
        if cache.1.len() >= CACHE {
            if let Some(old) = cache.1.pop_front() {
                cache.0.remove(&old);
            }
        }
        cache.0.insert(i, c.clone());
        cache.1.push_back(i);
        Some(c)
    }

    /// The terrain at a cell; `x` wraps, rows off the map are ocean.
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if !(0..H).contains(&y) {
            return OCEAN;
        }
        let (cx, cy) = (x.rem_euclid(W).div_euclid(CHUNK), y / CHUNK);
        if let Stored::Uniform(t) = self.table[(cy * self.cols + cx) as usize] {
            return t;
        }
        let c = self.chunk(cx, cy).expect("on the map");
        c[((y % CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize]
    }

    /// The terrain under a point in cells.
    pub fn at_f(&self, x: f32, y: f32) -> u8 {
        self.at(x.floor() as i32, y.floor() as i32)
    }

    /// The overview's terrain for a cell.
    pub fn overview_at(&self, x: i32, y: i32) -> u8 {
        let (ox, oy) = (x.rem_euclid(W) / 16, y.clamp(0, H - 1) / 16);
        self.overview[(oy * self.overview_w + ox) as usize]
    }
}

/// The cell under a longitude and latitude.
pub fn cell_of(lon: f32, lat: f32) -> (f32, f32) {
    ((lon + 180.0) / 360.0 * W as f32, (NORTH - lat) / (NORTH - SOUTH) * H as f32)
}

/// The longitude and latitude of a point in cells.
pub fn lonlat_of(x: f32, y: f32) -> (f32, f32) {
    (wrap_x(x) / W as f32 * 360.0 - 180.0, NORTH - y / H as f32 * (NORTH - SOUTH))
}

pub fn wrap_x(x: f32) -> f32 {
    x.rem_euclid(W as f32)
}

/// The shortest east-west step from `a` to `b`, across the date line if shorter.
pub fn dx(a: f32, b: f32) -> f32 {
    let d = (b - a).rem_euclid(W as f32);
    if d > W as f32 / 2.0 {
        d - W as f32
    } else {
        d
    }
}

/// Distance in cells between two points, the short way round.
pub fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    dx(a.0, b.0).hypot(b.1 - a.1)
}

/// `assets/world/terrain.bin` for tests, from the source tree.
#[cfg(test)]
pub fn test_map() -> Rc<Map> {
    thread_local! {
        static MAP: Rc<Map> = Rc::new(
            Map::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/world/terrain.bin")).expect("terrain.bin")
        );
    }
    MAP.with(Rc::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(m: &Map, lon: f32, lat: f32) -> u8 {
        let (x, y) = cell_of(lon, lat);
        m.at_f(x, y)
    }

    #[test]
    fn paris_is_land_mid_atlantic_is_sea() {
        let m = test_map();
        let paris = at(&m, 2.35, 48.86);
        assert!(paris != OCEAN && paris != LAKE, "Paris reads as {paris}");
        assert!(crate::data::get().terrain(paris).speed > 0.0);
        assert_eq!(at(&m, -35.0, 40.0), OCEAN, "the mid-Atlantic");
        assert_eq!(at(&m, -150.0, 0.0), OCEAN, "the mid-Pacific");
        assert!(at(&m, 25.0, 18.0) != OCEAN, "the Sahara");
        assert_eq!(at(&m, -87.5, 44.0), LAKE, "Lake Michigan");
    }

    #[test]
    fn wraps_and_measures() {
        let m = test_map();
        assert_eq!(m.at(-1, 3000), m.at(W - 1, 3000));
        assert_eq!(m.at(5, -1), OCEAN);
        assert_eq!(dx(W as f32 - 1.0, 1.0), 2.0);
        let (lon, lat) = lonlat_of(cell_of(2.35, 48.86).0, cell_of(2.35, 48.86).1);
        assert!((lon - 2.35).abs() < 1e-3 && (lat - 48.86).abs() < 1e-3);
    }
}
