use std::sync::OnceLock;

pub(super) const ERAS: [&str; 5] = ["汉", "唐", "宋元", "明", "清"];
pub(super) const ERA_YEARS: [&str; 5] =
    ["前 206 至 220 年", "618 至 907 年", "1004 至 1355 年", "1366 至 1644 年", "1645 至 1795 年"];
pub(super) const TOTAL: usize = 109;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trial {
    Choice,
    Mechanism,
    Escape,
    Supply,
    Passage,
    Delivery,
    Explore,
    Years,
}

#[derive(Debug)]
pub(super) struct Event {
    pub era: usize,
    pub anchor: i32,
    pub year: &'static str,
    pub title: &'static str,
    pub map: &'static str,
    pub trials: Vec<Trial>,
    pub danger: bool,
    pub warning: bool,
    pub note: &'static str,
    pub site: &'static str,
    pub role: &'static str,
    pub lon: f64,
    pub lat: f64,
    pub scene: &'static str,
    pub context: &'static str,
    pub choices: [&'static str; 2],
    pub results: [&'static str; 2],
}

pub(super) fn events() -> &'static [Event] {
    static EVENTS: OnceLock<Vec<Event>> = OnceLock::new();
    EVENTS.get_or_init(|| {
        let catalog = include_str!("../../assets/data/china-events.tsv").lines().skip(1);
        let stories: Vec<_> = include_str!("../../assets/data/china-stories.tsv").lines().skip(1).collect();
        let places: Vec<_> = include_str!("../../assets/data/china-places.tsv").lines().skip(1).collect();
        assert_eq!(stories.len(), TOTAL);
        assert_eq!(places.len(), TOTAL);
        let events: Vec<_> = catalog
            .enumerate()
            .map(|(i, line)| {
                let fields: Vec<_> = line.split('\t').collect();
                let [id, era, year, title, map, trials, danger, warning, note, anchor] = fields[..] else {
                    panic!("invalid event row {line}");
                };
                let story: Vec<_> = stories[i].split('\t').collect();
                let [story_id, context, action, alternative, success, setback] = story[..] else {
                    panic!("invalid story for {id}");
                };
                let place: Vec<_> = places[i].split('\t').collect();
                let [place_id, site, role, lon, lat, scene] = place[..] else {
                    panic!("invalid location for {id}");
                };
                assert_eq!(id, format!("ev{i}"));
                assert_eq!((story_id, place_id), (id, id));
                let era = ["han", "tang", "song", "ming", "qing"].iter().position(|v| *v == era).expect("known era");
                let trials = trials
                    .split(['+', '/'])
                    .map(|s| match s.trim() {
                        "抉择" => Trial::Choice,
                        "机关" => Trial::Mechanism,
                        "逃生" => Trial::Escape,
                        "补给" => Trial::Supply,
                        "航行" => Trial::Passage,
                        "送达" => Trial::Delivery,
                        "探索" => Trial::Explore,
                        "时间跳跃" => Trial::Years,
                        _ => panic!("unknown trial for {id}"),
                    })
                    .collect();
                Event {
                    era,
                    anchor: anchor.parse().expect("event year"),
                    year,
                    title,
                    map,
                    trials,
                    danger: danger == "1",
                    warning: warning == "1",
                    note,
                    site,
                    role,
                    lon: lon.parse().expect("event longitude"),
                    lat: lat.parse().expect("event latitude"),
                    scene,
                    context,
                    choices: [action, alternative],
                    results: [success, setback],
                }
            })
            .collect();
        assert_eq!(events.len(), TOTAL);
        events
    })
}

pub(super) fn year_text(year: i32) -> String {
    if year < 0 {
        format!("前 {} 年", -year)
    } else {
        format!("{year} 年")
    }
}
