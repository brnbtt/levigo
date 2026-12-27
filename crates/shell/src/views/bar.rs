//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::widgets::{Kind as W, Piece, Style, Widget};
use smooth_core::{rect, Rect};

/// How high the islands are, and how much of the bar an app takes, with as much room inside as the user likes.
pub fn height(st: &State) -> f32 {
    (38.0 + 8.0 * st.cfg.bar.padding).round()
}
pub fn slot(st: &State) -> f32 {
    (34.0 + 8.0 * st.cfg.bar.padding).round()
}
/// One tray icon.
pub const TRAY: f32 = 30.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
pub struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
    /// How much of the usual room there is around things.
    pad: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    /// Room that is there only to look at.
    fn room(&mut self, w: f32) {
        self.x += (w * self.pad).round();
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: height(st), pad: st.cfg.bar.padding };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), height(st))
}
/// How wide the widget is on the bar, for the settings.
pub fn width(st: &State, sh: &Shared, w: &Widget) -> f32 {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: height(st), pad: st.cfg.bar.padding };
    reading(&mut f, st, w);
    f.x
}
/// The widget alone, at the left of the area.
pub fn sample(ui: &mut Ui, w: &Widget) {
    let (st, c, sh) = (ui.st, ui.c, ui.p.shared());
    let h = ui.p.area().h;
    reading(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, pad: st.cfg.bar.padding }, st, w);
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h, pad: st.cfg.bar.padding }, st, ctx, i);
}

/// The disk a widget is about: the one with its letter, or the first.
fn disk<'x>(st: &'x State, w: &Widget) -> Option<&'x smooth_platform::stats::Disk> {
    let letter = w.drive.chars().next().map(|c| c.to_ascii_uppercase());
    match letter {
        Some(l) => st.stats.disks.iter().find(|d| d.letter == l),
        None => st.stats.disks.first(),
    }
}
/// The date and the minutes of the day a clock shows.
fn moment(st: &State, w: &Widget) -> (Date, i64) {
    let t = w.zone.map_or(st.now, |z| utc(st) + (z * 3600.0) as i64);
    (Date::of(t), minutes(t))
}
/// What a widget says, in words.
fn detail(st: &State, w: &Widget) -> String {
    let s = &st.stats;
    match w.kind {
        W::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        W::Cpu => {
            let heat = sensed(st, w).filter(|_| w.shows(Piece::Detail)).map(|r| r.text().0);
            [Some(percent(s.cpu)), heat].into_iter().flatten().collect::<Vec<_>>().join(", ")
        }
        W::Gpu => st
            .gpu_of(&w.card)
            .map_or(String::new(), |(_, g)| [Some(g.name.clone()), g.load.map(percent), g.temperature.map(|t| format!("{} °C", t.round()))].into_iter().flatten().collect::<Vec<_>>().join(", ")),
        W::Sensor => sensed(st, w).map_or(String::new(), |r| format!("{}: {}", r.name, r.text().0)),
        W::Weather => st.weather.as_ref().map_or(String::new(), |w| degrees(st, w.temp)),
        W::Disk => disk(st, w).map_or(String::new(), |d| match w.what.unwrap_or(DiskShows::Free) {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        W::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        W::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        W::ScreenTime => span(st.screen.total(Date::of(st.now))),
        W::Clock => st.clock(moment(st, w).1),
        W::Text => w.text.clone(),
        W::File => st.texts.get(&w.path).cloned().unwrap_or_default(),
        _ => String::new(),
    }
}

/// What the pill says, in words, and what it opens.
fn says(st: &State) -> Option<(String, Act)> {
    Some(match st.pill() {
        Pill::Toast => {
            let t = st.toast.as_ref()?;
            (
                format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                match &t.to {
                    To::Sender => Act::NoteOpen(t.note.id),
                    To::Update => Act::Open(What::Update),
                },
            )
        }
        Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
        Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
        Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
        // The date next to it is enough.
        Pill::Idle => return None,
        _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
    })
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// What the pill has to say, as one button. Where nothing plays and nothing happens there is nothing.
fn live(f: &mut Flow, st: &State) {
    let Some((label, act)) = says(st) else { return };
    let mut width = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h, pad: f.pad };
    pill(&mut width, st);
    let r = rect(f.x, 0.0, width.x, f.h);
    if let Some(ui) = &mut f.ui {
        // Below the buttons it has itself.
        let s = ui.spot(r, &label, r.h / 2.0 * st.cfg.bar.round.left.max(0.4), act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.take = st.shot.map(|s| s.id).filter(|_| st.pill() == Pill::Shot);
    }
    pill(f, st);
}

/// The arrow to the icons in the background, and those that are pinned.
fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = st.tray_pinned().collect();
    // On a narrow screen the last ones wait behind the arrow too.
    let room = ((ctx.w * 0.18 / TRAY) as usize).max(2);
    if st.tray_behind().next().is_some() || pins.len() > room {
        f.add(28.0, |ui, r| {
            let glyph = if ui.st.cfg.bar.edge == smooth_core::config::Edge::Bottom { g::UP } else { g::DOWN };
            let q = r.center(28.0, 32.0);
            ui.out.sprites.push(Sprite { key: "arrow".into(), r: q.center(16.0, 16.0), draw: Drawn::Arrow(glyph, ui.c.text), magnify: false });
            let s = ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Overflow));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.tip = Some(tr("Show hidden icons").into());
        });
    }
    for &i in &pins[..pins.len().min(room)] {
        f.add(TRAY, |ui, r| super::quick::tray_icon(ui, i, r.center(TRAY, 32.0)));
    }
}

