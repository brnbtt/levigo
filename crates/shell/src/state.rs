//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::badge::Badge;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{AppsOn, Badges, Config, Island, StartMenu};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_core::widgets::{Kind, Layout, Widget};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    /// The tray icons that are not on the bar.
    Overflow,
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

/// What the performance panel shows in full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Perf {
    #[default]
    Cpu,
    Memory,
    /// By its number.
    Disk(u32),
    /// The one with this letter.
    Volume(char),
    Network,
    Gpu(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Islands,
    Bar,
    /// The island on the left.
    Left,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 13] =
        [Page::General, Page::Look, Page::Islands, Page::Bar, Page::Left, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    /// What the left island should show, in one's own words.
    Wish,
    /// Of the widget that is picked: its label, and what it is about.
    Label,
    Content,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
    /// How round an island is; `Performance` stands for the panels.
    Round(Island),
    /// All of them.
    RoundAll,
    Shadow,
    Rim,
    Gap,
    Margin,
    /// The same to the sides, and inside.
    Side,
    Padding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the island on the left.
#[derive(Clone)]
pub enum Edit {
    Add(Kind),
    Remove(usize),
    Move(usize, isize),
    Change(usize, Rc<dyn Fn(&mut Widget)>),
    /// As it was before there was a file.
    Reset,
    /// Add the readings of an overlay, in its order.
    Overlay,
    /// The readings of the computer as one group, or each by itself again.
    Group(Option<smooth_core::widgets::Style>),
    /// What was last changed, back to how it was.
    Undo,
    /// The file has a mistake: write it as the bar shows it.
    Repair,
}

/// A row that is being dragged: which one, where it would go, and where it is now in the scrolled part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub from: usize,
    pub to: usize,
    pub y: f32,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    /// The Start menu of Windows, or of whoever has taken its place.
    Start,
    StartMenu(StartMenu),
    /// The menu Windows has for its volume icon, if it was clicked between these two places, or else the menu of the bar.
    VolumeMenu(f32, f32),
    Close,
    /// Takes the settings along with the pointer.
    Carry,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Airplane(bool),
    Captions,
    QuickPage(u8),
    Perf(Perf),
    /// The performance panel with this in it.
    Monitor(Perf),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Left(Edit),
    Widget(Option<usize>),
    Autostart(bool),
    Claude(Claude),
    Update,
    LookForUpdate,
    Minimize,
    /// The look of the islands as levigo comes with it, or back again.
    PlainIslands(bool),
    /// How round each of them is by itself.
    RoundEach(bool),
    /// The request for an agent: on the clipboard, or to be read.
    Request(bool),
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What stands in the corner of an app icon.
#[derive(Clone)]
pub enum Mark {
    Picture(Rc<Bitmap>),
    Count(u32),
    Dot,
}
impl PartialEq for Mark {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Mark::Picture(a), Mark::Picture(b)) => Rc::ptr_eq(a, b),
            (Mark::Count(a), Mark::Count(b)) => a == b,
            (Mark::Dot, Mark::Dot) => true,
            _ => false,
        }
    }
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    /// The island on the left, and what is wrong with its file.
    pub left: Layout,
    pub left_error: Option<String>,
    /// The left island before the last change, and what that was.
    pub left_before: Option<(smooth_core::widgets::Layout, String)>,
    /// A row of the settings on the pointer.
    pub moving: Option<Moving>,
    pub round_each: bool,
    /// How many screens there are, with a bar or without.
    pub monitors: usize,
    /// The islands before they were made plain.
    pub islands_before: Option<Box<smooth_core::config::Config>>,
    /// The wish whose request was copied.
    pub requested: Option<String>,
    /// The widget the settings show in full.
    pub picked: Option<usize>,
    /// Where the settings were taken, until the end of this run.
    /// The first lines of the files on it.
    pub texts: HashMap<String, String>,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// What programs put on their button: a small picture, and how far something has got. By window.
    pub overlays: HashMap<isize, Rc<Bitmap>>,
    pub progress: HashMap<isize, (f32, os::tasklist::State)>,
    /// The badges of packaged apps.
    pub badges: HashMap<String, Badge>,
    /// When each app was last in front, and when this program started. What came later is news.
    pub seen: HashMap<String, i64>,
    pub since: i64,
    /// Balloons, which are in no list of Windows: whose, and when.
    pub balloons: Vec<(String, i64)>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    /// Only while the performance panel is open, with the last minute of each of its lines.
    pub perf: Option<Box<os::perf::Detail>>,
    pub traces: HashMap<String, VecDeque<f32>>,
    pub chosen: Perf,
    /// The graphics cards, while one is on the bar.
    pub gpus: Vec<os::perf::Gpu>,
    /// What Afterburner and RTSS know, and the last minute of what is on the bar.
    pub sensors: Vec<smooth_core::sensors::Reading>,
    pub measured: HashMap<String, VecDeque<f32>>,
    /// What StartAllBack is set to, if it is here.
    pub startallback: Option<u32>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    /// Which of the pages of tiles in Quick settings.
    pub quick_page: u8,
    /// Live captions of Windows are on.
    pub captions: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            left: Layout::before(&cfg.bar),
            left_error: None,
            left_before: None,
            moving: None,
            round_each: false,
            monitors: 1,
            islands_before: None,
            requested: None,
            picked: None,
            texts: Default::default(),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            overlays: Default::default(),
            progress: Default::default(),
            badges: Default::default(),
            seen: Default::default(),
            since: os::util::now(),
            balloons: vec![],
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            perf: None,
            traces: Default::default(),
            chosen: Perf::Cpu,
            gpus: vec![],
            sensors: vec![],
            measured: Default::default(),
            startallback: None,
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            quick_page: 0,
            captions: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let media = self.has(Kind::Media);
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if media && self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if media && self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// This window is in front now. Whatever its app and the one before it had to say until now was seen. What an app has put on its icon
    /// itself stays until the app takes it away, as on the taskbar of Windows.
    pub fn came_forward(&mut self, h: isize, now: i64) {
        for w in [self.active, h] {
            if let Some(id) = self.owner.get(&w).cloned() {
                self.balloons.retain(|b| b.0 != id);
                self.seen.insert(id, now);
            }
        }
        self.active = h;
        self.attention.remove(&h);
    }
    /// The mark on the icon of an app: the picture it has chosen itself, the badge it gave to Windows, or how many notifications
    /// have come since it was last in front.
    pub fn mark(&self, t: &Task) -> Option<Mark> {
        let style = self.cfg.alerts.badges;
        if style == Badges::Off {
            return None;
        }
        if let Some(b) = t.windows.iter().find_map(|w| self.overlays.get(w)) {
            return Some(Mark::Picture(b.clone()));
        }
        let news = || {
            if self.owner.get(&self.active) == Some(&t.id) || self.cfg.alerts.muted.contains(&t.id) {
                return 0;
            }
            let since = self.seen.get(&t.id).map_or(self.since, |s| (*s).max(self.since));
            let notes = self.notes.iter().filter(|n| n.at > since && !self.cfg.alerts.muted.contains(&n.aumid) && self.sender(n) == t.id).count();
            (notes + self.balloons.iter().filter(|b| b.1 > since && b.0 == t.id).count()) as u32
        };
        let badge = self.badges.get(&t.id).copied().or_else(|| Some(news()).filter(|n| *n > 0).map(Badge::Count)).or_else(|| self.alert(t).then_some(Badge::Dot))?;
        Some(match badge {
            Badge::Count(n) if style == Badges::Count => Mark::Count(n),
            _ => Mark::Dot,
        })
    }
    /// How far the app has got with something, if it says so.
    pub fn progress(&self, t: &Task) -> Option<(f32, os::tasklist::State)> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).find(|p| p.1 != os::tasklist::State::None).copied()
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w))
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// Whether a widget of this kind is on the left.
    pub fn has(&self, k: Kind) -> bool {
        self.left.widgets.iter().any(|w| w.kind == k)
    }
    /// The graphics card with this in its name and its number, or else the one with the most memory of its own.
    pub fn gpu_of(&self, card: &str) -> Option<(usize, &os::perf::Gpu)> {
        let all = || self.gpus.iter().enumerate();
        let card = card.to_lowercase();
        all().find(|g| !card.is_empty() && g.1.name.to_lowercase().contains(&card)).or_else(|| all().max_by_key(|g| g.1.dedicated))
    }
    pub fn start_menu(&self) -> StartMenu {
        StartMenu::now(self.cfg.general.start, self.startallback)
    }
    /// The tray icons on the bar, in the order they were pinned.
    pub fn tray_pinned(&self) -> impl Iterator<Item = usize> + '_ {
        self.cfg.bar.tray_pins.iter().filter_map(|key| self.tray.iter().position(|t| t.available() && t.pin_key == *key))
    }
    /// The others, which wait behind the arrow.
    pub fn tray_behind(&self) -> impl Iterator<Item = usize> + '_ {
        self.tray.iter().enumerate().filter(|(_, t)| t.available() && !self.cfg.bar.tray_pins.contains(&t.pin_key)).map(|t| t.0)
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor, shape: 1.6 });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn an_icon_shows_what_came_since_its_app_was_in_front() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.since = 100;
        st.owner = [(1, "chat".into()), (2, "other".into())].into();
        let t = Task { id: "chat".into(), windows: vec![1], pinned: false };
        let note = |id, at| os::notify::Note { id, app: "Chat".into(), aumid: "chat".into(), title: String::new(), body: String::new(), at, face: None, link: None };
        let count = |st: &State| match st.mark(&t) {
            Some(Mark::Count(n)) => n as i32,
            Some(_) => -1,
            None => 0,
        };
        st.notes = vec![note(1, 90), note(2, 110), note(3, 120)];
        assert_eq!(count(&st), 2, "what was there before the start is old");
        st.balloons.push(("chat".into(), 130));
        assert_eq!(count(&st), 3);
        st.seen.insert("chat".into(), 115);
        assert_eq!(count(&st), 2);
        st.active = 1;
        assert_eq!(count(&st), 0, "the user is looking at it");
        st.active = 2;
        st.cfg.alerts.muted = vec!["chat".into()];
        assert_eq!(count(&st), 0);
        st.badges.insert("chat".into(), Badge::Count(7));
        assert_eq!(count(&st), 7, "its own badge counts for more");
        st.cfg.alerts.badges = Badges::Dot;
        assert_eq!(count(&st), -1);
        st.cfg.alerts.badges = Badges::Off;
        assert_eq!(count(&st), 0);
        // Asking for attention without a number.
        (st.cfg.alerts.badges, st.badges, st.attention) = (Badges::Count, Default::default(), [1].into());
        assert_eq!(count(&st), -1);
    }
    #[test]
    fn what_was_said_is_gone_once_its_app_was_in_front() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.since = 100;
        // Sent under a name below the one of the app, as unpackaged programs do.
        st.apps = vec![os::apps::App { id: "com.chat".into(), name: "Chat".into(), ..Default::default() }];
        st.owner = [(1, "com.chat".into()), (2, "other".into())].into();
        let t = Task { id: "com.chat".into(), windows: vec![1], pinned: false };
        let note = |id, at| os::notify::Note { id, app: "Chat".into(), aumid: "com.chat.window".into(), title: "x".into(), body: String::new(), at, face: None, link: None };
        st.came_forward(2, 105);
        st.notes = vec![note(1, 110)];
        st.balloons = vec![("com.chat".into(), 111)];
        st.attention.insert(1);
        assert!(matches!(st.mark(&t), Some(Mark::Count(2))) && st.alert(&t));
        st.came_forward(1, 120);
        assert!(st.mark(&t).is_none() && !st.alert(&t), "seen, and no longer amber");
        // One more while it is in front, then somebody goes elsewhere, and the list is read again.
        st.notes.push(note(2, 130));
        assert!(st.mark(&t).is_none());
        st.came_forward(2, 140);
        st.notes = vec![note(1, 110), note(2, 130)];
        assert!(st.mark(&t).is_none(), "what was seen does not come back");
        st.notes.push(note(3, 150));
        assert!(matches!(st.mark(&t), Some(Mark::Count(1))));
        // The app's own picture is the app's to take away.
        st.overlays.insert(1, Bitmap::new(1, 1, vec![255; 4]));
        st.came_forward(1, 160);
        assert!(matches!(st.mark(&t), Some(Mark::Picture(_))));
        st.overlays.remove(&1);
        assert!(st.mark(&t).is_none());
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
