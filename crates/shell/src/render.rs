//! Draws any view into a file, without touching the screen: `levigo --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::badge::Badge;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Config, Island, Round};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::widgets::{Kind, Piece, Style, Widget};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// How far the list is scrolled, and the phase of the moving pictures.
static SCROLL: AtomicU32 = AtomicU32::new(0);
static PHASE: AtomicU32 = AtomicU32::new(0);
/// The pictures of a page of settings.
fn scenes(p: &mut Painter, st: &State, ctx: Ctx, list: &[(Rect, crate::scenes::Scene)]) {
    let look = crate::scenes::Look::of(st, p.shared(), ctx);
    for (r, s) in list {
        p.inner(*r, |p| crate::scenes::behind(p, st, *s));
        p.inner(*r, |p| crate::scenes::draw(p, st, *s, PHASE.load(Relaxed) as f32 / 1000.0, &look, ctx));
    }
}

/// `what out.png [light] [en|pl|ru|…] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [scroll=300] [phase=0.5]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        SCROLL.store(val("scroll").and_then(|s| s.parse().ok()).unwrap_or(0), Relaxed);
        PHASE.store(val("phase").and_then(|s| s.parse::<f32>().ok()).map_or(0, |v| (v * 1000.0) as u32), Relaxed);
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        // Everything an app icon can say.
        "bar-marks" => {
            let ids: Vec<String> = st.tasks.iter().map(|t| t.id.clone()).collect();
            for (i, t) in st.tasks.iter_mut().enumerate() {
                t.windows = (0..[1, 3, 2, 1, 5, 1, 1, 1][i % 8]).map(|n| 900 + i as isize * 10 + n).collect();
                st.owner.extend(t.windows.iter().map(|w| (*w, t.id.clone())));
            }
            (st.active, st.attention) = (910, [930].into());
            st.badges = [(ids[1].clone(), Badge::Count(3)), (ids[2].clone(), Badge::Count(128)), (ids[4].clone(), Badge::Dot)].into();
            st.progress.entry(950).or_default().value(26000);
            let p = st.progress.entry(960).or_default();
            p.value(46000);
            p.state(os::tasklist::State::Error);
            if let Some(p) = crate::icons::load(&ids[0], None) {
                st.overlays.insert(920, Bitmap::new(p.w, p.h, p.bgra));
            }
            return Some(vec![]);
        }
        "home" => What::Home,
        "month" => {
            st.cfg.home.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        // A row on its way to another place.
        "left-drag" => {
            st.picked = None;
            st.moving = Some(Moving { from: 4, to: 1, y: 173.0 });
            What::Settings(Page::Left)
        }
        "left-undo" => {
            st.picked = None;
            st.left_before = Some((st.left.clone(), tr("{} was removed").replace("{}", "Tokyo")));
            What::Settings(Page::Left)
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1, shape: 1.7 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "tray" | "tray-pins" | "tray-bar" | "tray-square" | "tray-sensors" | "tray-line" | "tray-stacked" | "tray-plate" | "tray-line-hot" | "tray-stacked-hot" | "tray-plate-hot" => {
            for (id, label) in [
                ("Microsoft.Windows.Explorer", "Explorer"),
                (r"C:\Windows\System32\notepad.exe", "Notepad"),
                (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
                ("MSEdge", "Microsoft Edge"),
                (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
                (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
            ] {
                let Some(p) = crate::icons::load(id, None) else { continue };
                let i = st.tray.len();
                st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
                let mut icon = os::tray::Icon::default();
                icon.tip = label.into();
                icon.pin_key = id.into();
                icon.image = Some(Arc::new(p));
                st.tray.push(icon);
                if matches!(i, 0 | 2 | 3) {
                    st.cfg.bar.toggle_tray_pin(id);
                }
            }
            match name {
                _ if ["tray-line", "tray-stacked", "tray-plate"].iter().any(|n| name.starts_with(n)) => {
                    readings(st);
                    measure(st);
                    st.gpus = st.perf.take().map(|p| p.gpus).unwrap_or_default();
                    st.left.widgets = [Kind::Cpu, Kind::Weather, Kind::Media].map(Widget::new).into();
                    st.left.group(match name.trim_end_matches("-hot") {
                        "tray-line" => Style::Line,
                        "tray-stacked" => Style::Stacked,
                        _ => Style::Plate,
                    });
                    (st.code, st.track) = (None, None);
                    st.own.clear();
                    st.events.clear();
                    // A bar that is low and close to the edge.
                    let b = &mut st.cfg.bar;
                    (b.stick, b.round, b.gap, b.margin, b.side, b.padding) = (true, Round { left: 0.5, middle: 0.5, right: 0.5, panels: 0.5 }, 10.0, 4.0, Some(4.0), 0.75);
                    (b.shadow, b.rim) = (0.5, 1.0);
                    let hot = name.ends_with("-hot");
                    st.stats.cpu = if hot { 0.97 } else { 0.07 };
                    (st.stats.mem_total, st.stats.mem_used) = (32 << 30, if hot { 30 << 30 } else { 12 << 30 });
                    if let Some(d) = st.stats.disks.first_mut() {
                        (d.total, d.free) = (1000 << 30, 412 << 30);
                    }
                    for r in st.sensors.iter_mut().filter(|r| r.name == "CPU temperature") {
                        r.value = if hot { 91.0 } else { 48.0 };
                    }
                    for g in &mut st.gpus {
                        (g.load, g.temperature) = (Some(if hot { 0.99 } else { 0.03 }), Some(if hot { 71.0 } else { 41.0 }));
                    }
                    return Some(vec![]);
                }
                "tray-sensors" => {
                    readings(st);
                    let one = |s: &str, l: &str, show: Option<Vec<Piece>>, c: &str| Widget { sensor: s.into(), label: l.into(), show, color: c.into(), ..Widget::new(Kind::Sensor) };
                    let value = || Some(vec![Piece::Value]);
                    st.left.widgets = vec![
                        one("Framerate", "", None, ""),
                        one("Frametime", "", value(), ""),
                        Widget::new(Kind::Divider),
                        one("CPU usage", "CPU", None, "#7dd3fc"),
                        one("CPU temperature", "", Some(vec![Piece::Value, Piece::Chart]), "#7dd3fc"),
                        one("CPU power", "", value(), "#7dd3fc"),
                        Widget::new(Kind::Divider),
                        one("GPU1 usage", "GPU", None, "#4ade80"),
                        one("GPU1 temperature", "", value(), "#4ade80"),
                        one("GPU1 power", "", value(), "#4ade80"),
                    ];
                    st.code = None;
                    st.track = None;
                    return Some(vec![]);
                }
                "tray-bar" | "tray-square" => {
                    if name == "tray-square" {
                        st.cfg.bar.stick = true;
                        st.cfg.bar.round = Round { left: 0.35, middle: 0.0, right: 0.7, ..Default::default() };
                    }
                    st.left.widgets = [Kind::Gpu, Kind::Cpu, Kind::Memory, Kind::Weather, Kind::Media].map(Widget::new).into();
                    measure(st);
                    st.gpus = st.perf.take().map(|p| p.gpus).unwrap_or_default();
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray" => What::Overflow,
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "quick-more" => {
            st.quick_page = 1;
            What::Quick(Quick::Main)
        }
        "perf" | "perf-memory" | "perf-disk" | "perf-net" | "perf-gpu0" | "perf-gpu1" => {
            st.chosen = match name {
                "perf-memory" => Perf::Memory,
                "perf-disk" => Perf::Disk(0),
                "perf-net" => Perf::Network,
                "perf-gpu0" => Perf::Gpu(0),
                "perf-gpu1" => Perf::Gpu(1),
                _ => Perf::Cpu,
            };
            measure(st);
            What::Widget(Island::Performance)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "power-other" => {
            (st.mode, st.battery) = (None, None);
            st.plans = vec![os::power::Plan { id: os::power::BALANCED, name: "Balanced".into(), active: false }, os::power::Plan { id: 2, name: "High performance".into(), active: true }];
            What::Quick(Quick::Power)
        }
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => {
                if p == "left" {
                    measure(st);
                    st.gpus = st.perf.take().map(|p| p.gpus).unwrap_or_default();
                    let mut d = Widget::new(Kind::Clock);
                    (d.zone, d.label) = (Some(9.0), "Tokyo".into());
                    st.left.widgets = [Kind::Cpu, Kind::Gpu, Kind::Disk, Kind::Divider].map(Widget::new).into_iter().chain([d]).chain([Kind::Weather, Kind::Media].map(Widget::new)).collect();
                    st.picked = Some(1);
                }
                if p == "sensors" {
                    readings(st);
                    let mut t = Widget::new(Kind::Sensor);
                    t.show = Some(vec![Piece::Icon, Piece::Label, Piece::Value, Piece::Chart]);
                    st.left.widgets = vec![Widget::new(Kind::Cpu), t, Widget::new(Kind::Memory), Widget::new(Kind::Media)];
                    st.picked = Some(1);
                    return Some(vec![What::Settings(Page::Left)]);
                }
                What::Settings(page(p)?)
            }
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// A computer that has had something to do for a while.
fn measure(st: &mut State) {
    use os::perf::*;
    const GB: u64 = 1 << 30;
    let engines = |a: f32, b: f32| [("3D", a), ("Copy", b), ("Video Encode", 0.0), ("Video Decode", b * 2.0)].map(|e| (e.0.to_string(), e.1)).to_vec();
    let mut d = Detail {
        cpu: Cpu {
            name: "Processor with a long name, 24 cores".into(),
            mhz: Some(5091),
            base_mhz: Some(3200),
            sockets: 1,
            cores: 24,
            cache: [2_228_224, 32 << 20, 36 << 20],
            virtualization: Some(true),
            processes: 444,
            threads: 7521,
            handles: 202_722,
            uptime: 197_638,
            ..Default::default()
        },
        memory: Memory {
            used: 18 * GB,
            total: 32 * GB,
            committed: 30 * GB,
            commit_limit: 68 * GB,
            cached: 6 * GB,
            paged: GB,
            nonpaged: GB,
            modules: Some(Modules { speed: Some(3200), used: 2, slots: 4 }),
            reserved: Some(240 << 20),
        },
        drives: vec![Drive { letters: "C:".into(), model: "Drive 970".into(), kind: "SSD (NVMe)".into(), response: Some(0.3), capacity: Some(1863 * GB), ..Default::default() }],
        net: Some(Link {
            name: "Ethernet".into(),
            adapter: "Ethernet Controller I225-V".into(),
            speed: Some(1_000_000_000),
            v4: Some("192.0.2.10".into()),
            v6: Some("2001:db8:f50e:6f4d:2741:f195:d2c9:1bc7".into()),
            ..Default::default()
        }),
        gpus: vec![
            Gpu {
                name: "Built-in Graphics 770".into(),
                dedicated: 128 << 20,
                shared: 16 * GB,
                dedicated_used: Some(0),
                shared_used: Some(GB / 2),
                driver: Some("32.0.101.7085".into()),
                ..Default::default()
            },
            Gpu {
                name: "Graphics Card 4080 SUPER".into(),
                dedicated: 16 * GB,
                shared: 16 * GB,
                dedicated_used: Some(4 * GB),
                shared_used: Some(GB / 8),
                temperature: Some(41.8),
                driver: Some("32.0.16.2147".into()),
                ..Default::default()
            },
        ],
    };
    let (mut kept, start) = (crate::history::History::default(), Instant::now());
    for i in 0..60 {
        let wave = |k: f32| (0.5 + 0.5 * (i as f32 * k).sin()) * 0.6;
        d.cpu.each = (0..32).map(|n| wave(0.2 + n as f32 * 0.07) * if n % 3 == 0 { 1.2 } else { 0.4 }).collect();
        d.cpu.load = d.cpu.each.iter().sum::<f32>() / 32.0;
        d.memory.used = 18 * GB + (wave(0.1) * GB as f32) as u64;
        (d.drives[0].busy, d.drives[0].read, d.drives[0].write) = (wave(0.7) * 0.3, wave(0.4) as f64 * 9e6, wave(0.9) as f64 * 4e6);
        if let Some(n) = &mut d.net {
            (n.down, n.up) = (wave(0.3) as f64 * 2e6, wave(0.5) as f64 * 3e5);
        }
        for (g, k) in d.gpus.iter_mut().zip([0.05, 0.9]) {
            g.engines = engines(wave(0.3) * k, 0.1 * k);
            g.load = g.engines.iter().map(|e| e.1).reduce(f32::max);
        }
        kept.add(d.clone(), start + Duration::from_secs(i));
    }
    (st.perf, st.traces) = (kept.now, kept.traces);
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// As an overlay of RTSS would tell them, during a game.
fn readings(st: &mut State) {
    st.sensors = [
        ("Framerate", 144.0, "FPS"),
        ("Frametime", 6.9, "ms"),
        ("CPU usage", 38.0, "%"),
        ("CPU temperature", 64.0, "°C"),
        ("CPU power", 92.0, "W"),
        ("CPU clock", 5100.0, "MHz"),
        ("GPU1 usage", 97.0, "%"),
        ("GPU1 temperature", 67.0, "°C"),
        ("GPU1 power", 285.0, "W"),
        ("GPU1 memory usage", 9.4, "GB"),
        ("GPU1 fan speed", 46.0, "%"),
    ]
    .map(|(n, value, u)| smooth_core::sensors::Reading { name: n.into(), value, unit: u.into() })
    .into();
    let warm = (0..30).map(|i| 58.0 + (i as f32 * 0.5).sin() * 5.0 + i as f32 * 0.15).collect();
    st.measured.insert("CPU temperature".into(), warm);
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Smooth updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1, own.2 + 1) } else { own };
    let release = Release { version, notes, url: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        scenes(p, st, ctx, &out.scenes);
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y - SCROLL.load(Relaxed) as f32, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                scenes(p, st, ctx, &o.scenes);
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, parts: 99, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(st, &what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(st, x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    st.left.widgets = [Kind::Wallpaper, Kind::Github, Kind::Cpu, Kind::Memory, Kind::Media, Kind::Ai, Kind::Disk].map(Widget::new).into();
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.left.widgets.retain(|w| w.kind != Kind::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.left.widgets.retain(|w| w.kind != Kind::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win {
                hwnd: *w,
                title: title.into(),
                aumid: t.id.clone(),
                exe: String::new(),
                pid: 1,
                minimized: w % 4 == 3,
                monitor: 1,
                shape: [1.78, 1.2, 0.75, 1.6][*w as usize % 4],
            });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        airplane: false,
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}