/// One button among several of an island: what it is called and shows, what it does, and what a right click does.
struct Chunk<'x> {
    label: &'x str,
    detail: String,
    tip: Option<String>,
    act: Act,
    alt: Act,
    pad: f32,
}
fn chunk(f: &mut Flow, k: Chunk, draw: impl FnOnce(&mut Flow)) {
    let from = f.x;
    f.room(k.pad);
    draw(f);
    f.room(k.pad);
    let r = rect(from, f.h / 2.0 - 16.0, f.x - from, 32.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, k.label, 11.0f32.max(k.pad + 3.0), k.act);
        (s.alt, s.detail, s.tip) = (k.alt, k.detail, k.tip);
    }
}

/// Tray icons, one button for microphone, network, sound and battery, and the clock.
fn status(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let day = Date::of(st.now);
    let bar = || Act::Open(What::Menu(Menu::Bar));
    f.room(6.0);
    tray(f, st, ctx);
    let name = if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name };
    let loud = if st.sound.muted { tr("Muted").to_string() } else { percent(st.sound.volume) };
    let device = st.sound.devices.iter().find(|d| d.id == st.sound.device).map_or(tr("Volume"), |d| &d.name);
    let mut says = vec![];
    for (apps, what) in [(&st.in_use.microphone, tr("{} is listening")), (&st.in_use.camera, tr("{} is watching"))] {
        says.extend(apps.first().map(|a| what.replace("{}", &st.app_name(a))));
    }
    says.extend([name.to_string(), format!("{device}: {loud}")]);
    says.extend(st.battery.as_ref().map(|b| smooth_core::i18n::percent(b.percent)));
    let from = f.x;
    let (pad, gap) = (9.0, 9.0);
    // Where the volume is, for the right button.
    let around = (pad * f.pad).round();
    let before = |on: bool, w: f32| if on { w + 2.0 + gap } else { 0.0 };
    let sound = around + before(!st.in_use.microphone.is_empty(), 13.0) + before(!st.in_use.camera.is_empty(), 13.0) + before(true, 15.0);
    let alt = Act::VolumeMenu(sound - gap / 2.0, sound + 17.0 + gap / 2.0);
    chunk(f, Chunk { label: tr("Quick settings"), detail: says.join(", "), tip: Some(says.join(" · ")), act: Act::Toggle(What::Quick(Quick::Main)), alt, pad }, |f| {
        if !st.in_use.microphone.is_empty() {
            f.icon(g::MIC, 13.0, c.warn);
            f.gap(gap);
        }
        if !st.in_use.camera.is_empty() {
            f.icon(g::CAMERA, 13.0, c.good);
            f.gap(gap);
        }
        f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
        f.gap(gap);
        debug_assert!((f.x - from - sound).abs() < 0.1);
        f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
        if let Some(b) = &st.battery {
            f.gap(gap);
            f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
        }
    });
    let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
    chunk(f, Chunk { label: tr("Home"), detail: now, tip: Some(smooth_core::i18n::capital(&smooth_core::i18n::long_date(day))), act: Act::Toggle(What::Home), alt: bar(), pad: 9.0 }, |f| {
        f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
        f.gap(7.0);
        f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
    });
    if st.cfg.bar.order.contains(&Island::ShowDesktop) {
        let name = super::settings::island_name(Island::ShowDesktop);
        chunk(f, Chunk { label: name, detail: String::new(), tip: Some(name.into()), act: Act::ShowDesktop, alt: bar(), pad: 7.0 }, |f| f.icon(g::SCREEN, 15.0, c.text));
    }
    f.room(6.0);
}

