//! What the traveller has seen: one bit per map cell, set once a cell has
//! been revealed. 16384×6912 bits is 14 MB in memory, but a journey reveals
//! long runs of the same bit, so the save (`fog.bin`) is run-length encoded:
//!
//! ```text
//! "WTFOG1\0\0", u32 width, u32 height (little endian),
//! then LEB128 run lengths over the bits in row order, alternating
//! unrevealed and revealed, starting with unrevealed (a run may be 0).
//! ```
//!
//! An overview keeps one flag per 16×16 cells, for the zoomed-out Atlas.

use super::map::{H, W};

const MAGIC: &[u8; 8] = b"WTFOG1\0\0";
const OV: i32 = 16;

pub struct Fog {
    bits: Vec<u64>,
    /// Revealed cells.
    pub count: u64,
    overview: Vec<bool>,
}

impl Default for Fog {
    fn default() -> Self {
        Fog::new()
    }
}

fn index(x: i32, y: i32) -> Option<usize> {
    (0..H).contains(&y).then(|| (y as usize) * W as usize + x.rem_euclid(W) as usize)
}

impl Fog {
    pub fn new() -> Fog {
        Fog {
            bits: vec![0; (W as usize * H as usize).div_ceil(64)],
            count: 0,
            overview: vec![false; ((W / OV) * (H / OV)) as usize],
        }
    }

    /// Whether a cell has been revealed; `x` wraps, rows off the map never are.
    pub fn get(&self, x: i32, y: i32) -> bool {
        index(x, y).is_some_and(|i| self.bits[i / 64] >> (i % 64) & 1 == 1)
    }

    /// Reveals a cell. True when it was not revealed before.
    pub fn set(&mut self, x: i32, y: i32) -> bool {
        let Some(i) = index(x, y) else { return false };
        let (w, b) = (i / 64, 1u64 << (i % 64));
        if self.bits[w] & b != 0 {
            return false;
        }
        self.bits[w] |= b;
        self.count += 1;
        self.overview[((y / OV) * (W / OV) + x.rem_euclid(W) / OV) as usize] = true;
        true
    }

    /// Whether any cell in the overview block holding this cell is revealed.
    pub fn seen_near(&self, x: i32, y: i32) -> bool {
        (0..H).contains(&y) && self.overview[((y / OV) * (W / OV) + x.rem_euclid(W) / OV) as usize]
    }

    /// Reveals the cells within `r` of `(cx, cy)`. Returns the new ones.
    pub fn reveal_disc(&mut self, cx: f32, cy: f32, r: f32) -> Vec<(i32, i32)> {
        let mut new = Vec::new();
        let (x0, x1) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
        let (y0, y1) = ((cy - r).floor() as i32, (cy + r).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r && self.set(x, y) {
                    new.push((x.rem_euclid(W), y));
                }
            }
        }
        new
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&(W as u32).to_le_bytes());
        out.extend_from_slice(&(H as u32).to_le_bytes());
        let total = W as u64 * H as u64;
        let (mut cur, mut run, mut i) = (false, 0u64, 0u64);
        while i < total {
            let w = self.bits[(i / 64) as usize];
            // Whole words of the current bit go at once.
            if i % 64 == 0 && i + 64 <= total && w == if cur { u64::MAX } else { 0 } {
                run += 64;
                i += 64;
                continue;
            }
            let bit = w >> (i % 64) & 1 == 1;
            if bit != cur {
                leb(&mut out, run);
                cur = bit;
                run = 0;
            }
            run += 1;
            i += 1;
        }
        leb(&mut out, run);
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Fog, String> {
        if bytes.get(..8) != Some(MAGIC) {
            return Err("fog.bin: not a Worldtrip fog file".into());
        }
        let dims = |at: usize| bytes.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
        if (dims(8), dims(12)) != (Some(W as u32), Some(H as u32)) {
            return Err("fog.bin: made for a different map".into());
        }
        let mut fog = Fog::new();
        let total = W as u64 * H as u64;
        let (mut at, mut i, mut cur) = (16, 0u64, false);
        while at < bytes.len() {
            let (run, used) = unleb(&bytes[at..]).ok_or("fog.bin: a broken run")?;
            at += used;
            if i + run > total {
                return Err("fog.bin: runs past the end of the map".into());
            }
            if cur {
                for k in i..i + run {
                    let (x, y) = ((k % W as u64) as i32, (k / W as u64) as i32);
                    fog.set(x, y);
                }
            }
            i += run;
            cur = !cur;
        }
        Ok(fog)
    }
}

fn leb(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn unleb(b: &[u8]) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for (i, &byte) in b.iter().enumerate().take(10) {
        v |= ((byte & 0x7F) as u64) << (7 * i);
        if byte & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_and_round_trip() {
        let mut f = Fog::new();
        assert!(f.encode().len() < 32, "an unexplored world is a single run");
        let new = f.reveal_disc(100.5, 200.5, 6.0);
        assert!(new.len() > 100 && f.get(100, 200) && !f.get(100, 210));
        assert!(f.reveal_disc(100.5, 200.5, 6.0).is_empty(), "revealing twice adds nothing");
        // Across the date line and at the map's last cell.
        f.reveal_disc(1.0, 3000.0, 4.0);
        assert!(f.get(W - 2, 2999) && f.get(-2, 2999));
        f.set(W - 1, H - 1);
        f.set(0, 0);
        let bytes = f.encode();
        assert!(bytes.len() < 1024, "the RLE stays small: {} bytes", bytes.len());
        let g = Fog::decode(&bytes).unwrap();
        assert_eq!(g.count, f.count);
        assert_eq!(g.bits, f.bits);
        assert!(g.seen_near(100, 200) && !g.seen_near(1000, 200));
        assert!(Fog::decode(b"nonsense").is_err());
        assert!(
            Fog::decode(&bytes[..bytes.len() - 1]).map_or(true, |h| h.count <= f.count),
            "cut short loses, never adds"
        );
    }
}
