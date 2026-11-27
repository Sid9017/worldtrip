//! Progress in `GIZLET_SAVE_DIR` (`./save` when run outside Gizlet OS):
//! `progress.txt` for the language and the journey, `fog.bin` for what has
//! been seen (run-length encoded; see `world/fog.rs`).
//!
//! progress.txt is plain lines:
//!
//! ```text
//! lang zh
//! seed 12345
//! pos 8292.50 2213.25
//! mat jade 3
//! vehicle horse
//! riding horse
//! site waystone 8301 2230 1      (key, cell x, cell y, solved or lit)
//! ```
//!
//! Unknown lines are skipped so newer saves still load. Both files are
//! written atomically: a temporary file renamed over the old one.

use crate::world::fog::Fog;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const PROGRESS: &str = "progress.txt";
const FOG: &str = "fog.bin";

/// Everything about a journey except its fog.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Journey {
    pub seed: u64,
    pub trip: Option<crate::world::naples::TripLog>,
    pub pos: (f32, f32),
    pub materials: BTreeMap<String, u32>,
    pub vehicles: BTreeSet<String>,
    pub riding: Option<String>,
    /// key, x, y, done
    pub sites: Vec<(String, i32, i32, bool)>,
}

#[derive(Default)]
pub struct Save {
    /// None for a scratch save that never touches the disk (captures).
    dir: Option<PathBuf>,
    /// `zh` or `en` once the player has chosen.
    pub lang: String,
    pub journey: Option<Journey>,
    /// The last write failed.
    pub failed: bool,
    /// Lives lived in this slot, and what they achieved: kept from life to life.
    pub lives: u32,
    pub achievements: BTreeSet<String>,
}