/// What a click on a widget does.
fn opens(st: &State, w: &Widget) -> Act {
    let widget = |i| Act::Toggle(What::Widget(i));
    match w.kind {
        _ if st.app(&w.open).is_some() => Act::App(w.open.clone()),
        _ if !w.open.is_empty() => Act::Url(w.open.clone()),
        W::Cpu => Act::Monitor(Perf::Cpu),
        W::Gpu => Act::Monitor(Perf::Gpu(st.gpu_of(&w.card).map_or(0, |g| g.0))),
        W::Memory => Act::Monitor(Perf::Memory),
        W::Disk => Act::Monitor(Perf::Volume(disk(st, w).map_or('C', |d| d.letter))),
        W::Network => Act::Monitor(Perf::Network),
        W::Sensor => Act::Monitor(if w.sensor().starts_with("GPU") {
            Perf::Gpu(st.gpu_of("").map_or(0, |g| g.0))
        } else if w.sensor().contains("RAM") {
            Perf::Memory
        } else {
            Perf::Cpu
        }),
        W::Weather => Act::Toggle(What::Weather),
        W::Media | W::Clock => Act::Toggle(What::Home),
        W::Ai => widget(Island::Ai),
        W::Github => widget(Island::Github),
        W::ScreenTime => widget(Island::ScreenTime),
        W::Wallpaper => widget(Island::Wallpaper),
        W::File if !w.path.is_empty() => Act::Url(w.path.clone()),
        W::File | W::Text | W::Launch | W::Divider | W::Space => Act::None,
    }
}
/// Whether there is anything to show of it.
/// What a sensor widget is about, while somebody measures it.
fn sensed<'x>(st: &'x State, w: &Widget) -> Option<&'x smooth_core::sensors::Reading> {
    st.sensors.iter().find(|r| r.name.eq_ignore_ascii_case(w.sensor()))
}
fn there(st: &State, w: &Widget) -> bool {
    match w.kind {
        W::Sensor => sensed(st, w).is_some(),
        W::Weather => st.weather.is_some(),
        W::Media => st.pill() != Pill::Idle,
        _ => true,
    }
}
/// The island on the left: the widgets of its file, as many as there is room for. What happens stands where the media
/// are, or at the end if they are not wanted: a notification has to go somewhere, and there nothing has to move for it.
fn left(f: &mut Flow, st: &State, ctx: Ctx) {
    let media = Widget::new(W::Media);
    let mut list: Vec<&Widget> = st.left.widgets.iter().take(ctx.parts).filter(|w| there(st, w)).collect();
    if !list.iter().any(|w| w.kind == W::Media) && there(st, &media) {
        list.push(&media);
    }
    let c = f.c;
    let line = |f: &mut Flow| f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 20.0), 0.0, c.line));
    let last = list.len();
    let apart = |k: Option<&&Widget>| k.is_some_and(|w| !matches!(w.kind, W::Divider | W::Space));
    for (n, w) in list.iter().enumerate() {
        match w.kind {
            W::Media => {
                let from = f.x;
                if n > 0 && apart(list.get(n - 1)) {
                    f.gap(4.0);
                    line(f);
                }
                live(f, st);
                if apart(list.get(n + 1)) {
                    line(f);
                    f.gap(4.0);
                }
                let r = rect(from, 0.0, f.x - from, f.h);
                if let Some(ui) = &mut f.ui {
                    ui.out.live = Some(r);
                }
                continue;
            }
            W::Divider => {
                f.gap(5.0);
                line(f);
                f.gap(5.0);
                continue;
            }
            W::Space => {
                f.gap(w.width.unwrap_or(12.0));
                continue;
            }
            _ => {}
        }
        f.room(if n == 0 { 6.0 } else { 0.0 });
        let style = w.style();
        let near = |k: Option<&&Widget>| style.is_some() && k.is_some_and(|k| k.style() == style);
        if style == Some(Style::Plate) {
            if near(n.checked_sub(1).and_then(|n| list.get(n))) {
                f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 12.0), 0.0, c.line));
            } else {
                let mut m = Flow { ui: None, sh: f.sh, c, x: 0.0, h: f.h, pad: 1.0 };
                for (i, w) in list[n..].iter().take_while(|w| w.style() == style).enumerate() {
                    m.x += if i > 0 { 1.0 } else { 0.0 };
                    m.gap(8.0);
                    reading(&mut m, st, w);
                    m.gap(8.0);
                }
                let r = rect(f.x, f.h / 2.0 - 14.0, m.x, 28.0);
                if let Some(ui) = &mut f.ui {
                    ui.p.fill(r, 9.0, c.card);
                }
            }
        }
        let what = detail(st, w);
        // Without words on it, it says them when pointed at.
        let tip = match w.kind {
            W::Ai if st.cfg.ai.detail == Detail::Rings => Some(what.clone()),
            W::Gpu | W::Disk | W::Sensor => Some(what.clone()),
            W::Launch => Some(launches(st, w)),
            _ => None,
        };
        let label = if w.kind == W::Sensor {
            w.sensor()
        } else if w.label.is_empty() {
            super::settings::kind_name(w.kind)
        } else {
            &w.label
        };
        // The distances within a group make it one, so they stay whatever the islands have.
        let pad = f.pad;
        if style.is_some() {
            f.pad = 1.0;
        }
        chunk(f, Chunk { label, detail: what, tip, act: opens(st, w), alt: Act::Open(What::Menu(Menu::Bar)), pad: if style.is_some() { 8.0 } else { 9.0 } }, |f| reading(f, st, w));
        f.pad = pad;
        f.room(if n + 1 == last { 6.0 } else { 0.0 });
    }
}
/// What a shortcut leads to, in words.
fn launches(st: &State, w: &Widget) -> String {
    if !w.label.is_empty() {
        w.label.clone()
    } else if st.app(&w.open).is_some() {
        st.app_name(&w.open)
    } else if w.open.contains("://") {
        w.open.split("//").nth(1).unwrap_or(&w.open).split('/').next().unwrap_or("").into()
    } else {
        smooth_platform::util::file_stem(&w.open)
    }
}

