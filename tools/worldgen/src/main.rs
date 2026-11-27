//! worldgen: turns Natural Earth's 1:10m land, minor islands, lakes and
//! rivers (GeoJSON from nvkelso/natural-earth-vector) into Worldtrip's
//! `assets/world/terrain.bin`.
//!
//! ```text
//! cargo run --release -p worldgen -- NE_DIR assets/world/terrain.bin [overview.ppm]
//! ```
//!
//! A chapter sheet, a region drawn at a finer scale on the same grid:
//!
//! ```text
//! cargo run --release -p worldgen -- --region WEST NORTH EAST SOUTH KM X0 Y0 NE_DIR OUT.bin
//! ```
//!
//! The region's north-west corner lands on cell (X0, Y0) and each cell is
//! KM kilometres on a side, east-west corrected for the region's middle
//! latitude. Cells outside the region are sea. `src/world/naples.rs` uses
//! the same projection.
//!
//! NE_DIR holds `ne_10m_land.geojson`, `ne_10m_lakes.geojson`,
//! `ne_10m_rivers_lake_centerlines.geojson` and optionally
//! `ne_10m_minor_islands.geojson`.
//!
//! The map is equirectangular from 80°N to 72°S: 16384×6912 cells, one byte
//! of terrain each (ids in `assets/data/terrain.tsv`). Natural Earth only
//! tells land from water, so forests, deserts and ice are placeholders from
//! latitude and noise until real biome data arrives.
//!
//! The file (little endian), read by `src/world/map.rs`:
//!
//! ```text
//! "WTTERR1\0"
//! u32 width, height, chunk (64), cols, rows
//! u32 overview_w, overview_h, overview_len; overview_len bytes:
//!     lz4 block (size-prepended) of the overview, one byte per 16×16 cells
//! cols×rows × (u32 offset, u32 len), row-major:
//!     len 0: the whole chunk is terrain `offset`;
//!     else: an lz4 block of chunk×chunk bytes at `offset` in the data
//! the data
//! ```

use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

const W: usize = 16384;
const H: usize = 6912;
const CHUNK: usize = 64;
const NORTH: f64 = 80.0;
const SOUTH: f64 = -72.0;
const OVERVIEW: usize = 16;

// Terrain ids, as in assets/data/terrain.tsv.
const OCEAN: u8 = 0;
const LAKE: u8 = 1;
const RIVER: u8 = 2;
const COAST: u8 = 3;
const GRASS: u8 = 4;
const FOREST: u8 = 5;
const DESERT: u8 = 6;
const ICE: u8 = 7;
const KINDS: usize = 8;

/// A chapter sheet; see the module documentation.
#[derive(Clone, Copy, Debug)]
struct Region {
    west: f64,
    north: f64,
    east: f64,
    south: f64,
    km: f64,
    x0: f64,
    y0: f64,
}

impl Region {
    /// Cells per degree of longitude and of latitude.
    fn per_degree(&self) -> (f64, f64) {
        let mid = ((self.north + self.south) / 2.0).to_radians();
        (111.32 * mid.cos() / self.km, 110.95 / self.km)
    }

    fn cell(&self, lon: f64, lat: f64) -> (f64, f64) {
        let (sx, sy) = self.per_degree();
        (self.x0 + (lon - self.west) * sx, self.y0 + (self.north - lat) * sy)
    }

    fn contains(&self, col: usize, row: usize) -> bool {
        let (x1, y1) = self.cell(self.east, self.south);
        (self.x0..x1).contains(&(col as f64 + 0.5)) && (self.y0..y1).contains(&(row as f64 + 0.5))
    }
}

static REGION: OnceLock<Region> = OnceLock::new();

fn to_cell(lon: f64, lat: f64) -> (f64, f64) {
    if let Some(r) = REGION.get() {
        return r.cell(lon, lat);
    }
    ((lon + 180.0) / 360.0 * W as f64, (NORTH - lat) / (NORTH - SOUTH) * H as f64)
}

fn lat_of(row: usize) -> f64 {
    NORTH - (row as f64 + 0.5) / H as f64 * (NORTH - SOUTH)
}

