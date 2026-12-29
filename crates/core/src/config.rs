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

choice!(Edge { Bottom, Top });
choice!(
    /// Where Smooth runs.
    Place { Top, Taskbar, Both }
);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Top,
    Taskbar,
}
impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Top => "top",
            Role::Taskbar => "taskbar",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" => Some(Role::Top),
            "taskbar" => Some(Role::Taskbar),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct PlaceFile {
    place: Place,
}
impl Default for PlaceFile {
    fn default() -> Self {
        Self { place: Place::Top }
    }
}
impl Place {
    pub fn parse(text: &str) -> Place {
        toml::from_str::<PlaceFile>(text).map_or(Place::Top, |f| f.place)
    }
    pub fn load(path: &Path) -> Place {
        crate::store::read(path).map_or(Place::Top, |t| Self::parse(&t))
    }
    pub fn save(self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(&PlaceFile { place: self }).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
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
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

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
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Spotify,
    Tray,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Spotify,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the clock/status are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Those with a bar when not all have one, counted from the main one: 1, 2, 3.
    pub screens: Vec<u8>,
    /// Only with a bar on more than one screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// Stay at the bottom of the desktop, coming to the front while something is open.
    pub desktop: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// Drive letters shown on the disk island; empty shows only the Windows drive.
    pub disks: Vec<String>,
    /// Show removable drives automatically while connected.
    pub usb: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    /// A bar on the first `n` screens, or on all of them.
    pub fn use_screens(&mut self, n: Option<u8>) {
        self.all_screens = n.is_none();
        self.screens = (1..=n.unwrap_or(1)).collect();
    }
    pub fn many_screens(&self) -> bool {
        self.all_screens || self.screens.len() > 1
    }
    /// Which of the `n` connected screens get a bar, counted from 0. If the chosen ones are not there, the main one.
    pub fn on_screens(&self, n: usize) -> Vec<usize> {
        let v: Vec<usize> = (0..n).filter(|i| self.all_screens || self.screens.iter().any(|s| *s as usize == i + 1)).collect();
        if v.is_empty() {
            (0..n.min(1)).collect()
        } else {
            v
        }
    }
    /// Give one of the `n` connected screens a bar or take it away. The last one stays, and so do screens that are not connected.
    pub fn toggle_screen(&mut self, i: usize, n: usize) {
        let mut v = self.on_screens(n);
        if !v.contains(&i) {
            v.push(i);
        } else if v.len() > 1 {
            v.retain(|x| *x != i);
        }
        let away = self.screens.iter().copied().filter(|s| !self.all_screens && *s as usize > n);
        self.screens = v.iter().map(|x| *x as u8 + 1).chain(away).collect();
        self.screens.sort_unstable();
        self.all_screens = false;
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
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
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    pub antigravity: bool,
    pub muse: bool,
    pub grok: bool,
    /// Ask Codex, Claude, Antigravity, Muse and Grok directly for their limits.
    pub live: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// By account. Missing means use `number`.
    pub numbers: BTreeMap<String, Number>,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: false,
            win_key: false,
            alt_tab: false,
            media_keys: false,
            clips_key: false,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: true,
            updates: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            glass: Glass::Wallpaper,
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
            edge: Edge::Top,
            order: vec![Ai, Network, Disk, Pill, Cpu, Gpu, Memory, Spotify, Status],
            all_screens: true,
            screens: vec![1],
            apps_on: AppsOn::Everywhere,
            floating_panels: true,
            desktop: true,
            hide: Hide::Never,
            reserve_space: false,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            disks: vec![],
            usb: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: false, calendar: true, focus_minutes: 25 }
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
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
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
        Self {
            t3: true,
            claude: true,
            codex: true,
            antigravity: true,
            muse: true,
            grok: true,
            live: true,
            sources: vec![],
            number: Number::Fullest,
            numbers: BTreeMap::new(),
            count: Count::Left,
            detail: Detail::Names,
            warn: true,
            accounts: BTreeMap::new(),
        }
    }
}
impl Ai {
    /// Which limit stands for this account.
    pub fn number_for(&self, id: &str) -> Number {
        self.numbers.get(id).copied().unwrap_or(self.number)
    }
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
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.screens.retain(|s| *s > 0);
        self.bar.screens.sort_unstable();
        self.bar.screens.dedup();
        if self.bar.screens.is_empty() {
            self.bar.screens.push(1);
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn taskbar() -> Config {
        let mut c = Config::default();
        c.general.replace_taskbar = true;
        c.general.win_key = true;
        c.general.alt_tab = true;
        c.general.media_keys = true;
        c.general.clips_key = true;
        c.bar.edge = Edge::Bottom;
        c.bar.desktop = false;
        c.bar.reserve_space = true;
        c.bar.floating_panels = false;
        c.bar.order = vec![Island::Pill, Island::Apps, Island::Status];
        c.home.notifications = true;
        c
    }
    /// Take over what belongs to the person and not to the bar: language, size, colours.
    pub fn look_like(&mut self, other: &Config) {
        let (g, o) = (&mut self.general, &other.general);
        (g.language, g.name, g.size, g.clock, g.week_starts_monday) = (o.language.clone(), o.name.clone(), o.size, o.clock, o.week_starts_monday);
        self.look = other.look.clone();
        self.weather = other.weather.clone();
        (self.bar.all_screens, self.bar.screens) = (other.bar.all_screens, other.bar.screens.clone());
    }
    pub fn load(path: &Path) -> Config {
        Self::load_for(path, Role::Top)
    }
    pub fn load_for(path: &Path, role: Role) -> Config {
        let Some(t) = crate::store::read(path) else {
            return match role {
                Role::Top => Config::default(),
                Role::Taskbar => Config::taskbar(),
            };
        };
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
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn the_second_bar_takes_the_look_and_keeps_its_place() {
        let mut top = Config::default();
        (top.general.language, top.look.accent) = ("pt".into(), "#ff8866".into());
        let mut bar = Config::taskbar();
        bar.look_like(&top);
        assert_eq!((bar.general.language.as_str(), &bar.look), ("pt", &top.look));
        assert!(bar.general.replace_taskbar && !bar.bar.desktop && bar.bar.edge == Edge::Bottom);
    }

    #[test]
    fn a_bar_on_one_two_or_the_chosen_screens() {
        let mut b = Config::default().bar;
        assert_eq!((b.on_screens(3), b.many_screens()), (vec![0, 1, 2], true));
        b.use_screens(Some(1));
        assert_eq!((b.on_screens(3), b.many_screens()), (vec![0], false));
        b.use_screens(Some(3));
        assert_eq!((b.on_screens(2), b.on_screens(4)), (vec![0, 1], vec![0, 1, 2]), "the third one gets its bar once it is there");
        b.toggle_screen(0, 2);
        assert_eq!((b.on_screens(2), b.on_screens(3)), (vec![1], vec![1, 2]));
        b.toggle_screen(1, 2);
        assert_eq!(b.on_screens(2), [1], "one bar always stays");
        assert_eq!(b.on_screens(1), [0], "and the chosen screen may be unplugged");
        b.use_screens(None);
        b.toggle_screen(1, 3);
        assert_eq!((b.all_screens, b.on_screens(3)), (false, vec![0, 2]));
        assert!(b.on_screens(0).is_empty());
        assert_eq!(Config::parse("[bar]\nall_screens = false").bar.on_screens(2), [0], "as it was before there was a choice");
        assert_eq!(Config::parse("[bar]\nscreens = [2, 0, 2]").bar.screens, [2]);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = false;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Status] {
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
    fn per_account_number_falls_back_to_general() {
        let ai = Config::parse("[ai]\nnumber = \"session\"\n[ai.numbers]\ncodex = \"week\"\nmuse = \"fullest\"\n").ai;
        assert_eq!(ai.number_for("codex"), Number::Week);
        assert_eq!(ai.number_for("muse"), Number::Fullest);
        assert_eq!(ai.number_for("claude"), Number::Session);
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
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn place_parses_and_falls_back_to_top() {
        assert_eq!(Place::parse("place = \"top\""), Place::Top);
        assert_eq!(Place::parse("place = \"taskbar\""), Place::Taskbar);
        assert_eq!(Place::parse("place = \"both\""), Place::Both);
        assert_eq!(Place::parse("place = \"mars\""), Place::Top);
        assert_eq!(Place::parse("not toml ["), Place::Top);
        assert_eq!(Place::parse(""), Place::Top);
    }
    #[test]
    fn taskbar_defaults_differ_from_top() {
        let t = Config::taskbar();
        assert!(t.general.replace_taskbar && t.general.win_key && t.general.alt_tab && t.general.media_keys && t.general.clips_key);
        assert_eq!((t.bar.edge, t.bar.desktop, t.bar.reserve_space, t.bar.floating_panels), (Edge::Bottom, false, true, false));
        assert_eq!(t.bar.order, [Island::Pill, Island::Apps, Island::Status]);
        assert!(t.home.notifications);
    }
}
