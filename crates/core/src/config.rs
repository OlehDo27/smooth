//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top, Left, Right });
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// How a bar that hides comes back: spreading from the pointer, or all of it in one piece.
    Reveal { Wave, Slide }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// The clock that is apart from the bar: none, one over everything, or one that comes out at an edge.
    ClockKind { Off, Floating, Edge }
);
choice!(
    /// Where along its edge the clock comes out.
    Along { Pointer, Middle }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Pl });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Edge {
    /// The bar stands: its islands are one above the other.
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// One step from the edge into the screen.
    pub fn inward(self) -> (f32, f32) {
        match self {
            Edge::Bottom => (0.0, -1.0),
            Edge::Top => (0.0, 1.0),
            Edge::Left => (1.0, 0.0),
            Edge::Right => (-1.0, 0.0),
        }
    }
    /// The point of something at this edge that stays while it grows into the screen.
    pub fn anchor(self) -> (f32, f32) {
        let (x, y) = self.inward();
        (0.5 - x / 2.0, 0.5 - y / 2.0)
    }
}
impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    // Nothing but distance between two others. There can be several, so they have numbers.
    #[serde(rename = "space-1")]
    Space1,
    #[serde(rename = "space-2")]
    Space2,
    #[serde(rename = "space-3")]
    Space3,
    #[serde(rename = "space-4")]
    Space4,
    #[serde(rename = "space-5")]
    Space5,
    #[serde(rename = "space-6")]
    Space6,
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
    pub const SPACES: [Island; 6] = [Island::Space1, Island::Space2, Island::Space3, Island::Space4, Island::Space5, Island::Space6];
    /// Which of the spaces this is, if it is one.
    pub fn space(self) -> Option<usize> {
        Self::SPACES.iter().position(|s| *s == self)
    }
}

/// How wide a space is when it is new, and how wide it can be, in units of the interface.
pub const SPACE: u16 = 48;
const SPACE_MOST: u16 = 1200;
/// The width of a space that takes all the room there is.
pub const FILL: u16 = 0;