fn lon_of(col: usize) -> f64 {
    (col as f64 + 0.5) / W as f64 * 360.0 - 180.0
}

fn read_json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()))
}

fn points(ring: &Value) -> Vec<(f64, f64)> {
    ring.as_array()
        .map(|pts| pts.iter().filter_map(|p| Some(to_cell(p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect())
        .unwrap_or_default()
}

/// Every ring of every polygon in a feature collection.
fn rings(fc: &Value) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    for f in fc["features"].as_array().into_iter().flatten() {
        let g = &f["geometry"];
        let polys: Vec<&Value> = match g["type"].as_str() {
            Some("Polygon") => vec![&g["coordinates"]],
            Some("MultiPolygon") => g["coordinates"].as_array().map(|a| a.iter().collect()).unwrap_or_default(),
            _ => vec![],
        };
        for p in polys {
            for r in p.as_array().into_iter().flatten() {
                out.push(points(r));
            }
        }
    }
    out
}

/// Every line of every river that is a river (not a lake's centre line).
fn lines(fc: &Value) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    for f in fc["features"].as_array().into_iter().flatten() {
        if f["properties"]["featurecla"].as_str().is_some_and(|c| c.contains("Lake")) {
            continue;
        }
        let g = &f["geometry"];
        match g["type"].as_str() {
            Some("LineString") => out.push(points(&g["coordinates"])),
            Some("MultiLineString") => {
                for l in g["coordinates"].as_array().into_iter().flatten() {
                    out.push(points(l));
                }
            }
            _ => {}
        }
    }
    out
}

/// Fills the rings even-odd, scanline by scanline at cell centres, with
/// `paint(old) -> new`.
fn fill(grid: &mut [u8], rings: &[Vec<(f64, f64)>], paint: impl Fn(u8) -> u8) {
    let mut hits: Vec<(u32, f32)> = Vec::new();
    for ring in rings {
        for i in 0..ring.len() {
            let (x0, y0) = ring[i];
            let (x1, y1) = ring[(i + 1) % ring.len()];
            if (y0 - y1).abs() < 1e-12 {
                continue;
            }
            let (lo, hi) = (y0.min(y1), y0.max(y1));
            // Rows whose centre r + 0.5 lies in [lo, hi).
            let r0 = (lo - 0.5).ceil().max(0.0) as i64;
            let r1 = ((hi - 0.5).ceil() as i64).min(H as i64);
            for r in r0..r1 {
                let yc = r as f64 + 0.5;
                let x = x0 + (yc - y0) / (y1 - y0) * (x1 - x0);
                hits.push((r as u32, x as f32));
            }
        }
    }
    hits.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for row in hits.chunk_by(|a, b| a.0 == b.0) {
        let r = row[0].0 as usize;
        for pair in row.chunks_exact(2) {
            let c0 = ((pair[0].1 as f64 - 0.5).ceil().max(0.0)) as usize;
            let c1 = ((pair[1].1 as f64 - 0.5).ceil().max(0.0) as usize).min(W);
            for c in c0..c1 {
                let i = r * W + c;
                grid[i] = paint(grid[i]);
            }
        }
    }
}

/// Draws each line one cell wide, 8-connected, with `paint`.
fn stroke(grid: &mut [u8], lines: &[Vec<(f64, f64)>], paint: impl Fn(u8) -> u8) {
    for l in lines {
        for w in l.windows(2) {
            let (mut x, mut y) = (w[0].0.floor() as i64, w[0].1.floor() as i64);
            let (x1, y1) = (w[1].0.floor() as i64, w[1].1.floor() as i64);
            let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
            let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
            let mut err = dx + dy;
            loop {
                if (0..W as i64).contains(&x) && (0..H as i64).contains(&y) {
                    let i = y as usize * W + x as usize;
                    grid[i] = paint(grid[i]);
                }
                if x == x1 && y == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y += sy;
                }
            }
        }
    }
}