/// A value that wants to be seen: how far it is above the limit. `far`: from there on it is bad.
fn stands_out(c: &Palette, v: f32, limit: Option<f32>, far: f32) -> Option<Color> {
    let over = v - limit?;
    (over >= 0.0).then_some(if over >= far { c.bad } else { c.warn })
}
/// A text, the widest it gets, and its colour if it is not the usual one.
type Cell = (String, String, Option<Color>);
fn widest(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect()
}
/// What a reading says in a group: its name and its values.
fn cells(st: &State, w: &Widget) -> (String, Vec<Cell>) {
    let c = &st.pal;
    let (value, detail) = (w.shows(Piece::Value), w.shows(Piece::Detail));
    let load = |v: Option<f32>, col| (v.map_or("–".into(), percent), "88%".into(), col);
    let heat = |t: f32| (format!("{t:.0}°C"), "88°C".into(), stands_out(c, t, w.limit(), 10.0));
    let mut out: Vec<Cell> = vec![];
    let name = match w.kind {
        W::Cpu => {
            out.extend(value.then(|| load(Some(st.stats.cpu), None)));
            out.extend(sensed(st, w).filter(|_| detail).map(|r| if r.unit == "°C" { heat(r.value) } else { (r.text().0, r.text().1, None) }));
            "CPU".into()
        }
        W::Gpu => {
            let g = st.gpu_of(&w.card).map(|g| g.1);
            out.extend(value.then(|| load(g.and_then(|g| g.load), None)));
            out.extend(g.and_then(|g| g.temperature).filter(|_| detail).map(heat));
            "GPU".into()
        }
        W::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            let col = stands_out(c, v * 100.0, w.limit(), 5.0);
            out.extend(value.then(|| load(Some(v), col)));
            out.extend(detail.then(|| (bytes(s.mem_used), widest(&bytes(s.mem_total)), None)));
            "RAM".into()
        }
        W::Disk => {
            let d = disk(st, w).cloned().unwrap_or_default();
            let free = w.what.unwrap_or(DiskShows::Free) == DiskShows::Free;
            let used = if d.total > 0 { 100.0 - d.free as f32 / d.total as f32 * 100.0 } else { 0.0 };
            let col = stands_out(c, used, w.limit(), 5.0).filter(|_| free);
            out.extend(value.then(|| if free { (bytes(d.free), widest(&bytes(d.free)), col) } else { load(Some(d.busy), None) }));
            out.extend(detail.then(|| (if free { tr("free") } else { tr("active") }.into(), String::new(), Some(c.dim))));
            if w.drive.is_empty() {
                "DISK".into()
            } else {
                format!("{}:", d.letter)
            }
        }
        _ => {
            let r = sensed(st, w);
            let (t, wide) = r.map_or(("–".into(), "88".into()), |r| r.text());
            let col = r.filter(|r| r.unit == "°C").and_then(|r| stands_out(c, r.value, w.limit(), 10.0));
            out.extend(value.then_some((t, wide, col)));
            smooth_core::sensors::short(w.sensor()).into()
        }
    };
    let name = if w.label.is_empty() { name } else { w.label.clone() };
    (if w.shows(Piece::Label) { name } else { String::new() }, out)
}
/// One reading of a group. The numbers end where they ended before, so nothing beside them moves.
fn quiet(f: &mut Flow, st: &State, w: &Widget, style: Style) {
    let c = f.c;
    let (name, cells) = cells(st, w);
    let ink = w.tint().unwrap_or(c.dim);
    let (small, size) = if style == Style::Stacked { (9.5, 12.5) } else { (11.0, 13.0) };
    let wide = |s: &str, size: f32| f.sh.measure(s, size, 600, None).0.ceil() + 1.0;
    // The place is that of two digits. Three, such as 100%, reach into the room before them, a little smaller, and move nothing.
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).count();
    let more = |x: &Cell| digits(&x.1) == 2 && digits(&x.0) == 3;
    let w: Vec<f32> = cells.iter().map(|x| if more(x) { wide(&x.1, size) } else { wide(&x.0, size).max(wide(&x.1, size)) }).collect();
    let values = w.iter().sum::<f32>() + 6.0 * (w.len().max(1) - 1) as f32;
    let label = if name.is_empty() { 0.0 } else { wide(&name, small) };
    let paint = |ui: &mut Ui, mut r: Rect, left: bool| {
        for (n, (cell, w)) in cells.iter().zip(&w).enumerate() {
            let (s, _, col) = cell;
            r.cut_left(if n > 0 { 6.0 } else { 0.0 });
            let q = r.cut_left(*w);
            let weight = if *col == Some(c.dim) { 400 } else { 600 };
            // Below a name they begin with it.
            let put = if left && n == 0 { Ui::text } else { Ui::right };
            if more(cell) {
                let q = if left && n == 0 { rect(q.x, q.y, q.w + 5.0, q.h) } else { rect(q.x - 5.0, q.y, q.w + 5.0, q.h) };
                put(ui, s, q, size - 1.0, weight, col.unwrap_or(c.text));
            } else {
                put(ui, s, q, size, weight, col.unwrap_or(c.text));
            }
        }
    };
    if style == Style::Stacked && label > 0.0 && !cells.is_empty() {
        f.add(label.max(values), |ui, r| {
            ui.text(&name, rect(r.x, r.cy() - 15.0, r.w, 13.0), small, 600, ink);
            paint(ui, rect(r.x, r.cy() - 3.0, r.w, 18.0), true);
        });
        return;
    }
    if label > 0.0 {
        f.add(label, |ui, r| ui.text(&name, r, small, 600, ink));
        f.gap(if cells.is_empty() { 0.0 } else { 7.0 });
    }
    f.add(values, |ui, r| paint(ui, r, false));
}