impl Save {
    pub fn load() -> Save {
        let dir = std::env::var_os("GIZLET_SAVE_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("save"));
        Save::load_from(&dir)
    }

    pub fn naples_slot(&self) -> Save {
        self.dir.as_ref().map_or_else(Save::scratch, |dir| Save::load_from(&dir.join("naples")))
    }

    pub fn load_from(dir: &Path) -> Save {
        let mut s = Save { dir: Some(dir.to_path_buf()), ..Save::default() };
        if let Ok(text) = std::fs::read_to_string(dir.join(PROGRESS)) {
            s.parse(&text);
        }
        s
    }

    /// A save that lives only in memory.
    pub fn scratch() -> Save {
        Save::default()
    }

    fn parse(&mut self, text: &str) {
        let mut j = Journey::default();
        let mut any = false;
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            match f[..] {
                ["lang", v] => self.lang = v.to_string(),
                ["lives", n] => self.lives = n.parse().unwrap_or(0),
                ["ach", k] => {
                    self.achievements.insert(k.to_string());
                }
                ["seed", v] => {
                    if let Ok(v) = v.parse() {
                        j.seed = v;
                        any = true;
                    }
                }
                ["pos", x, y] => {
                    if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                        j.pos = (x, y);
                    }
                }
                ["naples", walk, puzzle, back, done, ref rest @ ..] => {
                    let num = |v: &str| v.parse::<f32>().ok().filter(|t| t.is_finite() && *t >= 0.0);
                    if let (Some(a), Some(b), Some(c)) = (num(walk), num(puzzle), num(back)) {
                        // Later fields: the life's clock, its birthplace, whether it ended.
                        let clock = rest.first().and_then(|v| num(v)).unwrap_or(0.0);
                        let born = rest.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                        j.trip = Some(crate::world::naples::TripLog {
                            seconds: [a, b, c],
                            returned: done == "1",
                            clock,
                            born,
                            dead: rest.get(2) == Some(&"1"),
                        });
                    }
                }
                ["mat", k, n] => {
                    if let Ok(n) = n.parse() {
                        j.materials.insert(k.to_string(), n);
                    }
                }
                ["vehicle", k] => {
                    j.vehicles.insert(k.to_string());
                }
                ["riding", k] => j.riding = Some(k.to_string()),
                ["site", k, x, y, done] => {
                    if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                        j.sites.push((k.to_string(), x, y, done == "1"));
                    }
                }
                _ => {}
            }
        }
        self.journey = any.then_some(j);
    }

    fn render(&self) -> String {
        let mut out = String::new();
        if !self.lang.is_empty() {
            out.push_str(&format!("lang {}\n", self.lang));
        }
        if self.lives > 0 {
            out.push_str(&format!("lives {}\n", self.lives));
        }
        for k in &self.achievements {
            out.push_str(&format!("ach {k}\n"));
        }
        if let Some(j) = &self.journey {
            out.push_str(&format!("seed {}\npos {:.3} {:.3}\n", j.seed, j.pos.0, j.pos.1));
            if let Some(log) = j.trip {
                let [a, b, c] = log.seconds;
                out.push_str(&format!(
                    "naples {a} {b} {c} {} {} {} {}\n",
                    log.returned as u8, log.clock, log.born, log.dead as u8
                ));
            }
            for (k, n) in &j.materials {
                out.push_str(&format!("mat {k} {n}\n"));
            }
            for v in &j.vehicles {
                out.push_str(&format!("vehicle {v}\n"));
            }
            if let Some(r) = &j.riding {
                out.push_str(&format!("riding {r}\n"));
            }
            for (k, x, y, done) in &j.sites {
                out.push_str(&format!("site {k} {x} {y} {}\n", *done as u8));
            }
        }
        out
    }

    /// The saved fog, or an unexplored one.
    pub fn load_fog(&self) -> Fog {
        let Some(dir) = &self.dir else { return Fog::new() };
        match std::fs::read(dir.join(FOG)) {
            Ok(b) => Fog::decode(&b).unwrap_or_else(|e| {
                eprintln!("worldtrip: {e}");
                Fog::new()
            }),
            Err(_) => Fog::new(),
        }
    }

    /// Writes progress, and the fog when given.
    pub fn store(&mut self, fog: Option<&Fog>) {
        let Some(dir) = self.dir.clone() else { return };
        let write = |name: &str, bytes: &[u8]| {
            let tmp = dir.join(format!("{name}.tmp"));
            std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, dir.join(name)).is_ok()
        };
        let ok = std::fs::create_dir_all(&dir).is_ok()
            && write(PROGRESS, self.render().as_bytes())
            && fog.is_none_or(|f| write(FOG, &f.encode()));
        self.failed = !ok;
        if !ok {
            eprintln!("worldtrip: could not save to {}", dir.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Journey {
        Journey {
            seed: 42,
            trip: Some(crate::world::naples::TripLog {
                seconds: [1.5, 2.0, 0.5],
                returned: false,
                clock: 123.25,
                born: 3,
                dead: true,
            }),
            pos: (8292.5, 2213.25),
            materials: BTreeMap::from([("jade".into(), 3), ("gold".into(), 1)]),
            vehicles: BTreeSet::from(["horse".into()]),
            riding: Some("horse".into()),
            sites: vec![("sunstone".into(), 8290, 2210, true), ("waystone".into(), 8301, 2230, false)],
        }
    }

    #[test]
    fn progress_round_trip() {
        let s = Save {
            lang: "en".into(),
            journey: Some(sample()),
            lives: 3,
            achievements: BTreeSet::from(["aqua".into(), "rebirth".into()]),
            ..Save::default()
        };
        let mut t = Save::default();
        t.parse(&(s.render() + "future line 1 2\n"));
        assert_eq!(t.lang, "en");
        assert_eq!((t.lives, &t.achievements), (3, &s.achievements));
        // A line from before lives had clocks still reads.
        let mut old = Save::default();
        old.parse("seed 1\nnaples 1 2 3 1\n");
        assert_eq!(old.journey.unwrap().trip.map(|l| (l.returned, l.clock)), Some((true, 0.0)));
        assert_eq!(t.journey, Some(sample()));
        let mut empty = Save::default();
        empty.parse("lang zh\n");
        assert!(empty.journey.is_none(), "no seed, no journey");
    }

    #[test]
    fn files_round_trip() {
        let dir = std::env::temp_dir().join(format!("worldtrip-save-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut fog = Fog::new();
        fog.reveal_disc(8292.5, 2213.25, 7.0);
        let mut s = Save::load_from(&dir);
        assert!(s.journey.is_none());
        s.lang = "zh".into();
        s.journey = Some(sample());
        s.store(Some(&fog));
        assert!(!s.failed);
        let t = Save::load_from(&dir);
        assert_eq!((t.lang.as_str(), &t.journey), ("zh", &Some(sample())));
        let g = t.load_fog();
        assert_eq!(g.count, fog.count);
        assert!(g.get(8292, 2213));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