fn hash(x: i64, y: i64, seed: u64) -> f64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ seed;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in 0..1 with a lattice every `scale` cells, wrapping east-west.
fn noise(x: f64, y: f64, scale: f64, seed: u64) -> f64 {
    let period = (W as f64 / scale).round() as i64;
    let (fx, fy) = (x / scale, y / scale);
    let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let h = |a: i64, b: i64| hash(a.rem_euclid(period), b, seed);
    let top = h(ix, iy) + (h(ix + 1, iy) - h(ix, iy)) * s(tx);
    let bot = h(ix, iy + 1) + (h(ix + 1, iy + 1) - h(ix, iy + 1)) * s(tx);
    top + (bot - top) * s(ty)
}

fn biome(col: usize, row: usize) -> u8 {
    let (lat, lon) = (lat_of(row), lon_of(col));
    let (x, y) = (col as f64, row as f64);
    let n = 0.6 * noise(x, y, 220.0, 1) + 0.4 * noise(x, y, 60.0, 2);
    let greenland = (-74.0..=-11.0).contains(&lon) && lat > 62.0 + (lon + 40.0).abs() * 0.05;
    if !(-60.0..=76.0).contains(&lat) || greenland {
        return ICE;
    }
    let a = lat.abs();
    let desert = 1.0 - (a - 24.0).abs() / 11.0 + (n - 0.5) * 1.2;
    if desert > 0.5 {
        return DESERT;
    }
    let m = noise(x, y, 120.0, 3);
    if (a < 12.0 && m > 0.35) || ((45.0..66.0).contains(&a) && m > 0.45) || m > 0.72 {
        return FOREST;
    }
    GRASS
}

/// Placeholder ground for a chapter sheet: grassland with patches of wood.
fn region_biome(col: usize, row: usize) -> u8 {
    let (x, y) = (col as f64, row as f64);
    if 0.65 * noise(x, y, 48.0, 3) + 0.35 * noise(x, y, 14.0, 4) > 0.62 {
        FOREST
    } else {
        GRASS
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--region") {
        let n: Vec<f64> = args.get(1..8).map(|v| v.iter().filter_map(|a| a.parse().ok()).collect()).unwrap_or_default();
        if n.len() != 7 {
            eprintln!("usage: worldgen --region WEST NORTH EAST SOUTH KM X0 Y0 NE_DIR OUT.bin");
            std::process::exit(2);
        }
        let r = Region { west: n[0], north: n[1], east: n[2], south: n[3], km: n[4], x0: n[5], y0: n[6] };
        REGION.set(r).expect("set once");
        args.drain(..8);
    }
    if args.len() < 2 {
        eprintln!("usage: worldgen NE_DIR OUT.bin [overview.ppm]");
        std::process::exit(2);
    }
    let dir = Path::new(&args[0]);
    let mut grid = vec![OCEAN; W * H];

    let land = |g: u8| if g == OCEAN { GRASS } else { g };
    eprintln!("land…");
    fill(&mut grid, &rings(&read_json(&dir.join("ne_10m_land.geojson"))), land);
    let islands = dir.join("ne_10m_minor_islands.geojson");
    if islands.is_file() {
        eprintln!("minor islands…");
        fill(&mut grid, &rings(&read_json(&islands)), land);
    }

    eprintln!("biomes…");
    let region = REGION.get().copied();
    for row in 0..H {
        for col in 0..W {
            let i = row * W + col;
            match region {
                // The rest of the world, squeezed through the sheet's projection, is dropped.
                Some(r) if !r.contains(col, row) => grid[i] = OCEAN,
                Some(_) if grid[i] != OCEAN => grid[i] = region_biome(col, row),
                None if grid[i] != OCEAN => grid[i] = biome(col, row),
                _ => {}
            }
        }
    }

    eprintln!("coasts…");
    let mut coast = Vec::new();
    for row in 0..H {
        for col in 0..W {
            let g = grid[row * W + col];
            if g == OCEAN || g == ICE {
                continue;
            }
            let near_sea = (-1i64..=1).any(|dy| {
                (-1i64..=1).any(|dx| {
                    let r = row as i64 + dy;
                    let c = (col as i64 + dx).rem_euclid(W as i64) as usize;
                    (0..H as i64).contains(&r) && grid[r as usize * W + c] == OCEAN
                })
            });
            if near_sea {
                coast.push(row * W + col);
            }
        }
    }
    for i in coast {
        grid[i] = COAST;
    }

    eprintln!("rivers…");
    stroke(&mut grid, &lines(&read_json(&dir.join("ne_10m_rivers_lake_centerlines.geojson"))), |g| {
        if g == OCEAN || g == ICE {
            g
        } else {
            RIVER
        }
    });

    eprintln!("lakes…");
    fill(&mut grid, &rings(&read_json(&dir.join("ne_10m_lakes.geojson"))), |g| if g == OCEAN { g } else { LAKE });

    let out = encode(&grid);
    std::fs::write(&args[1], &out).unwrap_or_else(|e| panic!("cannot write {}: {e}", args[1]));
    let land_cells = grid.iter().filter(|&&g| g != OCEAN && g != LAKE).count();
    eprintln!("{}: {} bytes, {:.1}% land", args[1], out.len(), land_cells as f64 * 100.0 / grid.len() as f64);

    if let Some(ppm) = args.get(2) {
        let (ow, oh, ov) = overview(&grid);
        let pal: [[u8; 3]; KINDS] = [
            [70, 90, 110],
            [90, 120, 140],
            [80, 120, 160],
            [220, 200, 150],
            [160, 170, 100],
            [90, 120, 70],
            [210, 180, 120],
            [240, 240, 240],
        ];
        let mut img = format!("P6\n{ow} {oh}\n255\n").into_bytes();
        for g in ov {
            img.extend_from_slice(&pal[g as usize % KINDS]);
        }
        std::fs::write(ppm, img).expect("cannot write the overview");
    }
}