impl Bar {
    /// The distance a space keeps between its neighbours; `FILL` for all there is.
    pub fn space(&self, i: Island) -> Option<u16> {
        Some(self.spaces.get(i.space()?).copied().unwrap_or(SPACE))
    }
    pub fn set_space(&mut self, i: Island, w: u16) {
        let Some(n) = i.space() else { return };
        if self.spaces.len() <= n {
            self.spaces.resize(n + 1, SPACE);
        }
        self.spaces[n] = w.min(SPACE_MOST);
    }
    /// Put a new space behind an island. `false`: there are as many as there can be.
    pub fn add_space(&mut self, after: Island) -> bool {
        let Some(new) = Island::SPACES.into_iter().find(|s| !self.order.contains(s)) else { return false };
        let at = self.order.iter().position(|o| *o == after).map_or(self.order.len(), |n| n + 1);
        self.order.insert(at, new);
        self.set_space(new, SPACE);
        true
    }
    /// Swap an island with its neighbour on that side. `false`: there is none.
    pub fn shift(&mut self, i: Island, right: bool) -> bool {
        let Some(at) = self.order.iter().position(|o| *o == i) else { return false };
        let to = if right { at + 1 } else { at.wrapping_sub(1) };
        let there = to < self.order.len();
        if there {
            self.order.swap(at, to);
        }
        there
    }
    /// The category an app belongs to.
    pub fn category_of(&self, app: &str) -> Option<usize> {
        self.categories.iter().take(CATEGORIES).position(|c| c.apps.iter().any(|a| a == app))
    }
    /// Move an app to a category, or back to the others.
    pub fn put(&mut self, app: &str, category: Option<usize>) {
        self.categories.iter_mut().for_each(|c| c.apps.retain(|a| a != app));
        if let Some(n) = category.filter(|n| *n < CATEGORIES) {
            self.category_mut(n).apps.push(app.into());
        }
    }
    pub fn category_mut(&mut self, n: usize) -> &mut Category {
        if self.categories.len() <= n {
            self.categories.resize(n + 1, Category::default());
        }
        &mut self.categories[n]
    }
    /// The categories from left to right; `None` are the apps without one.
    pub fn row(&self) -> impl Iterator<Item = Option<usize>> + '_ {
        self.category_order.iter().map(|n| (*n as usize).checked_sub(1))
    }
    /// The order with a category on the other side of its neighbour, if there is one. Only those in `seen` count.
    pub fn shifted(&self, c: Option<usize>, right: bool, seen: &[Option<usize>]) -> Option<Vec<u8>> {
        let row: Vec<_> = self.row().collect();
        let at = row.iter().position(|o| *o == c)?;
        let there = |n: &usize| seen.contains(&row[*n]);
        let to = if right { (at + 1..row.len()).find(there) } else { (0..at).rev().find(there) }?;
        let mut order = self.category_order.clone();
        crate::layout::move_item(&mut order, at, to);
        Some(order)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub clock: ScreenClock,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub tiles: crate::tiles::Tiles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Win+Space and Alt+Space show the languages of the keyboard.
    pub lang_keys: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

/// How many categories of apps there can be.
pub const CATEGORIES: usize = 4;
/// Apps that stand together, with a line between them and the rest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Category {
    pub name: String,
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// How wide `space-1`, `space-2`… are. 0: as wide as there is room.
    pub spaces: Vec<u16>,
    pub all_screens: bool,
    pub hide: Hide,
    pub reveal: Reveal,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub magnify: bool,
    pub labels: bool,
    /// The button that opens Start, before the apps.
    pub start_button: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Where they stand: 1 to 4, and 0 for the apps without a category.
    pub category_order: Vec<u8>,
    pub categories: Vec<Category>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenClock {
    pub kind: ClockKind,
    /// The one over everything can do without the day.
    pub date: bool,
    pub size: Size,
    /// Which screen it is on; one that is not there means the main one.
    pub screen: String,
    pub everywhere: bool,
    /// Where on the screen: 0 is all the way to the left or up, 1 to the right or down.
    pub x: f32,
    pub y: f32,
    /// Also over a video or a presentation. Games are left alone anyway.
    pub over_full: bool,
    pub edge: Edge,
    pub along: Along,
    /// Neither comes out nor stands where a window has its close button.
    pub off_buttons: bool,
}
impl ScreenClock {
    /// The edge it comes out at. The one with the bar is taken.
    pub fn side(&self, bar: Edge) -> Edge {
        if self.edge != bar {
            return self.edge;
        }
        match bar {
            Edge::Bottom => Edge::Top,
            Edge::Top => Edge::Bottom,
            Edge::Left => Edge::Right,
            Edge::Right => Edge::Left,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// Where a click on a notification leads, by the name Windows has for its program. See `toast::tagged`.
    pub open: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            lang_keys: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            spaces: vec![],
            all_screens: true,
            hide: Hide::Never,
            reveal: Reveal::Wave,
            reserve_space: true,
            magnify: true,
            labels: true,
            start_button: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            category_order: vec![1, 2, 3, 4, 0],
            categories: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for ScreenClock {
    fn default() -> Self {
        Self {
            kind: ClockKind::Off,
            date: true,
            size: Size::Normal,
            screen: String::new(),
            everywhere: false,
            x: 1.0,
            y: 0.0,
            over_full: true,
            edge: Edge::Top,
            along: Along::Pointer,
            off_buttons: true,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![], open: BTreeMap::new() }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            clock: section(&t, "clock"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            tiles: section(&t, "tiles"),
        };
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        self.bar.spaces.truncate(Island::SPACES.len());
        self.bar.spaces.iter_mut().for_each(|w| *w = (*w).min(SPACE_MOST));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.categories.truncate(CATEGORIES);
        let mut placed = std::collections::HashSet::new();
        self.bar.categories.iter_mut().for_each(|c| c.apps.retain(|a| placed.insert(a.clone())));
        let mut seen = std::collections::HashSet::new();
        self.bar.category_order.retain(|n| *n as usize <= CATEGORIES && seen.insert(*n));
        self.bar.category_order.extend((1..=CATEGORIES as u8).chain([0]).filter(|n| !seen.contains(n)));
        for (v, usual) in [(&mut self.clock.x, 1.0), (&mut self.clock.y, 0.0)] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { usual };
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        if !self.look.accent.is_empty() && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.tiles.repair();
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    /// What somebody begins with who has no settings yet.
    pub fn first() -> Config {
        Config::parse(include_str!("first.toml"))
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::first() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spaces_between_islands() {
        let mut b = Bar { order: vec![Island::Status, Island::Pill, Island::Apps], ..Default::default() };
        assert!(b.add_space(Island::Status) && b.add_space(Island::Pill));
        assert_eq!(b.order, [Island::Status, Island::Space1, Island::Pill, Island::Space2, Island::Apps]);
        b.set_space(Island::Space2, FILL);
        assert_eq!((b.space(Island::Space1), b.space(Island::Space2), b.space(Island::Pill)), (Some(SPACE), Some(FILL), None));
        let mut c = Config { bar: b, ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
        // A number that has become free is used again, with a fresh width.
        c.bar.set_space(Island::Space1, 200);
        c.bar.order.retain(|i| *i != Island::Space1);
        assert!(c.bar.add_space(Island::Apps));
        assert_eq!((c.bar.order.last(), c.bar.space(Island::Space1)), (Some(&Island::Space1), Some(SPACE)));
        while c.bar.add_space(Island::Apps) {}
        assert_eq!(c.bar.order.iter().filter(|i| i.space().is_some()).count(), 6);
    }
    #[test]
    fn what_is_at_an_edge_grows_away_from_it() {
        assert_eq!(Edge::ALL.iter().map(|e| e.anchor()).collect::<Vec<_>>(), [(0.5, 1.0), (0.5, 0.0), (0.0, 0.5), (1.0, 0.5)]);
        assert!(!Edge::Bottom.upright() && Edge::Right.upright());
    }
    #[test]
    fn islands_change_places() {
        let mut b = Bar { order: vec![Island::Cpu, Island::Pill, Island::Apps], ..Default::default() };
        assert!(b.shift(Island::Pill, true));
        assert_eq!(b.order, [Island::Cpu, Island::Apps, Island::Pill]);
        assert!(!b.shift(Island::Pill, true) && !b.shift(Island::Cpu, false) && !b.shift(Island::Disk, true));
        assert!(b.shift(Island::Apps, false));
        assert_eq!(b.order, [Island::Apps, Island::Cpu, Island::Pill]);
    }
    #[test]
    fn the_clock_keeps_off_the_bar() {
        let mut c = Config::parse("[clock]\nkind = \"edge\"\nx = 7.0\ny = nan\n");
        assert_eq!((c.clock.kind, c.clock.x, c.clock.y), (ClockKind::Edge, 1.0, 0.0));
        assert_eq!(c.clock.side(Edge::Bottom), Edge::Top);
        assert_eq!(c.clock.side(Edge::Top), Edge::Bottom);
        c.clock.edge = Edge::Left;
        assert_eq!((c.clock.side(Edge::Left), c.clock.side(Edge::Top)), (Edge::Right, Edge::Left));
    }
    #[test]
    fn apps_in_categories() {
        let mut c = Config::default();
        c.bar.put("telegram", Some(1));
        c.bar.put("claude", Some(0));
        c.bar.category_mut(1).name = "Messengers".into();
        assert_eq!((c.bar.category_of("telegram"), c.bar.category_of("claude"), c.bar.category_of("x")), (Some(1), Some(0), None));
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
        // An app is in one category at most, and there are no more than four.
        c.bar.put("telegram", Some(0));
        assert_eq!((c.bar.category_of("telegram"), c.bar.categories[1].apps.len()), (Some(0), 0));
        c.bar.put("telegram", None);
        c.bar.put("claude", Some(4));
        assert_eq!((c.bar.category_of("telegram"), c.bar.category_of("claude"), c.bar.categories.len()), (None, None, 2));
        let c = Config::parse("[bar]\ncategory_order = [9, 0, 2, 0]\ncategories = [{ apps = [\"a\"] }, { apps = [\"a\", \"b\"] }, {}, {}, { apps = [\"c\"] }]");
        assert_eq!((c.bar.categories.len(), c.bar.categories[1].apps.as_slice(), c.bar.category_of("c")), (4, &["b".to_string()][..], None));
        assert_eq!(c.bar.category_order, [0, 2, 1, 3, 4]);
    }
    #[test]
    fn categories_change_places() {
        let b = Bar::default();
        let all: Vec<_> = b.row().collect();
        assert_eq!(all, [Some(0), Some(1), Some(2), Some(3), None]);
        assert_eq!(b.shifted(Some(0), true, &all).unwrap(), [2, 1, 3, 4, 0]);
        // What has nothing open is not there to be passed.
        assert_eq!(b.shifted(Some(0), true, &[Some(0), None]).unwrap(), [2, 3, 4, 0, 1]);
        assert_eq!(b.shifted(None, false, &[Some(0), None]).unwrap(), [0, 1, 2, 3, 4]);
        assert_eq!((b.shifted(Some(0), false, &all), b.shifted(None, true, &all)), (None, None));
    }
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.tiles.pin("a");
        c.tiles.pin("b");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_new_installation() {
        let c = Config::load(Path::new("nowhere/config.toml"));
        assert_eq!((c.bar.hide, c.clock.kind, c.clock.along, c.tiles.on, c.general.updates), (Hide::Never, ClockKind::Edge, Along::Middle, true, true));
        // Nothing in it is misspelt, and nothing in it belongs to one computer.
        let (mine, all) = (include_str!("first.toml").parse::<toml::Table>().unwrap(), toml::Table::try_from(&c).unwrap());
        for (section, keys) in &mine {
            for (k, v) in keys.as_table().unwrap() {
                let got = &all[section][k];
                assert!(got == v || matches!((got, v), (toml::Value::Float(a), toml::Value::Float(b)) if (a - b).abs() < 1e-6), "{section}.{k}: {got}");
            }
        }
        assert!(c.bar.pins.is_none() && c.bar.categories.is_empty() && c.bar.spaces.is_empty() && c.tiles.groups.is_empty() && c.clock.screen.is_empty() && !c.general.welcomed);
        assert!(!include_str!("rustyfiles.toml").contains(":\\") && include_str!("rustyfiles.toml").parse::<toml::Table>().is_ok());
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
    }
}