/// One widget. Each piece keeps its distance from the one before it.
pub fn reading(f: &mut Flow, st: &State, w: &Widget) {
    if let Some(s) = w.style() {
        return quiet(f, st, w, s);
    }
    let mut c = f.c;
    if let Some(own) = w.tint() {
        c.accent = own;
    }
    // Rings take their colours from there.
    let before = std::mem::replace(&mut f.c, c);
    let start = f.x;
    let day = Date::of(st.now);
    let on = |p: Piece| w.shows(p);
    macro_rules! space {
        ($w:expr) => {
            if f.x > start {
                f.gap($w);
            }
        };
    }
    macro_rules! label {
        ($usual:expr) => {
            if on(Piece::Label) {
                space!(7.0);
                f.text(if w.label.is_empty() { $usual } else { &w.label }, 11.0, 600, c.dim);
            }
        };
    }
    match w.kind {
        W::Weather => {
            if let Some(now) = &st.weather {
                if on(Piece::Icon) {
                    f.text(sky_glyph(now.sky, now.day), 14.0, 400, c.text);
                }
                label!(st.cfg.weather.town.as_ref().map_or("", |t| &t.name));
                if on(Piece::Value) {
                    space!(5.0);
                    f.text(&degrees(st, now.temp), 13.0, 600, c.text);
                }
                if let (true, Some(d)) = (on(Piece::Detail), now.days.first()) {
                    space!(6.0);
                    f.text(&format!("{} / {}", degrees(st, d.2), degrees(st, d.1)), 12.5, 400, c.dim);
                }
            }
        }
        W::Gpu => {
            let g = st.gpu_of(&w.card).map(|g| g.1);
            let load = g.and_then(|g| g.load);
            if on(Piece::Icon) {
                gauge(f, load.unwrap_or(0.0), g::SCREEN);
            }
            label!("GPU");
            if on(Piece::Value) {
                space!(7.0);
                f.sized(&load.map_or("–".into(), percent), "88%", 13.0, 600, c.text);
            }
            if let (true, Some(t)) = (on(Piece::Detail), g.and_then(|g| g.temperature)) {
                space!(6.0);
                f.sized(&format!("{} °C", t.round()), "88 °C", 12.5, 400, c.dim);
            }
        }
        W::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            if on(Piece::Icon) {
                gauge(f, v, g::MEMORY);
            }
            label!("RAM");
            if on(Piece::Value) {
                space!(8.0);
                f.sized(&percent(v), "88%", 13.0, 600, c.text);
            }
            if on(Piece::Detail) {
                space!(6.0);
                f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
            }
        }
        W::Cpu => {
            let v = st.stats.cpu;
            if on(Piece::Icon) {
                f.icon(g::CPU, 15.0, c.dim);
            }
            label!("CPU");
            if on(Piece::Value) {
                space!(7.0);
                f.sized(&percent(v), "88%", 13.0, 600, c.text);
            }
            if let (true, Some(r)) = (on(Piece::Detail), sensed(st, w)) {
                space!(6.0);
                let (t, wide) = r.text();
                f.sized(&t, &wide, 12.5, 400, stands_out(&c, r.value, w.limit().filter(|_| r.unit == "°C"), 10.0).unwrap_or(c.dim));
            }
            if on(Piece::Chart) {
                space!(8.0);
                let h: Vec<f32> = st.cpu.iter().copied().collect();
                sparkline(f, &h, load_color(&c, v));
            }
        }
        W::Sensor => {
            let r = sensed(st, w);
            if on(Piece::Icon) {
                f.icon(sensor_glyph(w.sensor()), 14.0, c.dim);
            }
            let name = smooth_core::sensors::short(w.sensor());
            if !w.label.is_empty() || !name.is_empty() {
                label!(name);
            }
            if on(Piece::Value) {
                space!(7.0);
                let (t, wide) = r.map_or(("–".into(), "88".into()), |r| r.text());
                let hot = r.filter(|r| r.unit == "°C").and_then(|r| stands_out(&c, r.value, w.limit(), 10.0));
                let col = hot.or(w.tint()).unwrap_or(c.text);
                f.sized(&t, &wide, 13.0, 600, col);
            }
            if on(Piece::Chart) {
                space!(8.0);
                let h: Vec<f32> = r.and_then(|r| st.measured.get(&r.name)).map_or(vec![], |h| h.iter().copied().collect());
                let most = r.and_then(|r| r.most()).unwrap_or(h.iter().fold(1.0, |a: f32, b| a.max(*b)) * 1.15);
                sparkline(f, &h.iter().map(|v| v / most).collect::<Vec<_>>(), c.accent);
            }
        }
        W::Disk => {
            let d = disk(st, w).cloned().unwrap_or_default();
            let what = w.what.unwrap_or(DiskShows::Free);
            if on(Piece::Icon) {
                let v = match what {
                    DiskShows::Free if d.total > 0 => 1.0 - d.free as f32 / d.total as f32,
                    DiskShows::Free => 0.0,
                    DiskShows::Activity => d.busy,
                };
                gauge(f, v, g::DISK);
            }
            let letter = format!("{}:", if d.total > 0 { d.letter } else { 'C' });
            label!(&letter);
            if on(Piece::Value) {
                space!(8.0);
                match what {
                    DiskShows::Free => f.text(&bytes(d.free), 13.0, 600, c.text),
                    DiskShows::Activity => f.sized(&percent(d.busy), "88%", 13.0, 600, c.text),
                }
            }
            if on(Piece::Detail) {
                space!(5.0);
                f.text(if what == DiskShows::Free { tr("free") } else { tr("active") }, 12.5, 400, c.dim);
            }
        }
        W::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                if on(Piece::Icon) {
                    space!(8.0);
                    f.text(&glyph.to_string(), 13.0, 600, c.accent);
                }
                if on(Piece::Value) {
                    space!(if on(Piece::Icon) { 4.0 } else { 8.0 });
                    f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                }
            }
            if on(Piece::Chart) {
                space!(8.0);
                let most = st.traffic.iter().map(|t| t.0 + t.1).fold(100_000.0, f32::max);
                let h: Vec<f32> = st.traffic.iter().map(|t| (t.0 + t.1) / most).collect();
                sparkline(f, &h, c.accent);
            }
        }
        W::Clock => {
            let (d, m) = moment(st, w);
            if on(Piece::Icon) {
                f.icon(g::CLOCK, 14.0, c.dim);
            }
            let zone = w.zone.map_or(String::new(), |z| format!("UTC{z:+}"));
            if !w.label.is_empty() || !zone.is_empty() {
                label!(&zone);
            }
            if on(Piece::Value) {
                space!(7.0);
                f.sized(&st.clock(m), &st.clock(20 * 60), 13.0, 600, c.text);
            }
            if on(Piece::Detail) {
                space!(6.0);
                f.text(&format!("{} {}", weekday_short(d.weekday()), d.d), 12.5, 400, c.dim);
            }
        }
        W::Text => {
            let t = if w.text.is_empty() { tr("Text") } else { &w.text };
            f.text(t, 13.0, 600, w.tint().unwrap_or(c.text));
        }
        W::File => {
            if on(Piece::Icon) {
                f.icon(g::FILE, 14.0, c.dim);
            }
            if !w.label.is_empty() {
                label!("");
            }
            if on(Piece::Value) {
                space!(7.0);
                let t = st.texts.get(&w.path).map_or("–", |t| t.as_str());
                f.text(t, 13.0, 600, w.tint().unwrap_or(c.text));
            }
        }
        W::Launch => {
            if on(Piece::Icon) {
                f.add(20.0, |ui, r| {
                    let web = w.open.is_empty() || w.open.contains("://");
                    let i = if web { IconRef::Glyph(g::GLOBE) } else { IconRef::App(w.open.clone()) };
                    ui.picture(&i, r.center(20.0, 20.0))
                });
            }
            if on(Piece::Label) {
                space!(7.0);
                f.text(&launches(st, w), 13.0, 600, c.text);
            }
        }
        W::Ai => limits(f, st),
        W::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        W::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        W::Wallpaper => {
            f.add(74.0, |ui, r| {
                let r = r.center(74.0, 32.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
        }
        W::Media | W::Divider | W::Space => {}
    }
    f.c = before;
}
fn sensor_glyph(name: &str) -> char {
    let n = name.to_lowercase();
    let has = |w: &str| n.contains(w);
    if has("temp") {
        g::TEMPERATURE
    } else if has("power") || has("voltage") {
        g::BOLT
    } else if has("fan") {
        g::FAN
    } else if has("frame") {
        g::GAME
    } else if has("memory") || has("ram") {
        g::MEMORY
    } else if has("gpu") {
        g::SCREEN
    } else {
        g::CPU
    }
}
/// The last minute of something as a small line.
fn sparkline(f: &mut Flow, values: &[f32], col: Color) {
    f.add(52.0, |ui, r| {
        let mut h = values.to_vec();
        while h.len() < 30 {
            h.insert(0, 0.0);
        }
        ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, col, true);
    });
}
/// The limits of AI accounts.
fn limits(f: &mut Flow, st: &State) {
    let c = f.c;
    let mut any = false;
    let cfg = &st.cfg.ai;
    if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
        // One small thing, quiet until a limit is nearly used up. The rest is a click away.
        f.add(24.0, |ui, r| {
            for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                let v = w.used / 100.0;
                ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
            }
        });
        return;
    }
    for (p, w) in on_bar(st) {
        let v = w.used / 100.0;
        let shown = cfg.shown(v);
        f.gap(if any { 12.0 } else { 0.0 });
        any = true;
        f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
        f.gap(7.0);
        if cfg.detail == Detail::Names {
            f.text(&p.name, 12.5, 400, c.dim);
            f.gap(5.0);
        }
        f.sized(&percent(shown), "88%", 13.0, 600, c.text);
    }
    if !any {
        f.icon(g::BOLT, 14.0, c.dim);
        f.gap(7.0);
        f.text(tr("AI limits"), 12.5, 400, c.dim);
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    match i {
        Island::Pill => left(f, st, ctx),
        Island::Apps => apps(f, st, ctx),
        Island::Status => status(f, st, ctx),
        // Parts of these.
        _ => {}
    }
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let (icon, slot) = (st.cfg.bar.icon_size, slot(st));
    f.room(5.0);
    f.add(slot, |ui, r| {
        let a = r.center(36f32.min(slot), 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Start);
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38f32.min(slot), 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            // With several windows it says how many.
            s.tip = Some(if t.windows.len() > 1 { format!("{name} · {}", plural(t.windows.len() as u64, "window", "windows")) } else { name.clone() });
            let mark = st.mark(t);
            s.detail = match &mark {
                Some(Mark::Count(n)) => plural(*n as u64, "notification", "notifications"),
                Some(_) => tr("Wants your attention").into(),
                None => String::new(),
            };
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            if alert {
                ui.p.fill(r.center(38f32.min(slot), 38f32.min(r.h)), 11.0, c.warn.alpha(0.26));
            }
            let draw = Drawn::App(ui.st.icon(key), name, mark);
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon.inset(-ROOM, -ROOM), draw, magnify: true });
            let col = if alert {
                c.warn
            } else if on {
                c.accent
            } else {
                c.dim
            };
            if let Some((v, state)) = st.progress(t) {
                use smooth_platform::tasklist::State;
                let q = rect(r.cx() - 13.0, r.bottom() - 6.5, 26.0, 4.0);
                let (v, col) = match state {
                    State::Error => (v.max(0.1), c.bad),
                    State::Paused => (v, c.warn),
                    // Without an end in sight it is only there.
                    State::Busy => (1.0, c.accent.alpha(0.5)),
                    _ => (v, c.good),
                };
                ui.p.fill(q, 2.0, c.track);
                ui.p.fill(rect(q.x, q.y, (q.w * v).max(4.0), q.h), 2.0, col);
                return;
            }
            // One for each window. In the app in front the first is long.
            let n = smooth_core::badge::dots(t.windows.len());
            let (small, gap) = (4.0, 3.0);
            let long = if !on {
                small
            } else if n > 1 {
                10.0
            } else {
                16.0
            };
            let all = long + (n.max(1) - 1) as f32 * (small + gap);
            let mut x = r.cx() - all / 2.0;
            for i in 0..n {
                let w = if i == 0 { long } else { small };
                ui.out.sprites.push(Sprite { key: format!("dot:{i}:{}", t.id), r: rect(x, r.bottom() - 6.5, w, small), draw: Drawn::Dot(col), magnify: false });
                x += w + gap;
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.room(5.0);
}

pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (height(st) - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    // Two lines meet here.
    let mid = f.h / 2.0;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, mid - 17.0, r.w, 18.0), Some(rect(r.x, mid, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(12.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(30.0, 30.0)),
                Some(picked) => ui.p.fill(r.center(28.0, 28.0), 9.0, picked),
                None if n.app == smooth_core::NAME => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, mid - 18.0, r.w, 19.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, mid, r.w, 17.0), 12.0, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, mid - 17.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, mid, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pill_leaves_media_alone_that_nobody_wants() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.track = Some(smooth_platform::media::Track { title: "Song".into(), playing: true, ..track() });
        assert_eq!((st.pill(), there(&st, &Widget::new(W::Media))), (Pill::Media, true));
        st.left.widgets = vec![Widget::new(W::Cpu)];
        assert_eq!((st.pill(), there(&st, &Widget::new(W::Media))), (Pill::Idle, false));
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(9));
        assert!(there(&st, &Widget::new(W::Media)), "the volume is shown all the same");
    }
    fn track() -> smooth_platform::media::Track {
        smooth_platform::media::Track {
            app: String::new(),
            title: String::new(),
            artist: String::new(),
            cover: None,
            playing: false,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        }
    }

    #[test]
    fn a_group_stays_as_wide_whatever_it_reads() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let reading = |v: f32| vec![smooth_core::sensors::Reading { name: "CPU temperature".into(), value: v, unit: "°C".into() }];
        for style in [Style::Line, Style::Stacked, Style::Plate] {
            let mut w = Widget::new(W::Cpu);
            w.style = Some(style);
            let mut wide = vec![];
            for (load, heat) in [(0.04, 9.0), (0.57, 61.0), (1.0, 104.0)] {
                (st.stats.cpu, st.sensors) = (load, reading(heat));
                wide.push(width(&st, &sh, &w));
            }
            assert!(wide.iter().all(|x| *x == wide[0]), "{style:?} {wide:?}");
            // Without the sensor there is no hole where it was.
            st.sensors.clear();
            assert!(width(&st, &sh, &w) < wide[0]);
            assert_eq!(cells(&st, &w).1.len(), 1);
        }
    }
    #[test]
    fn a_value_stands_out_from_its_limit_on() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        (st.stats.mem_total, st.stats.mem_used) = (100, 91);
        let mut w = Widget::new(W::Memory);
        w.style = Some(Style::Line);
        let mut col = |alert| {
            w.alert = alert;
            cells(&st, &w).1[0].2
        };
        assert_eq!((col(None), col(Some(95.0)), col(Some(0.0)), col(Some(80.0))), (Some(st.pal.warn), None, None, Some(st.pal.bad)));
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
