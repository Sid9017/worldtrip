//! The game's tables: terrain, materials, recipes and sites, as tab-separated
//! text in `assets/data/*.tsv`, built into the program.
//!
//! A table is a header row of column names and then one row per entry.
//! Blank lines and lines starting with `#` are skipped. Columns are found by
//! name, so new columns can be added without breaking old readers.

use crate::text::Text;
use crate::world::tracks::TrackKind;
use std::sync::OnceLock;

pub struct Table<'a> {
    header: Vec<&'a str>,
    pub rows: Vec<Vec<&'a str>>,
}

impl<'a> Table<'a> {
    pub fn parse(text: &'a str) -> Result<Table<'a>, String> {
        let mut lines =
            text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let header: Vec<&str> = lines.next().ok_or("an empty table")?.split('\t').map(str::trim).collect();
        let mut rows = Vec::new();
        for (n, l) in lines.enumerate() {
            let row: Vec<&str> = l.split('\t').map(str::trim).collect();
            if row.len() != header.len() {
                return Err(format!("row {} has {} fields, the header {}", n + 1, row.len(), header.len()));
            }
            rows.push(row);
        }
        Ok(Table { header, rows })
    }

    fn col(&self, name: &str) -> Result<usize, String> {
        self.header.iter().position(|h| *h == name).ok_or_else(|| format!("no column {name}"))
    }

    /// The `name` field of every row.
    pub fn column(&self, name: &str) -> Result<Vec<&'a str>, String> {
        let c = self.col(name)?;
        Ok(self.rows.iter().map(|r| r[c]).collect())
    }
}

fn num<T: std::str::FromStr>(s: &str, what: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("{what}: {s:?} is not a number"))
}

fn color(s: &str) -> Result<u32, String> {
    u32::from_str_radix(s, 16).map_err(|_| format!("{s:?} is not an RRGGBB color"))
}

/// `jade:2,gold:1` (or `-` for none).
fn counts(s: &'static str) -> Result<Vec<(&'static str, u32)>, String> {
    if s == "-" || s.is_empty() {
        return Ok(Vec::new());
    }
    s.split(',')
        .map(|p| {
            let (k, n) = p.split_once(':').ok_or_else(|| format!("{p:?} is not material:count"))?;
            Ok((k.trim(), num(n.trim(), k)?))
        })
        .collect()
}

pub struct Terrain {
    pub key: &'static str,
    pub name: Text,
    /// Share of walking speed; 0 cannot be entered.
    pub speed: f32,
    pub color: u32,
}

pub struct Material {
    pub key: &'static str,
    pub name: Text,
    pub color: u32,
}

