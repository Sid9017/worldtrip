use super::catalog::{self, ERAS, TOTAL};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Success = 1,
    Setback = 2,
    DiedOnRoad = 3,
    DiedWithoutSupplies = 4,
    DiedInEvent = 5,
}

impl Outcome {
    pub fn fatal(self) -> bool {
        !matches!(self, Self::Success | Self::Setback)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Journal {
    pub current: usize,
    pub origin: usize,
    pub lives: u32,
    pub result: Option<Outcome>,
    pub records: BTreeMap<usize, u8>,
    pub traces: BTreeSet<(usize, i32, i32)>,
}

impl Journal {
    pub fn new(era: usize) -> Self {
        let first = catalog::events().iter().position(|e| e.era == era).expect("known era");
        Self {
            current: first,
            origin: first,
            lives: 1,
            result: None,
            records: BTreeMap::new(),
            traces: BTreeSet::new(),
        }
    }

    pub fn read(path: &Path) -> io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ill-formed chapter save"))
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let mut header = lines.next()?.split_ascii_whitespace();
        (header.next()? == "WTCHINA1").then_some(())?;
        let current = header.next()?.parse::<usize>().ok()?;
        let origin = header.next()?.parse::<usize>().ok()?;
        let lives = header.next()?.parse::<u32>().ok()?;
        if origin > current
            || current >= TOTAL
            || lives == 0
            || catalog::events()[origin].era != catalog::events()[current].era
        {
            return None;
        }
        let result = match header.next()? {
            "0" => None,
            "1" => Some(Outcome::Success),
            "2" => Some(Outcome::Setback),
            "3" => Some(Outcome::DiedOnRoad),
            "4" => Some(Outcome::DiedWithoutSupplies),
            "5" => Some(Outcome::DiedInEvent),
            _ => return None,
        };
        let mut journal = Self { current, origin, lives, result, records: BTreeMap::new(), traces: BTreeSet::new() };
        for line in lines {
            let mut fields = line.split_ascii_whitespace();
            match fields.next() {
                Some("record") => {
                    let id = fields.next()?.parse().ok()?;
                    let bits = fields.next()?.parse().ok()?;
                    if id >= TOTAL || !(1..=7).contains(&bits) {
                        return None;
                    }
                    journal.records.insert(id, bits);
                }
                Some("ink") => {
                    let sheet = fields.next()?.parse().ok()?;
                    let x = fields.next()?.parse().ok()?;
                    let y = fields.next()?.parse().ok()?;
                    if sheet >= 6 || !(0..crate::world::map::W).contains(&x) || !(0..crate::world::map::H).contains(&y)
                    {
                        return None;
                    }
                    journal.traces.insert((sheet, x, y));
                }
                _ => return None,
            }
        }
        Some(journal)
    }

    fn render(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "WTCHINA1 {} {} {} {}\n",
            self.current,
            self.origin,
            self.lives,
            self.result.map_or(0, |outcome| outcome as u8)
        );
        for (id, bits) in &self.records {
            writeln!(out, "record {id} {bits}").unwrap();
        }
        for (sheet, x, y) in &self.traces {
            writeln!(out, "ink {sheet} {x} {y}").unwrap();
        }
        out
    }

    pub fn write(&self, path: Option<&Path>) -> io::Result<()> {
        let Some(path) = path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, self.render())?;
        std::fs::rename(temp, path)
    }

    pub fn finish(&mut self, result: Outcome) {
        self.result = Some(result);
        *self.records.entry(self.current).or_default() |= 1 << (result as u8).min(3).saturating_sub(1);
    }

    pub fn next_in_life(&self) -> Option<usize> {
        let events = catalog::events();
        let next = events.get(self.current + 1)?;
        let origin = &events[self.origin];
        (!self.result.is_some_and(Outcome::fatal) && next.era == origin.era && next.anchor <= origin.anchor + 45)
            .then_some(self.current + 1)
    }

    pub fn advance(&mut self, target: usize, rebirth: bool) {
        self.current = target;
        self.result = None;
        if rebirth {
            self.origin = target;
            self.lives = self.lives.saturating_add(1);
        }
    }

    pub fn rebirth_target(&self) -> usize {
        let events = catalog::events();
        let era = events[self.current].era;
        (1..ERAS.len())
            .find_map(|offset| {
                let next_era = (era + offset) % ERAS.len();
                events.iter().enumerate().position(|(i, e)| e.era == next_era && !self.records.contains_key(&i))
            })
            .unwrap_or_else(|| events.iter().position(|e| e.era == (era + 1) % ERAS.len()).expect("era has events"))
    }
}

pub(super) fn save_path(dir: &Path) -> PathBuf {
    dir.join("china.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_can_be_seen_in_normal_progression_even_with_fatal_choices() {
        for start in 0..ERAS.len() {
            let mut journal = Journal::new(start);
            for _ in 0..(TOTAL * 3) {
                let event = &catalog::events()[journal.current];
                journal.finish(if event.danger { Outcome::DiedOnRoad } else { Outcome::Success });
                if journal.records.len() == TOTAL {
                    break;
                }
                let next = journal.next_in_life();
                journal.advance(next.unwrap_or_else(|| journal.rebirth_target()), next.is_none());
            }
            assert_eq!(journal.records.len(), TOTAL);
        }
    }

    #[test]
    fn death_and_ink_survive_reopen_and_the_next_life_can_change_map() {
        let mut journal = Journal::new(2);
        journal.traces.insert((0, 1040, 1024));
        journal.finish(Outcome::DiedOnRoad);
        let mut loaded = Journal::parse(&journal.render()).unwrap();
        assert_eq!(loaded, journal);
        assert!(loaded.next_in_life().is_none());
        let next = loaded.rebirth_target();
        assert_ne!(catalog::events()[next].era, catalog::events()[loaded.current].era);
        loaded.advance(next, true);
        assert_eq!(loaded.lives, 2);
        assert!(loaded.traces.contains(&(0, 1040, 1024)));
    }
}