/// The most common terrain in each 16×16 block, water winning ties so coasts stay open.
fn overview(grid: &[u8]) -> (usize, usize, Vec<u8>) {
    let (ow, oh) = (W / OVERVIEW, H / OVERVIEW);
    let mut ov = vec![OCEAN; ow * oh];
    for by in 0..oh {
        for bx in 0..ow {
            let mut counts = [0u32; KINDS];
            for y in 0..OVERVIEW {
                let row = &grid[(by * OVERVIEW + y) * W + bx * OVERVIEW..][..OVERVIEW];
                for &g in row {
                    counts[g as usize % KINDS] += 1;
                }
            }
            let water = counts[OCEAN as usize] + counts[LAKE as usize];
            ov[by * ow + bx] = if water * 2 >= (OVERVIEW * OVERVIEW) as u32 {
                if counts[LAKE as usize] > counts[OCEAN as usize] {
                    LAKE
                } else {
                    OCEAN
                }
            } else {
                (2..KINDS).max_by_key(|&k| counts[k]).unwrap_or(GRASS as usize) as u8
            };
        }
    }
    (ow, oh, ov)
}

fn encode(grid: &[u8]) -> Vec<u8> {
    let (cols, rows) = (W / CHUNK, H / CHUNK);
    let mut out = b"WTTERR1\0".to_vec();
    let u32s = |out: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|x| out.extend_from_slice(&x.to_le_bytes()));
    u32s(&mut out, &[W as u32, H as u32, CHUNK as u32, cols as u32, rows as u32]);
    let (ow, oh, ov) = overview(grid);
    let ov = lz4_flex::block::compress_prepend_size(&ov);
    u32s(&mut out, &[ow as u32, oh as u32, ov.len() as u32]);
    out.extend_from_slice(&ov);

    let mut table = Vec::with_capacity(cols * rows);
    let mut data = Vec::new();
    let mut buf = vec![0u8; CHUNK * CHUNK];
    for cy in 0..rows {
        for cx in 0..cols {
            for y in 0..CHUNK {
                buf[y * CHUNK..][..CHUNK].copy_from_slice(&grid[(cy * CHUNK + y) * W + cx * CHUNK..][..CHUNK]);
            }
            if buf.iter().all(|&g| g == buf[0]) {
                table.push((buf[0] as u32, 0));
            } else {
                let c = lz4_flex::block::compress(&buf);
                table.push((data.len() as u32, c.len() as u32));
                data.extend_from_slice(&c);
            }
        }
    }
    for (o, l) in table {
        u32s(&mut out, &[o, l]);
    }
    out.extend_from_slice(&data);
    out
}