pub struct Recipe {
    pub key: &'static str,
    pub kind: &'static str,
    pub name: Text,
    /// For vehicles: how much faster than walking.
    pub speed: f32,
    pub cost: Vec<(&'static str, u32)>,
    pub track: TrackKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteKind {
    Puzzle,
    Teleport,
    /// A person, an inscription or a place to read: it tells, and may give.
    Lore,
}

pub struct SiteDef {
    pub key: &'static str,
    pub kind: SiteKind,
    pub name: Text,
    pub min: u32,
    pub max: u32,
    pub rewards: Vec<(&'static str, u32)>,
    /// What a lore site says.
    pub note: Option<Text>,
}

pub struct Data {
    pub terrain: Vec<Terrain>,
    pub materials: Vec<Material>,
    pub recipes: Vec<Recipe>,
    pub sites: Vec<SiteDef>,
}

impl Data {
    pub fn material(&self, key: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.key == key)
    }

    pub fn recipe(&self, key: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.key == key)
    }

    pub fn site(&self, key: &str) -> Option<&SiteDef> {
        self.sites.iter().find(|s| s.key == key)
    }

    /// Terrain by id; unknown ids read as the first (ocean, impassable).
    pub fn terrain(&self, id: u8) -> &Terrain {
        self.terrain.get(id as usize).unwrap_or(&self.terrain[0])
    }
}

static TERRAIN: &str = include_str!("../assets/data/terrain.tsv");
static MATERIALS: &str = include_str!("../assets/data/materials.tsv");
static RECIPES: &str = include_str!("../assets/data/recipes.tsv");
static SITES: &str = include_str!("../assets/data/sites.tsv");

fn load() -> Result<Data, String> {
    let ctx = |f: &'static str| move |e: String| format!("{f}: {e}");

    let t = Table::parse(TERRAIN).map_err(ctx("terrain.tsv"))?;
    let (ids, keys, zh, en, speed, col) =
        (t.column("id")?, t.column("key")?, t.column("zh")?, t.column("en")?, t.column("speed")?, t.column("color")?);
    let mut terrain = Vec::new();
    for i in 0..t.rows.len() {
        if num::<usize>(ids[i], "id")? != i {
            return Err(format!("terrain.tsv: ids must count from 0, row {i} is {}", ids[i]));
        }
        terrain.push(Terrain {
            key: keys[i],
            name: Text::new(zh[i], en[i]),
            speed: num(speed[i], "speed")?,
            color: color(col[i])?,
        });
    }

    let t = Table::parse(MATERIALS).map_err(ctx("materials.tsv"))?;
    let (keys, zh, en, col) = (t.column("key")?, t.column("zh")?, t.column("en")?, t.column("color")?);
    let materials = (0..t.rows.len())
        .map(|i| Ok(Material { key: keys[i], name: Text::new(zh[i], en[i]), color: color(col[i])? }))
        .collect::<Result<Vec<_>, String>>()?;

    let t = Table::parse(RECIPES).map_err(ctx("recipes.tsv"))?;
    let (keys, kind, zh, en, speed, cost) =
        (t.column("key")?, t.column("kind")?, t.column("zh")?, t.column("en")?, t.column("speed")?, t.column("cost")?);
    let tracks = t.column("track")?;
    let recipes = (0..t.rows.len())
        .map(|i| {
            Ok(Recipe {
                key: keys[i],
                kind: kind[i],
                name: Text::new(zh[i], en[i]),
                speed: num(speed[i], "speed")?,
                cost: counts(cost[i])?,
                track: match tracks[i] {
                    "foot" => TrackKind::Foot,
                    "hoof" => TrackKind::Hoof,
                    "wheels" => TrackKind::Wheels,
                    "wake" => TrackKind::Wake,
                    value => return Err(format!("recipes.tsv: unknown track {value:?} for {}", keys[i])),
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let t = Table::parse(SITES).map_err(ctx("sites.tsv"))?;
    let (keys, kind, zh, en, min, max, rewards) = (
        t.column("key")?,
        t.column("kind")?,
        t.column("zh")?,
        t.column("en")?,
        t.column("min")?,
        t.column("max")?,
        t.column("rewards")?,
    );
    let (note_zh, note_en) = (t.column("note_zh")?, t.column("note_en")?);
    let sites = (0..t.rows.len())
        .map(|i| {
            let kind = match kind[i] {
                "puzzle" => SiteKind::Puzzle,
                "teleport" => SiteKind::Teleport,
                "lore" => SiteKind::Lore,
                k => return Err(format!("sites.tsv: unknown kind {k}")),
            };
            Ok(SiteDef {
                key: keys[i],
                kind,
                name: Text::new(zh[i], en[i]),
                min: num(min[i], "min")?,
                max: num(max[i], "max")?,
                rewards: counts(rewards[i])?,
                note: (note_zh[i] != "-").then(|| Text::new(note_zh[i], note_en[i])),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;

    let data = Data { terrain, materials, recipes, sites };
    for (k, _) in data.recipes.iter().flat_map(|r| &r.cost).chain(data.sites.iter().flat_map(|s| &s.rewards)) {
        if data.material(k).is_none() {
            return Err(format!("unknown material {k}"));
        }
    }
    Ok(data)
}

/// The tables, read on first use. They are built in, so a broken one is a bug.
pub fn get() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| load().unwrap_or_else(|e| panic!("worldtrip data: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_load() {
        let d = get();
        assert_eq!(d.terrain[0].key, "ocean");
        assert_eq!(d.terrain[0].speed, 0.0);
        assert!(d.recipe("horse").is_some_and(|r| r.track == TrackKind::Hoof && r.speed == 2.5 && !r.cost.is_empty()));
        assert!(d.site("sunstone").is_some_and(|s| s.kind == SiteKind::Puzzle));
    }

    #[test]
    fn parse_rules() {
        let t = Table::parse("# note\na\tb\n\n1\t2\r\n3\t4\n").unwrap();
        assert_eq!(t.column("b").unwrap(), vec!["2", "4"]);
        assert!(Table::parse("a\tb\n1\n").is_err());
        assert!(t.column("c").is_err());
        assert_eq!(counts("jade:2, gold:1").unwrap(), vec![("jade", 2), ("gold", 1)]);
    }
}
